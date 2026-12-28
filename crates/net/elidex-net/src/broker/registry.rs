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
        if let Some(parent) = parent {
            let row = rows.get_mut(&parent)?;
            if matches!(row.state, State::Reserved(_)) {
                return None;
            }
            row.children.insert(id);
        }
        rows.insert(
            id,
            Row {
                parent,
                children: HashSet::new(),
                state,
                work: Arc::default(),
                destinations: Destinations::default(),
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
        timeout: std::time::Duration,
    ) -> Result<super::register::PendingRegistration, super::RegistrationError> {
        let mut rows = self.rows();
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
            timeout,
        );
        drop(rows);
        match result {
            Ok(pending) => Ok(pending.tracked(self.clone())),
            Err(error) => {
                self.retire(id);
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

    pub(super) fn publish(&self, id: u64, deadline: std::time::Instant) -> bool {
        let mut rows = self.rows();
        let Some(row) = rows.get_mut(&id) else {
            return false;
        };
        let State::Reserved(control) = &row.state else {
            return false;
        };
        if control.strong_count() == 0 || std::time::Instant::now() >= deadline {
            return false;
        }
        row.state = State::Published(control.clone());
        true
    }

    pub(super) fn retire(&self, id: u64) {
        let mut discarded = Vec::new();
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
                        .and_then(|tx| tx.retire(&mut discarded));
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
        for (client_id, row, operations, replies, notices) in removed.into_iter().rev() {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publish(registry: &ClientRegistry, id: u64) -> bool {
        registry.publish(
            id,
            std::time::Instant::now() + std::time::Duration::from_secs(1),
        )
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
        assert!(registry.publish(
            client,
            std::time::Instant::now() + std::time::Duration::from_secs(5)
        ));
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
