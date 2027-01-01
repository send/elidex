//! `AnimStyle` ECS component for animation/transition computed values.

use crate::timing::TimingFunction;

/// Computed animation/transition style attached as an ECS component.
///
/// This component is only inserted on elements that have explicit
/// `transition-*` or `animation-*` properties set.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimStyle {
    // --- Transition properties ---
    /// `transition-property` — list of animatable property names.
    pub transition_property: Vec<TransitionProperty>,
    /// `transition-duration` — list of durations in seconds.
    pub transition_duration: Vec<f32>,
    /// `transition-timing-function` — list of timing functions.
    pub transition_timing_function: Vec<TimingFunction>,
    /// `transition-delay` — list of delays in seconds.
    pub transition_delay: Vec<f32>,

    // --- Animation properties ---
    /// `animation-name` — list of `@keyframes` names. `None` is the keyword, not a quoted name.
    pub animation_name: Vec<Option<String>>,
    /// `animation-duration` — list of durations in seconds.
    pub animation_duration: Vec<f32>,
    /// `animation-timing-function` — list of timing functions.
    pub animation_timing_function: Vec<TimingFunction>,
    /// `animation-delay` — list of delays in seconds.
    pub animation_delay: Vec<f32>,
    /// `animation-iteration-count` — list of iteration counts.
    pub animation_iteration_count: Vec<IterationCount>,
    /// `animation-direction` — list of directions.
    pub animation_direction: Vec<AnimationDirection>,
    /// `animation-fill-mode` — list of fill modes.
    pub animation_fill_mode: Vec<AnimationFillMode>,
    /// `animation-play-state` — list of play states.
    pub animation_play_state: Vec<PlayState>,
}

impl Default for AnimStyle {
    fn default() -> Self {
        // CSS Transitions 1 §2.1. Omitting the property still matches
        // every longhand, including one with an existing endpoint.
        Self {
            transition_property: vec![TransitionProperty::All],
            transition_duration: Vec::new(),
            transition_timing_function: Vec::new(),
            transition_delay: Vec::new(),
            animation_name: Vec::new(),
            animation_duration: Vec::new(),
            animation_timing_function: Vec::new(),
            animation_delay: Vec::new(),
            animation_iteration_count: Vec::new(),
            animation_direction: Vec::new(),
            animation_fill_mode: Vec::new(),
            animation_play_state: Vec::new(),
        }
    }
}

impl AnimStyle {
    /// Resolve the longhands for one entry in animation-name, cycling shorter lists.
    ///
    /// Returns `None` for absent or inactive slots.
    #[must_use]
    pub fn animation_spec(&self, position: usize) -> Option<crate::SingleAnimationSpec> {
        fn value_at<T: Clone>(list: &[T], position: usize, initial: T) -> T {
            list.get(position % list.len().max(1))
                .cloned()
                .unwrap_or(initial)
        }
        Some(crate::SingleAnimationSpec {
            name: self.animation_name.get(position)?.clone()?,
            duration: crate::time::duration(value_at(&self.animation_duration, position, 0.0)),
            timing_function: value_at(
                &self.animation_timing_function,
                position,
                TimingFunction::EASE,
            ),
            delay: crate::time::delay(value_at(&self.animation_delay, position, 0.0)),
            iteration_count: value_at(
                &self.animation_iteration_count,
                position,
                IterationCount::default(),
            ),
            direction: value_at(
                &self.animation_direction,
                position,
                AnimationDirection::default(),
            ),
            fill_mode: value_at(
                &self.animation_fill_mode,
                position,
                AnimationFillMode::default(),
            ),
            play_state: value_at(&self.animation_play_state, position, PlayState::default()),
        })
    }
}

/// Which properties to transition.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum TransitionProperty {
    /// `none` — no property transitions.
    None,
    /// `all` — all animatable properties.
    All,
    /// A specific property name.
    Property(String),
}

use std::fmt;

/// `animation-iteration-count` value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IterationCount {
    /// A finite number of iterations.
    Number(f32),
    /// `infinite`.
    Infinite,
}

impl Default for IterationCount {
    fn default() -> Self {
        Self::Number(1.0)
    }
}

impl fmt::Display for IterationCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Infinite => f.write_str("infinite"),
        }
    }
}

elidex_plugin::keyword_enum! {
    /// `animation-direction` value.
    AnimationDirection {
        Normal => "normal",
        Reverse => "reverse",
        Alternate => "alternate",
        AlternateReverse => "alternate-reverse",
    }
}

elidex_plugin::keyword_enum! {
    /// `animation-fill-mode` value.
    AnimationFillMode {
        None => "none",
        Forwards => "forwards",
        Backwards => "backwards",
        Both => "both",
    }
}

elidex_plugin::keyword_enum! {
    /// `animation-play-state` value.
    PlayState {
        Running => "running",
        Paused => "paused",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anim_style_default() {
        let style = AnimStyle::default();
        assert_eq!(style.transition_property, [TransitionProperty::All]);
        assert!(style.animation_name.is_empty());
    }

    #[test]
    fn iteration_count_default() {
        assert_eq!(IterationCount::default(), IterationCount::Number(1.0));
    }

    #[test]
    fn animation_direction_default() {
        assert_eq!(AnimationDirection::default(), AnimationDirection::Normal);
    }

    #[test]
    fn fill_mode_default() {
        assert_eq!(AnimationFillMode::default(), AnimationFillMode::None);
    }

    #[test]
    fn play_state_default() {
        assert_eq!(PlayState::default(), PlayState::Running);
    }

    #[test]
    fn transition_property_variants() {
        let none = TransitionProperty::None;
        let all = TransitionProperty::All;
        let prop = TransitionProperty::Property("opacity".into());
        assert_ne!(none, all);
        assert_ne!(all, prop);
    }
}
