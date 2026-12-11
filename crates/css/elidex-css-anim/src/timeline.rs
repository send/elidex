//! Default document timeline (Web Animations Level 1 §4.3.1).

use std::time::Instant;

/// The document's clock origin and most recently sampled frame.
#[derive(Clone, Debug)]
pub struct DocumentTimeline {
    origin: Instant,
    frame: Option<Instant>,
}

impl DocumentTimeline {
    /// Create an unresolved timeline at document initialization.
    #[must_use]
    pub fn new(origin: Instant) -> Self {
        Self {
            origin,
            frame: None,
        }
    }

    /// Freeze the clock for a rendering update. A repeated or older frame
    /// produces no new tick. The first tick measures from the document origin.
    pub fn sample_frame(&mut self, frame: Instant) -> Option<f64> {
        if self.frame.is_some_and(|previous| frame <= previous) {
            return None;
        }
        let elapsed = frame.checked_duration_since(self.frame.unwrap_or(self.origin))?;
        self.frame = Some(frame);
        Some(elapsed.as_secs_f64())
    }

    /// Seconds from the document origin, unresolved until the first active sample.
    #[must_use]
    pub fn current_time(&self) -> Option<f64> {
        Some(self.frame?.duration_since(self.origin).as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn document_clocks_freeze_independently_across_effect_free_frames() {
        let origin = Instant::now();
        let mut active = DocumentTimeline::new(origin);
        let mut inactive = DocumentTimeline::new(origin + Duration::from_secs(1));
        assert_eq!(active.sample_frame(origin), Some(0.0));
        assert_eq!(active.current_time(), Some(0.0));
        assert_eq!(
            active.sample_frame(origin + Duration::from_secs(3)),
            Some(3.0)
        );
        let frame = origin + Duration::from_millis(4500);
        assert_eq!(active.sample_frame(frame), Some(1.5));
        assert_eq!(active.sample_frame(frame), None);
        assert_eq!(active.sample_frame(origin), None);
        assert_eq!(active.current_time(), Some(4.5));
        assert_eq!(inactive.current_time(), None);
        assert_eq!(inactive.sample_frame(origin), None);
        assert_eq!(inactive.sample_frame(frame), Some(3.5));
        assert_eq!(inactive.current_time(), Some(3.5));
    }
}
