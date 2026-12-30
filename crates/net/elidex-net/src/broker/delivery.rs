//! One notification per event. The subscriber owns all undelivered values.
use super::outbox::{self, Flush, Store};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use super::{FetchEvent, FetchId};
use crossbeam_channel::{Receiver, RecvTimeoutError, Select, Sender, TryRecvError};

#[derive(Debug, Default)]
pub(super) struct Row {
    started: Option<Instant>,
    terminal: Option<FetchEvent>,
    claimed: bool,
    #[cfg(feature = "test-hooks")]
    hold: Option<Sender<Batch>>,
}

type Slots = std::collections::BTreeMap<u64, Row>;
type Rows = Store<Slots, Notice>;
pub(super) type Batch = Flush<Slots, Notice>;

#[derive(Clone, Copy, Debug)]
pub(super) enum Notice {
    Start(FetchId),
    Finish(FetchId),
}

#[derive(Clone, Debug)]
pub(super) struct Publisher {
    notices: Sender<Notice>,
    rows: Weak<Rows>,
}

pub(super) struct Deliveries {
    notices: Receiver<Notice>,
    rows: Arc<Rows>,
}

pub(super) fn channel() -> (Publisher, Deliveries) {
    let (tx, rx) = crossbeam_channel::unbounded();
    let rows = Arc::new(Mutex::new(outbox::Queue::default()));
    (
        Publisher {
            notices: tx,
            rows: Arc::downgrade(&rows),
        },
        Deliveries { notices: rx, rows },
    )
}

impl Publisher {
    pub(super) fn send(&self, event: FetchEvent) -> Result<(), ()> {
        outbox::flush(self.stage(event)?)
    }

    pub(super) fn stage(&self, event: FetchEvent) -> Result<Option<Batch>, ()> {
        self.stage_pending(&mut Some(event))
    }

    /// Take ownership only after the row accepts the event.
    pub(super) fn stage_pending(
        &self,
        pending: &mut Option<FetchEvent>,
    ) -> Result<Option<Batch>, ()> {
        #[cfg(feature = "test-hooks")]
        let mut hold = None;
        let batch = outbox::stage(&self.rows, &self.notices, |rows, queue| {
            let id = match pending.as_ref().ok_or(())? {
                FetchEvent::Started(id, _)
                | FetchEvent::Response(id, _)
                | FetchEvent::NotStarted(id) => *id,
            };
            let row = rows.get_mut(&id.0).ok_or(())?;
            if row.claimed || row.terminal.is_some() {
                return Err(());
            }
            let notice = match pending.take().ok_or(())? {
                FetchEvent::Started(_, at) => {
                    row.started = Some(at);
                    Notice::Start(id)
                }
                terminal => {
                    #[cfg(feature = "test-hooks")]
                    {
                        hold = row.hold.take();
                    }
                    row.terminal = Some(terminal);
                    Notice::Finish(id)
                }
            };
            queue.push_back(notice);
            Ok(())
        })?;
        #[cfg(feature = "test-hooks")]
        if let Some(tx) = hold {
            tx.send(batch.expect("first unflushed notice"))
                .map_err(|_| ())?;
            return Ok(None);
        }
        Ok(batch)
    }

    pub(super) fn retire(&self, discard: &mut Vec<super::Response>) -> Option<Batch> {
        outbox::stage(&self.rows, &self.notices, |rows, queue| {
            for (&key, row) in rows {
                if row.claimed {
                    continue;
                }
                let id = FetchId(key);
                match &row.terminal {
                    Some(FetchEvent::Response(_, Ok(_))) => {}
                    Some(_) => continue,
                    None => queue.push_back(Notice::Finish(id)),
                }
                if let Some(FetchEvent::Response(_, Ok(body))) = row
                    .terminal
                    .replace(FetchEvent::Response(id, Err(super::FetchFailure::Retired)))
                {
                    discard.push(body);
                }
            }
            Ok(())
        })
        .ok()
        .flatten()
    }
}

impl Drop for Deliveries {
    fn drop(&mut self) {
        outbox::discard(&self.rows);
    }
}

impl Deliveries {
    #[cfg(feature = "test-hooks")]
    pub(super) fn hold(&self, id: FetchId) -> impl FnOnce() -> (bytes::Bytes, Box<dyn FnOnce()>) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let rows = self.rows.clone();
        rows.lock().unwrap().rows.get_mut(&id.0).unwrap().hold = Some(tx);
        move || {
            let batch = rx.recv_timeout(Duration::from_secs(10)).unwrap();
            let guard = rows.lock().unwrap();
            let Some(FetchEvent::Response(_, Ok(response))) = &guard.rows[&id.0].terminal else {
                panic!()
            };
            (
                response.body.clone(),
                Box::new(move || {
                    let _ = outbox::flush(Some(batch));
                }) as Box<dyn FnOnce()>,
            )
        }
    }

    pub(super) fn reserve(&self, id: FetchId) {
        self.rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .rows
            .insert(id.0, Row::default());
    }

    pub(super) fn withdraw(&self, id: FetchId) {
        self.rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .rows
            .remove(&id.0);
    }

    pub(super) fn register<'a>(&'a self, select: &mut Select<'a>) -> usize {
        select.recv(&self.notices)
    }

    // Snapshot all expired IDs together. Leave the row until its FIFO
    // notification arrives, so retirement cannot publish another result.
    pub(super) fn claim(&self, ids: &[FetchId]) -> Vec<FetchEvent> {
        let mut guard = self
            .rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ids.iter()
            .filter_map(|id| {
                let row = guard.rows.get_mut(&id.0)?;
                let event = row.terminal.take()?;
                row.claimed = true;
                Some(event)
            })
            .collect()
    }

    fn consume(&self, notice: Option<Notice>) -> Result<Option<FetchEvent>, TryRecvError> {
        let mut guard = self
            .rows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let rows = &mut guard.rows;
        Ok(match notice {
            Some(Notice::Start(id)) => rows
                .get_mut(&id.0)
                .and_then(|r| r.started.take())
                .map(|at| FetchEvent::Started(id, at)),
            Some(Notice::Finish(id)) => rows.remove(&id.0).and_then(|row| row.terminal),
            // The FIFO is disconnected and empty. This also covers an
            // accepted request discarded before the broker read its inbox.
            None => {
                let (id, row) = rows.pop_first().ok_or(TryRecvError::Disconnected)?;
                if row.claimed {
                    return Ok(None);
                }
                drop(guard);
                drop(row);
                Some(FetchEvent::Response(
                    FetchId(id),
                    Err(super::FetchFailure::Network("aborted".into())),
                ))
            }
        })
    }

    pub(super) fn try_recv(&self) -> Result<FetchEvent, TryRecvError> {
        self.poll_image()?.ok_or(TryRecvError::Disconnected)
    }

    pub(super) fn poll_image(&self) -> Result<Option<FetchEvent>, TryRecvError> {
        let notice = match self.notices.try_recv() {
            Ok(n) => Some(n),
            Err(TryRecvError::Empty) => return Err(TryRecvError::Empty),
            Err(TryRecvError::Disconnected) => None,
        };
        self.consume(notice)
    }

    pub(super) fn recv_timeout(&self, timeout: Duration) -> Result<FetchEvent, RecvTimeoutError> {
        let notice = match self.notices.recv_timeout(timeout) {
            Ok(n) => Some(n),
            Err(RecvTimeoutError::Timeout) => return Err(RecvTimeoutError::Timeout),
            Err(RecvTimeoutError::Disconnected) => None,
        };
        self.consume(notice)
            .ok()
            .flatten()
            .ok_or(RecvTimeoutError::Disconnected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_disconnect_drains_claimed_rows_without_an_extra_abort() {
        let (tx, rx) = channel();
        let a = FetchId::next();
        let b = FetchId::next();
        rx.reserve(a);
        rx.reserve(b);
        let batch = tx
            .stage(FetchEvent::Response(
                a,
                Err(crate::broker::FetchFailure::Network("done".into())),
            ))
            .unwrap();
        assert_eq!(rx.claim(&[a]).len(), 1);
        drop(batch);
        drop(tx);
        assert!(rx.poll_image().unwrap().is_none());
        assert!(matches!(rx.poll_image(),Ok(Some(FetchEvent::Response(id,Err(_)))) if id==b));
        assert!(matches!(rx.poll_image(), Err(TryRecvError::Disconnected)));
    }

    #[test]
    fn image_claim_survives_retirement_and_duplicate_notices() {
        let (tx, rx) = channel();
        let a = FetchId::next();
        let b = FetchId::next();
        rx.reserve(a);
        rx.reserve(b);
        let batch = tx
            .stage(FetchEvent::Response(
                a,
                Ok(super::super::tests::ok_response()),
            ))
            .unwrap();
        assert_eq!(rx.claim(&[a, b, a]).len(), 1);
        assert!(tx.stage(FetchEvent::NotStarted(a)).is_err());
        outbox::flush(batch).unwrap();
        tx.notices.send(Notice::Finish(a)).unwrap();
        outbox::flush(tx.retire(&mut Vec::new())).unwrap();
        drop(tx);
        assert!(rx.poll_image().unwrap().is_none());
        assert!(rx.poll_image().unwrap().is_none());
        assert!(matches!(rx.poll_image(),Ok(Some(FetchEvent::Response(id,Err(_)))) if id==b));
        assert!(matches!(rx.poll_image(), Err(TryRecvError::Disconnected)));
    }

    #[test]
    fn retirement_revokes_a_subscription_body_before_consumption() {
        let (publisher, events) = channel();
        let a = FetchId::next();
        let b = FetchId::next();
        let id = FetchId::next();
        let late = FetchId::next();
        events.reserve(a);
        events.reserve(b);
        events.reserve(late);
        publisher.send(FetchEvent::NotStarted(a)).unwrap();
        publisher
            .send(FetchEvent::Response(
                b,
                Err(crate::broker::FetchFailure::Network("refused".into())),
            ))
            .unwrap();
        events.reserve(id);
        let body = bytes::Bytes::from(vec![1, 2, 3]);
        let mut response = super::super::tests::ok_response();
        response.body = body.clone();
        let mut other = response.clone();
        other.body = bytes::Bytes::new();
        publisher
            .send(FetchEvent::Response(id, Ok(response)))
            .unwrap();
        assert!(!body.is_unique());
        publisher
            .send(FetchEvent::Started(late, std::time::Instant::now()))
            .unwrap();
        outbox::flush(publisher.retire(&mut Vec::new())).unwrap();
        assert!(body.is_unique());
        publisher
            .send(FetchEvent::Response(late, Ok(other)))
            .unwrap_err();
        assert!(matches!(events.try_recv(),Ok(FetchEvent::NotStarted(actual)) if actual==a));
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==b && e == crate::broker::FetchFailure::Network("refused".into()))
        );
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==id && e == crate::broker::FetchFailure::Retired)
        );
        assert!(matches!(events.try_recv(),Ok(FetchEvent::Started(actual,_)) if actual==late));
        assert!(
            matches!(events.try_recv(),Ok(FetchEvent::Response(actual,Err(e))) if actual==late && e == crate::broker::FetchFailure::Retired)
        );
        assert!(matches!(
            events.try_recv(),
            Err(crossbeam_channel::TryRecvError::Empty)
        ));
    }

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
                    encoded_size: None,
                    status_message: std::borrow::Cow::Borrowed(&[]),
                    is_redirect_tainted: false,
                    checked_cors: None,
                }),
            ))
            .unwrap();
        let paused = publisher.rows.upgrade().unwrap();
        assert!(!body.is_unique());
        drop(events);
        assert!(body.is_unique());
        assert!(paused.lock().unwrap().rows.is_empty());
        assert!(publisher.send(FetchEvent::NotStarted(second)).is_err());
    }

    #[test]
    fn late_success_stays_with_the_sender_after_retirement() {
        let id = FetchId::next();
        let (publisher, receiver) = channel();
        receiver.reserve(id);
        outbox::flush(publisher.retire(&mut Vec::new())).unwrap();
        let mut late = Some(FetchEvent::Response(
            id,
            Ok(super::super::tests::ok_response()),
        ));
        assert!(publisher.stage_pending(&mut late).is_err());
        assert!(matches!(late, Some(FetchEvent::Response(_, Ok(_)))));
    }

    #[test]
    fn retirement_queues_abort_behind_unflushed_start() {
        let (tx, rx) = channel();
        let id = FetchId::next();
        rx.reserve(id);
        let at = Instant::now();
        let batch = tx.stage(FetchEvent::Started(id, at)).unwrap();
        assert!(tx.retire(&mut Vec::new()).is_none());
        assert!(rx.notices.is_empty());
        outbox::flush(batch).unwrap();
        assert!(matches!(rx.try_recv(), Ok(FetchEvent::Started(key,t)) if key == id && t == at));
        assert!(
            matches!(rx.try_recv(), Ok(FetchEvent::Response(key,Err(e))) if key == id && e == crate::broker::FetchFailure::Retired)
        );
        assert!(rx.notices.is_empty());
    }

    #[test]
    fn retirement_replaces_unflushed_success_in_place() {
        let (tx, rx) = channel();
        let id = FetchId::next();
        rx.reserve(id);
        let batch = tx
            .stage(FetchEvent::Response(
                id,
                Ok(super::super::tests::ok_response()),
            ))
            .unwrap();
        let mut discarded = Vec::new();
        assert!(tx.retire(&mut discarded).is_none());
        assert_eq!(discarded.len(), 1);
        assert!(rx.notices.is_empty());
        outbox::flush(batch).unwrap();
        assert!(
            matches!(rx.try_recv(), Ok(FetchEvent::Response(key,Err(e))) if key == id && e == crate::broker::FetchFailure::Retired)
        );
        assert!(rx.notices.is_empty());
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
        assert!(rx.rows.lock().unwrap().rows.is_empty());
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
        tx.send(FetchEvent::Response(
            second,
            Err(crate::broker::FetchFailure::Network("finished".into())),
        ))
        .unwrap();
        drop(tx);
        assert!(matches!(rx.try_recv(),Ok(FetchEvent::Started(id,_)) if id==second));
        assert!(
            matches!(rx.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==second && e == crate::broker::FetchFailure::Network("finished".into()))
        );
        assert!(
            matches!(rx.try_recv(),Ok(FetchEvent::Response(id,Err(e))) if id==first && e == crate::broker::FetchFailure::Network("aborted".into()))
        );
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(rx.rows.lock().unwrap().rows.is_empty());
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
            .send(FetchEvent::Response(
                next,
                Err(crate::broker::FetchFailure::Network("late".into()))
            ))
            .is_err());
    }
}
