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
#[derive(Debug, Default)]
struct Targets {
    brokers: Vec<Target>,
    slots: std::collections::HashMap<u64, Weak<dyn Release>>,
}

trait Release: Send + Sync {
    fn release(&self);
}

impl<T: Send> Release for Mutex<Option<T>> {
    fn release(&self) {
        let value = self
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        drop(value);
    }
}

/// A single-use payload. The owner can claim it once. Ending its
/// family drops an unclaimed value even if the owner stops running.
pub struct FamilySlot<T> {
    family: NetworkFamily,
    id: u64,
    value: Arc<Mutex<Option<T>>>,
}

impl<T> FamilySlot<T> {
    /// Claim the payload unless the family has already ended.
    pub fn take(self) -> Option<T> {
        let mut value = self
            .value
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // The acquire load orders the claim against end. A concurrent
        // release waits only for this move, never for work on the value.
        if self.family.retired() {
            return None;
        }
        value.take()
    }
}

impl<T> Drop for FamilySlot<T> {
    fn drop(&mut self) {
        if let Some(targets) = self.family.targets().as_mut() {
            targets.slots.remove(&self.id);
        }
    }
}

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
    fn new(brokers: Vec<Target>) -> Self {
        Self {
            id: FamilyId(NEXT.fetch_add(1, Ordering::Relaxed)),
            ended: Arc::default(),
            targets: Arc::new(Mutex::new(Some(Targets {
                brokers,
                ..Targets::default()
            }))),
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

    /// A missing network connection still permits local work. Only an
    /// explicit family end revokes an owner's authority to run locally.
    #[must_use]
    pub fn retired(&self) -> bool {
        self.id.0 != 0 && !self.live()
    }

    /// Attach one payload to the family. Values must be safe to drop
    /// promptly on the closing thread. No user code runs under the lock.
    pub fn hold<T: Send + 'static>(&self, payload: T) -> Option<FamilySlot<T>> {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let value = Arc::new(Mutex::new(Some(payload)));
        let weak = Arc::downgrade(&value);
        if let Some(targets) = self.targets().as_mut() {
            targets.slots.insert(id, weak);
        } else if self.retired() {
            return None;
        }
        Some(FamilySlot {
            family: self.clone(),
            id,
            value,
        })
    }

    /// Retire every member without waiting for a renderer or a broker reply.
    pub(super) fn end(self) {
        let Some(targets) = ({
            let mut guard = self.targets();
            self.ended.store(true, Ordering::Release);
            guard.take()
        }) else {
            return;
        };
        for slot in targets
            .slots
            .into_values()
            .filter_map(|weak| weak.upgrade())
        {
            slot.release();
        }
        for target in targets.brokers {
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
            targets
                .brokers
                .retain(|target| target.control().strong_count() != 0);
            targets
                .brokers
                .push(Target::Dedicated(Arc::downgrade(control)));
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
    fn revoke_unread_values_without_holding_the_family_lock() {
        struct Probe(NetworkFamily);
        impl Drop for Probe {
            fn drop(&mut self) {
                assert!(self.0.targets.try_lock().is_ok());
            }
        }
        let family = NetworkFamily::new(Vec::new());
        let taken = family.hold(Probe(family.clone())).unwrap();
        let dropped = family.hold(Probe(family.clone())).unwrap();
        assert!(taken.take().is_some());
        drop(dropped);
        assert!(family.targets().as_ref().unwrap().slots.is_empty());
        let unread = family.hold(Probe(family.clone())).unwrap();
        family.clone().end();
        assert!(unread.take().is_none());
        assert!(family.hold(Probe(family.clone())).is_none());
    }

    #[test]
    fn ending_the_family_revokes_a_subscription_body_before_consumption() {
        let family = NetworkFamily::new(Vec::new());
        let (publisher, events) = crate::broker::delivery::for_family(family.clone());
        use crate::broker::{FetchEvent, FetchId};
        let a = FetchId::next();
        let b = FetchId::next();
        let id = FetchId::next();
        let late = FetchId::next();
        events.reserve(a);
        events.reserve(b);
        events.reserve(late);
        publisher.send(FetchEvent::NotStarted(a)).unwrap();
        publisher
            .send(FetchEvent::Response(b, Err("refused".into())))
            .unwrap();
        events.reserve(id);
        let body = bytes::Bytes::from(vec![1, 2, 3]);
        let response = crate::Response {
            status: 200,
            headers: vec![],
            body: body.clone(),
            url: url::Url::parse("https://example.test/").unwrap(),
            version: crate::HttpVersion::H1,
            url_list: vec![],
            is_redirect_tainted: false,
        };
        let mut other = response.clone();
        other.body = bytes::Bytes::new();
        publisher
            .send(FetchEvent::Response(id, Ok(response)))
            .unwrap();
        assert!(!body.is_unique());
        publisher
            .send(FetchEvent::Started(late, std::time::Instant::now()))
            .unwrap();
        family.end();
        assert!(body.is_unique());
        publisher
            .send(FetchEvent::Response(late, Ok(other)))
            .unwrap();
        assert!(matches!(events.try_recv(),Ok(FetchEvent::NotStarted(actual)) if actual==a));
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==b && e=="refused")
        );
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==id && e=="aborted")
        );
        assert!(matches!(events.try_recv(),Ok(FetchEvent::Started(actual,_)) if actual==late));
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==late && e=="aborted")
        );
        assert!(matches!(
            events.try_recv(),
            Err(crossbeam_channel::TryRecvError::Empty)
        ));
    }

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
