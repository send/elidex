//! Recursion checks shared by the formatters and inline text collection.
//! A scope samples the counters before and after its work. A nested probe
//! cannot clear a stop that the surrounding screen pass needs to observe.
use std::cell::Cell;

thread_local! {
    static STOPS: Cell<Stops> = const { Cell::new(Stops { any:0, space:0 }) };
}

/// A snapshot for one synchronous collection on this thread.
#[derive(Clone, Copy)]
pub struct Stops {
    any: u64,
    space: u64,
}

impl Stops {
    #[must_use]
    pub fn now() -> Self {
        STOPS.with(Cell::get)
    }

    #[must_use]
    pub fn interrupted(self) -> bool {
        self.any != Self::now().any
    }

    #[must_use]
    pub fn short_of_space(self) -> bool {
        self.space != Self::now().space
    }
}

/// Compare like entry points without treating small frame differences as new input.
#[must_use]
pub fn available() -> usize {
    elidex_stack::rendering_space() / (64 * 1024)
}

/// Leave room for child dispatch, measurement and the return to this formatter.
#[inline]
#[must_use]
pub fn reached(depth: u32) -> bool {
    stop_if(depth >= crate::MAX_LAYOUT_DEPTH)
}

/// Check remaining space and record either reason for stopping. Each walk
/// keeps its own depth convention.
#[inline]
#[must_use]
pub fn stop_if(by_depth: bool) -> bool {
    const RESERVE: usize = 256 * 1024;
    if !by_depth && elidex_stack::rendering_space() >= RESERVE {
        return false;
    }
    record_stop(!by_depth);
    true
}

/// Iterative walks have a fixed depth budget independent of stack space.
#[must_use]
pub fn depth_reached(depth: u32) -> bool {
    if depth < crate::MAX_LAYOUT_DEPTH {
        return false;
    }
    record_stop(false);
    true
}

pub(crate) fn record_stop(short_of_space: bool) {
    STOPS.with(|cell| {
        let mut stops = cell.get();
        stops.any = stops.any.wrapping_add(1);
        if short_of_space {
            stops.space = stops.space.wrapping_add(1);
        }
        cell.set(stops);
    });
}
