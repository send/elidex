//! Browser-owned roots and renderer endpoints in the session client tree.
use crossbeam_channel::Sender;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use super::register::REGISTER_ACK_TIMEOUT;
#[cfg(test)]
pub(super) use super::registry::test_client_id;
use super::registry::ClientRegistry;
use super::{NetworkHandle, NetworkProcessControl, RegistrationError};

type Control = Sender<NetworkProcessControl>;

// Bind a newly spawned broker once, either to its own session or to a
// dedicated branch in the embedding session. Closing wins over late binding.
#[derive(Default)]
enum Binding {
    #[default]
    Fresh,
    Active(Scope),
    Closed,
}

#[derive(Clone, Default)]
pub(super) struct BrokerLifetime(Arc<std::sync::Mutex<Binding>>);

impl BrokerLifetime {
    fn binding(&self) -> std::sync::MutexGuard<'_, Binding> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn scope(&self) -> Scope {
        let mut binding = self.binding();
        if matches!(*binding, Binding::Fresh) {
            *binding = Binding::Active(Scope::new(ClientRegistry::default()));
        }
        match &*binding {
            Binding::Active(scope) => scope.clone(),
            _ => Scope::unavailable(false),
        }
    }

    pub(super) fn bind(&self, scope: Scope) -> bool {
        let mut binding = self.binding();
        if !matches!(*binding, Binding::Fresh) {
            return false;
        }
        *binding = Binding::Active(scope);
        true
    }

    pub(super) fn close(&self) {
        let previous = std::mem::replace(&mut *self.binding(), Binding::Closed);
        if let Binding::Active(scope) = previous {
            scope.end();
        }
    }
}

pub(super) struct BrokerExit(pub(super) BrokerLifetime);

impl Drop for BrokerExit {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Sole browser-side authority for retiring a network client tree.
#[must_use = "dropping the root retires all its clients"]
#[derive(Debug)]
pub struct NetworkRoot(Scope);

/// Authority to submit a top-level navigation for one registration tree.
/// The browser keeps this separate from handles shared with frames.
#[derive(Debug, Clone, Copy)]
pub struct RootNavigation(u64);

impl RootNavigation {
    #[cfg(test)]
    pub(super) fn tree_for_test(self) -> u64 {
        self.0
    }

    pub(super) fn permits(self, tree: u64) -> bool {
        self.0 == tree && tree != 0
    }
}

impl NetworkRoot {
    /// Issue the navigation authority for this window.
    #[must_use]
    pub fn navigation(&self) -> RootNavigation {
        self.0.navigation()
    }

    /// An inert root for use without a broker.
    pub fn disconnected() -> Self {
        Self(Scope::unavailable(false))
    }

    /// Retire this tree. Repeated calls and dropping the root are harmless.
    pub fn end(&self) {
        self.0.end();
    }
}

impl Drop for NetworkRoot {
    fn drop(&mut self) {
        self.end();
    }
}

#[derive(Debug)]
struct Branch {
    local: Option<super::LocalOwner>,
    registry: ClientRegistry,
    id: u64,
    // A dedicated broker may outlive its first document.
    parent: Option<Scope>,
}

impl Drop for Branch {
    fn drop(&mut self) {
        self.registry.retire(self.id);
    }
}

#[derive(Clone, Debug)]
pub(super) struct Scope(Arc<Branch>);

impl NetworkHandle {
    /// Observe this client, or the issuing scope after a failed registration.
    #[must_use]
    pub fn retirement(&self) -> super::NetworkRetirement {
        let id = if self.client_id == 0 {
            self.scope.0.id
        } else {
            self.client_id
        };
        super::NetworkRetirement::new(self.scope.registry().clone(), id)
    }
}

impl Scope {
    pub(super) fn unavailable(offline: bool) -> Self {
        Self(Arc::new(Branch {
            local: offline.then(super::LocalOwner::new),
            registry: ClientRegistry::default(),
            id: 0,
            parent: None,
        }))
    }

    pub(super) fn new(registry: ClientRegistry) -> Self {
        let id = registry.root().unwrap_or(0);
        Self(Arc::new(Branch {
            local: None,
            registry,
            id,
            parent: None,
        }))
    }

    fn navigation(&self) -> RootNavigation {
        RootNavigation(self.0.id)
    }

    pub(super) fn standalone_navigation(&self, owner: &Self) -> Option<RootNavigation> {
        let parent = self.0.parent.as_ref()?;
        Arc::ptr_eq(&parent.0, &owner.0).then(|| self.navigation())
    }

    pub(super) fn offline(&self) -> bool {
        self.0.local.is_some()
    }

    pub(super) fn local_owner(&self) -> Option<&super::LocalOwner> {
        self.0.local.as_ref()
    }

    pub(super) fn live(&self) -> bool {
        self.0.registry.live(self.0.id)
    }

    pub(super) fn end(&self) {
        self.0.registry.retire(self.0.id);
    }

    pub(super) fn registry(&self) -> &ClientRegistry {
        &self.0.registry
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn mock_client(&self, handle: &mut NetworkHandle, parent: Option<u64>) -> bool {
        let (output, rx) = handle.pending.channel();
        let Some(id) = self.0.registry.mock(
            parent.unwrap_or(self.0.id),
            &handle.control_tx,
            output.clone(),
        ) else {
            return false;
        };
        handle.client_id = id;
        handle.scope = self.clone();
        handle.local_output = Some(output);
        handle.response_rx = rx;
        true
    }

    pub(super) fn retire(&self, client: u64) {
        self.0.registry.retire(client);
    }

    pub(super) fn child(&self) -> Self {
        let Some(id) = self.0.registry.branch(self.0.id) else {
            return Self::unavailable(false);
        };
        Self(Arc::new(Branch {
            local: None,
            registry: self.0.registry.clone(),
            id,
            parent: Some(self.clone()),
        }))
    }

    pub(super) fn first_renderer(&self, control: &Arc<Control>) -> NetworkHandle {
        self.issue(
            control,
            None,
            "create_renderer_handle",
            REGISTER_ACK_TIMEOUT,
        )
        .0
    }

    pub(super) fn create_root(&self, control: &Arc<Control>) -> (NetworkRoot, NetworkHandle) {
        let scope = self.child();
        let handle = scope.first_renderer(control);
        (NetworkRoot(scope), handle)
    }

    pub(super) fn attach(
        &self,
        control: &Arc<Control>,
        lifetime: &BrokerLifetime,
    ) -> (NetworkHandle, Result<(), RegistrationError>) {
        let Some(id) = self.0.registry.dedicated(self.0.id, control) else {
            return rejected(RegistrationError::Disconnected);
        };
        let child = Self(Arc::new(Branch {
            local: None,
            registry: self.0.registry.clone(),
            id,
            parent: Some(self.clone()),
        }));
        if !lifetime.bind(child.clone()) {
            return rejected(RegistrationError::Disconnected);
        }
        child.issue(control, None, "create_frame_handle", REGISTER_ACK_TIMEOUT)
    }

    pub(super) fn issue(
        &self,
        control: &Arc<Control>,
        parent: Option<u64>,
        label: &'static str,
        timeout: Duration,
    ) -> (NetworkHandle, Result<(), RegistrationError>) {
        self.issue_until(
            control,
            parent,
            label,
            std::time::Instant::now() + timeout.min(REGISTER_ACK_TIMEOUT),
        )
    }

    pub(super) fn issue_until(
        &self,
        control: &Arc<Control>,
        parent: Option<u64>,
        label: &'static str,
        deadline: std::time::Instant,
    ) -> (NetworkHandle, Result<(), RegistrationError>) {
        match self
            .begin_issue(control, parent, label, deadline)
            .and_then(PendingIssue::wait)
        {
            Ok(handle) => (handle, Ok(())),
            Err(error) => {
                let (mut handle, result) = rejected(error);
                handle.scope = self.clone();
                handle.control_tx = control.clone();
                (handle, result)
            }
        }
    }

    pub(super) fn begin_issue(
        &self,
        control: &Arc<Control>,
        parent: Option<u64>,
        label: &'static str,
        deadline: std::time::Instant,
    ) -> Result<PendingIssue, RegistrationError> {
        let pending = super::renderer::Pending::default();
        let (output, events) = pending.channel();
        let registration = self.0.registry.start(
            parent.unwrap_or(self.0.id),
            control,
            output.clone(),
            label,
            deadline,
        )?;
        Ok(PendingIssue {
            endpoint: Endpoint {
                client_id: registration.id(),
                scope: self.clone(),
                control: control.clone(),
                output,
                events,
                pending,
            },
            registration,
        })
    }
}

pub(super) struct PendingIssue {
    pub(super) registration: super::register::PendingRegistration,
    pub(super) endpoint: Endpoint,
}

impl PendingIssue {
    pub(super) fn wait(self) -> Result<NetworkHandle, RegistrationError> {
        self.registration
            .receive()
            .map(|sender| self.endpoint.connect(sender))
    }
}

pub(super) struct Endpoint {
    client_id: u64,
    scope: Scope,
    control: Arc<Control>,
    output: super::renderer::Output,
    events: crossbeam_channel::Receiver<super::renderer::Notice>,
    pending: super::renderer::Pending,
}

impl Endpoint {
    pub(super) fn connect(self, sender: super::requests::RequestSender) -> NetworkHandle {
        NetworkHandle {
            client_id: self.client_id,
            next_ws: std::cell::Cell::default(),
            next_sse: std::cell::Cell::default(),
            scope: self.scope,
            request_tx: sender,
            control_tx: self.control,
            local_output: Some(self.output),
            response_rx: self.events,
            realtime_consumed: std::cell::Cell::default(),
            buffered: std::cell::RefCell::default(),
            unregistered: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            pending: self.pending,
            #[cfg(feature = "test-hooks")]
            mock_responses: None,
            #[cfg(feature = "test-hooks")]
            recorded_requests: None,
            #[cfg(feature = "test-hooks")]
            recorded_outgoing: None,
            #[cfg(feature = "test-hooks")]
            mock_streams: std::cell::RefCell::default(),
        }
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
    fn broker_exit_closes_issuance_before_an_ack_can_publish() {
        let broker = BrokerLifetime::default();
        let scope = broker.scope().child();
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let (output, _events) = super::super::renderer::Pending::default().channel();
        let registration = scope
            .0
            .registry
            .start(
                scope.0.id,
                &tx,
                output,
                "test",
                std::time::Instant::now() + REGISTER_ACK_TIMEOUT,
            )
            .unwrap();
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = rx.try_recv().unwrap()
        else {
            panic!("expected registration");
        };
        let mut requests = Requests::new();
        ack_tx.send(requests.register(client_id)).unwrap();
        drop(BrokerExit(broker.clone()));
        assert!(!scope.live());
        assert!(!broker.scope().child().live());
        assert!(matches!(
            registration.receive(),
            Err(RegistrationError::Disconnected)
        ));
        assert_eq!(
            rx.try_iter()
                .filter(|msg| matches!(msg, NetworkProcessControl::UnregisterRenderer { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn end_does_not_wait_for_an_ack_and_the_late_ack_grants_no_sender() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let scope = Scope::new(ClientRegistry::default());
        let pending = scope.clone();
        let timeout = Duration::from_secs(10);
        let waiter = std::thread::spawn(move || pending.issue(&tx, None, "pending", timeout));
        let NetworkProcessControl::RegisterRenderer {
            client_id, ack_tx, ..
        } = rx.recv_timeout(timeout).unwrap()
        else {
            panic!("expected registration");
        };
        scope.clone().end();
        assert!(
            matches!(rx.recv_timeout(timeout).unwrap(), NetworkProcessControl::UnregisterRenderer { client_id: id } if id == client_id)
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
        let scope = Scope::new(ClientRegistry::default());
        let (failed, result) = scope.issue(&Arc::new(tx), None, "timeout", Duration::ZERO);
        assert_eq!(result, Err(RegistrationError::Timeout));
        assert!(failed.unregistered.load(Ordering::Acquire));
        assert!(rx.is_empty());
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
        assert_eq!(handle.scope.0.id, scope.0.id);
    }
}

#[cfg(test)]
mod deadline_tests {
    use super::*;

    #[test]
    fn gate_expired_entry_sends_no_registration() {
        let scope = Scope::new(ClientRegistry::default());
        let (tx, rx) = crossbeam_channel::unbounded();
        let (_, status) = scope.issue(&Arc::new(tx), None, "deadline", Duration::ZERO);
        assert_eq!(status, Err(RegistrationError::Timeout));
        assert!(rx.is_empty());
    }
}
