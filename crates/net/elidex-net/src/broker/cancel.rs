//! Each worker owns its slot until drop. Removing its cancellation
//! token decides whether it also owns the one terminal response.

use std::collections::HashMap;
use std::sync::Arc;

use super::FetchId;

/// Per-fetch cancellation token map.  Worker tasks drop their
/// entry on completion (regardless of outcome) so the map is
/// bounded by the broker start limit rather than the total
/// fetch count.  Wrapped in `Arc<Mutex<...>>` because the broker
/// thread inserts/cancels and worker tasks remove on
/// completion.
///
/// **Key shape**: `(client_id, FetchId)` — keying on `FetchId`
/// alone would let one renderer cancel another renderer's
/// in-flight fetch by guessing/observing its id (the broker's
/// synthetic `Err("aborted")` reply would also be misrouted to
/// the *cancelling* client while the original client's promise
/// stays unresolved).  Pairing with `client_id` mirrors the
/// `ws_handles` / `sse_handles` ownership convention (Copilot
/// R1).
pub(super) type CancelMap = Arc<std::sync::Mutex<HashMap<(u64, FetchId), Running>>>;

pub(super) type Blocking = crossbeam_channel::Sender<Result<crate::Response, String>>;

/// The worker and cancellation path compete for this reply sender.
/// The registry retains another sender until consumption or retirement.
pub(super) struct Running {
    pub token: crate::CancelHandle,
    pub blocking: Option<Blocking>,
}

pub(super) enum Reply {
    Subscriber(std::sync::Weak<super::delivery::Publisher>),
    Renderer(super::renderer::Output),
}

/// Construct before spawning so even a failed spawn releases the slot.
pub(super) struct CancelMapEntryGuard {
    pub(super) work: Arc<super::work::ClientWork>,
    pub(super) token: crate::CancelHandle,
    pub(super) map: CancelMap,
    pub(super) key: (u64, FetchId),
    pub(super) body: Option<crate::runtime::budget::Body<'static>>,
    pub(super) slot: Option<Arc<crate::runtime::Reservation>>,
    pub(super) done: crossbeam_channel::Sender<()>,
    pub(super) reply: Reply,
    pub(super) result: Option<Result<crate::Response, String>>,
}

impl Drop for CancelMapEntryGuard {
    fn drop(&mut self) {
        let mut subscriber = None;
        let mut renderer = None;
        let mut blocking = None;
        let mut pending_subscriber = None;
        let mut pending_renderer = None;
        let mut entries = self
            .map
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Reserve the FIFO position before teardown can enqueue its marker.
        // Flush only after releasing the map shared by all clients.
        if entries
            .get(&self.key)
            .is_some_and(|current| current.token.same_signal(&self.token))
        {
            let running = entries.remove(&self.key).expect("matched entry");
            let id = self.key.1;
            let result = self
                .result
                .take()
                .unwrap_or_else(|| Err("fetch worker stopped".into()));
            if let Some(tx) = running.blocking {
                blocking = Some((tx, result));
            } else {
                let result = result.map_err(super::FetchFailure::Network);
                match &self.reply {
                    Reply::Subscriber(weak) => {
                        pending_subscriber = Some(super::FetchEvent::Response(id, result));
                        if let Some(events) = weak.upgrade() {
                            subscriber =
                                events.stage_pending(&mut pending_subscriber).ok().flatten();
                        }
                    }
                    Reply::Renderer(tx) => {
                        pending_renderer =
                            Some(super::NetworkToRenderer::FetchResponse(id, result));
                        renderer = tx.stage_pending(&mut pending_renderer).ok().flatten();
                    }
                }
            }
        }
        drop(entries);
        // A late body may own a release callback. Run it outside both locks.
        drop((pending_subscriber, pending_renderer));
        if let Some((tx, result)) = blocking {
            let _ = tx.try_send(result);
        }
        let _ = super::outbox::flush(subscriber);
        let _ = super::outbox::flush(renderer);
        self.work.finish(super::work::Operation::Fetch(self.key.1));
        drop(self.body.take());
        drop(self.slot.take());
        let _ = self.done.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression for Copilot R2 (PR-true-request-cancellation,
    /// PR #136 — `cancel_map` leak on worker panic): the worker
    /// thread must remove its
    /// `(cid, fetch_id)` entry from [`CancelMap`] even on
    /// unwind, otherwise an `expect()` panic anywhere in the
    /// hot path leaks the entry and grows the map past its
    /// `MAX_CONCURRENT_FETCHES` bound.
    ///
    /// We can't easily force a panic inside the live worker
    /// without test-only inject points, so we exercise the
    /// guard directly: insert an entry, drop the guard via
    /// `catch_unwind` after deliberately panicking, then
    /// verify the map is empty.
    #[test]
    fn cancel_map_entry_guard_removes_on_panic() {
        let map: CancelMap = Arc::new(std::sync::Mutex::new(HashMap::new()));
        let key = (42_u64, FetchId::next());
        let token = crate::CancelHandle::new();
        map.lock().unwrap().insert(
            key,
            Running {
                token: token.clone(),
                blocking: None,
            },
        );
        assert_eq!(map.lock().unwrap().len(), 1);

        let map_for_worker = Arc::clone(&map);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _entry = CancelMapEntryGuard {
                work: Arc::default(),
                body: None,
                slot: None,
                done: crossbeam_channel::unbounded().0,
                reply: Reply::Renderer(crossbeam_channel::unbounded().0.into()),
                result: None,
                token,
                map: map_for_worker,
                key,
            };
            panic!("simulated worker panic");
        }));
        assert!(result.is_err(), "panic was caught");
        // Guard's Drop ran during unwind → entry removed.
        assert!(
            map.lock().unwrap().is_empty(),
            "CancelMapEntryGuard leaked entry on panic"
        );
    }

    /// Sibling assertion: the guard removes the entry on
    /// normal scope exit too (the success path).
    #[test]
    fn cancel_map_entry_guard_removes_on_normal_drop() {
        let map: CancelMap = Arc::new(std::sync::Mutex::new(HashMap::new()));
        let key = (7_u64, FetchId::next());
        let token = crate::CancelHandle::new();
        map.lock().unwrap().insert(
            key,
            Running {
                token: token.clone(),
                blocking: None,
            },
        );
        {
            let _entry = CancelMapEntryGuard {
                work: Arc::default(),
                body: None,
                slot: None,
                done: crossbeam_channel::unbounded().0,
                reply: Reply::Renderer(crossbeam_channel::unbounded().0.into()),
                result: None,
                token,
                map: Arc::clone(&map),
                key,
            };
            // No panic — guard drops at end of block.
        }
        assert!(map.lock().unwrap().is_empty());
    }

    #[test]
    fn old_guard_preserves_replacement_entry() {
        let map = CancelMap::default();
        let key = (7, FetchId::next());
        let old = crate::CancelHandle::new();
        let replacement = crate::CancelHandle::new();
        map.lock().unwrap().insert(
            key,
            Running {
                token: old.clone(),
                blocking: None,
            },
        );
        let guard = CancelMapEntryGuard {
            work: Arc::default(),
            body: None,
            slot: None,
            done: crossbeam_channel::unbounded().0,
            reply: Reply::Renderer(crossbeam_channel::unbounded().0.into()),
            result: None,
            token: old,
            key,
            map: Arc::clone(&map),
        };
        map.lock().unwrap().insert(
            key,
            Running {
                token: replacement.clone(),
                blocking: None,
            },
        );
        drop(guard);
        assert!(map.lock().unwrap()[&key].token.same_signal(&replacement));
    }
}
