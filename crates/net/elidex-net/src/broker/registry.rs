//! A session's network clients. Only published entries can issue children.
//! Removing a branch detaches its rows before any broker is notified.
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use super::{cancel::Blocking, delivery, outbox, renderer, FetchId, NetworkProcessControl};

#[derive(Debug, Default)]
pub(super) struct Destinations {
    pub renderer: Option<renderer::Output>,
    pub subscriber: Option<delivery::Publisher>,
    pub blocking: HashMap<FetchId, Blocking>,
}

type Control = crossbeam_channel::Sender<NetworkProcessControl>;
static NEXT: AtomicU64 = AtomicU64::new(1);

fn allocate(counter: &AtomicU64) -> Option<u64> {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .ok()
}

pub(super) fn local_id() -> Option<u64> {
    allocate(&NEXT)
}

#[cfg(test)]
pub(super) fn test_client_id() -> u64 {
    allocate(&NEXT).unwrap()
}

#[derive(Debug)]
enum State {
    Root,
    Dedicated(Weak<Control>),
    Reserved(Weak<Control>),
    Published(Weak<Control>),
}

#[derive(Debug)]
struct Row {
    parent: Option<u64>,
    children: HashSet<u64>,
    state: State,
    work: Arc<super::work::ClientWork>,
    destinations: Destinations,
    tables: Vec<Weak<dyn RetirementTable>>,
}

#[derive(Debug, Default, Clone)]
pub(super) struct ClientRegistry(Arc<Mutex<HashMap<u64, Row>>>);

impl ClientRegistry {
    fn rows(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Row>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn insert(rows: &mut HashMap<u64, Row>, parent: Option<u64>, state: State) -> Option<u64> {
        let id = allocate(&NEXT)?;
        let mut tree = id;
        if let Some(parent) = parent {
            let row = rows.get_mut(&parent)?;
            if matches!(row.state, State::Reserved(_)) {
                return None;
            }
            // The process root owns independent window branches. A dedicated
            // broker further down the tree changes lifetime, not accounting.
            if row.parent.is_some() {
                tree = row.work.tree;
            }
            row.children.insert(id);
        }
        rows.insert(
            id,
            Row {
                parent,
                children: HashSet::new(),
                state,
                work: Arc::new(super::work::ClientWork::new(tree)),
                destinations: Destinations::default(),
                tables: Vec::new(),
            },
        );
        Some(id)
    }

    pub(super) fn root(&self) -> Option<u64> {
        Self::insert(&mut self.rows(), None, State::Root)
    }

    pub(super) fn branch(&self, parent: u64) -> Option<u64> {
        Self::insert(&mut self.rows(), Some(parent), State::Root)
    }

    pub(super) fn dedicated(&self, parent: u64, control: &Arc<Control>) -> Option<u64> {
        Self::insert(
            &mut self.rows(),
            Some(parent),
            State::Dedicated(Arc::downgrade(control)),
        )
    }

    pub(super) fn live(&self, id: u64) -> bool {
        self.rows()
            .get(&id)
            .is_some_and(|row| !matches!(row.state, State::Reserved(_)))
    }

    pub(super) fn client_work(&self, id: u64) -> Option<Arc<super::work::ClientWork>> {
        let rows = self.rows();
        let row = rows.get(&id)?;
        matches!(row.state, State::Published(_)).then(|| row.work.clone())
    }

    pub(super) fn with_client<T>(
        &self,
        id: u64,
        action: impl FnOnce(&mut Destinations) -> T,
    ) -> Option<T> {
        let mut rows = self.rows();
        let row = rows.get_mut(&id)?;
        if !matches!(row.state, State::Published(_)) {
            return None;
        }
        Some(action(&mut row.destinations))
    }

    #[cfg(feature = "test-hooks")]
    pub(super) fn mock(
        &self,
        parent: u64,
        control: &Arc<Control>,
        output: renderer::Output,
    ) -> Option<u64> {
        let mut rows = self.rows();
        let id = Self::insert(
            &mut rows,
            Some(parent),
            State::Published(Arc::downgrade(control)),
        )?;
        rows.get_mut(&id)?.destinations.renderer = Some(output);
        Some(id)
    }

    pub(super) fn start(
        &self,
        parent: u64,
        control: &Arc<Control>,
        output: super::renderer::Output,
        label: &'static str,
        deadline: std::time::Instant,
    ) -> Result<super::register::PendingRegistration, super::RegistrationError> {
        let mut rows = self.rows();
        if !rows.contains_key(&parent) {
            return Err(super::RegistrationError::Disconnected);
        }
        if std::time::Instant::now() >= deadline {
            return Err(super::RegistrationError::Timeout);
        }
        let id = Self::insert(
            &mut rows,
            Some(parent),
            State::Reserved(Arc::downgrade(control)),
        )
        .ok_or(super::RegistrationError::Disconnected)?;
        let row = rows.get_mut(&id).expect("inserted client");
        row.destinations.renderer = Some(output.clone());
        let result = super::register::send_registration(
            control,
            id,
            row.work.clone(),
            output,
            label,
            deadline,
        );
        drop(rows);
        match result {
            Ok(pending) => Ok(pending.tracked(self.clone())),
            Err(error) => {
                self.retire(id);
                tracing::warn!(client_id = id, caller = label, "registration send failed");
                Err(error)
            }
        }
    }

    #[cfg(test)]
    fn reserve(&self, parent: u64, control: &Arc<Control>) -> Option<u64> {
        Self::insert(
            &mut self.rows(),
            Some(parent),
            State::Reserved(Arc::downgrade(control)),
        )
    }

    pub(super) fn publish(
        &self,
        id: u64,
        deadline: std::time::Instant,
    ) -> Result<(), super::RegistrationError> {
        let mut rows = self.rows();
        let Some(row) = rows.get_mut(&id) else {
            return Err(super::RegistrationError::Disconnected);
        };
        let State::Reserved(control) = &row.state else {
            return Err(super::RegistrationError::Disconnected);
        };
        if control.strong_count() == 0 {
            return Err(super::RegistrationError::Disconnected);
        }
        if std::time::Instant::now() >= deadline {
            return Err(super::RegistrationError::Timeout);
        }
        row.state = State::Published(control.clone());
        Ok(())
    }

    pub(super) fn retire(&self, id: u64) {
        let mut discarded = Vec::new();
        let mut events = Vec::new();
        let removed = {
            let mut rows = self.rows();
            if let Some(parent) = rows.get(&id).and_then(|r| r.parent) {
                if let Some(row) = rows.get_mut(&parent) {
                    row.children.remove(&id);
                }
            }
            let mut work = vec![id];
            let mut removed = Vec::new();
            while let Some(next) = work.pop() {
                if let Some(row) = rows.remove(&next) {
                    #[cfg(test)]
                    super::visits::record(|v| v.rows += 1);
                    let operations = row.work.detach();
                    work.extend(row.children.iter().copied());
                    let replies = row
                        .destinations
                        .renderer
                        .as_ref()
                        .and_then(|tx| tx.retire(&mut discarded, &mut events));
                    let notices = row
                        .destinations
                        .subscriber
                        .as_ref()
                        .and_then(|tx| tx.retire(&mut discarded));
                    removed.push((next, row, operations, replies, notices));
                }
            }
            removed
        };
        // Notify children first. A dedicated broker must still be running
        // when its clients are withdrawn.
        let branch = removed.len() > 1;
        let mut affected = HashMap::new();
        let mut callbacks = Vec::new();
        for (client_id, row, operations, replies, notices) in removed.into_iter().rev() {
            callbacks.extend(row.tables);
            let _ = outbox::flush(replies);
            let _ = outbox::flush(notices);
            for tx in row.destinations.blocking.into_values() {
                let _ = tx.try_send(Err("aborted".into()));
            }
            if let Some(work) = operations {
                for token in work.into_values() {
                    token.cancel();
                }
            }
            match row.state {
                State::Root => {}
                State::Dedicated(control) => {
                    if let Some(tx) = control.upgrade() {
                        let _ = tx.send(NetworkProcessControl::Shutdown);
                    }
                }
                State::Reserved(control) | State::Published(control) => {
                    if let Some(tx) = control.upgrade() {
                        super::issuer::unregister(&tx, client_id);
                        if branch {
                            affected.insert(Arc::as_ptr(&tx), tx);
                        }
                    }
                }
            }
        }
        for target in affected.into_values() {
            let _ = target.send(NetworkProcessControl::PruneRetired);
        }
        // No external code can interrupt cancellation or strand a reserved notice.
        for table in callbacks.into_iter().filter_map(|weak| weak.upgrade()) {
            table.retire();
        }
    }
}

/// Payloads owned outside the broker. Callbacks run without the registry lock:
/// an image job may hold its own lock while checking retirement.
pub trait RetirementTable: Send + Sync {
    /// Discard queued work and wake the owner after retirement.
    fn retire(&self);
    /// Discard unread payloads when the owner leaves, even if a producer is active.
    fn depart(&self);
}

/// Observation only. A missing broker still permits local image conversion.
#[derive(Clone)]
pub struct NetworkRetirement {
    registry: ClientRegistry,
    id: u64,
}

impl NetworkRetirement {
    pub(super) fn new(registry: ClientRegistry, id: u64) -> Self {
        Self { registry, id }
    }

    /// Whether this client or its issuing scope has been retired.
    #[must_use]
    pub fn retired(&self) -> bool {
        self.id != 0 && !self.registry.live(self.id)
    }

    /// Register once per table. Late registration immediately retires the table.
    pub fn register_table<T: RetirementTable + 'static>(
        &self,
        table: &Arc<T>,
    ) -> RetirementRegistration {
        let weak: Weak<dyn RetirementTable> = Arc::<T>::downgrade(table);
        if self.id != 0 {
            let mut rows = self.registry.rows();
            if let Some(row) = rows.get_mut(&self.id) {
                row.tables.push(weak.clone());
            } else {
                drop(rows);
                table.retire();
            }
        }
        RetirementRegistration {
            owner: self.clone(),
            table: weak,
        }
    }
}

/// Keeps a table registered until its owner leaves.
#[must_use]
pub struct RetirementRegistration {
    owner: NetworkRetirement,
    table: Weak<dyn RetirementTable>,
}

impl Drop for RetirementRegistration {
    fn drop(&mut self) {
        if let Some(table) = self.table.upgrade() {
            table.depart();
        }
        if self.owner.id != 0 {
            if let Some(row) = self.owner.registry.rows().get_mut(&self.owner.id) {
                row.tables.retain(|weak| !weak.ptr_eq(&self.table));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publish(registry: &ClientRegistry, id: u64) -> bool {
        registry
            .publish(
                id,
                std::time::Instant::now() + std::time::Duration::from_secs(1),
            )
            .is_ok()
    }

    #[test]
    fn registrations_inherit_the_window_across_brokers() {
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let a = registry.branch(root).unwrap();
        let b = registry.branch(root).unwrap();
        let (tx, _rx) = crossbeam_channel::unbounded();
        let control = Arc::new(tx);
        let dedicated = registry.dedicated(a, &control).unwrap();
        for (parent, tree) in [(a, a), (dedicated, a), (b, b)] {
            let id = registry.reserve(parent, &control).unwrap();
            assert!(publish(&registry, id));
            assert_eq!(registry.client_work(id).unwrap().tree, tree);
            let child = registry.reserve(id, &control).unwrap();
            assert!(publish(&registry, child));
            assert_eq!(registry.client_work(child).unwrap().tree, tree);
        }
    }

    #[test]
    fn expired_publication_withdraws_the_tracked_reservation_once() {
        use std::time::{Duration, Instant};
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let (output, _events) = super::super::renderer::Pending::default().channel();
        let pending = registry
            .start(
                root,
                &tx,
                output,
                "test",
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        let id = pending.id();
        let NetworkProcessControl::RegisterRenderer {
            client_id,
            ack_tx: _ack,
            ..
        } = rx.try_recv().unwrap()
        else {
            panic!("expected registration");
        };
        assert_eq!(client_id, id);
        assert_eq!(
            registry.publish(id, Instant::now()),
            Err(super::super::RegistrationError::Timeout)
        );
        assert!(rx.is_empty());
        drop(pending);
        assert!(!registry.rows().contains_key(&id));
        assert!(
            matches!(rx.try_recv(), Ok(NetworkProcessControl::UnregisterRenderer { client_id }) if client_id == id)
        );
        assert!(rx.is_empty());
    }

    #[test]
    fn direct_command_holds_registration_through_enqueue() {
        use crate::ws::{ws_command_channel, WsCommand};
        use std::time::Duration;

        let broker = crate::broker::spawn_network_process(crate::NetClient::default());
        let (root, handle) = broker.create_root();
        let registry = handle.scope.registry().clone();
        let (mut commands, port) = ws_command_channel();
        assert!(port.bind(handle.client_id()));
        let (entered, ready) = crossbeam_channel::bounded(1);
        let (resume, wait) = crossbeam_channel::bounded(1);
        commands.before_enqueue = Some((entered, wait));
        let limit = Duration::from_secs(3);
        let (finished, done) = crossbeam_channel::bounded(1);
        let retiring = std::thread::spawn(move || {
            ready.recv_timeout(limit).unwrap();
            // Probe the exact gap between the ownership check and enqueue.
            let held = matches!(
                registry.0.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            );
            resume.send(()).unwrap();
            root.end();
            finished.send(held).unwrap();
        });
        assert!(handle.send_ws_command(&commands, WsCommand::SendBinary(vec![1])));
        assert!(done.recv_timeout(limit).unwrap());
        retiring.join().unwrap();
        commands.before_enqueue = None;
        assert!(!handle.send_ws_command(&commands, WsCommand::SendBinary(vec![2])));
    }

    #[test]
    fn exhausted_ids_never_wrap() {
        let counter = AtomicU64::new(u64::MAX - 1);
        assert_eq!(allocate(&counter), Some(u64::MAX - 1));
        assert_eq!(allocate(&counter), None);
        assert_eq!(allocate(&counter), None);
    }

    #[test]
    fn retiring_parent_withdraws_reserved_child_once_and_spares_siblings() {
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let other = registry.root().unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let parent = registry.reserve(root, &tx).unwrap();
        assert!(registry.reserve(parent, &tx).is_none());
        assert!(publish(&registry, parent));
        let child = registry.reserve(parent, &tx).unwrap();
        let sibling = registry.reserve(root, &tx).unwrap();
        registry.retire(parent);
        registry.retire(child);
        registry.retire(parent);
        assert!(!publish(&registry, child));
        assert!(publish(&registry, sibling));
        assert!(!publish(&registry, sibling));
        assert!(registry.live(other));
        for expected in [child, parent] {
            assert!(
                matches!(rx.try_recv(), Ok(NetworkProcessControl::UnregisterRenderer { client_id }) if client_id == expected)
            );
        }
        assert!(matches!(
            rx.try_recv(),
            Ok(NetworkProcessControl::PruneRetired)
        ));
        assert!(rx.is_empty());
        registry.retire(root);
        registry.retire(other);
        assert!(registry.rows().is_empty());
    }

    #[test]
    fn deep_retirement_is_iterative_and_does_not_keep_brokers_alive() {
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let tx = Arc::new(tx);
        let mut parent = registry.dedicated(root, &tx).unwrap();
        for _ in 0..10_000 {
            parent = registry.reserve(parent, &tx).unwrap();
            assert!(publish(&registry, parent));
        }
        drop(tx);
        assert!(rx.try_recv().is_err());
        registry.retire(root);
        assert!(registry.rows().is_empty());
    }
}

#[cfg(test)]
mod work_tests {
    use super::super::work::Operation;
    use super::*;

    #[test]
    fn root_retirement_cancels_registered_starts_and_refuses_late_ones() {
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let (control, _rx) = crossbeam_channel::unbounded();
        let control = Arc::new(control);
        let client = registry.reserve(root, &control).unwrap();
        assert!(registry
            .publish(
                client,
                std::time::Instant::now() + std::time::Duration::from_secs(5)
            )
            .is_ok());
        let work = registry.rows()[&client].work.clone();
        let operations = [
            Operation::WebSocket(1),
            Operation::EventSource(1),
            Operation::Fetch(FetchId::next()),
        ];
        let tokens = operations.map(|op| work.start(op).unwrap());
        let finished = work.start(Operation::WebSocket(2)).unwrap();
        work.finish(Operation::WebSocket(2));
        registry.retire(root);
        assert!(!finished.is_cancelled());
        for (op, token) in operations.into_iter().zip(tokens) {
            assert!(token.is_cancelled());
            assert!(work.start(op).is_none());
        }
    }
}

#[cfg(test)]
mod retirement_tests {
    use super::*;
    use crate::broker::{issuer::Scope, spawn_network_process, NetworkHandle, RegistrationError};
    use std::sync::atomic::AtomicBool;

    struct Probe(NetworkRetirement, AtomicBool);

    impl RetirementTable for Probe {
        fn depart(&self) {
            assert!(self.0.registry.0.try_lock().is_ok());
        }

        fn retire(&self) {
            assert!(self.0.registry.0.try_lock().is_ok());
            assert!(self.0.retired());
            assert!(!self.1.swap(true, Ordering::Relaxed));
        }
    }

    fn probe(owner: &NetworkRetirement) -> Arc<Probe> {
        Arc::new(Probe(owner.clone(), AtomicBool::default()))
    }

    #[test]
    fn tables_retire_once_outside_the_registration_lock() {
        let scope = Scope::new(ClientRegistry::default());
        let (tx, _rx) = crossbeam_channel::unbounded();
        let (handle, result) =
            scope.issue(&Arc::new(tx), None, "timeout", std::time::Duration::ZERO);
        assert_eq!(result, Err(RegistrationError::Timeout));
        let owner = handle.retirement();
        assert!(!owner.retired());
        let removed = probe(&owner);
        drop(owner.register_table(&removed));
        assert!(owner.registry.rows()[&owner.id].tables.is_empty());
        let live = probe(&owner);
        let _registration = owner.register_table(&live);
        scope.end();
        scope.end();
        let late = probe(&owner);
        let _late = owner.register_table(&late);
        assert!(!removed.1.load(Ordering::Relaxed));
        assert!(live.1.load(Ordering::Relaxed));
        assert!(late.1.load(Ordering::Relaxed));
    }

    #[test]
    fn failed_registration_observes_the_tab_until_it_ends() {
        use crate::broker::FetchFailure;
        let scope = Scope::new(ClientRegistry::default());
        let (tx, rx) = crossbeam_channel::unbounded();
        drop(rx);
        let (failed, result) = scope.issue(
            &Arc::new(tx),
            None,
            "closed",
            std::time::Duration::from_secs(1),
        );
        assert_eq!(result, Err(RegistrationError::Disconnected));
        let owner = failed.retirement();
        assert!(!owner.retired());
        let send = |handle: &NetworkHandle| handle.fetch_async(crate::Request::default());
        let read = |handle: &NetworkHandle| {
            handle
                .drain_fetch_responses_only()
                .pop()
                .unwrap()
                .1
                .unwrap_err()
        };
        send(&failed);
        assert!(matches!(read(&failed), FetchFailure::Network(_)));
        send(&failed);
        scope.end();
        assert!(owner.retired());
        assert_eq!(read(&failed), FetchFailure::Retired);
        let offline = NetworkHandle::disconnected();
        assert!(!offline.retirement().retired());
        send(&offline);
        assert!(matches!(read(&offline), FetchFailure::Network(_)));
    }

    #[test]
    fn registering_after_client_removal_retires_immediately() {
        let broker = spawn_network_process(crate::NetClient::new());
        let (_root, handle) = broker.create_root();
        let owner = handle.retirement();
        drop(handle);
        let late = probe(&owner);
        let _registration = owner.register_table(&late);
        assert!(late.1.load(Ordering::Relaxed));
    }

    #[test]
    fn sibling_departure_spares_the_table_but_broker_exit_retires_it() {
        let broker = spawn_network_process(crate::NetClient::new());
        let (_root, handle) = broker.create_root();
        let owner = handle.retirement();
        let live = probe(&owner);
        let _registration = owner.register_table(&live);
        drop(handle.create_sibling_handle());
        assert!(!live.1.load(Ordering::Relaxed));
        broker.shutdown();
        assert!(live.1.load(Ordering::Relaxed));
    }

    #[test]
    fn consume_rejects_success_before_the_first_external_callback_returns() {
        use crate::broker::FetchEvent;
        struct Reader(delivery::Deliveries, FetchId, AtomicBool);
        impl RetirementTable for Reader {
            fn depart(&self) {}
            fn retire(&self) {
                assert!(
                    matches!(self.0.try_recv(), Ok(FetchEvent::Response(key, Err(e))) if key == self.1 && e == crate::broker::FetchFailure::Retired)
                );
                self.2.store(true, Ordering::Relaxed);
            }
        }
        let registry = ClientRegistry::default();
        let root = registry.root().unwrap();
        let (tx, _rx) = crossbeam_channel::unbounded();
        let control = Arc::new(tx);
        let client = registry.reserve(root, &control).unwrap();
        assert!(registry
            .publish(
                client,
                std::time::Instant::now() + std::time::Duration::from_secs(3)
            )
            .is_ok());
        let (publisher, events) = delivery::channel();
        let id = FetchId::next();
        events.reserve(id);
        publisher
            .send(FetchEvent::Response(
                id,
                Ok(super::super::tests::ok_response()),
            ))
            .unwrap();
        registry
            .with_client(client, |dest| dest.subscriber = Some(publisher))
            .unwrap();
        let observer = NetworkRetirement::new(registry.clone(), client);
        let reader = Arc::new(Reader(events, id, AtomicBool::default()));
        let _registration = observer.register_table(&reader);
        registry.retire(root);
        assert!(reader.2.load(Ordering::Relaxed));
    }
}
