//! A job can be taken by a Rayon worker or the publishing owner. Queued
//! closures hold neither a permit nor a strong reference to the body.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Weak,
};
use std::sync::{Arc, LazyLock, Mutex};

use crossbeam_channel::{Receiver, Sender};
use elidex_ecs::ImageData;
use elidex_net::broker::{NetworkRetirement, RetirementTable};

use crate::image_decode::decode_image;

pub(super) enum Input {
    Local(elidex_net::broker::LocalData),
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
        let pixels = |body: bytes::Bytes| decode_image(&mut Vec::from(body)).ok();
        match self {
            Self::Local(data) => data.decode(|parsed| pixels(parsed.body)).ok().flatten(),
            Self::Body(body) => pixels(body),
            #[cfg(test)]
            Self::Pixels(image) => Some(image),
            #[cfg(test)]
            Self::Block(release) => {
                // Test owners close the channel even on panic.
                let _ = release.recv();
                None
            }
            #[cfg(test)]
            Self::Panic => panic!("injected failure"),
        }
    }
}

pub(super) enum Event {
    Started(usize),
    Finished(usize),
    Retired,
}

// Only the bounded set of queued inputs and unread results occupy space.
// A driver cannot reuse a row before consuming Finished.
#[derive(Default)]
struct Payloads {
    departed: bool,
    staged: Vec<super::transport::Delivery>,
    inputs: Vec<(usize, Input)>,
    images: Vec<(usize, ImageData)>,
}

pub(super) struct Jobs {
    pub(super) retirement: NetworkRetirement,
    sender: Sender<Event>,
    payloads: Mutex<Payloads>,
}

impl RetirementTable for Jobs {
    fn depart(&self) {
        let unread = std::mem::replace(
            &mut *self.lock(),
            Payloads {
                departed: true,
                ..Payloads::default()
            },
        );
        drop(unread);
    }

    fn retire(&self) {
        let unread = std::mem::take(&mut *self.lock());
        drop(unread);
        let _ = self.sender.try_send(Event::Retired);
    }
}

impl Jobs {
    pub(super) fn new(retirement: NetworkRetirement, sender: Sender<Event>) -> Arc<Self> {
        Arc::new(Self {
            retirement,
            sender,
            payloads: Mutex::default(),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Payloads> {
        self.payloads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn stage(&self, delivery: super::transport::Delivery) {
        let mut data = self.lock();
        if !data.departed && !self.retirement.retired() {
            data.staged.push(delivery);
        }
    }

    pub(super) fn take_staged(&self) -> Option<super::transport::Delivery> {
        let mut data = self.lock();
        if data.departed || self.retirement.retired() {
            return None;
        }
        data.staged.pop()
    }

    pub(super) fn withdraw(&self, row: usize) -> bool {
        let discarded = {
            let mut data = self.lock();
            let Some(i) = data.staged.iter().position(|d| d.0 == row) else {
                return false;
            };
            data.staged.swap_remove(i)
        };
        drop(discarded);
        true
    }

    fn input(&self, row: usize) -> Option<Input> {
        let mut data = self.lock();
        if data.departed || self.retirement.retired() {
            return None;
        }
        let pos = data.inputs.iter().position(|(i, _)| *i == row)?;
        Some(data.inputs.swap_remove(pos).1)
    }

    pub(super) fn image(&self, row: usize) -> Option<ImageData> {
        let mut data = self.lock();
        if data.departed || self.retirement.retired() {
            return None;
        }
        let pos = data.images.iter().position(|(i, _)| *i == row)?;
        Some(data.images.swap_remove(pos).1)
    }

    fn finish(&self, row: usize, result: Option<ImageData>) {
        if let Some(image) = result {
            let mut data = self.lock();
            if data.departed || self.retirement.retired() {
                return;
            }
            data.images.push((row, image));
        }
        // Independent rows may notify in either order. Each row sends Started first.
        let _ = self.sender.try_send(Event::Finished(row));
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

pub(super) struct Task {
    veto: Option<elidex_net::broker::StartVeto>,
    // Departure or retirement leaves a running task only the empty table and sender.
    jobs: Arc<Jobs>,
    pub(super) row: usize,
    claimed: AtomicBool,
}

impl Task {
    pub(super) fn new(
        jobs: &Arc<Jobs>,
        input: Input,
        row: usize,
        veto: Option<elidex_net::broker::StartVeto>,
    ) -> Option<Arc<Self>> {
        let mut data = jobs.lock();
        if data.departed || jobs.retirement.retired() {
            return None;
        }
        data.inputs.push((row, input));
        Some(Arc::new(Self {
            jobs: jobs.clone(),
            veto,
            row,
            claimed: AtomicBool::new(false),
        }))
    }

    pub(super) fn schedule(self: &Arc<Self>, inline_first: bool) {
        queue().jobs.push_back(Arc::downgrade(self));
        if !inline_first {
            dispatch();
        }
    }

    pub(super) fn run(&self, _permit: Permit) {
        if self.claimed.swap(true, Ordering::Relaxed) {
            return;
        }
        let jobs = &self.jobs;
        let Some(input) = jobs.input(self.row) else {
            return;
        };
        let _ = jobs.sender.try_send(Event::Started(self.row));
        if self
            .veto
            .as_ref()
            .is_some_and(elidex_net::broker::StartVeto::expired)
        {
            jobs.finish(self.row, None);
            return;
        }
        let result = catch_unwind(AssertUnwindSafe(|| input.decode()))
            .ok()
            .flatten();
        jobs.finish(self.row, result);
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        if *self.claimed.get_mut() {
            return;
        }
        queue().jobs.retain(|job| !std::ptr::eq(job.as_ptr(), self));
        if self.jobs.input(self.row).is_some() {
            let _ = self.jobs.sender.try_send(Event::Started(self.row));
            self.jobs.finish(self.row, None);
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
    fn late_pixels_do_not_survive_retirement_or_owner_departure() {
        for end in [true, false] {
            let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
            let (root, main) = process.create_root();
            let mut driver = super::super::Driver::new(main.retirement());
            driver.manual = true;
            let body = bytes::Bytes::from(vec![1, 2, 3]);
            driver.enqueue(1, Input::Body(body.clone()));
            let jobs = driver.jobs.clone();
            let owner = Arc::new(vec![1u8; 4]);
            let weak = Arc::downgrade(&owner);
            let pixels = ImageData {
                width: 1,
                height: 1,
                pixels: elidex_ecs::Blob::new(owner),
            };
            if end {
                root.end();
            } else {
                drop(driver);
            }
            assert!(body.is_unique());
            jobs.finish(0, Some(pixels));
            assert!(weak.upgrade().is_none());
            process.shutdown();
        }
    }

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
        let retirement = elidex_net::broker::NetworkHandle::disconnected().retirement();
        let table = Jobs::new(retirement, tx);
        let jobs: Vec<_> = (0..4)
            .map(|i| Task::new(&table, Input::Body(bytes::Bytes::new()), i, None).unwrap())
            .collect();
        for job in &jobs {
            job.schedule(false);
        }
        let cancelled = Task::new(&table, Input::Panic, 4, None).unwrap();
        cancelled.schedule(false);
        let weak = Arc::downgrade(&cancelled);
        drop(cancelled);
        assert!(!queue().jobs.iter().any(|job| job.ptr_eq(&weak)));
        assert!(matches!(rx.try_recv(), Ok(Event::Started(4))));
        assert!(matches!(rx.try_recv(), Ok(Event::Finished(4))));
        assert!(rx.is_empty());
        // Keep one permit throughout so start order also reflects claim order.
        assert!(run_next(first));
        for i in 0..4 {
            let next = || rx.recv_timeout(Duration::from_secs(60)).unwrap();
            assert!(matches!(next(), Event::Started(row) if row == i));
            assert!(matches!(next(), Event::Finished(row) if row == i));
        }
        drop(jobs);
        drop(second);
        let returned = [take(), take()];
        assert!(rx.is_empty());
        drop(returned);
    }
}
