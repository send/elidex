//! One request receiver per registered connection. The broker issues the
//! sender in the registration reply and owns the mapping to client IDs.

use super::BrokerRequest;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

pub(super) struct Inbox {
    client: u64,
    requests: Receiver<BrokerRequest>,
}

impl Inbox {
    pub(super) fn receive(&self) -> (u64, BrokerRequest) {
        let request = self
            .requests
            .try_recv()
            .expect("request precedes its notice");
        (self.client, request)
    }
}

enum Notice {
    Ready(Weak<Inbox>),
    Closed(Weak<Inbox>),
}

type Queue = Arc<Mutex<Sender<Notice>>>;

#[derive(Debug)]
pub(super) struct RequestSender {
    requests: Sender<BrokerRequest>,
    inbox: Weak<Inbox>,
    queue: Queue,
}

impl RequestSender {
    pub(super) fn disconnected() -> Self {
        Requests::new().register(0)
    }

    // Return a rejected payload to the caller. Its Bytes owner can run user
    // code on drop, so it must outlive both the queue and registration locks.
    pub(super) fn send(&self, request: BrokerRequest) -> Result<(), Option<Box<BrokerRequest>>> {
        // Serialize the two unbounded sends across connections. Each
        // notification reserves one FIFO ingress turn. Worker assignment
        // rotates between clients after ingress.
        let queue = self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.requests
            .send(request)
            .map_err(|e| Some(Box::new(e.0)))?;
        queue
            .send(Notice::Ready(self.inbox.clone()))
            .map_err(|_| None)
    }
}

impl Drop for RequestSender {
    fn drop(&mut self) {
        let queue = self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.inbox.strong_count() != 0 {
            let _ = queue.send(Notice::Closed(self.inbox.clone()));
        }
    }
}

pub(super) struct Requests {
    inboxes: HashMap<u64, Arc<Inbox>>,
    queue: Queue,
    ready: Receiver<Notice>,
    backlog: VecDeque<Notice>,
}

pub(super) enum Turn {
    Ready(Arc<Inbox>),
    Closed(u64),
    Retired,
}

impl Requests {
    pub(super) fn new() -> Self {
        let (tx, ready) = unbounded();
        Self {
            inboxes: HashMap::new(),
            queue: Arc::new(Mutex::new(tx)),
            ready,
            backlog: VecDeque::new(),
        }
    }

    pub(super) fn register(&mut self, client: u64) -> RequestSender {
        let (requests, rx) = unbounded();
        let inbox = Arc::new(Inbox {
            client,
            requests: rx,
        });
        let sender = RequestSender {
            requests,
            inbox: Arc::downgrade(&inbox),
            queue: self.queue.clone(),
        };
        self.inboxes.insert(client, inbox);
        sender
    }

    #[cfg(test)]
    pub(super) fn disconnect_ready(&mut self) {
        self.ready = crossbeam_channel::never();
    }

    pub(super) fn remove(&mut self, client: u64) {
        self.inboxes.remove(&client);
    }

    pub(super) fn listen<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) {
        select.recv(&self.ready);
    }

    pub(super) fn has_backlog(&self) -> bool {
        !self.backlog.is_empty()
    }

    /// Detach the FIFO under the send lock, then filter it without
    /// holding up new submissions. Survivors precede all later notices.
    pub(super) fn discard_retired(&mut self) {
        let (tx, rx) = unbounded();
        *self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = tx;
        let previous = std::mem::replace(&mut self.ready, rx);
        let live = |notice: &Notice| match notice {
            Notice::Ready(slot) | Notice::Closed(slot) => {
                let retained = slot.strong_count() != 0;
                #[cfg(test)]
                super::visits::record(|v| {
                    v.notices += 1;
                    v.retained += usize::from(retained);
                });
                retained
            }
        };
        self.backlog.retain(live);
        self.backlog.extend(previous.try_iter().filter(live));
    }

    pub(super) fn next(&mut self) -> Option<Turn> {
        // Retired notifications count towards the same per-turn budget.
        Some(
            match self
                .backlog
                .pop_front()
                .or_else(|| self.ready.try_recv().ok())?
            {
                Notice::Ready(slot) => slot.upgrade().map_or(Turn::Retired, Turn::Ready),
                Notice::Closed(slot) => slot
                    .upgrade()
                    .map_or(Turn::Retired, |inbox| Turn::Closed(inbox.client)),
            },
        )
    }
}
