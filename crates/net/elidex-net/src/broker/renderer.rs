//! A renderer queues fetch IDs in order with its realtime events.
use super::outbox::{self, Flush, Store};
use super::realtime::{Position, Streams};
use super::{FetchId, NetworkHandle, NetworkToRenderer, Response};
use crossbeam_channel::{Receiver, Sender};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

type Value = Result<Response, super::FetchFailure>;
#[derive(Default, Debug)]
pub(super) struct Slots {
    fetch: std::collections::BTreeMap<u64, Option<Value>>,
    pub(super) streams: Streams,
}
type Rows = Store<Slots, Notice>;
pub(super) type Batch = Flush<Slots, Notice>;

#[derive(Debug)]
pub(super) enum Notice {
    Fetch(FetchId),
    Event(NetworkToRenderer),
    Stream(Position),
}

#[derive(Clone, Debug)]
pub(super) enum Output {
    Renderer {
        tx: Sender<Notice>,
        rows: Weak<Rows>,
    },
    // Dispatch unit tests inject requests without creating a renderer.
    #[cfg(test)]
    Probe(Sender<NetworkToRenderer>),
}

#[cfg(test)]
impl From<Sender<NetworkToRenderer>> for Output {
    fn from(tx: Sender<NetworkToRenderer>) -> Self {
        Self::Probe(tx)
    }
}

impl Output {
    pub(super) fn send(&self, event: NetworkToRenderer) -> Result<(), ()> {
        outbox::flush(self.stage(event)?)
    }

    pub(super) fn stage(&self, event: NetworkToRenderer) -> Result<Option<Batch>, ()> {
        self.stage_pending(&mut Some(event))
    }

    /// On refusal the caller owns the event until it releases the cancellation map.
    pub(super) fn stage_pending(
        &self,
        pending: &mut Option<NetworkToRenderer>,
    ) -> Result<Option<Batch>, ()> {
        match self {
            #[cfg(test)]
            Self::Probe(tx) => match tx.send(pending.take().ok_or(())?) {
                Ok(()) => Ok(None),
                Err(error) => {
                    *pending = Some(error.0);
                    Err(())
                }
            },
            Self::Renderer { tx, rows } => outbox::stage(rows, tx, |slots, queue| {
                let notice = if let Some(NetworkToRenderer::FetchResponse(id, _)) = pending.as_ref()
                {
                    let slot = slots.fetch.get_mut(&id.0).ok_or(())?;
                    if slot.is_some() {
                        return Err(());
                    }
                    let Some(NetworkToRenderer::FetchResponse(id, result)) = pending.take() else {
                        unreachable!("checked fetch reply");
                    };
                    *slot = Some(result);
                    Notice::Fetch(id)
                } else {
                    Notice::Event(pending.take().ok_or(())?)
                };
                queue.push_back(notice);
                Ok(())
            }),
        }
    }

    pub(super) fn retire(
        &self,
        discard: &mut Vec<Response>,
        events: &mut Vec<NetworkToRenderer>,
    ) -> Option<Batch> {
        match self {
            #[cfg(test)]
            Self::Probe(_) => None,
            Self::Renderer { tx, rows } => outbox::stage(rows, tx, |slots, queue| {
                #[cfg(test)]
                super::visits::record(|v| v.replies += slots.fetch.len());
                slots.streams.retire(queue, events);
                for (&id, slot) in &mut slots.fetch {
                    match slot {
                        Some(Err(_)) => continue,
                        Some(Ok(_)) => {}
                        None => queue.push_back(Notice::Fetch(FetchId(id))),
                    }
                    if let Some(Ok(body)) = slot.replace(Err(super::FetchFailure::Retired)) {
                        discard.push(body);
                    }
                }
                Ok(())
            })
            .ok()
            .flatten(),
        }
    }
}

#[derive(Default)]
pub(super) struct Pending(Arc<Rows>);

impl Drop for Pending {
    fn drop(&mut self) {
        outbox::discard(&self.0);
    }
}

impl Pending {
    pub(super) fn channel(&self) -> (Output, Receiver<Notice>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        (
            Output::Renderer {
                tx,
                rows: Arc::downgrade(&self.0),
            },
            rx,
        )
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, outbox::Queue<Slots, Notice>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn reserve(&self, id: FetchId) {
        self.lock().rows.fetch.insert(id.0, None);
    }

    #[cfg(test)]
    pub(super) fn ready(&self, id: FetchId) -> bool {
        matches!(self.lock().rows.fetch.get(&id.0), Some(Some(_)))
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.lock().rows.fetch.is_empty()
    }

    fn take(&self, id: FetchId) -> Option<Value> {
        self.lock().rows.fetch.remove(&id.0).flatten()
    }
}

/// A callback can unwind after consuming its own result. Restore only
/// unvisited notices ahead of any arrivals collected by the callback.
struct FetchBatch<'a> {
    handle: &'a NetworkHandle,
    remaining: std::vec::IntoIter<FetchId>,
}

impl Drop for FetchBatch<'_> {
    fn drop(&mut self) {
        if self.remaining.len() != 0 {
            let mut queue = self.handle.buffered.borrow_mut();
            for id in self.remaining.by_ref().rev() {
                queue.push_front(Notice::Fetch(id));
            }
        }
    }
}

impl NetworkHandle {
    /// Queue local script responses through the same delivery path as broker replies.
    #[must_use]
    pub fn fetch_script(&self, request: crate::Request) -> FetchId {
        if request.url.scheme() != "data" || self.scope.offline() {
            return self.fetch_async(request);
        }
        let id = FetchId::next();
        let result = crate::data_url::response(&request.url)
            .map_err(|e| super::FetchFailure::Network(e.to_string()));
        self.local_reply(id, result);
        id
    }

    /// Replace an outstanding delivery without retrying its request.
    /// Preserve retirement across successive client replacements.
    #[must_use]
    pub fn replace_delivery(&self, old: FetchId, next: &Self) -> FetchId {
        let retired = self.retirement().retired()
            || matches!(
                self.pending.lock().rows.fetch.get(&old.0),
                Some(Some(Err(super::FetchFailure::Retired)))
            );
        let _ = self.cancel_fetch(old);
        let failure = if retired {
            super::FetchFailure::Retired
        } else {
            super::FetchFailure::Network("network client replaced".into())
        };
        let id = FetchId::next();
        next.local_reply(id, Err(failure));
        id
    }

    pub(super) fn stage_local(&self, id: FetchId, value: Value) -> Option<Batch> {
        let output = self.local_output.as_ref()?;
        self.pending.reserve(id);
        output
            .stage(NetworkToRenderer::FetchResponse(id, value))
            .ok()
            .flatten()
    }

    pub(super) fn local_reply(&self, id: FetchId, value: Value) {
        if self.local_output.is_some() {
            let _ = outbox::flush(self.stage_local(id, value));
            return;
        }
        self.pending.lock().rows.fetch.insert(id.0, Some(value));
        self.buffered.borrow_mut().push_back(Notice::Fetch(id));
    }

    pub(super) fn process_response(&self, notice: Notice) {
        let mut buffer = self.buffered.borrow_mut();
        if matches!(
            notice,
            Notice::Event(NetworkToRenderer::RendererUnregistered)
        ) {
            self.unregistered.store(true, Ordering::Release);
        } else {
            buffer.push_back(notice);
        }
    }

    pub(super) fn collect_arrivals(&self) {
        for notice in self.response_rx.try_iter().take(self.response_rx.len()) {
            self.process_response(notice);
        }
    }

    // Call only after releasing the delivery lock. Retirement holds the
    // registry lock across the sweep of every client in this branch.
    pub(super) fn checked_result(&self, result: Value) -> Value {
        if self.retirement().retired() {
            Err(super::FetchFailure::Retired)
        } else {
            result
        }
    }

    pub(super) fn consume(&self, notice: Notice) -> Option<NetworkToRenderer> {
        match notice {
            Notice::Fetch(id) => self
                .pending
                .take(id)
                .map(|r| NetworkToRenderer::FetchResponse(id, self.checked_result(r))),
            Notice::Event(event) => Some(event),
            Notice::Stream(position) => {
                let event = self.pending.lock().rows.streams.take(position)?;
                (super::realtime::preserved(&event) || self.scope.registry().live(self.client_id))
                    .then_some(event)
            }
        }
    }

    #[cfg(test)]
    pub(super) fn recv_test(
        &self,
        timeout: std::time::Duration,
    ) -> Result<NetworkToRenderer, crossbeam_channel::RecvTimeoutError> {
        let notice = self.response_rx.recv_timeout(timeout)?;
        Ok(self.consume(notice).expect("reserved result"))
    }

    /// Process the fetches present on entry. Returning false abandons the
    /// rest of this batch. No queue borrow crosses a callback. Returns
    /// the realtime prefix fixed before the first callback.
    /// If a callback unwinds, the next drain receives the unvisited replies.
    pub fn visit_fetches(
        &self,
        mut visit: impl FnMut(FetchId, Result<Response, super::FetchFailure>) -> bool,
    ) -> super::RealtimeBatch<'_> {
        self.collect_arrivals();
        let mut batch = Vec::new();
        self.buffered.borrow_mut().retain(|notice| {
            if let Notice::Fetch(id) = notice {
                batch.push(*id);
                false
            } else {
                true
            }
        });
        let realtime = self.realtime_batch();
        let mut guard = FetchBatch {
            handle: self,
            remaining: batch.into_iter(),
        };
        let mut active = true;
        for id in guard.remaining.by_ref() {
            if let Some(value) = self.pending.take(id) {
                if active {
                    active = visit(id, self.checked_result(value));
                }
            }
        }
        realtime
    }

    #[cfg(any(test, feature = "test-hooks"))]
    /// Inject test events ahead of the next batch.
    pub fn rebuffer_events(&self, events: Vec<NetworkToRenderer>) {
        #[cfg(feature = "test-hooks")]
        let events = self.inject(events);
        let mut buffer = self.buffered.borrow_mut();
        for event in events.into_iter().rev() {
            let notice = match event {
                NetworkToRenderer::FetchResponse(id, result) => {
                    self.pending.lock().rows.fetch.insert(id.0, Some(result));
                    Notice::Fetch(id)
                }
                other => Notice::Event(other),
            };
            buffer.push_front(notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_success_stays_with_the_sender_after_retirement() {
        let id = FetchId::next();
        let pending = Pending::default();
        let (output, _rx) = pending.channel();
        pending.reserve(id);
        outbox::flush(output.retire(&mut Vec::new(), &mut Vec::new())).unwrap();
        let mut late = Some(NetworkToRenderer::FetchResponse(
            id,
            Ok(super::super::tests::ok_response()),
        ));
        assert!(output.stage_pending(&mut late).is_err());
        assert!(matches!(
            late,
            Some(NetworkToRenderer::FetchResponse(_, Ok(_)))
        ));
    }

    #[test]
    fn a_panic_preserves_unvisited_replies_in_order() {
        let handle = NetworkHandle::disconnected();
        let [a, b, c, later] = std::array::from_fn(|_| FetchId::next());
        for id in [a, b, c] {
            handle.local_reply(
                id,
                Err(crate::broker::FetchFailure::Network("queued".into())),
            );
        }
        let mut seen = Vec::new();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle.visit_fetches(|id, _| {
                seen.push(id);
                handle.local_reply(
                    later,
                    Err(crate::broker::FetchFailure::Network("new".into())),
                );
                panic!("visitor stopped");
            });
        }));
        assert!(outcome.is_err());
        assert_eq!(seen, [a]);
        assert!(handle.has_events());
        handle.visit_fetches(|id, _| {
            seen.push(id);
            true
        });
        assert_eq!(seen, [a, b, c, later]);
        assert!(handle.pending.is_empty());
        assert!(!handle.has_events());
        assert!(handle.drain_events().is_empty());
    }
}
