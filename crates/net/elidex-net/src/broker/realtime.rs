//! The renderer owns unread feedback. A worker owns exactly one completion.
use super::renderer::{Notice, Output};
use super::work::{ClientWork, Operation};
use super::{
    outbox, BrokerRequest, NetworkHandle, NetworkToRenderer as Event, RendererToNetwork as Request,
};
use crate::{sse::SseEvent, ws::WsEvent, CancelHandle};
use crossbeam_channel::{Receiver, Sender};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub(super) struct Position(Operation, u64);

#[derive(Default, Debug)]
struct Cursor {
    read: u64,
    forwarded: u64,
    end: u64,
    direct: bool,
}

#[derive(Default, Debug)]
pub(super) struct Streams {
    routes: HashMap<Operation, Cursor>,
    values: HashMap<Position, Event>,
    retired: bool,
}

fn terminal(event: &Event) -> bool {
    matches!(
        event,
        Event::WebSocketEvent(_, WsEvent::Closed { .. })
            | Event::EventSourceEvent(_, SseEvent::FatalError(_))
    )
}

pub(super) fn preserved(event: &Event) -> bool {
    terminal(event) || matches!(event, Event::WebSocketEvent(_, WsEvent::BytesSent(_)))
}

impl Cursor {
    fn forward(&mut self, op: Operation, notices: &mut VecDeque<Notice>) {
        if self.forwarded < self.end {
            notices.push_back(Notice::Stream(Position(op, self.forwarded)));
            self.forwarded += 1;
        }
    }

    fn detach(&mut self, op: Operation, notices: &mut VecDeque<Notice>) {
        self.direct = true;
        while self.forwarded < self.end {
            self.forward(op, notices);
        }
    }
}

impl Streams {
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.routes.is_empty() && self.values.is_empty()
    }

    pub(super) fn take(&mut self, pos: Position) -> Option<Event> {
        let row = self.routes.get_mut(&pos.0)?;
        row.read += 1;
        let event = self.values.remove(&pos)?;
        if terminal(&event) {
            self.routes.remove(&pos.0);
        }
        Some(event)
    }

    pub(super) fn pending(&self, id: u64) -> bool {
        self.routes
            .get(&Operation::EventSource(id))
            .is_some_and(|row| row.read < row.end)
    }

    pub(super) fn retire(&mut self, notices: &mut VecDeque<Notice>, discard: &mut Vec<Event>) {
        self.retired = true;
        for (&op, row) in &mut self.routes {
            row.detach(op, notices);
        }
        discard.extend(
            self.values
                .extract_if(|_, event| !preserved(event))
                .map(|(_, event)| event),
        );
    }
}

impl Output {
    fn update_streams(
        &self,
        update: impl FnOnce(&mut Streams, &mut VecDeque<Notice>) -> Result<(), ()>,
    ) -> Result<(), ()> {
        match self {
            #[cfg(test)]
            Self::Probe(_) => Err(()),
            Self::Renderer { rows, tx } => {
                outbox::flush(outbox::stage(rows, tx, |slots, queue| {
                    update(&mut slots.streams, queue)
                })?)
            }
        }
    }

    pub(super) fn advance(&self, op: Operation, detach: bool) {
        let _ = self.update_streams(|streams, notices| {
            let row = streams.routes.get_mut(&op).ok_or(())?;
            if detach {
                row.detach(op, notices);
            } else {
                row.forward(op, notices);
            }
            Ok(())
        });
    }
}

#[derive(Debug)]
pub(crate) struct Completion {
    op: Operation,
    output: Output,
    work: Arc<ClientWork>,
    pub(crate) cancel: CancelHandle,
    wake: Option<Sender<()>>,
    finished: std::cell::Cell<bool>,
}

impl Completion {
    pub(crate) fn permits(&self) -> bool {
        self.work.permits(self.op)
    }

    pub(crate) fn attach(&mut self) -> crossbeam_channel::Receiver<()> {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.wake = Some(tx);
        rx
    }

    fn emit(&self, event: Event) -> Result<(), ()> {
        if self.finished.get() {
            return Err(());
        }
        if terminal(&event) {
            self.finished.set(true);
            self.work.finish(self.op);
        }
        let mut value = Some(event);
        self.output.update_streams(|streams, notices| {
            let row = streams.routes.get_mut(&self.op).ok_or(())?;
            if streams.retired && !preserved(value.as_ref().ok_or(())?) {
                return Ok(());
            }
            streams
                .values
                .insert(Position(self.op, row.end), value.take().ok_or(())?);
            row.end += 1;
            if self.wake.is_none() || row.direct {
                row.detach(self.op, notices);
            }
            Ok(())
        })?;
        if let Some(wake) = &self.wake {
            if wake.send(()).is_err() {
                self.output.advance(self.op, true);
            }
        }
        Ok(())
    }

    pub(crate) fn retry_task(
        &self,
        task: super::RetryTask,
    ) -> Option<tokio::sync::oneshot::Receiver<()>> {
        let Operation::EventSource(id) = self.op else {
            return None;
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.emit(Event::EventSourceRetry(id, task, tx)).ok()?;
        Some(rx)
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        if self.finished.get() {
            return;
        }
        let event = match self.op {
            Operation::WebSocket(id) => Event::WebSocketEvent(id, WsEvent::failure()),
            Operation::EventSource(id) => {
                Event::EventSourceEvent(id, SseEvent::FatalError("connection ended".into()))
            }
            Operation::Fetch(_) => return,
        };
        let _ = self.emit(event);
    }
}

pub(crate) trait Feedback<T> {
    fn send(&self, event: T) -> Result<(), ()>;
    fn connection(&self) -> Option<&Completion> {
        None
    }
}

impl<T> Feedback<T> for Sender<T> {
    fn send(&self, event: T) -> Result<(), ()> {
        self.send(event).map_err(|_| ())
    }
}

impl Feedback<WsEvent> for Box<Completion> {
    fn send(&self, event: WsEvent) -> Result<(), ()> {
        let Operation::WebSocket(id) = self.op else {
            return Err(());
        };
        self.emit(Event::WebSocketEvent(id, event))
    }
}

impl Feedback<SseEvent> for Box<Completion> {
    fn send(&self, event: SseEvent) -> Result<(), ()> {
        let Operation::EventSource(id) = self.op else {
            return Err(());
        };
        self.emit(Event::EventSourceEvent(id, event))
    }
    fn connection(&self) -> Option<&Completion> {
        Some(self)
    }
}

impl NetworkHandle {
    /// Queue a synthetic retry task and probe whether its receiver authorized it.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn mock_retry_task(&self, id: u64, task: super::RetryTask) -> impl FnOnce() -> bool {
        let (tx, mut rx) = tokio::sync::oneshot::channel();
        self.rebuffer_events(vec![Event::EventSourceRetry(id, task, tx)]);
        move || rx.try_recv().is_ok()
    }

    pub(super) fn open_stream(&self, op: Operation, msg: Request) -> bool {
        let registry = self.scope.registry();
        let Some(output) = self.local_output.clone() else {
            return false;
        };
        let mut pending = self.pending.lock();
        let std::collections::hash_map::Entry::Vacant(slot) = pending.rows.streams.routes.entry(op)
        else {
            return false;
        };
        slot.insert(Cursor::default());
        drop(pending);
        let work = registry.client_work(self.client_id).unwrap_or_default();
        let cancel = work.start(op);
        let end = Box::new(Completion {
            op,
            output,
            work,
            cancel: cancel.clone().unwrap_or_default(),
            wake: None,
            finished: false.into(),
        });
        if cancel.is_none() {
            return false;
        }
        let request = BrokerRequest::Open(msg, end);
        #[cfg(feature = "test-hooks")]
        if self.mock_responses.is_some() {
            return registry
                .with_client(self.client_id, |_| {
                    self.mock_streams.borrow_mut().insert(op, request)
                })
                .is_some();
        }
        registry
            .with_client(self.client_id, |_| self.request_tx.send(request))
            .is_some_and(|result| result.is_ok())
    }

    pub(super) fn abandon(&self, only: Option<Operation>) {
        let mut discard = Vec::new();
        let removed = {
            let mut pending = self.pending.lock();
            let streams = &mut pending.rows.streams;
            let keys = match only {
                Some(op) => vec![op],
                None => streams.routes.keys().copied().collect(),
            };
            for &op in &keys {
                if let Some(row) = streams.routes.remove(&op) {
                    for n in row.read..row.end {
                        if let Some(event) = streams.values.remove(&Position(op, n)) {
                            discard.push(event);
                        }
                    }
                }
            }
            keys
        };
        #[cfg(feature = "test-hooks")]
        for op in &removed {
            self.mock_streams.borrow_mut().remove(op);
        }
        if let Some(work) = self.scope.registry().client_work(self.client_id) {
            for op in removed {
                work.stop(op);
            }
        }
    }
}

/// Standalone callers consume events directly. A broker receives only wakeups.
pub(crate) enum Launch {
    Direct(CancelHandle),
    Registered(Box<Completion>),
}

impl From<CancelHandle> for Launch {
    fn from(cancel: CancelHandle) -> Self {
        Self::Direct(cancel)
    }
}

pub(crate) enum Sink<T> {
    Direct(Sender<T>),
    Registered(Box<Completion>),
}

impl<T> Feedback<T> for Sink<T>
where
    Box<Completion>: Feedback<T>,
{
    fn send(&self, event: T) -> Result<(), ()> {
        match self {
            Self::Direct(tx) => tx.send(event).map_err(|_| ()),
            Self::Registered(owner) => owner.send(event),
        }
    }

    fn connection(&self) -> Option<&Completion> {
        match self {
            Self::Registered(owner) => Some(owner),
            Self::Direct(_) => None,
        }
    }
}

type Channels<T> = (CancelHandle, Sink<T>, Receiver<T>, Option<Receiver<()>>);
impl Launch {
    pub(crate) fn channel<T>(self) -> Channels<T> {
        match self {
            Self::Direct(cancel) => {
                let (tx, rx) = crossbeam_channel::unbounded();
                (cancel, Sink::Direct(tx), rx, None)
            }
            Self::Registered(mut end) => {
                let wake = end.attach();
                (
                    end.cancel.clone(),
                    Sink::Registered(end),
                    crossbeam_channel::never(),
                    Some(wake),
                )
            }
        }
    }
}
