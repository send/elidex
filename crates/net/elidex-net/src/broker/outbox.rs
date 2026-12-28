//! Commit a result and its FIFO position together. Only the thread that
//! claimed the queue may flush it, including notices added during a flush.
use crossbeam_channel::Sender;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

#[derive(Debug)]
pub(super) struct Queue<R, N> {
    pub rows: BTreeMap<u64, R>,
    notices: VecDeque<N>,
    flushing: bool,
}

impl<R, N> Default for Queue<R, N> {
    fn default() -> Self {
        Self {
            rows: BTreeMap::new(),
            notices: VecDeque::new(),
            flushing: false,
        }
    }
}

pub(super) type Store<R, N> = Mutex<Queue<R, N>>;

pub(super) struct Flush<R, N> {
    store: Arc<Store<R, N>>,
    tx: Sender<N>,
}

pub(super) fn stage<R, N>(
    weak: &Weak<Store<R, N>>,
    tx: &Sender<N>,
    update: impl FnOnce(&mut BTreeMap<u64, R>, &mut VecDeque<N>) -> Result<(), ()>,
) -> Result<Option<Flush<R, N>>, ()> {
    let store = weak.upgrade().ok_or(())?;
    let mut queue = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Queue {
        rows,
        notices,
        flushing,
    } = &mut *queue;
    update(rows, notices)?;
    if *flushing || notices.is_empty() {
        return Ok(None);
    }
    *flushing = true;
    drop(queue);
    Ok(Some(Flush {
        store,
        tx: tx.clone(),
    }))
}

/// Release unread bodies even when a publisher still holds a strong reference.
pub(super) fn discard<R, N>(store: &Store<R, N>) {
    let unread = std::mem::take(
        &mut *store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    drop(unread);
}

pub(super) fn flush<R, N>(batch: Option<Flush<R, N>>) -> Result<(), ()> {
    let Some(batch) = batch else { return Ok(()) };
    loop {
        let notice = {
            let mut q = batch
                .store
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(notice) = q.notices.pop_front() else {
                q.flushing = false;
                return Ok(());
            };
            notice
        };
        if batch.tx.try_send(notice).is_err() {
            discard(&batch.store);
            return Err(());
        }
    }
}
