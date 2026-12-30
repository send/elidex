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

/// The keyframe value to publish at the instance's current local time.
#[derive(Clone, Copy, Debug)]
pub enum KeyframeSample {
    /// A forward first iteration starts at the initial keyframe.
    FillFrom,
    /// A reversed first iteration starts at the final keyframe.
    FillTo,
    /// Apply interval easing to this directed progress.
    Progress(f64),
}

impl From<f64> for KeyframeSample {
    fn from(progress: f64) -> Self {
        Self::Progress(progress)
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AnimationPhase {
    Before,
    Active(IterationIndex),
    After,
}

mod iteration;
use iteration::IterationIndex;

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
            spec: crate::SingleAnimationSpec {
                duration: crate::time::duration(spec.duration),
                delay: crate::time::delay(spec.delay),
                ..spec.clone()
            },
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

    /// Where the effect is, in a word, for measurement.
    #[must_use]
    pub fn state_name(&self) -> &'static str {
        if self.play_state() == PlayState::Paused {
            "paused"
        } else if self.is_finished() {
            match self.fill_mode() {
                AnimationFillMode::Forwards | AnimationFillMode::Both => "held-at-end",
                _ => "ended",
            }
        } else if self.start_time.is_none() || self.elapsed < f64::from(self.delay()) {
            "before-start"
        } else {
            "running"
        }
    }

    pub(crate) fn active_duration(&self) -> f64 {
        match self.iteration_count() {
            _ if self.duration() == 0.0 => 0.0,
            IterationCount::Number(n) => f64::from(n) * f64::from(self.duration()),
            IterationCount::Infinite => f64::INFINITY,
        }
    }

    pub(crate) fn current_iteration(&self, active_time: f64) -> IterationIndex {
        IterationIndex::at(self, active_time)
    }

    pub(crate) fn reached_active_end(&self, active_time: f64, duration: f64) -> bool {
        crate::time::reached_end(self.elapsed, self.delay(), active_time, duration)
    }

    /// Compute the current iteration progress (0.0..=1.0), accounting for
    /// direction and iteration count.
    ///
    /// Returns `None` if the animation is in the delay phase or finished
    /// without a fill mode that applies.
    #[must_use]
    pub fn progress(&self) -> Option<f64> {
        self.keyframe_sample().map(|sample| match sample {
            KeyframeSample::FillFrom => 0.0,
            KeyframeSample::FillTo => 1.0,
            KeyframeSample::Progress(p) => p,
        })
    }

    /// Select the first iteration's starting keyframe for backwards or zero-count
    /// forwards fill. Other samples use directed progress.
    #[must_use]
    pub fn keyframe_sample(&self) -> Option<KeyframeSample> {
        self.start_time?;
        let active_time = self.elapsed - f64::from(self.spec.delay);
        let after = self.reached_active_end(active_time, self.active_duration());
        // CSS Animations 1 §4.2 and Web Animations 1 §4.7.2: a zero-duration
        // effect goes directly from before to after, including for infinite count.
        if active_time < 0.0 {
            if !matches!(
                self.fill_mode(),
                AnimationFillMode::Backwards | AnimationFillMode::Both
            ) {
                return None;
            }
            return Some(self.starting_keyframe());
        }
        let (simple, odd_iteration) = if after {
            if !matches!(
                self.fill_mode(),
                AnimationFillMode::Forwards | AnimationFillMode::Both
            ) {
                return None;
            }
            // Web Animations 1 §§4.7.4–5: iteration-start is zero. At a whole
            // nonzero count the final sample belongs to the preceding iteration.
            match self.iteration_count() {
                // CSS Animations 1 §4.8: zero iterations fill with the same
                // starting keyframe as backwards fill, including its direction.
                IterationCount::Number(0.0) => return Some(self.starting_keyframe()),
                IterationCount::Number(n) => {
                    let count = f64::from(n);
                    let fraction = count.fract();
                    let at_end = count > 0.0 && fraction == 0.0;
                    let odd = (count.floor() % 2.0 != 0.0) ^ at_end;
                    (if at_end { 1.0 } else { fraction }, Some(odd))
                }
                IterationCount::Infinite => (1.0, None),
            }
        } else {
            return Some(KeyframeSample::Progress(self.active_progress()));
        };

        // §4.7.6: an infinite current iteration selects forwards for both
        // alternating directions.
        let directed = if self.reversed(odd_iteration) {
            1.0 - simple
        } else {
            simple
        };
        Some(KeyframeSample::Progress(directed))
    }

    fn starting_keyframe(&self) -> KeyframeSample {
        if self.reversed(Some(false)) {
            KeyframeSample::FillTo
        } else {
            KeyframeSample::FillFrom
        }
    }

    fn reversed(&self, odd_iteration: Option<bool>) -> bool {
        match self.direction() {
            AnimationDirection::Normal => false,
            AnimationDirection::Reverse => true,
            AnimationDirection::Alternate => odd_iteration == Some(true),
            AnimationDirection::AlternateReverse => odd_iteration == Some(false),
        }
    }

    fn active_progress(&self) -> f64 {
        let duration = f64::from(self.duration());
        let half = duration / 2.0;
        // Reduce each clock separately. Forming local time minus delay first
        // can discard entire frames before the modular reduction.
        let centered = |time: f64| {
            let pair = time % (2.0 * duration);
            let odd = pair.abs() >= duration;
            let offset = if odd {
                pair - duration.copysign(pair)
            } else {
                pair
            };
            // Use [-half, half) so two offsets differ by less than a duration.
            if offset >= half {
                (offset - duration, !odd)
            } else if offset < -half {
                (offset + duration, !odd)
            } else {
                (offset, odd)
            }
        };
        let (local, local_odd) = centered(self.elapsed);
        let (delay, delay_odd) = centered(f64::from(self.delay()));
        let borrow = local < delay;
        let odd = local_odd ^ delay_odd ^ borrow;
        let distance = if borrow ^ self.reversed(Some(odd)) {
            // Distance across the interval boundary. Computing duration minus
            // an already rounded distance could erase a short residual.
            (half - local.max(delay)) + (half + local.min(delay))
        } else {
            (local - delay).abs()
        };
        distance / duration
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
            duration: crate::time::duration(duration),
            timing_function,
            delay: crate::time::delay(delay),
            elapsed: 0.0,
            finished: false,
            end_event_dispatched: false,
            run_event_dispatched: false,
            start_event_dispatched: false,
        }
    }

    /// Where the effect is, in a word, for measurement.
    #[must_use]
    pub fn state_name(&self) -> &'static str {
        if self.finished {
            "ended"
        } else if self.elapsed < f64::from(self.delay) {
            "before-start"
        } else {
            "running"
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
    pub fn current_value(&self) -> Option<elidex_plugin::CssValue> {
        let active_time = self.elapsed - f64::from(self.delay);
        if active_time < 0.0 {
            return Some(self.from.clone());
        }
        let dur = f64::from(self.duration);
        if crate::time::reached_end(self.elapsed, self.delay, active_time, dur) {
            return Some(self.to.clone());
        }
        let eased = self
            .timing_function
            .sample_active_transition(active_time / dur);
        crate::interpolate::interpolate(&self.from, &self.to, eased, &self.property)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{AnimationDirection, AnimationFillMode, IterationCount, PlayState};
    use elidex_plugin::{CssValue, LengthUnit};

    #[test]
    fn zero_iterations_fill_from_the_first_iterations_starting_keyframe() {
        use crate::engine::AnimationEngine;
        use crate::timing::StepPosition;
        let mut engine = AnimationEngine::new();
        engine.register_keyframes(crate::parse::parse_keyframes(
            "test",
            "from {opacity:0} to {opacity:1}",
        ));
        for (direction, expected) in [
            (AnimationDirection::Normal, 0.0),
            (AnimationDirection::Alternate, 0.0),
            (AnimationDirection::Reverse, 1.0),
            (AnimationDirection::AlternateReverse, 1.0),
        ] {
            for fill in [AnimationFillMode::Forwards, AnimationFillMode::Both] {
                let mut anim = make_anim(1.0, 1.0, IterationCount::Number(0.0), direction, fill);
                anim.spec.timing_function = TimingFunction::Steps(2, StepPosition::JumpStart);
                for time in [1.0, 1.5] {
                    anim.elapsed = time;
                    let values = engine.keyframe_values(
                        "test",
                        anim.keyframe_sample().unwrap(),
                        Some(anim.timing_function()),
                        None,
                    );
                    assert_eq!(
                        values,
                        vec![("opacity".into(), CssValue::Number(expected))],
                        "{direction:?}, {fill:?}, {time}"
                    );
                }
            }
        }
    }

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
    fn zero_duration_direction_and_fill_matrix() {
        use AnimationDirection::{Alternate, AlternateReverse, Normal, Reverse};
        use AnimationFillMode::{Backwards, Both, Forwards, None as NoFill};
        use IterationCount::{Infinite, Number};

        // Entries are the unmasked after-phase progress in each direction.
        let directions = [Normal, Reverse, Alternate, AlternateReverse];
        let before = [0.0, 1.0, 0.0, 1.0];
        for (count, after) in [
            (Number(0.0), [0.0, 1.0, 0.0, 1.0]),
            (Number(1.0), [1.0, 0.0, 1.0, 0.0]),
            (Number(2.0), [1.0, 0.0, 0.0, 1.0]),
            (Number(1.25), [0.25, 0.75, 0.75, 0.25]),
            (Number(2.25), [0.25, 0.75, 0.25, 0.75]),
            (Number(2.0_f32.powi(55)), [1.0, 0.0, 0.0, 1.0]),
            (Infinite, [1.0, 0.0, 1.0, 1.0]),
        ] {
            for (i, direction) in directions.iter().copied().enumerate() {
                for (fill, during_delay, at_end) in [
                    (NoFill, None, None),
                    (Backwards, Some(before[i]), None),
                    (Forwards, None, Some(after[i])),
                    (Both, Some(before[i]), Some(after[i])),
                ] {
                    let mut anim = make_anim(0.0, 1.0, count, direction, fill);
                    for (time, expected) in [(0.0, during_delay), (1.0, at_end), (2.0, at_end)] {
                        anim.elapsed = time;
                        assert_eq!(
                            anim.progress(),
                            expected,
                            "{count:?} {direction:?} {fill:?} at {time}"
                        );
                    }
                    for delay in [0.0, -1.0] {
                        let anim = make_anim(0.0, delay, count, direction, fill);
                        assert_eq!(
                            anim.progress(),
                            at_end,
                            "{count:?} {direction:?} {fill:?} delay {delay}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn large_negative_delay_preserves_active_iteration_fraction() {
        for (direction, expected) in [
            (AnimationDirection::Normal, 2.0 / 3.0),
            (AnimationDirection::Reverse, 1.0 / 3.0),
            (AnimationDirection::Alternate, 2.0 / 3.0),
            (AnimationDirection::AlternateReverse, 1.0 / 3.0),
        ] {
            let anim = make_anim(
                3.0,
                -2.0_f32.powi(55),
                IterationCount::Infinite,
                direction,
                AnimationFillMode::None,
            );
            // The bounded delay magnitude (2^31) is two modulo six.
            assert_eq!(anim.progress(), Some(expected), "{direction:?}");
        }
    }

    #[test]
    fn delay_still_applies_in_the_last_iteration_at_large_local_time() {
        let mut anim = make_anim(
            1.0,
            0.5,
            IterationCount::Number(2.0_f32.powi(55)),
            AnimationDirection::Normal,
            AnimationFillMode::Forwards,
        );
        anim.elapsed = 2.0_f64.powi(55);
        assert_eq!(anim.progress(), Some(0.5));
    }

    #[test]
    fn iteration_progress_at_numeric_boundaries() {
        use AnimationDirection::{Alternate, AlternateReverse, Normal, Reverse};
        use IterationCount::{Infinite, Number};

        // All samples use local time zero and both fill. The expected columns
        // are normal, reverse, alternate and alternate-reverse respectively.
        let mut mismatches = Vec::new();
        for (duration, delay, count, expected) in [
            (3.0, f32::MAX, Infinite, [0.0, 1.0, 0.0, 1.0]),
            (3.0, 0.0, Infinite, [0.0, 1.0, 0.0, 1.0]),
            (3.0, -3.0, Infinite, [0.0, 1.0, 1.0, 0.0]),
            (
                3.0,
                -4.0,
                Infinite,
                [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0 / 3.0],
            ),
            // 2^30 is four modulo six: one second into an odd iteration.
            (
                3.0,
                -2.0_f32.powi(30),
                Infinite,
                [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0 / 3.0],
            ),
            (
                3.0,
                -f32::MAX,
                Infinite,
                [2.0 / 3.0, 1.0 / 3.0, 2.0 / 3.0, 1.0 / 3.0],
            ),
            (f32::from_bits(1), -f32::MAX, Infinite, [0.0, 1.0, 0.0, 1.0]),
            (f32::MAX, -f32::MAX, Infinite, [0.0, 1.0, 1.0, 0.0]),
            (3.0, -f32::MAX, Number(2.25), [0.25, 0.75, 0.25, 0.75]),
            (0.0, -0.0, Infinite, [1.0, 0.0, 1.0, 1.0]),
            (0.0, 0.0, Number(0.0), [0.0, 1.0, 0.0, 1.0]),
        ] {
            for (direction, value) in [Normal, Reverse, Alternate, AlternateReverse]
                .into_iter()
                .zip(expected)
            {
                let anim = make_anim(duration, delay, count, direction, AnimationFillMode::Both);
                if anim.progress() != Some(value) {
                    mismatches.push((duration, delay, count, direction, anim.progress(), value));
                }
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:?}");
    }

    #[test]
    fn constructed_effects_normalize_timing_inputs() {
        let anim = make_anim(
            f32::INFINITY,
            f32::NEG_INFINITY,
            IterationCount::Infinite,
            AnimationDirection::Normal,
            AnimationFillMode::Both,
        );
        assert_eq!(
            (anim.duration(), anim.delay()),
            (crate::time::MAX_TIME, -crate::time::MAX_TIME)
        );
        assert!(anim.progress().unwrap().is_finite());
        let trans = TransitionInstance::new(
            "opacity".into(),
            CssValue::Number(0.0),
            CssValue::Number(1.0),
            f32::from_bits(1),
            f32::INFINITY,
            TimingFunction::Linear,
        );
        assert_eq!(
            (trans.duration, trans.delay),
            (crate::time::MIN_DURATION, crate::time::MAX_TIME)
        );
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
    fn dimension_transitions_publish_wide_scalars_and_mixed_samples() {
        use crate::apply::apply_animated_value;
        use elidex_plugin::{
            css_resolve::resolve_dimension, CalcExpr, ComputedStyle, Dimension, LengthUnit,
        };

        let mixed = resolve_dimension(
            &CssValue::Calc(Box::new(CalcExpr::Add(
                Box::new(CalcExpr::Percentage(10.)),
                Box::new(CalcExpr::Length(2., LengthUnit::Px)),
            ))),
            &elidex_plugin::ResolveContext::default(),
        );
        let px = Dimension::Length;
        for (from, to, time, expected) in [
            (mixed.clone(), px(30.), 0.25, (16.5, 24.)),
            (px(30.), mixed, 0.5, (21., 26.)),
        ] {
            let mut transition = TransitionInstance::new(
                "width".into(),
                from.to_css_value(),
                to.to_css_value(),
                1.,
                0.,
                TimingFunction::Linear,
            );
            transition.elapsed = time;
            let mut style = ComputedStyle::default();
            apply_animated_value(&mut style, "width", &transition.current_value().unwrap());
            let used = |basis| style.width.used_value(Some(basis)).unwrap();
            assert_eq!((used(100.), used(200.)), expected);
        }
        for (from, to, time, expected) in [
            (px(10.), px(30.), 0.25, px(15.)),
            (px(16_777_216.), px(16_777_218.), 0.5, px(16_777_217.)),
            (px(16_777_217.), px(16_777_219.), 0.25, px(16_777_217.5)),
        ] {
            let mut transition = TransitionInstance::new(
                "width".into(),
                from.to_css_value(),
                to.to_css_value(),
                1.,
                0.,
                TimingFunction::Linear,
            );
            transition.elapsed = time;
            let sample = transition.current_value().unwrap();
            let mut style = ComputedStyle::default();
            apply_animated_value(&mut style, "width", &sample);
            assert_eq!(style.width, expected);
            assert_eq!(style.width.to_css_value(), sample);
        }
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
