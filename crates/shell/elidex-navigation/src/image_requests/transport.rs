//! The broker assigns starts. Navigation owns only the response timeout
//! and one document-wide fallback for a broker that stops making progress.
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use crate::loader::make_get_request;
use elidex_net::broker::{
    FetchEvent, FetchId, FetchSubscription, NetworkHandle, RegistrationError,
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

#[derive(Default)]
pub(super) struct Transport {
    pub(super) subscription: Option<FetchSubscription>,
    waits: HashMap<FetchId, (usize, Deadline)>,
    closed: bool,
    deferred: BTreeSet<usize>,
    peer_settled: bool,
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
        self.waits.values().map(|(_, d)| d.at()).min()
    }

    // Keep the position but release the id. Only a terminal outcome
    // releases a deferred row. Another refusal cannot wake a peer.
    fn defer(&mut self, row: usize) -> bool {
        !self.waits.is_empty() && self.deferred.insert(row)
    }

    pub(super) fn retry(&mut self) -> Option<usize> {
        if self.waits.is_empty() || self.peer_settled {
            self.peer_settled = false;
            return self.deferred.pop_first();
        }
        None
    }

    pub(super) fn can_fill(&self) -> bool {
        self.deferred.is_empty()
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
        while self.subscription.is_none() {
            let remaining = start_by.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            match main.subscribe_fetches(remaining.min(Duration::from_millis(500))) {
                Ok(sub) => self.subscription = Some(sub),
                Err(RegistrationError::Timeout) => {}
                Err(RegistrationError::Disconnected) => {
                    self.closed = true;
                    return false;
                }
            }
        }
        if Instant::now() >= start_by {
            return false;
        }
        let sub = self.subscription.as_ref().expect("registered");
        let Ok(id) = sub.submit(make_get_request(url), Some(start_by)) else {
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
                    *deadline = Deadline::Response(at + TIMEOUT);
                }
                return None;
            }
            FetchEvent::NotStarted(id) => (id, Err("start timed out".into()), false),
            FetchEvent::Response(id, reply) => {
                let refused = reply.is_err();
                (id, reply, refused)
            }
        };
        let (row, deadline) = self.waits.remove(&id)?;
        if refusal && matches!(deadline, Deadline::Silent(_)) && self.defer(row) {
            return None;
        }
        self.peer_settled = !self.deferred.is_empty();
        Some((row, body))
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

    // Called only after an empty poll. Freeze the entire set before cancelling.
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
