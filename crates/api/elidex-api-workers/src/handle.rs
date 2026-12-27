//! Worker handle — parent-side reference to a running worker thread.

use std::thread::JoinHandle;

use elidex_plugin::{ClosingFlag, LocalChannel};

use crate::types::{ParentToWorker, WorkerToParent};

/// Parent-side handle to a dedicated worker thread.
///
/// Owns the channel endpoint and the thread join handle. Dropping the handle
/// without calling [`terminate()`](Self::terminate) will send `Shutdown` and
/// detach the thread.
pub struct WorkerHandle {
    /// Channel to communicate with the worker thread.
    pub(crate) channel: LocalChannel<ParentToWorker, WorkerToParent>,
    /// Shared with the worker's realm.
    closing: ClosingFlag,
    /// Thread join handle (consumed on terminate/drop).
    pub(crate) thread: Option<JoinHandle<()>>,
    /// Worker name (from `new Worker(url, { name })` option).
    pub(crate) name: String,
}

impl WorkerHandle {
    /// Create a new worker handle.
    pub fn new(
        name: String,
        channel: LocalChannel<ParentToWorker, WorkerToParent>,
        closing: ClosingFlag,
        thread: JoinHandle<()>,
    ) -> Self {
        Self {
            channel,
            closing,
            thread: Some(thread),
            name,
        }
    }

    /// The worker's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Send a `postMessage` to the worker. No origin travels with it — see
    /// [`ParentToWorker`].
    pub fn post_message(&self, data: String) {
        let _ = self.channel.send(ParentToWorker::PostMessage { data });
    }

    /// Try to receive a message from the worker without blocking.
    ///
    /// Returns `Ok(msg)` if a message is available, `Err(Empty)` if the channel
    /// is empty, or `Err(Disconnected)` if the worker thread has exited.
    pub fn try_recv(&self) -> Result<WorkerToParent, crossbeam_channel::TryRecvError> {
        self.channel.try_recv()
    }

    /// Whether [`try_recv`](Self::try_recv) has something to say: a message
    /// waits, or the thread has ended. A peek: it takes no message.
    ///
    /// `thread` is `None` after [`terminate`](Self::terminate). The parent then
    /// waits for nothing from the worker, so its end is not a delivery.
    #[must_use]
    pub fn has_delivery(&self) -> bool {
        !self.channel.is_empty() || self.thread.as_ref().is_some_and(JoinHandle::is_finished)
    }

    /// Terminate the worker (WHATWG HTML §10.2.4 "terminate a worker").
    ///
    /// Sets the closing flag, which the worker reads before each task, sends
    /// `Shutdown`, which wakes an idle worker, and drops the `JoinHandle` to
    /// detach the thread.
    pub fn terminate(&mut self) {
        self.closing.set();
        let _ = self.channel.send(ParentToWorker::Shutdown);
        // Drop the JoinHandle to detach the worker thread.
        self.thread.take();
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.terminate();
        }
    }
}
