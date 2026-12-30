//! The clock of the rendering opportunities, and when an update is one (HTML §8.1.7.3
//! "update the rendering").

use std::time::Instant;

use elidex_plugin::Size;

use super::{iframe, ContentState, FRAME_INTERVAL};

/// The time of a frame: the one place that reads the wall clock for it, on the content
/// thread and on the thread of a frame.
pub(crate) fn now() -> Instant {
    #[cfg(test)]
    if let Some(set) = test_clock::SET.get() {
        return set;
    }
    Instant::now()
}

/// What the content thread knows of its last rendering opportunity. It stays when the
/// document is replaced. [`ContentState::take_frame_opportunity`] is its only writer.
pub(super) struct FrameClock {
    /// When the last opportunity was taken, if there was one.
    pub(super) last_opportunity: Option<Instant>,
    /// The size of the viewport at that time, or that of the first document before it.
    viewport: Size,
}

impl FrameClock {
    pub(super) fn new(viewport: Size) -> Self {
        Self {
            last_opportunity: None,
            viewport,
        }
    }

    /// When the next opportunity is due at the earliest. `None`: at once.
    pub(super) fn next_due(&self) -> Option<Instant> {
        self.last_opportunity.map(|last| last + FRAME_INTERVAL)
    }
}

/// Whether something waits for an opportunity: a document of this thread that needs an
/// animation frame or an update, or a frame elsewhere that wants an animation frame or whose
/// request waits.
pub(super) fn frame_wanted(state: &ContentState) -> bool {
    state.pipeline.needs_animation_frame()
        || iframe::any_iframe_needs_animation_frame(state)
        || state.pipeline.needs_update()
        || iframe::any_iframe_needs_update(state)
}

impl ContentState {
    /// Take the rendering opportunity that this update is, if it is one, and return its
    /// time. An update is an opportunity if one is wanted and a frame interval has passed
    /// since the last. Any other update paints with the values of the last opportunity.
    ///
    /// A new size of the viewport does not wait for the interval: the update that lays out
    /// for it is an opportunity as a whole, so that `resize`, the animation events and the
    /// paint belong together. A hidden tab takes none (step 3), and finds its new size when
    /// it is shown.
    pub(super) fn take_frame_opportunity(&mut self) -> Option<Instant> {
        if !self.system_visible {
            return None;
        }
        let now = now();
        let viewport = self.pipeline.viewport;
        let due = self.frame_clock.next_due().is_none_or(|due| now >= due);
        if viewport == self.frame_clock.viewport && !(due && frame_wanted(self)) {
            return None;
        }
        self.frame_clock = FrameClock {
            last_opportunity: Some(now),
            viewport,
        };
        self.iframes.start_opportunity(&self.pipeline.dom);
        Some(now)
    }
}

/// A clock that stands still until the test moves it.
#[cfg(test)]
pub(crate) mod test_clock {
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    thread_local! {
        pub(super) static SET: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    /// While this lives, [`now`](super::now) returns the time that it was set to on this
    /// thread. Timers and `performance.now()` go on with the wall clock.
    pub(crate) struct TestClock {
        before: Option<Instant>,
    }

    impl TestClock {
        /// Set the clock to the time that it shows now.
        pub(crate) fn start() -> Self {
            Self {
                before: SET.replace(Some(super::now())),
            }
        }

        #[allow(clippy::unused_self)] // only a test that has set the clock can move it
        pub(crate) fn advance(&self, by: Duration) {
            SET.set(Some(super::now() + by));
        }
    }

    impl Drop for TestClock {
        fn drop(&mut self) {
            SET.set(self.before);
        }
    }
}
