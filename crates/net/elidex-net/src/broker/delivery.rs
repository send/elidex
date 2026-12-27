//! One notification per event. The subscriber owns all undelivered values.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use super::{FamilySlot, FetchEvent, FetchId, NetworkFamily};
use crossbeam_channel::{Receiver, RecvTimeoutError, Select, Sender, TryRecvError};

#[derive(Default)]
struct Row {
    started: Option<Instant>,
    terminal: Option<Terminal>,
}

enum Terminal {
    NotStarted,
    Failure(String),
    Success(FamilySlot<super::Response>),
}

// Rows hold values only. The family and retirement marker determine liveness.
type Rows = Mutex<BTreeMap<u64, Row>>;

#[derive(Clone, Copy, Debug)]
enum Notice {
    Start(FetchId),
    Finish(FetchId),
}

#[derive(Debug)]
pub(super) struct Publisher {
    family: NetworkFamily,
    notices: Sender<Notice>,
    rows: Weak<Rows>,
}

pub(super) struct Deliveries {
    notices: Receiver<Notice>,
    rows: Arc<Rows>,
}

#[cfg(test)]
pub(super) fn channel() -> (Publisher, Deliveries) {
    for_family(NetworkFamily::disconnected())
}

pub(super) fn for_family(family: NetworkFamily) -> (Publisher, Deliveries) {
    let (tx, rx) = crossbeam_channel::unbounded();
    let rows = Arc::new(Mutex::new(BTreeMap::new()));
    (
        Publisher {
            family,
            notices: tx,
            rows: Arc::downgrade(&rows),
        },
        Deliveries { notices: rx, rows },
    )
}

impl Publisher {
    pub(super) fn send(&self, event: FetchEvent) -> Result<(), ()> {
        let rows = self.rows.upgrade().ok_or(())?;
        let mut rows = rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = match &event {
            FetchEvent::Started(id, _)
            | FetchEvent::Response(id, _)
            | FetchEvent::NotStarted(id) => *id,
        };
        let row = rows.get_mut(&id.0).ok_or(())?;
        if row.terminal.is_some() {
            return Err(());
        }
        let terminal = match event {
            FetchEvent::Started(_, at) => {
                row.started = Some(at);
                None
            }
            // A committed failure carries no body to revoke. If end
            // raced a mock Start, finish its reserved row in place.
            FetchEvent::NotStarted(_) => Some(Terminal::NotStarted),
            FetchEvent::Response(_, Err(reason)) => Some(Terminal::Failure(reason)),
            FetchEvent::Response(_, Ok(response)) => Some(
                self.family
                    .hold(response)
                    .map_or_else(|| Terminal::Failure("aborted".into()), Terminal::Success),
            ),
        };
        let notice = if terminal.is_some() {
            row.terminal = terminal;
            Notice::Finish(id)
        } else {
            Notice::Start(id)
        };
        // The nonblocking enqueue and value write have the same order.
        self.notices.try_send(notice).map_err(|_| {
            rows.remove(&id.0);
        })
    }
}

impl Deliveries {
    pub(super) fn reserve(&self, id: FetchId) {
        self.rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id.0, Row::default());
    }

    pub(super) fn withdraw(&self, id: FetchId) {
        self.rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id.0);
    }

    pub(super) fn register<'a>(&'a self, select: &mut Select<'a>) -> usize {
        select.recv(&self.notices)
    }

    fn consume(&self, notice: Option<Notice>) -> Option<FetchEvent> {
        let mut rows = self
            .rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match notice {
            Some(Notice::Start(id)) => {
                let at = rows.get_mut(&id.0)?.started.take()?;
                Some(FetchEvent::Started(id, at))
            }
            Some(Notice::Finish(id)) => Some(match rows.remove(&id.0)?.terminal? {
                Terminal::NotStarted => FetchEvent::NotStarted(id),
                Terminal::Failure(reason) => FetchEvent::Response(id, Err(reason)),
                Terminal::Success(slot) => {
                    FetchEvent::Response(id, slot.take().ok_or_else(|| "aborted".into()))
                }
            }),
            // The FIFO is disconnected and empty. This also covers an
            // accepted request discarded before the broker read its inbox.
            None => rows
                .pop_first()
                .map(|(id, _)| FetchEvent::Response(FetchId(id), Err("aborted".into()))),
        }
    }

    pub(super) fn try_recv(&self) -> Result<FetchEvent, TryRecvError> {
        let notice = match self.notices.try_recv() {
            Ok(n) => Some(n),
            Err(TryRecvError::Empty) => return Err(TryRecvError::Empty),
            Err(TryRecvError::Disconnected) => None,
        };
        self.consume(notice).ok_or(TryRecvError::Disconnected)
    }

    pub(super) fn recv_timeout(&self, timeout: Duration) -> Result<FetchEvent, RecvTimeoutError> {
        let notice = match self.notices.recv_timeout(timeout) {
            Ok(n) => Some(n),
            Err(RecvTimeoutError::Timeout) => return Err(RecvTimeoutError::Timeout),
            Err(RecvTimeoutError::Disconnected) => None,
        };
        self.consume(notice).ok_or(RecvTimeoutError::Disconnected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readiness_does_not_consume_the_last_notice() {
        let (tx, rx) = channel();
        let id = FetchId::next();
        rx.reserve(id);
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        assert!(matches!(
            rx.recv_timeout(Duration::ZERO),
            Err(RecvTimeoutError::Timeout)
        ));
        tx.send(FetchEvent::NotStarted(id)).unwrap();
        for _ in 0..2 {
            let mut select = Select::new();
            let index = rx.register(&mut select);
            assert_eq!(select.ready_timeout(Duration::ZERO).unwrap(), index);
        }
        drop(tx);
        assert!(matches!(rx.try_recv(),Ok(FetchEvent::NotStarted(actual)) if actual==id));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(rx.rows.lock().unwrap().is_empty());
    }

    #[test]
    fn disconnect_settles_unread_submissions_after_committed_events() {
        let (tx, rx) = channel();
        let first = FetchId::next();
        let second = FetchId::next();
        rx.reserve(first);
        rx.reserve(second);
        tx.send(FetchEvent::Started(second, Instant::now()))
            .unwrap();
        tx.send(FetchEvent::Response(second, Err("finished".into())))
            .unwrap();
        drop(tx);
        assert!(matches!(rx.try_recv(),Ok(FetchEvent::Started(id,_)) if id==second));
        assert!(
            matches!(rx.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==second && e=="finished")
        );
        assert!(
            matches!(rx.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==first && e=="aborted")
        );
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(rx.rows.lock().unwrap().is_empty());
    }

    #[test]
    fn late_completion_cannot_restore_an_abandoned_row() {
        let (tx, rx) = channel();
        let id = FetchId::next();
        rx.reserve(id);
        rx.withdraw(id);
        assert!(tx.send(FetchEvent::NotStarted(id)).is_err());
        assert!(rx.notices.is_empty());
        let next = FetchId::next();
        rx.reserve(next);
        tx.send(FetchEvent::Started(next, Instant::now())).unwrap();
        drop(rx);
        assert!(tx.rows.upgrade().is_none());
        assert!(tx
            .send(FetchEvent::Response(next, Err("late".into())))
            .is_err());
    }
}
