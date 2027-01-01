//! The broker assigns starts. Navigation owns only the response timeout
//! and one document-wide fallback for a broker that stops making progress.
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use crate::loader::make_get_request;
use elidex_net::broker::{
    FetchEvent, FetchId, FetchSubscription, ImageSubscription, NetworkHandle, PendingSubscription,
    RegistrationError,
};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy)]
enum Deadline {
    Silent(Instant),
    Response(Instant),
}

impl Deadline {
    fn at(self) -> Instant {
        match self {
            Self::Silent(t) | Self::Response(t) => t,
        }
    }
}

pub(super) type Delivery = (usize, Result<elidex_net::Response, String>);

// The first network row retains its place while the broker registers the
// connection. A retry gets another acknowledgement deadline, not another start budget.
struct Opening {
    row: usize,
    url: Url,
    start_by: Instant,
    reply: Option<PendingSubscription>,
}

impl Opening {
    fn poll(
        &mut self,
        main: &NetworkHandle,
    ) -> Result<Option<FetchSubscription>, RegistrationError> {
        let reply = match &mut self.reply {
            Some(reply) => reply,
            None if Instant::now() >= self.start_by => return Err(RegistrationError::Timeout),
            None => self
                .reply
                .insert(main.begin_subscribe_fetches(self.start_by)?),
        };
        reply.try_finish()
    }
}

#[derive(Default)]
pub(super) struct Transport {
    pub(super) veto: Option<elidex_net::broker::StartVeto>,
    pub(super) subscription: Option<ImageSubscription>,
    opening: Option<Opening>,
    waits: HashMap<FetchId, (usize, Deadline)>,
    closed: bool,
    deferred: VecDeque<usize>,
    peer_settled: bool,
    #[cfg(test)]
    pub(super) cancelled: Vec<FetchId>,
}

impl Transport {
    #[cfg(test)]
    pub(super) fn id_for(&self, row: usize) -> FetchId {
        self.waits
            .iter()
            .find_map(|(&id, &(index, _))| (index == row).then_some(id))
            .unwrap()
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        // Requests cannot be in flight before the subscription exists.
        self.registration()
            .map(PendingSubscription::deadline)
            .or_else(|| self.waits.values().map(|(_, d)| d.at()).min())
    }

    pub(super) fn registration(&self) -> Option<&PendingSubscription> {
        self.opening.as_ref()?.reply.as_ref()
    }

    // Keep the position but release the id. Only a terminal outcome
    // releases a deferred row. Another refusal cannot wake a peer.
    fn defer(&mut self, row: usize) -> bool {
        if self.waits.is_empty() || self.deferred.contains(&row) {
            return false;
        }
        self.deferred.push_back(row);
        true
    }

    pub(super) fn retry(&mut self) -> Option<usize> {
        if self.waits.is_empty() || self.peer_settled {
            self.peer_settled = false;
            return self.deferred.pop_front();
        }
        None
    }

    pub(super) fn can_fill(&self) -> bool {
        self.opening.is_none() && self.deferred.is_empty()
    }

    pub(super) fn submission_error(&self) -> &'static str {
        if self.closed {
            "broker disconnected"
        } else {
            "could not start request"
        }
    }

    pub(super) fn submit(&mut self, main: &NetworkHandle, row: usize, url: Url) -> bool {
        if self.closed {
            return false;
        }
        let start_by = Instant::now() + TIMEOUT;
        if self.subscription.is_some() {
            return self.send(row, url, start_by);
        }
        debug_assert!(self.opening.is_none());
        self.opening = Some(Opening {
            row,
            url,
            start_by,
            reply: None,
        });
        !matches!(self.advance(main), Some(Err(_)))
    }

    // At most one registration per step. None means idle or still waiting.
    // An immediate mock reply can submit in the same operation as inspection.
    pub(super) fn advance(&mut self, main: &NetworkHandle) -> Option<Result<(), usize>> {
        let opening = self.opening.as_mut()?;
        match opening.poll(main) {
            Ok(None) => return None,
            Err(RegistrationError::Timeout) if Instant::now() < opening.start_by => {
                opening.reply = None;
                return Some(Ok(()));
            }
            Err(RegistrationError::Disconnected) => self.closed = true,
            Err(RegistrationError::Timeout) => {}
            Ok(Some(sub)) => self.subscription = Some(sub.into_images()),
        }
        let Opening {
            row, url, start_by, ..
        } = self.opening.take().expect("pending row");
        Some(
            if self.subscription.is_some() && self.send(row, url, start_by) {
                Ok(())
            } else {
                Err(row)
            },
        )
    }

    fn send(&mut self, row: usize, url: Url, start_by: Instant) -> bool {
        if Instant::now() >= start_by {
            return false;
        }
        let sub = self.subscription.as_ref().expect("registered");
        let Ok(id) = sub.submit_with_veto(make_get_request(url), start_by, self.veto.clone())
        else {
            return self.defer(row);
        };
        self.waits
            .insert(id, (row, Deadline::Silent(start_by + TIMEOUT)));
        true
    }

    pub(super) fn apply(&mut self, event: FetchEvent) -> Option<Delivery> {
        let (id, body, refusal) = match event {
            FetchEvent::Started(id, at) => {
                if let Some((_, deadline @ Deadline::Silent(_))) = self.waits.get_mut(&id) {
                    *deadline = Deadline::Response(at + 2 * TIMEOUT);
                }
                return None;
            }
            FetchEvent::NotStarted(id) => (id, Err("start timed out".into()), false),
            FetchEvent::Response(id, reply) => {
                let refused = reply.is_err();
                (id, reply.map_err(|failure| failure.to_string()), refused)
            }
        };
        let (row, deadline) = self.waits.remove(&id)?;
        if refusal && matches!(deadline, Deadline::Silent(_)) && self.defer(row) {
            return None;
        }
        self.peer_settled = !self.deferred.is_empty();
        Some((row, body))
    }

    pub(super) fn withdraw(&mut self, row: usize) -> bool {
        if self.opening.as_ref().is_some_and(|op| op.row == row) {
            self.opening = None;
            return true;
        }
        if let Some(i) = self.deferred.iter().position(|&r| r == row) {
            self.deferred.remove(i);
            return true;
        }
        let Some(id) = self
            .waits
            .iter()
            .find_map(|(&id, &(r, _))| (r == row).then_some(id))
        else {
            return false;
        };
        self.waits.remove(&id);
        self.peer_settled = !self.deferred.is_empty();
        let _ = self.subscription.as_ref().expect("live fetch").cancel(id);
        true
    }

    pub(super) fn disconnect(&mut self) -> Vec<usize> {
        self.closed = true;
        self.subscription = None;
        self.waits
            .drain()
            .map(|(_, (row, _))| row)
            .chain(std::mem::take(&mut self.deferred))
            .collect()
    }

    #[cfg(test)]
    pub(super) fn force_expiry(&mut self, id: FetchId, silent: bool) {
        let deadline = &mut self.waits.get_mut(&id).unwrap().1;
        assert_eq!(matches!(deadline, Deadline::Silent(_)), silent);
        *deadline = if silent {
            Deadline::Silent(Instant::now())
        } else {
            Deadline::Response(Instant::now())
        };
    }

    // Claim every staged response in one snapshot before a silent
    // neighbour can disconnect the subscription.
    pub(super) fn reconcile(&mut self, now: Instant, jobs: &super::cpu::Jobs) -> bool {
        let ids: Vec<_> = self
            .waits
            .iter()
            .filter_map(|(&id, (_, deadline))| {
                matches!(deadline, Deadline::Response(at) if *at <= now).then_some(id)
            })
            .collect();
        if ids.is_empty() {
            return false;
        }
        let events = self
            .subscription
            .as_mut()
            .expect("assigned fetch")
            .take_finished(&ids);
        for event in events {
            if let Some(delivery) = self.apply(event) {
                jobs.stage(delivery);
            }
        }
        true
    }

    pub(super) fn expire(&mut self, now: Instant) -> Vec<usize> {
        if self
            .waits
            .values()
            .any(|(_, d)| matches!(d,Deadline::Silent(t) if *t<=now))
        {
            return self.disconnect();
        }
        let mut expired = Vec::new();
        self.waits.retain(|id, (row, d)| {
            if d.at() > now {
                return true;
            }
            expired.push((*id, *row));
            false
        });
        if !expired.is_empty() && !self.deferred.is_empty() {
            self.peer_settled = true;
        }
        if let Some(sub) = &self.subscription {
            for (id, _) in &expired {
                #[cfg(test)]
                self.cancelled.push(*id);
                let _ = sub.cancel(*id);
            }
        }
        expired.into_iter().map(|(_, row)| row).collect()
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        if let Some(sub) = &self.subscription {
            for id in self.waits.keys() {
                let _ = sub.cancel(*id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_requests::{Driver, Notice};

    #[test]
    fn retry_after_a_budget_cut_cannot_reopen_an_expired_row() {
        let main = NetworkHandle::mock_with_responses(vec![]);
        let mut driver = Driver::new(main.retirement());
        let transport = &mut driver.transport;
        transport.opening = Some(Opening {
            row: 3,
            url: Url::parse("https://example.invalid/image").unwrap(),
            start_by: Instant::now(),
            reply: None,
        });
        assert_eq!(transport.advance(&main), Some(Err(3)));
        assert!(transport.subscription.is_none());
        assert!(main.drain_recorded_requests().is_empty());
        assert!(transport.can_fill());
        assert_eq!(transport.advance(&main), None);
    }

    #[test]
    fn registration_wakes_the_driver_without_extending_the_row_start_budget() {
        let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
        let (root, main) = process.create_root();
        let mut driver = Driver::new(main.retirement());
        let reply = main
            .begin_subscribe_fetches(Instant::now() + TIMEOUT)
            .unwrap();
        let deadline = reply.deadline();
        // Model a budget cut after registration, with the row expiring before resumption.
        driver.transport.opening = Some(Opening {
            row: 7,
            url: Url::parse("https://example.invalid/image").unwrap(),
            start_by: Instant::now(),
            reply: Some(reply),
        });
        assert!(!driver.transport.can_fill());
        assert_eq!(driver.transport.deadline(), Some(deadline));
        loop {
            assert!(matches!(driver.receive(true), Some(Notice::Wake)));
            if let Some(result) = driver.transport.advance(&main) {
                assert_eq!(result, Err(7));
                break;
            }
        }
        assert!(driver.transport.can_fill());
        assert_eq!(driver.transport.deadline(), None);
        assert_eq!(driver.transport.advance(&main), None);
        drop(driver);
        root.end();
        process.shutdown();
    }

    #[test]
    fn live_background_retry_keeps_refusal_order_when_rows_are_reused() {
        let main = NetworkHandle::mock_with_responses(vec![]);
        let mut transport = Transport::default();
        assert!(transport.submit(&main, 2, Url::parse("https://example.test/peer").unwrap()));
        assert!(transport.defer(1));
        assert!(transport.defer(0));
        assert!(transport.withdraw(2));
        assert_eq!(transport.retry(), Some(1));
        assert_eq!(transport.retry(), Some(0));
    }
}
