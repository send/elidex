//! One request receiver per registered connection. The broker issues the
//! sender in the registration reply and owns the mapping to client IDs.

use super::BrokerRequest;
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

struct Inbox {
    client: u64,
    requests: Receiver<BrokerRequest>,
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

    pub(super) fn send(&self, request: BrokerRequest) -> Result<(), ()> {
        // Serialize the two unbounded sends across connections. Each
        // notification reserves exactly one turn in global admission order.
        let queue = self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.requests.send(request).map_err(|_| ())?;
        queue
            .send(Notice::Ready(self.inbox.clone()))
            .map_err(|_| ())
    }
}

impl Drop for RequestSender {
    fn drop(&mut self) {
        let queue = self
            .queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = queue.send(Notice::Closed(self.inbox.clone()));
    }
}

pub(super) struct Requests {
    inboxes: HashMap<u64, Arc<Inbox>>,
    queue: Queue,
    ready: Receiver<Notice>,
}

pub(super) enum Turn {
    Request(u64, BrokerRequest),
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

    pub(super) fn remove(&mut self, client: u64) {
        self.inboxes.remove(&client);
    }

    pub(super) fn listen<'a>(&'a self, select: &mut crossbeam_channel::Select<'a>) {
        select.recv(&self.ready);
    }

    pub(super) fn next(&self) -> Option<Turn> {
        // Retired notifications count towards the same per-turn budget.
        Some(match self.ready.try_recv().ok()? {
            Notice::Ready(slot) => slot.upgrade().map_or(Turn::Retired, |inbox| {
                let request = inbox
                    .requests
                    .try_recv()
                    .expect("request precedes its notice");
                Turn::Request(inbox.client, request)
            }),
            Notice::Closed(slot) => slot
                .upgrade()
                .map_or(Turn::Retired, |inbox| Turn::Closed(inbox.client)),
        })
    }
}
