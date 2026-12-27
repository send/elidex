//! The broker assigns starts. Navigation owns only the response timeout
//! and one document-wide fallback for a broker that stops making progress.
use std::collections::HashMap;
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

pub(super) type Delivery = (usize, Option<bytes::Bytes>);

#[derive(Default)]
pub(super) struct Transport {
    pub(super) subscription: Option<FetchSubscription>,
    waits: HashMap<FetchId, (usize, Deadline)>,
    closed: bool,
    pub(super) paused: bool,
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
            self.paused = !self.waits.is_empty();
            return false;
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
            FetchEvent::NotStarted(id) => (id, None, false),
            FetchEvent::Response(id, reply) => {
                let refused = reply.is_err();
                (id, reply.ok().map(|r| r.body), refused)
            }
        };
        let (row, deadline) = self.waits.remove(&id)?;
        self.paused = refusal && matches!(deadline, Deadline::Silent(_)) && !self.waits.is_empty();
        Some((row, body))
    }

    pub(super) fn disconnect(&mut self) -> Vec<usize> {
        self.closed = true;
        self.paused = false;
        self.subscription = None;
        self.waits.drain().map(|(_, (row, _))| row).collect()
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
        if !expired.is_empty() {
            self.paused = false;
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
