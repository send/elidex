//! A renderer queues fetch IDs in order with its realtime events.
use super::{FetchId, NetworkHandle, NetworkToRenderer, Response};
use crossbeam_channel::{Receiver, Sender};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, Weak};

type Value = Result<Response, String>;
// Rows store values only. The family and retirement marker determine liveness.
type Rows = Mutex<BTreeMap<u64, Option<Value>>>;

#[derive(Debug)]
pub(super) enum Notice {
    Fetch(FetchId),
    Event(NetworkToRenderer),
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
        match self {
            #[cfg(test)]
            Self::Probe(tx) => tx.send(event).map_err(|_| ()),
            Self::Renderer { tx, rows } => match event {
                NetworkToRenderer::FetchResponse(id, result) => {
                    let rows = rows.upgrade().ok_or(())?;
                    let mut rows = rows
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let slot = rows.get_mut(&id.0).ok_or(())?;
                    if slot.is_some() {
                        return Err(());
                    }
                    *slot = Some(result);
                    tx.try_send(Notice::Fetch(id)).map_err(|_| {
                        rows.remove(&id.0);
                    })
                }
                other => tx.try_send(Notice::Event(other)).map_err(|_| ()),
            },
        }
    }
}

#[derive(Default)]
pub(super) struct Pending(Arc<Rows>);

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

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<u64, Option<Value>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn reserve(&self, id: FetchId) {
        self.lock().insert(id.0, None);
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn take(&self, id: FetchId) -> Option<Value> {
        self.lock().remove(&id.0).flatten()
    }
}

impl NetworkHandle {
    pub(super) fn local_reply(&self, id: FetchId, value: Value) {
        self.pending.lock().insert(id.0, Some(value));
        self.buffered.borrow_mut().push_back(Notice::Fetch(id));
    }

    pub(super) fn process_response(&self, notice: Notice) {
        let mut buffer = self.buffered.borrow_mut();
        if matches!(
            notice,
            Notice::Event(NetworkToRenderer::RendererUnregistered)
        ) {
            self.unregistered.store(true, Ordering::Release);
            // The broker has committed all earlier replies. Retain those
            // notifications and only fill the remaining holes in ID order.
            for (&id, slot) in self.pending.lock().iter_mut() {
                if slot.is_none() {
                    *slot = Some(Err("renderer unregistered".into()));
                    buffer.push_back(Notice::Fetch(FetchId(id)));
                }
            }
        } else {
            buffer.push_back(notice);
        }
    }

    pub(super) fn collect_arrivals(&self) {
        for notice in self.response_rx.try_iter().take(self.response_rx.len()) {
            self.process_response(notice);
        }
    }

    pub(super) fn consume(&self, notice: Notice) -> Option<NetworkToRenderer> {
        match notice {
            Notice::Fetch(id) => self
                .pending
                .take(id)
                .map(|r| NetworkToRenderer::FetchResponse(id, r)),
            Notice::Event(event) => Some(event),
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
    /// the count of realtime events collected before the first callback.
    pub fn visit_fetches(
        &self,
        mut visit: impl FnMut(FetchId, Result<Response, String>) -> bool,
    ) -> usize {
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
        let realtime = self.buffered_len();
        let mut active = true;
        for id in batch {
            if let Some(value) = self.pending.take(id) {
                if active {
                    active = visit(id, value);
                }
            }
        }
        realtime
    }

    #[cfg(any(test, feature = "test-hooks"))]
    /// Inject test events ahead of the next batch.
    pub fn rebuffer_events(&self, events: Vec<NetworkToRenderer>) {
        let mut buffer = self.buffered.borrow_mut();
        for event in events.into_iter().rev() {
            let notice = match event {
                NetworkToRenderer::FetchResponse(id, result) => {
                    self.pending.lock().insert(id.0, Some(result));
                    Notice::Fetch(id)
                }
                other => Notice::Event(other),
            };
            buffer.push_front(notice);
        }
    }
}
