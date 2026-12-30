//! Consumption of an HTTP request body (Fetch §4.7 step 8.5).
use std::sync::{Arc, Mutex, Weak};

/// Stage the new remaining length. Flush outside the attempt and delivery locks.
pub(crate) type Observer = Arc<dyn Fn(usize) -> Option<Box<dyn FnOnce() + Send>> + Send + Sync>;

#[derive(Default)]
pub(crate) struct Hop<'a> {
    pub image: Option<&'a mut crate::pool::WaitBudget>,
    pub upload: Option<&'a Observer>,
}

/// A driver may retain a buffer after the request has already failed.
/// Serialize closing the attempt with staging, but never with flushing.
pub(crate) struct Attempt(Arc<Mutex<Option<Observer>>>);

impl Attempt {
    pub fn new(observer: &Observer) -> Self {
        Self(Arc::new(Mutex::new(Some(observer.clone()))))
    }

    pub fn tap(&self) -> Tap {
        Tap(Some(Arc::downgrade(&self.0)))
    }
}

impl Drop for Attempt {
    fn drop(&mut self) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
    }
}

#[derive(Clone, Default)]
pub(crate) struct Tap(Option<Weak<Mutex<Option<Observer>>>>);

impl Tap {
    pub fn record(&self, left: usize) {
        self.consume(|| left, || {});
    }

    /// Keep DATA consumption and completion publication on the same side
    /// of attempt closure. A detached buffer still has to advance.
    pub fn consume(&self, advance: impl FnOnce() -> usize, complete: impl FnOnce()) {
        let Some(weak) = &self.0 else {
            if advance() == 0 {
                complete();
            }
            return;
        };
        let Some(attempt) = weak.upgrade() else {
            advance();
            return;
        };
        let flush = {
            let guard = attempt
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let left = advance();
            let Some(stage) = guard.as_ref() else { return };
            let flush = stage(left);
            if left == 0 {
                complete();
            }
            flush
        };
        if let Some(flush) = flush {
            flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::{Buf, Bytes};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::sync_channel;
    use std::time::Duration;

    #[test]
    fn final_data_is_staged_before_publishing_completion_or_closing() {
        let limit = Duration::from_secs(5);
        let uploaded = Arc::new(AtomicBool::new(false));
        let (staging, entered) = sync_channel(1);
        let (resume, wait) = sync_channel(0);
        let wait = Mutex::new(wait);
        let (flushing, delivered) = sync_channel(1);
        let observer: Observer = Arc::new(move |left| {
            staging.send(left).unwrap();
            wait.lock().unwrap().recv_timeout(limit).unwrap();
            let flushing = flushing.clone();
            Some(Box::new(move || flushing.send(()).unwrap()))
        });
        let attempt = Attempt::new(&observer);
        let mut data =
            crate::pool::streams::Upload(Bytes::from_static(b"x"), uploaded.clone(), attempt.tap());
        std::thread::scope(|scope| {
            scope.spawn(move || data.advance(1));
            assert_eq!(entered.recv_timeout(limit).unwrap(), 0);
            assert!(attempt.0.try_lock().is_err());
            assert!(!uploaded.load(Ordering::Acquire));
            resume.send(()).unwrap();
            drop(attempt);
            assert!(uploaded.load(Ordering::Acquire));
            delivered.recv_timeout(limit).unwrap();
        });
    }
}
