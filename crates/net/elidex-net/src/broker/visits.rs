//! Count work on the test thread driving the broker, independently of wall time.
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Visits {
    pub rows: usize,
    pub replies: usize,
    pub notices: usize,
    pub retained: usize,
    pub keys: usize,
    pub foreign: usize,
}

thread_local! {
    static COUNTS: Cell<Visits> = Cell::default();
}

pub(super) fn record(update: impl FnOnce(&mut Visits)) {
    let mut visits = COUNTS.get();
    update(&mut visits);
    COUNTS.set(visits);
}

pub(super) fn take() -> Visits {
    COUNTS.take()
}
