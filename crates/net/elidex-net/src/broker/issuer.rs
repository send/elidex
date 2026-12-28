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
    tables: Vec<Weak<dyn FamilyTable>>,
}

/// Storage owned by one subscriber or image driver. A family never
/// holds its registration lock while calling a table.
pub trait FamilyTable: Send + Sync {
    /// Detach unread payloads under the table lock, then drop them outside it.
    fn retire(&self);
    /// The owner is leaving. Empty the table before unregistering it,
    /// even if a producer has already upgraded its weak reference.
    fn depart(&self);
}

/// Keeps a table registered until its owner goes away.
#[must_use]
pub struct FamilyRegistration {
    family: NetworkFamily,
    table: Weak<dyn FamilyTable>,
}

impl Drop for FamilyRegistration {
    fn drop(&mut self) {
        if let Some(table) = self.table.upgrade() {
            table.depart();
        }
        if let Some(targets) = self.family.targets().as_mut() {
            targets.tables.retain(|table| !table.ptr_eq(&self.table));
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

    /// Register once per table. A table arriving after shutdown is
    /// retired immediately. A disconnected local client has no family.
    pub fn register_table<T: FamilyTable + 'static>(&self, table: &Arc<T>) -> FamilyRegistration {
        let weak: Weak<dyn FamilyTable> = Arc::<T>::downgrade(table);
        let registered = {
            let mut guard = self.targets();
            if let Some(targets) = guard.as_mut() {
                targets.tables.push(weak.clone());
                true
            } else {
                false
            }
        };
        if !registered && self.retired() {
            table.retire();
        }
        FamilyRegistration {
            family: self.clone(),
            table: weak,
        }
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
        for table in targets.tables.into_iter().filter_map(|weak| weak.upgrade()) {
            table.retire();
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
    fn tables_retire_once_outside_the_registration_lock() {
        struct Probe(NetworkFamily, AtomicBool);
        impl FamilyTable for Probe {
            fn depart(&self) {
                assert!(self.0.targets.try_lock().is_ok());
            }
            fn retire(&self) {
                assert!(self.0.targets.try_lock().is_ok());
                assert!(!self.1.swap(true, Ordering::Relaxed));
            }
        }
        let family = NetworkFamily::new(Vec::new());
        let probe = || Arc::new(Probe(family.clone(), AtomicBool::default()));
        let removed = probe();
        drop(family.register_table(&removed));
        assert!(family.targets().as_ref().unwrap().tables.is_empty());
        let live = probe();
        let _registration = family.register_table(&live);
        family.clone().end();
        family.clone().end();
        let late = probe();
        let _late = family.register_table(&late);
        assert!(!removed.1.load(Ordering::Relaxed));
        assert!(live.1.load(Ordering::Relaxed));
        assert!(late.1.load(Ordering::Relaxed));
    }

    fn success(body: bytes::Bytes) -> crate::Response {
        crate::Response {
            status: 200,
            headers: vec![],
            body,
            url: url::Url::parse("https://example.test/").unwrap(),
            version: crate::HttpVersion::H1,
            url_list: vec![],
            is_redirect_tainted: false,
        }
    }

    #[test]
    fn consume_rejects_success_before_the_family_reaches_this_table() {
        use crate::broker::{FetchEvent, FetchId};
        let family = NetworkFamily::new(Vec::new());
        let (publisher, events) = crate::broker::delivery::for_family(family.clone());
        let id = FetchId::next();
        events.reserve(id);
        publisher
            .send(FetchEvent::Response(id, Ok(success(bytes::Bytes::new()))))
            .unwrap();
        // Pause end after publishing its flag, before draining the tables.
        family.ended.store(true, Ordering::Release);
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==id && e=="aborted")
        );
    }

    #[test]
    fn ending_the_family_revokes_a_subscription_body_before_consumption() {
        use crate::broker::{FetchEvent, FetchId};
        let family = NetworkFamily::new(Vec::new());
        let (publisher, events) = crate::broker::delivery::for_family(family.clone());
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
        let response = success(body.clone());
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
