//! Issue one client at a time. A tab owns the lifetime shared by its brokers.
//! Brokers check the shared flag at assignment even before control delivery.

use crossbeam_channel::Sender;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use super::register::{register_with_timeout, REGISTER_ACK_TIMEOUT};
use super::{FamilyId, NetworkHandle, NetworkProcessControl, RegistrationError};

type Control = Sender<NetworkProcessControl>;
#[derive(Debug)]
enum Target {
    Shared(Weak<Control>),
    Dedicated(Weak<Control>),
}
impl Target {
    fn control(&self) -> &Weak<Control> {
        match self {
            Self::Shared(tx) | Self::Dedicated(tx) => tx,
        }
    }
}
type Targets = Vec<Target>;

static NEXT: AtomicU64 = AtomicU64::new(1);

#[cfg(test)]
pub(super) fn test_client_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A tab's network lifetime, shared across documents and dedicated brokers.
/// Dropping a single renderer only unregisters that client.
#[derive(Clone, Debug)]
pub struct NetworkFamily {
    id: FamilyId,
    ended: Arc<AtomicBool>,
    targets: Arc<Mutex<Option<Targets>>>,
}

impl NetworkFamily {
    fn new(targets: Targets) -> Self {
        Self {
            id: FamilyId(NEXT.fetch_add(1, Ordering::Relaxed)),
            ended: Arc::default(),
            targets: Arc::new(Mutex::new(Some(targets))),
        }
    }

    pub(super) fn disconnected() -> Self {
        Self {
            id: FamilyId(0),
            ended: Arc::new(AtomicBool::new(true)),
            targets: Arc::new(Mutex::new(None)),
        }
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn mock() -> Self {
        Self::new(Vec::new())
    }

    fn targets(&self) -> std::sync::MutexGuard<'_, Option<Targets>> {
        self.targets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn live(&self) -> bool {
        !self.ended.load(Ordering::Acquire)
    }

    /// Retire every member without waiting for a renderer or a broker reply.
    pub(super) fn end(self) {
        self.ended.store(true, Ordering::Release);
        let targets = self.targets().take();
        for target in targets.into_iter().flatten() {
            if let Some(control) = target.control().upgrade() {
                let _ = control.send(match target {
                    Target::Shared(_) => NetworkProcessControl::EndFamily(self.id),
                    Target::Dedicated(_) => NetworkProcessControl::Shutdown,
                });
            }
        }
    }

    pub(super) fn root(control: &Arc<Control>) -> NetworkHandle {
        Self::new(vec![Target::Shared(Arc::downgrade(control))])
            .issue(control, "create_renderer_handle", REGISTER_ACK_TIMEOUT)
            .0
    }

    pub(super) fn attach(&self, control: &Arc<Control>) -> NetworkHandle {
        {
            let mut guard = self.targets();
            let Some(targets) = guard.as_mut() else {
                return NetworkHandle::disconnected();
            };
            targets.retain(|target| target.control().strong_count() != 0);
            targets.push(Target::Dedicated(Arc::downgrade(control)));
        }
        self.issue(control, "create_frame_handle", REGISTER_ACK_TIMEOUT)
            .0
    }

    pub(super) fn issue(
        &self,
        control: &Control,
        label: &'static str,
        timeout: Duration,
    ) -> (NetworkHandle, Result<(), RegistrationError>) {
        if !self.live() {
            return rejected(RegistrationError::Disconnected);
        }
        let client_id = NEXT.fetch_add(1, Ordering::Relaxed);
        let pending = super::renderer::Pending::default();
        let (response_tx, response_rx) = pending.channel();
        let sender = match register_with_timeout(
            control,
            client_id,
            self.id,
            Arc::clone(&self.ended),
            response_tx,
            label,
            timeout,
        ) {
            Ok(sender) => sender,
            Err(error) => {
                let (mut failed, result) = rejected(error);
                if self.live() {
                    failed.family = self.clone();
                    failed.control_tx = control.clone();
                }
                return (failed, result);
            }
        };
        // EndFamily racing the handshake either prevents the ack or closes
        // the new client. Never publish the acknowledged sender in that case.
        if !self.live() {
            return rejected(RegistrationError::Disconnected);
        }

        (
            NetworkHandle {
                client_id,
                family: self.clone(),
                request_tx: sender,
                control_tx: control.clone(),
                response_rx,
                buffered: std::cell::RefCell::default(),
                unregistered: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                pending,
                #[cfg(feature = "test-hooks")]
                mock_responses: None,
                #[cfg(feature = "test-hooks")]
                recorded_requests: None,
                #[cfg(feature = "test-hooks")]
                recorded_outgoing: None,
            },
            Ok(()),
        )
    }
}

fn rejected(error: RegistrationError) -> (NetworkHandle, Result<(), RegistrationError>) {
    let handle = NetworkHandle::disconnected();
    handle.unregistered.store(true, Ordering::Release);
    (handle, Err(error))
}

pub(super) fn unregister(control: &Control, client_id: u64) {
    let _ = control.send(NetworkProcessControl::UnregisterRenderer { client_id });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broker::requests::Requests;

    #[test]
    fn end_does_not_wait_for_an_ack_and_the_late_ack_grants_no_sender() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let family = NetworkFamily::new(vec![Target::Shared(Arc::downgrade(&tx))]);
        let pending = family.clone();
        let timeout = Duration::from_secs(10);
        let waiter = std::thread::spawn(move || pending.issue(&tx, "pending", timeout));
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = rx.recv_timeout(timeout).unwrap()
        else {
            panic!("expected registration");
        };
        family.clone().end();
        assert!(
            matches!(rx.recv_timeout(timeout).unwrap(), NetworkProcessControl::EndFamily(id) if id == family.id)
        );
        let mut requests = Requests::new();
        ack_tx.send(requests.register(client_id)).unwrap();
        let (handle, result) = waiter.join().unwrap();
        assert_eq!(result, Err(RegistrationError::Disconnected));
        assert_eq!(handle.client_id(), 0);
    }

    #[test]
    fn registration_timeout_does_not_orphan_the_next_document() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let family = NetworkFamily::new(Vec::new());
        let (failed, result) = family.issue(&tx, "timeout", Duration::ZERO);
        assert_eq!(result, Err(RegistrationError::Timeout));
        assert!(failed.unregistered.load(Ordering::Acquire));
        let _registration = rx.try_recv().unwrap();
        let _retirement = rx.try_recv().unwrap();
        let sibling = std::thread::spawn(move || failed.register_sibling(Duration::from_secs(5)));
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = rx.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!("expected retry")
        };
        let mut requests = Requests::new();
        ack_tx.send(requests.register(client_id)).unwrap();
        let (handle, result) = sibling.join().unwrap();
        assert_eq!(result, Ok(()));
        assert_eq!(handle.family().id, family.id);
    }
}
