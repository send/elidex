//! One notification per event. The subscriber owns all undelivered values.
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use super::{FamilyRegistration, FamilyTable, FetchEvent, FetchId, NetworkFamily};
use crossbeam_channel::{Receiver, RecvTimeoutError, Select, Sender, TryRecvError};

#[derive(Default)]
struct Row {
    started: Option<Instant>,
    terminal: Option<FetchEvent>,
}

// Rows hold values only. The family and retirement marker determine liveness.
type Rows = Mutex<BTreeMap<u64, Row>>;

impl FamilyTable for Rows {
    fn depart(&self) {
        let unread = std::mem::take(
            &mut *self
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        drop(unread);
    }

    fn retire(&self) {
        let mut unread = Vec::new();
        let mut rows = self
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for row in rows.values_mut() {
            if let Some(FetchEvent::Response(id, Ok(_))) = row.terminal {
                unread.push(
                    row.terminal
                        .replace(FetchEvent::Response(id, Err("aborted".into()))),
                );
            }
        }
        drop(rows);
        drop(unread);
    }
}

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
    // Drop the registration before releasing our reference to the rows.
    _registration: FamilyRegistration,
    notices: Receiver<Notice>,
    rows: Arc<Rows>,
    family: NetworkFamily,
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
            family: family.clone(),
            notices: tx,
            rows: Arc::downgrade(&rows),
        },
        Deliveries {
            notices: rx,
            _registration: family.register_table(&rows),
            rows,
            family,
        },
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
        let notice = match event {
            FetchEvent::Started(_, at) => {
                row.started = Some(at);
                Notice::Start(id)
            }
            // After retirement keep committed failures and finish even a
            // late mock success in place. Drop its body after unlocking the rows.
            FetchEvent::Response(_, Ok(_)) if self.family.retired() => {
                row.terminal = Some(FetchEvent::Response(id, Err("aborted".into())));
                Notice::Finish(id)
            }
            terminal => {
                row.terminal = Some(terminal);
                Notice::Finish(id)
            }
        };
        // The nonblocking enqueue and value write have the same order.
        if self.notices.try_send(notice).is_err() {
            let discarded = rows.remove(&id.0);
            drop(rows);
            drop(discarded);
            return Err(());
        }
        Ok(())
    }
}

impl Deliveries {
    pub(super) fn reserve(&self, id: FetchId) {
        let discarded = self
            .rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id.0, Row::default());
        drop(discarded);
    }

    pub(super) fn withdraw(&self, id: FetchId) {
        let discarded = self
            .rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id.0);
        drop(discarded);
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
            Some(Notice::Finish(id)) => {
                let terminal = rows.remove(&id.0)?.terminal?;
                let retired = self.family.retired();
                drop(rows);
                if retired && matches!(terminal, FetchEvent::Response(_, Ok(_))) {
                    return Some(FetchEvent::Response(id, Err("aborted".into())));
                }
                Some(terminal)
            }
            // After committed notices, settle accepted but abandoned IDs.
            None => {
                let (id, row) = rows.pop_first()?;
                drop(rows);
                drop(row);
                Some(FetchEvent::Response(FetchId(id), Err("aborted".into())))
            }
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
    fn departure_empties_rows_even_if_a_publisher_has_upgraded() {
        let (publisher, events) = channel();
        let first = FetchId::next();
        let second = FetchId::next();
        events.reserve(first);
        events.reserve(second);
        let body = bytes::Bytes::from(vec![1, 2, 3]);
        publisher
            .send(FetchEvent::Response(
                first,
                Ok(crate::Response {
                    status: 200,
                    headers: vec![],
                    body: body.clone(),
                    url: url::Url::parse("https://example.test/").unwrap(),
                    version: crate::HttpVersion::H1,
                    url_list: vec![],
                    is_redirect_tainted: false,
                }),
            ))
            .unwrap();
        let paused = publisher.rows.upgrade().unwrap();
        assert!(!body.is_unique());
        drop(events);
        assert!(body.is_unique());
        assert!(paused.lock().unwrap().is_empty());
        assert!(publisher.send(FetchEvent::NotStarted(second)).is_err());
    }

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
