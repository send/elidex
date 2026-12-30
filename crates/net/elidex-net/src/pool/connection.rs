//! Connection lifetime is shared by checked-out senders and the idle pool.
use bytes::Bytes;
use http_body_util::Full;
use hyper::client::conn::{http1, http2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::watch;

pub(crate) struct H1 {
    pub sender: http1::SendRequest<Full<Bytes>>,
    pub progress: Arc<Progress>,
    pub _driver: Driver,
}

#[derive(Clone)]
pub(crate) struct H2 {
    pub sender: http2::SendRequest<Full<super::streams::Upload>>,
    pub flow: Arc<super::streams::Flow>,
    pub id: Arc<Driver>,
    pub(super) last_used: Instant,
}

/// Hyper runs the HTTP/2 socket and stream tasks through its executor.
/// They must not keep their own owner alive after the last user leaves.
pub(crate) struct Driver {
    task: tokio::task::AbortHandle,
    _stop: Option<watch::Sender<()>>,
}

impl Driver {
    pub fn new<T>(task: &tokio::task::JoinHandle<T>, stop: Option<watch::Sender<()>>) -> Self {
        Self {
            task: task.abort_handle(),
            _stop: stop,
        }
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Clone)]
pub(super) struct Executor(pub watch::Receiver<()>, pub Arc<super::streams::Flow>);

impl<F> hyper::rt::Executor<F> for Executor
where
    F: std::future::Future + Send + 'static,
    F::Output: Send + 'static,
{
    fn execute(&self, fut: F) {
        let mut stop = self.0.clone();
        let flow = self.1.clone();
        tokio::spawn(async move {
            let mut fut = std::pin::pin!(fut);
            // Hyper processes SETTINGS in a separate task. Wake the observer
            // after polling that task, even when no request is being sent.
            let observed = std::future::poll_fn(|cx| {
                let result = fut.as_mut().poll(cx);
                flow.waker.wake();
                result
            });
            tokio::select! {
                biased;
                _ = stop.changed() => {}
                _ = observed => {}
            }
        });
    }
}

/// HTTP/1.1 has one request on the wire at a time, so byte counts
/// on this socket belong to the current exchange.
#[derive(Default)]
pub(crate) struct Progress {
    read: AtomicBool,
    write: Mutex<Upload>,
}

#[derive(Default)]
struct Upload {
    tap: crate::upload::Tap,
    delimiter: usize,
    remaining: Option<usize>,
    flushed: bool,
}

impl Progress {
    pub fn begin(&self, length: usize, tap: crate::upload::Tap) {
        self.read.store(false, Ordering::Release);
        *self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Upload {
            tap,
            remaining: Some(length),
            ..Upload::default()
        };
    }

    pub fn received(&self) {
        self.read.store(true, Ordering::Release);
    }
    pub fn empty(&self) -> bool {
        !self.read.load(Ordering::Acquire)
    }

    pub fn written(&self, mut bytes: &[u8]) {
        const END: &[u8] = b"\r\n\r\n";
        let mut state = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.flushed = false;
        while state.delimiter < END.len() {
            let Some((&byte, rest)) = bytes.split_first() else {
                return;
            };
            bytes = rest;
            state.delimiter = if byte == END[state.delimiter] {
                state.delimiter + 1
            } else {
                usize::from(byte == END[0])
            };
        }
        state.remaining = state.remaining.and_then(|n| n.checked_sub(bytes.len()));
        if let Some(left) = state.remaining.filter(|_| !bytes.is_empty()) {
            let tap = state.tap.clone();
            drop(state);
            tap.record(left);
        }
    }

    pub fn flushed(&self) {
        let mut state = self
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.flushed = state.delimiter == 4 && state.remaining == Some(0);
    }

    pub fn complete(&self) -> bool {
        self.write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .flushed
    }
}
