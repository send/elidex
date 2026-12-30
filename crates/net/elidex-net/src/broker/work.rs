//! The client row and the broker share the same set of running operations.
//! A start either installs its cancellation signal or observes retirement.
use std::collections::HashMap;
use std::sync::Mutex;

use super::FetchId;
use crate::CancelHandle;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) enum Operation {
    Fetch(FetchId),
    WebSocket(u64),
    EventSource(u64),
}

#[derive(Debug)]
pub(super) struct ClientWork {
    pub(super) tree: u64,
    operations: Mutex<Option<HashMap<Operation, CancelHandle>>>,
}

impl Default for ClientWork {
    fn default() -> Self {
        Self::new(0)
    }
}

impl ClientWork {
    pub(super) fn new(tree: u64) -> Self {
        Self {
            tree,
            operations: Mutex::new(Some(HashMap::new())),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<HashMap<Operation, CancelHandle>>> {
        self.operations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn active(&self) -> bool {
        self.lock().is_some()
    }

    pub(super) fn start(&self, op: Operation) -> Option<CancelHandle> {
        self.start_with(op, || ()).map(|(cancel, ())| cancel)
    }

    // Reserve the Started notice before detach can reserve the terminal.
    // The caller flushes the notice after releasing this lock.
    pub(super) fn start_with<T>(
        &self,
        op: Operation,
        reserve: impl FnOnce() -> T,
    ) -> Option<(CancelHandle, T)> {
        let mut state = self.lock();
        let std::collections::hash_map::Entry::Vacant(slot) = state.as_mut()?.entry(op) else {
            return None;
        };
        Some((slot.insert(CancelHandle::new()).clone(), reserve()))
    }

    pub(super) fn permits(&self, op: Operation) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|work| work.contains_key(&op))
    }

    pub(super) fn stop(&self, op: Operation) {
        let cancel = self.lock().as_mut().and_then(|work| work.remove(&op));
        if let Some(cancel) = cancel {
            cancel.cancel();
        }
    }

    pub(super) fn finish(&self, op: Operation) {
        if let Some(work) = self.lock().as_mut() {
            work.remove(&op);
        }
    }

    pub(super) fn detach(&self) -> Option<HashMap<Operation, CancelHandle>> {
        self.lock().take()
    }
}
