//! A job can be taken by a Rayon worker or the publishing owner. Queued
//! closures hold neither a permit nor a strong reference to the body.
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, LazyLock, Mutex};

use crossbeam_channel::{Receiver, Sender};
use elidex_ecs::ImageData;
use url::Url;

use crate::image_decode::decode_image;

pub(super) enum Input {
    Local(Url),
    Body(bytes::Bytes),
    #[cfg(test)]
    Panic,
    #[cfg(test)]
    Block(Receiver<()>),
}

impl Input {
    fn decode(self) -> Option<ImageData> {
        let bytes = match self {
            Self::Local(url) => elidex_net::data_url::parse_data_url(&url).ok()?.body,
            Self::Body(body) => body,
            #[cfg(test)]
            Self::Block(release) => {
                release
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                return None;
            }
            #[cfg(test)]
            Self::Panic => panic!("injected failure"),
        };
        decode_image(&mut Vec::from(bytes)).ok()
    }
}

pub(super) enum Event {
    Started(usize),
    Finished(usize, Option<ImageData>),
}

struct Job {
    input: Option<Input>,
    settled: bool,
    row: usize,
    sender: Sender<Event>,
}

impl Drop for Job {
    fn drop(&mut self) {
        if self.settled {
            return;
        }
        // A job dropped before starting also returns its window position.
        if self.input.is_some() {
            let _ = self.sender.send(Event::Started(self.row));
        }
        let _ = self.sender.send(Event::Finished(self.row, None));
    }
}

pub(super) struct Permit;
impl Drop for Permit {
    fn drop(&mut self) {
        let _ = PERMITS.0.try_send(());
    }
}

static PERMITS: LazyLock<(Sender<()>, Receiver<()>)> = LazyLock::new(|| {
    let (tx, rx) = crossbeam_channel::bounded(2);
    for _ in 0..2 {
        tx.send(()).expect("live permit queue");
    }
    (tx, rx)
});

pub(super) fn available() -> &'static Receiver<()> {
    &PERMITS.1
}

// A blocked global pool must not accumulate one stale closure per image.
// At most two queued callbacks exist. Owners can always claim directly.
struct Callback;
static QUEUED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
impl Drop for Callback {
    fn drop(&mut self) {
        QUEUED.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub(super) struct Task(Mutex<Option<Job>>);

impl Task {
    pub(super) fn new(input: Input, row: usize, sender: Sender<Event>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Some(Job {
            settled: false,
            input: Some(input),
            row,
            sender,
        }))))
    }

    pub(super) fn schedule(self: &Arc<Self>) {
        use std::sync::atomic::Ordering::Relaxed;
        if QUEUED
            .try_update(Relaxed, Relaxed, |n| (n < 2).then_some(n + 1))
            .is_err()
        {
            return;
        }
        let callback = Callback;
        let task = Arc::downgrade(self);
        // If enqueue fails the owner can still claim the job inline.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            rayon::spawn(move || {
                drop(callback);
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if let Some(task) = task.upgrade() {
                        if available().try_recv().is_ok() {
                            task.run(Permit);
                        }
                    }
                }));
            });
        }));
    }

    pub(super) fn run(&self, _permit: Permit) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let job = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            if let Some(mut job) = job {
                let input = job.input.take().expect("unclaimed input");
                let _ = job.sender.send(Event::Started(job.row));
                let result = input.decode();
                let _ = job.sender.send(Event::Finished(job.row, result));
                job.settled = true;
            }
        }));
    }
}
