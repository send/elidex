//! The closing flag of a `WorkerGlobalScope`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The closing flag (WHATWG HTML §10.2.2), shared by the realm and the handle of its
/// parent. Both *close a worker* and *terminate a worker* set it, and nothing clears it.
/// The event loop of the realm reads it before each task.
#[derive(Clone, Debug, Default)]
pub struct ClosingFlag(Arc<AtomicBool>);

impl ClosingFlag {
    pub fn set(&self) {
        self.0.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
