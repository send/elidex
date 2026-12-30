//! Only blocked admission consumes wait time. Image requests pause their
//! transfer clock during those intervals, across all hops and attempts.
use crate::error::{NetError, NetErrorKind};
use std::time::Duration;
use tokio::time::Instant;

pub(crate) struct WaitBudget {
    request: Option<Instant>,
    separate: bool,
    paused: Option<Duration>,
    remaining: Option<Duration>,
    until: Option<Instant>,
    #[cfg(test)]
    departures: [Option<Instant>; 2],
}

impl WaitBudget {
    pub(crate) fn new(request: Option<Instant>) -> Self {
        Self::with_wait(
            request,
            request.map(|end| end.saturating_duration_since(Instant::now())),
            false,
        )
    }

    fn with_wait(request: Option<Instant>, remaining: Option<Duration>, separate: bool) -> Self {
        Self {
            request,
            separate,
            paused: None,
            remaining,
            until: None,
            #[cfg(test)]
            departures: [None; 2],
        }
    }

    pub(crate) fn image(at: std::time::Instant) -> Self {
        let limit = Duration::from_secs(30);
        Self::with_wait(Some(Instant::from_std(at) + limit), Some(limit), true)
    }

    pub(crate) fn transfer_end(&self) -> Option<Instant> {
        self.request.filter(|_| self.separate)
    }

    pub(crate) async fn transfer<T>(
        &self,
        operation: impl std::future::Future<Output = T>,
    ) -> Result<T, NetError> {
        if let Some(end) = self.transfer_end() {
            tokio::time::timeout_at(end, operation)
                .await
                .map_err(|_| self.timeout())
        } else {
            Ok(operation.await)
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

    pub(super) fn start(&mut self) -> Result<(), NetError> {
        if self.until.is_none() {
            let now = Instant::now();
            if self.separate {
                self.check_at(now)?;
                self.paused = self.request.take().map(|end| end - now);
            }
            self.until = self.remaining.and_then(|left| now.checked_add(left));
        }
        Ok(())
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
        self.timeout()
    }

    fn timeout(&self) -> NetError {
        let message = if self.separate {
            "network request timed out"
        } else {
            "connection checkout timed out"
        };
        NetError::new(NetErrorKind::Timeout, message)
    }

    pub(crate) fn check(&self) -> Result<(), NetError> {
        self.check_at(Instant::now())
    }

    fn check_at(&self, now: Instant) -> Result<(), NetError> {
        if self.deadline().is_some_and(|end| now >= end) {
            return Err(self.timeout());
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
            if let Some(left) = self.paused.take() {
                self.request = Some(now + left);
            }
        }
        Ok(())
    }
}
