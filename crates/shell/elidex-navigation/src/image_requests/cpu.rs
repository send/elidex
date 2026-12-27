//! A job can be taken by a Rayon worker or the publishing owner. Queued
//! closures hold neither a permit nor a strong reference to the body.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Weak;
use std::sync::{Arc, LazyLock, Mutex};

use crossbeam_channel::{Receiver, Sender};
use elidex_ecs::ImageData;
use elidex_net::broker::{FamilySlot, NetworkFamily};
use url::Url;

use crate::image_decode::decode_image;

pub(super) enum Input {
    Local(Url),
    Body(bytes::Bytes),
    #[cfg(test)]
    Panic,
    #[cfg(test)]
    Block(Receiver<()>),
    #[cfg(test)]
    Pixels(ImageData),
}

impl Input {
    fn decode(self) -> Option<ImageData> {
        let bytes = match self {
            Self::Local(url) => elidex_net::data_url::parse_data_url(&url).ok()?.body,
            Self::Body(body) => body,
            #[cfg(test)]
            Self::Pixels(image) => return Some(image),
            #[cfg(test)]
            Self::Block(release) => {
                // Test owners close the channel even on panic.
                let _ = release.recv();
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
    Finished(usize, Option<FamilySlot<ImageData>>),
    Retired,
}

struct Job {
    family: NetworkFamily,
    input: Option<FamilySlot<Input>>,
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
        dispatch();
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

// Both inline owners and pool callbacks take the oldest live job.
// Never drop a strong task reference or spawn while holding this lock.
struct Queue {
    jobs: VecDeque<Weak<Task>>,
    callbacks: usize,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    jobs: VecDeque::new(),
    callbacks: 0,
});

fn queue() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn claim() -> Option<Arc<Task>> {
    let mut q = queue();
    std::iter::from_fn(|| q.jobs.pop_front()).find_map(|job| job.upgrade())
}

pub(super) fn run_next(permit: Permit) -> bool {
    if let Some(task) = claim() {
        task.run(permit);
        true
    } else {
        false
    }
}

// Limit queued and running callbacks together, including when a blocking
// publisher occupies the only worker of a pool. Reserve no permit here.
fn dispatch() {
    {
        let mut q = queue();
        if q.jobs.is_empty() || q.callbacks == 2 || available().is_empty() {
            return;
        }
        q.callbacks += 1;
    }
    let callback = Callback;
    let _ = catch_unwind(AssertUnwindSafe(|| {
        rayon::spawn(move || {
            let _guard = callback;
            let _ = catch_unwind(AssertUnwindSafe(|| {
                if available().try_recv().is_ok() {
                    run_next(Permit);
                }
            }));
        });
    }));
}

struct Callback;

impl Drop for Callback {
    fn drop(&mut self) {
        queue().callbacks -= 1;
        // Do not retry recursively if spawning itself unwound.
        if !std::thread::panicking() {
            dispatch();
        }
    }
}

pub(super) struct Task(Mutex<Option<Job>>);

impl Task {
    pub(super) fn new(
        family: &NetworkFamily,
        input: Input,
        row: usize,
        sender: Sender<Event>,
    ) -> Option<Arc<Self>> {
        Some(Arc::new(Self(Mutex::new(Some(Job {
            settled: false,
            family: family.clone(),
            input: Some(family.hold(input)?),
            row,
            sender,
        })))))
    }

    pub(super) fn schedule(self: &Arc<Self>, inline_first: bool) {
        queue().jobs.push_back(Arc::downgrade(self));
        if !inline_first {
            dispatch();
        }
    }

    pub(super) fn run(&self, _permit: Permit) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let job = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            if let Some(mut job) = job {
                let Some(input) = job.input.take().expect("unclaimed input").take() else {
                    job.settled = true;
                    return;
                };
                let _ = job.sender.send(Event::Started(job.row));
                let result = input.decode().and_then(|image| job.family.hold(image));
                let _ = job.sender.send(Event::Finished(job.row, result));
                job.settled = true;
            }
        }));
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        // Claimed tasks were already popped. A cancelled job must not
        // leave a weak entry behind a blocked pool indefinitely.
        if self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
        {
            queue().jobs.retain(|job| !std::ptr::eq(job.as_ptr(), self));
        }
    }
}

#[cfg(test)]
pub(super) fn serial() -> std::sync::MutexGuard<'static, ()> {
    static TEST: Mutex<()> = Mutex::new(());
    TEST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn both_permits_busy_then_inline_and_callbacks_share_the_queue() {
        let _serial = serial();
        let (tx, rx) = crossbeam_channel::unbounded();
        let take = || {
            available().recv_timeout(Duration::from_secs(60)).unwrap();
            Permit
        };
        let first = take();
        let second = take();
        let family = elidex_net::broker::NetworkHandle::disconnected().family();
        let jobs: Vec<_> = (0..4)
            .map(|i| Task::new(&family, Input::Body(bytes::Bytes::new()), i, tx.clone()).unwrap())
            .collect();
        for job in &jobs {
            job.schedule(false);
        }
        let cancelled = Task::new(&family, Input::Panic, 4, tx).unwrap();
        cancelled.schedule(false);
        let weak = Arc::downgrade(&cancelled);
        drop(cancelled);
        assert!(!queue().jobs.iter().any(|job| job.ptr_eq(&weak)));
        assert!(matches!(rx.try_recv(), Ok(Event::Started(4))));
        assert!(matches!(rx.try_recv(), Ok(Event::Finished(4, None))));
        assert!(rx.is_empty());
        // Keep one permit throughout so start order also reflects claim order.
        assert!(run_next(first));
        for i in 0..4 {
            let next = || rx.recv_timeout(Duration::from_secs(60)).unwrap();
            assert!(matches!(next(), Event::Started(row) if row == i));
            assert!(matches!(next(), Event::Finished(row, None) if row == i));
        }
        drop(jobs);
        drop(second);
        let returned = [take(), take()];
        assert!(rx.is_empty());
        drop(returned);
    }
}
