//! Admission consumes wait time only while blocked. The request deadline
//! still bounds every phase, including the dial between two waits.
use crate::error::{NetError, NetErrorKind};
use std::time::Duration;
use tokio::time::Instant;

pub(crate) struct WaitBudget {
    request: Option<Instant>,
    remaining: Option<Duration>,
    until: Option<Instant>,
    #[cfg(test)]
    departures: [Option<Instant>; 2],
}

impl WaitBudget {
    pub(crate) fn new(request: Option<Instant>) -> Self {
        Self {
            request,
            remaining: request.map(|end| end.saturating_duration_since(Instant::now())),
            until: None,
            #[cfg(test)]
            departures: [None; 2],
        }
    }

    #[cfg(test)]
    pub(crate) fn set_wait(&mut self, remaining: Duration, departure: Option<Instant>) {
        self.remaining = Some(remaining);
        self.departures = [departure, None];
    }

    #[cfg(test)]
    pub(super) fn set_stream_departure(&mut self, at: Instant) {
        self.departures = [None, Some(at)];
    }

    pub(super) fn start(&mut self) {
        if self.until.is_none() {
            self.until = self
                .remaining
                .and_then(|left| Instant::now().checked_add(left));
        }
    }

    fn deadline(&self) -> Option<Instant> {
        match (self.request, self.until) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    pub(super) async fn timer(&self) -> NetError {
        match self.deadline() {
            Some(end) => tokio::time::sleep_until(end).await,
            None => std::future::pending().await,
        }
        Self::timeout()
    }

    fn timeout() -> NetError {
        NetError::new(NetErrorKind::Timeout, "connection checkout timed out")
    }

    pub(super) fn check(&self) -> Result<(), NetError> {
        self.check_at(Instant::now())
    }

    fn check_at(&self, now: Instant) -> Result<(), NetError> {
        if self.deadline().is_some_and(|end| now >= end) {
            return Err(Self::timeout());
        }
        Ok(())
    }

    pub(crate) fn leave(&mut self) -> Result<(), NetError> {
        let now = Instant::now();
        #[cfg(test)]
        let now = self.departures[0].take().unwrap_or(now);
        #[cfg(test)]
        self.departures.rotate_left(1);
        self.check_at(now)?;
        if let Some(end) = self.until.take() {
            self.remaining = Some(end.saturating_duration_since(now));
        }
        Ok(())
    }
}
