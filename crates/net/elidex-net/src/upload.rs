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
        Tap(Arc::downgrade(&self.0))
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
pub(crate) struct Tap(Weak<Mutex<Option<Observer>>>);

impl Tap {
    pub fn record(&self, left: usize) {
        let Some(attempt) = self.0.upgrade() else {
            return;
        };
        let flush = attempt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .and_then(|stage| stage(left));
        if let Some(flush) = flush {
            flush();
        }
    }
}
