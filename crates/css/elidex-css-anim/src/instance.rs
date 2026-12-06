//! Animation and transition instance tracking.

use crate::style::{AnimationDirection, AnimationFillMode, IterationCount, PlayState};
use crate::timing::TimingFunction;

/// Identity survives list edits, cancellation capture and queued delivery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectId(u64);

impl EffectId {
    fn allocate() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// A running animation instance bound to a specific element.
#[derive(Clone, Debug)]
pub struct AnimationInstance {
    /// Identity of this creation.
    pub id: EffectId,
    /// Position in the current animation-name list.
    pub list_position: usize,
    /// Current CSS list entry. Playback identity and sampled time survive style edits.
    pub(crate) spec: crate::SingleAnimationSpec,
    /// Elapsed time since the animation started (after delay), in seconds.
    pub(crate) elapsed: f64,
    /// The time at which this animation was started (document time).
    pub(crate) start_time: Option<f64>,
    /// Event baseline from the last rendering opportunity that sampled this effect.
    pub(crate) last_frame_phase: Option<AnimationPhase>,
    /// Frozen document time at which the current playback parameters took effect.
    pub(crate) timing_edit: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnimationPhase {
    Before,
    Active(u32),
    After,
}

impl AnimationInstance {
    /// Create a new animation instance from a spec and start time.
    #[must_use]
    pub fn new(spec: &crate::SingleAnimationSpec, start_time: f64) -> Self {
        Self::on_timeline(spec, Some(start_time))
    }

    /// Create an effect against a document's possibly unresolved timeline.
    pub fn on_timeline(spec: &crate::SingleAnimationSpec, start_time: Option<f64>) -> Self {
        Self {
            id: EffectId::allocate(),
            list_position: 0,
            spec: spec.clone(),
            elapsed: 0.0,
            start_time,
            last_frame_phase: None,
            timing_edit: None,
        }
    }

    /// The `@keyframes` name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.spec.name
    }

    /// Duration in seconds.
    #[must_use]
    pub fn duration(&self) -> f32 {
        self.spec.duration
    }

    /// Delay in seconds (can be negative for a head start).
    #[must_use]
    pub fn delay(&self) -> f32 {
        self.spec.delay
    }

    /// Timing function.
    #[must_use]
    pub fn timing_function(&self) -> &TimingFunction {
        &self.spec.timing_function
    }

    /// Iteration count.
    #[must_use]
    pub fn iteration_count(&self) -> IterationCount {
        self.spec.iteration_count
    }

    /// Direction.
    #[must_use]
    pub fn direction(&self) -> AnimationDirection {
        self.spec.direction
    }

    /// Fill mode.
    #[must_use]
    pub fn fill_mode(&self) -> AnimationFillMode {
        self.spec.fill_mode
    }

    /// Play state.
    #[must_use]
    pub fn play_state(&self) -> PlayState {
        self.spec.play_state
    }

    /// The time at which this animation was started (document time).
    #[must_use]
    pub fn start_time(&self) -> Option<f64> {
        self.start_time
    }

    /// Effect current time remains unresolved until its timeline is active.
    pub fn current_time(&self) -> Option<f64> {
        self.start_time.map(|_| self.elapsed)
    }

    /// Pausing holds the resolved current time.
    pub fn hold_time(&self) -> Option<f64> {
        self.current_time()
            .filter(|_| self.spec.play_state == PlayState::Paused)
    }

    /// Whether the animation has finished.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.last_frame_phase == Some(AnimationPhase::After)
    }

    pub(crate) fn active_duration(&self) -> f64 {
        match self.iteration_count() {
            _ if self.duration() == 0.0 => 0.0,
            IterationCount::Number(n) => f64::from(n) * f64::from(self.duration()),
            IterationCount::Infinite => f64::INFINITY,
        }
    }

    /// Compute the current iteration progress (0.0..=1.0), accounting for
    /// direction and iteration count.
    ///
    /// Returns `None` if the animation is in the delay phase or finished
    /// without a fill mode that applies.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn progress(&self) -> Option<f32> {
        self.start_time?;
        let active_time = self.elapsed - f64::from(self.spec.delay);

        if active_time < 0.0 {
            // In delay phase
            return match self.spec.fill_mode {
                AnimationFillMode::Backwards | AnimationFillMode::Both => {
                    // CSS Animations §3.9: directed progress (timing applied per-interval).
                    Some(self.directed_progress(0, 0.0))
                }
                _ => None,
            };
        }

        // CSS Animations 1 §4.2 and Web Animations 1 §4.7.2: zero duration
        // enters the after phase at the delay boundary, with the usual fill rules.
        if active_time >= self.active_duration() {
            return match self.spec.fill_mode {
                AnimationFillMode::Forwards | AnimationFillMode::Both => {
                    let final_iteration = self.final_iteration();
                    let iteration_n = match self.spec.iteration_count {
                        IterationCount::Number(n) => n,
                        IterationCount::Infinite => 1.0,
                    };
                    let raw = if iteration_n != 0.0 && iteration_n.fract() == 0.0 {
                        1.0
                    } else {
                        iteration_n.fract()
                    };
                    // CSS Animations §3.9: directed progress (timing applied per-interval).
                    Some(self.directed_progress(final_iteration, raw))
                }
                _ => None,
            };
        }

        let dur = f64::from(self.spec.duration);
        #[allow(clippy::cast_sign_loss)]
        let iteration = (active_time / dur).floor().min(f64::from(u32::MAX)) as u32;
        let raw_progress = ((active_time % dur) / dur) as f32;
        // Per CSS Animations Level 1 §3.9: apply direction (step 2).
        // Timing function (step 3) is applied per-interval in keyframe_values().
        Some(self.directed_progress(iteration, raw_progress))
    }

    /// Compute the final iteration index for a finite animation.
    ///
    /// Used by `progress()` in the zero-duration and finished branches.
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation
    )]
    fn final_iteration(&self) -> u32 {
        match self.spec.iteration_count {
            IterationCount::Number(n) => {
                if n <= 0.0 {
                    return 0;
                }
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                {
                    (n.ceil().min(u32::MAX as f32) as u32).saturating_sub(1)
                }
            }
            IterationCount::Infinite => 0,
        }
    }

    /// Apply direction adjustment for a given iteration.
    ///
    /// Returns the directed progress without applying the timing function.
    /// Per CSS Animations L1 §3.9.1, the timing function is applied per-keyframe
    /// interval in `AnimationEngine::keyframe_values()`, not globally here.
    fn directed_progress(&self, iteration: u32, raw: f32) -> f32 {
        self.direction_for_iteration(iteration, raw)
    }

    /// Compute direction-adjusted progress for a given iteration.
    fn direction_for_iteration(&self, iteration: u32, raw: f32) -> f32 {
        let reversed = match self.spec.direction {
            AnimationDirection::Normal => false,
            AnimationDirection::Reverse => true,
            AnimationDirection::Alternate => iteration % 2 == 1,
            AnimationDirection::AlternateReverse => iteration.is_multiple_of(2),
        };
        if reversed {
            1.0 - raw
        } else {
            raw
        }
    }
}

/// A running transition instance for a single property.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct TransitionInstance {
    /// Identity of this creation.
    pub id: EffectId,
    /// Generation of the style update that created this transition.
    pub generation: u64,
    /// Frozen document time at creation.
    pub start_time: f64,
    /// The property being transitioned.
    pub property: String,
    /// Start value (as CSS computed value).
    pub(crate) from: elidex_plugin::CssValue,
    /// End value (as CSS computed value).
    pub(crate) to: elidex_plugin::CssValue,
    /// Duration in seconds.
    pub(crate) duration: f32,
    /// Timing function.
    pub(crate) timing_function: TimingFunction,
    /// Delay in seconds.
    pub(crate) delay: f32,
    /// Elapsed time since transition start, in seconds.
    pub(crate) elapsed: f64,
    /// Whether the transition has completed.
    pub(crate) finished: bool,
    /// Whether the `transitionend` event has been dispatched.
    pub(crate) end_event_dispatched: bool,
    /// Whether the `transitionrun` event has been dispatched.
    pub(crate) run_event_dispatched: bool,
    /// Whether the `transitionstart` event has been dispatched.
    pub(crate) start_event_dispatched: bool,
}

impl TransitionInstance {
    /// Create a new transition instance.
    #[must_use]
    pub fn new(
        property: String,
        from: elidex_plugin::CssValue,
        to: elidex_plugin::CssValue,
        duration: f32,
        delay: f32,
        timing_function: TimingFunction,
    ) -> Self {
        Self {
            id: EffectId::allocate(),
            generation: 0,
            start_time: 0.0,
            property,
            from,
            to,
            duration,
            timing_function,
            delay,
            elapsed: 0.0,
            finished: false,
            end_event_dispatched: false,
            run_event_dispatched: false,
            start_event_dispatched: false,
        }
    }

    /// The underlying after-change value for transition discovery at the next style update.
    pub fn end_value(&self) -> &elidex_plugin::CssValue {
        &self.to
    }

    /// Compute the current interpolated value.
    ///
    /// Returns `None` if the transition is in the delay phase.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn current_value(&self) -> Option<elidex_plugin::CssValue> {
        let active_time = self.elapsed - f64::from(self.delay);
        if active_time < 0.0 {
            return Some(self.from.clone());
        }
        let dur = f64::from(self.duration);
        if self.duration <= 0.0 || active_time >= dur {
            return Some(self.to.clone());
        }
        let raw_progress = (active_time / dur) as f32;
        let eased = self.timing_function.sample(raw_progress);
        crate::interpolate::interpolate(&self.from, &self.to, eased, &self.property)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{AnimationDirection, AnimationFillMode, IterationCount, PlayState};
    use elidex_plugin::{CssValue, LengthUnit};

    fn make_anim(
        duration: f32,
        delay: f32,
        count: IterationCount,
        direction: AnimationDirection,
        fill: AnimationFillMode,
    ) -> AnimationInstance {
        AnimationInstance::new(
            &crate::SingleAnimationSpec {
                name: "test".into(),
                duration,
                timing_function: TimingFunction::Linear,
                delay,
                iteration_count: count,
                direction,
                fill_mode: fill,
                play_state: PlayState::Running,
            },
            0.0,
        )
    }

    #[test]
    fn animation_progress_linear() {
        let mut anim = make_anim(
            1.0,
            0.0,
            IterationCount::Number(1.0),
            AnimationDirection::Normal,
            AnimationFillMode::None,
        );
        anim.elapsed = 0.5;
        let p = anim.progress().unwrap();
        assert!((p - 0.5).abs() < 0.01);
    }

    #[test]
    fn animation_progress_delay() {
        let mut anim = make_anim(
            1.0,
            0.5,
            IterationCount::Number(1.0),
            AnimationDirection::Normal,
            AnimationFillMode::None,
        );
        anim.elapsed = 0.25;
        assert!(anim.progress().is_none());
    }

    #[test]
    fn animation_progress_delay_fill_backwards() {
        let mut anim = make_anim(
            1.0,
            0.5,
            IterationCount::Number(1.0),
            AnimationDirection::Normal,
            AnimationFillMode::Backwards,
        );
        anim.elapsed = 0.25;
        assert!(anim.progress().is_some());
    }

    #[test]
    fn animation_reverse() {
        let mut anim = make_anim(
            1.0,
            0.0,
            IterationCount::Number(1.0),
            AnimationDirection::Reverse,
            AnimationFillMode::None,
        );
        anim.elapsed = 0.25;
        let p = anim.progress().unwrap();
        // Reversed: 1.0 - 0.25 = 0.75
        assert!((p - 0.75).abs() < 0.01);
    }

    #[test]
    fn animation_alternate() {
        let mut anim = make_anim(
            1.0,
            0.0,
            IterationCount::Number(3.0),
            AnimationDirection::Alternate,
            AnimationFillMode::None,
        );
        // First iteration: normal (0.5 -> 0.5)
        anim.elapsed = 0.5;
        assert!((anim.progress().unwrap() - 0.5).abs() < 0.01);

        // Second iteration: reversed (1.5 -> iteration=1, raw=0.5 -> 1-0.5=0.5)
        anim.elapsed = 1.5;
        assert!((anim.progress().unwrap() - 0.5).abs() < 0.01);
    }

    #[test]
    fn animation_zero_duration() {
        use AnimationFillMode::{Backwards, Both, Forwards, None as NoFill};
        for (fill, before, after) in [
            (NoFill, None, None),
            (Backwards, Some(0.0), None),
            (Forwards, None, Some(1.0)),
            (Both, Some(0.0), Some(1.0)),
        ] {
            for count in [IterationCount::Number(1.0), IterationCount::Infinite] {
                let mut anim = make_anim(0.0, 1.0, count, AnimationDirection::Normal, fill);
                assert_eq!(anim.progress(), before);
                anim.elapsed = 1.0;
                assert_eq!(anim.progress(), after);
            }
        }
    }

    // S3-5: Zero-duration animation should still respect direction.
    // With direction:reverse, the final progress should be 0.0 (reversed 1.0).
    #[test]
    fn animation_zero_duration_respects_direction() {
        let anim = make_anim(
            0.0,
            0.0,
            IterationCount::Number(1.0),
            AnimationDirection::Reverse,
            AnimationFillMode::Forwards,
        );
        // direction:reverse → 1.0 - 1.0 = 0.0
        assert_eq!(anim.progress(), Some(0.0));
    }

    #[test]
    fn zero_duration_after_fill_uses_the_final_iteration_fraction() {
        for (count, expected) in [(0.0, 0.0), (2.25, 0.25)] {
            let anim = make_anim(
                0.0,
                -1.0,
                IterationCount::Number(count),
                AnimationDirection::Normal,
                AnimationFillMode::Forwards,
            );
            assert_eq!(anim.progress(), Some(expected));
        }
    }

    #[test]
    fn animation_zero_duration_alternate_two_iterations() {
        let anim = make_anim(
            0.0,
            0.0,
            IterationCount::Number(2.0),
            AnimationDirection::Alternate,
            AnimationFillMode::Both,
        );
        // 2 iterations, alternate: final iteration is 1 (reversed) → 1.0 - 1.0 = 0.0
        assert_eq!(anim.progress(), Some(0.0));
    }

    #[test]
    fn transition_current_value() {
        let mut trans = TransitionInstance::new(
            "opacity".into(),
            CssValue::Number(0.0),
            CssValue::Number(1.0),
            1.0,
            0.0,
            TimingFunction::Linear,
        );
        trans.elapsed = 0.5;
        let v = trans.current_value().unwrap();
        assert_eq!(v, CssValue::Number(0.5));
    }

    #[test]
    fn transition_in_delay() {
        let mut trans = TransitionInstance::new(
            "opacity".into(),
            CssValue::Number(0.0),
            CssValue::Number(1.0),
            1.0,
            0.5,
            TimingFunction::Linear,
        );
        trans.elapsed = 0.25;
        // In delay: returns from value
        assert_eq!(trans.current_value(), Some(CssValue::Number(0.0)));
    }

    #[test]
    fn transition_finished() {
        let mut trans = TransitionInstance::new(
            "width".into(),
            CssValue::Length(10.0, LengthUnit::Px),
            CssValue::Length(20.0, LengthUnit::Px),
            1.0,
            0.0,
            TimingFunction::Linear,
        );
        trans.elapsed = 2.0;
        assert_eq!(
            trans.current_value(),
            Some(CssValue::Length(20.0, LengthUnit::Px))
        );
    }

    // F18: fill-mode forwards with non-integer iteration count (2.5 iterations).
    //
    // CSS Animations §3.9: when the animation ends with a non-integer iteration
    // count, the final state should reflect the progress of the fractional part
    // of the last iteration rather than clamping to the end (1.0).
    // With 2.5 iterations of 1.0s duration, total active time = 2.5s.
    // The fractional part: (2.5 % 1.0) / 1.0 = 0.5, so progress = 0.5.
    #[test]
    fn fill_mode_forwards_non_integer_iteration() {
        let mut anim = make_anim(
            1.0,
            0.0,
            IterationCount::Number(2.5),
            AnimationDirection::Normal,
            AnimationFillMode::Forwards,
        );
        // Set elapsed to exactly the total duration (2.5 iterations × 1.0s = 2.5s).
        // active_time = 2.5 - 0.0 = 2.5 >= total_duration = 2.5, so we enter
        // the "finished with forwards fill" branch.
        // n_is_whole(2.5) = false, so raw = (2.5 % 1.0) / 1.0 = 0.5.
        anim.elapsed = 2.5;
        let p = anim
            .progress()
            .expect("should have progress with fill:forwards");
        // Progress should reflect the fractional position (0.5), not 1.0.
        assert!(
            (p - 0.5).abs() < 0.01,
            "expected ~0.5 for 2.5 non-integer iterations with forwards fill, got {p}"
        );
    }

    // F19: AlternateReverse direction test.
    //
    // alternate-reverse starts in the reverse direction and alternates:
    //   iteration 0 → reversed  (progress = 1.0 - raw)
    //   iteration 1 → normal    (progress = raw)
    //   iteration 2 → reversed  (progress = 1.0 - raw)
    #[test]
    fn animation_alternate_reverse() {
        let mut anim = make_anim(
            1.0,
            0.0,
            IterationCount::Number(3.0),
            AnimationDirection::AlternateReverse,
            AnimationFillMode::None,
        );

        // Iteration 0 at raw=0.25 → reversed → 1.0 - 0.25 = 0.75
        anim.elapsed = 0.25;
        let p0 = anim.progress().unwrap();
        assert!(
            (p0 - 0.75).abs() < 0.01,
            "iteration 0 alternate-reverse: expected 0.75, got {p0}"
        );

        // Iteration 1 at raw=0.25 → normal → 0.25
        anim.elapsed = 1.25;
        let p1 = anim.progress().unwrap();
        assert!(
            (p1 - 0.25).abs() < 0.01,
            "iteration 1 alternate-reverse: expected 0.25, got {p1}"
        );

        // Iteration 2 at raw=0.25 → reversed → 0.75
        anim.elapsed = 2.25;
        let p2 = anim.progress().unwrap();
        assert!(
            (p2 - 0.75).abs() < 0.01,
            "iteration 2 alternate-reverse: expected 0.75, got {p2}"
        );
    }

    // F20: Negative delay test — animation should start partway through.
    //
    // A negative delay means the animation conceptually started |delay| seconds
    // ago, so elapsed=0 should already show progress > 0.
    #[test]
    fn negative_delay_starts_partway_through() {
        let mut anim = make_anim(
            2.0,
            -0.5,
            IterationCount::Number(1.0),
            AnimationDirection::Normal,
            AnimationFillMode::None,
        );
        // elapsed=0, but delay=-0.5, so active_time = 0 - (-0.5) = 0.5 seconds
        // out of 2.0s duration → progress = 0.5 / 2.0 = 0.25
        anim.elapsed = 0.0;
        let p = anim
            .progress()
            .expect("should have active progress with negative delay");
        assert!(
            (p - 0.25).abs() < 0.01,
            "negative delay: expected ~0.25 at elapsed=0, got {p}"
        );
    }

    // F21: Mismatched type interpolation — interpolating between a length and a
    // color should use discrete fallback and return the "from" value before 50%.
    #[test]
    fn transition_mismatched_types_returns_from() {
        let mut trans = TransitionInstance::new(
            "x".into(),
            CssValue::Length(10.0, LengthUnit::Px),
            CssValue::Color(elidex_plugin::CssColor::RED),
            1.0,
            0.0,
            TimingFunction::Linear,
        );
        // At 30% (before 50%), should return the "from" value
        trans.elapsed = 0.3;
        assert_eq!(
            trans.current_value(),
            Some(CssValue::Length(10.0, LengthUnit::Px)),
            "mismatched types at t=0.3 should return from value"
        );
        // At 70% (after 50%), should return the "to" value
        trans.elapsed = 0.7;
        assert_eq!(
            trans.current_value(),
            Some(CssValue::Color(elidex_plugin::CssColor::RED)),
            "mismatched types at t=0.7 should return to value"
        );
    }
}
