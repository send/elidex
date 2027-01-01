//! Resolution of animation/transition property values into `AnimStyle`.

use crate::style::{
    AnimStyle, AnimationDirection, AnimationFillMode, IterationCount, PlayState, TransitionProperty,
};
use crate::timing::TimingFunction;
use elidex_plugin::CssValue;

use crate::MAX_LIST_ITEMS;

/// Resolve a parsed transition-property string into `TransitionProperty` values.
#[must_use]
pub fn resolve_transition_property(value: &CssValue) -> Vec<TransitionProperty> {
    let s = match value {
        CssValue::String(s) | CssValue::RawTokens(s) => s.as_str(),
        CssValue::Keyword(k) => k.as_str(),
        _ => return AnimStyle::default().transition_property,
    };
    elidex_css::map_comma_list(s, MAX_LIST_ITEMS, |part| {
        let name = decode_identifier(part);
        match name.as_str() {
            "none" => TransitionProperty::None,
            "all" => TransitionProperty::All,
            _ => TransitionProperty::Property(name),
        }
    })
}

/// Resolve a parsed time list (single Time or List of Time) into seconds.
#[must_use]
pub fn resolve_time_list(value: &CssValue) -> Vec<f32> {
    resolve_times(value, crate::time::delay)
}

fn resolve_times(value: &CssValue, convert: fn(f32) -> f32) -> Vec<f32> {
    match value {
        CssValue::Time(t) => vec![convert(*t)],
        CssValue::Number(n) => vec![convert(*n)],
        CssValue::List(items) => items
            .iter()
            .take(MAX_LIST_ITEMS)
            .map(|v| match v {
                CssValue::Time(t) => convert(*t),
                CssValue::Number(n) => convert(*n),
                _ => 0.0,
            })
            .collect(),
        _ => vec![0.0],
    }
}

/// Resolve a timing function list string into `TimingFunction` values.
#[must_use]
pub fn resolve_timing_function_list(value: &CssValue) -> Vec<TimingFunction> {
    let s = match value {
        CssValue::String(s) | CssValue::RawTokens(s) => s.as_str(),
        _ => return vec![TimingFunction::default()],
    };
    // Each entry could be a keyword or a function — re-parse
    elidex_css::map_comma_list(s, MAX_LIST_ITEMS, |part| {
        let mut pi = cssparser::ParserInput::new(part.trim());
        let mut parser = cssparser::Parser::new(&mut pi);
        crate::parse::parse_timing_function(&mut parser).unwrap_or_default()
    })
}

/// Resolve a comma-separated string into animation name list.
#[must_use]
pub fn resolve_animation_names(value: &CssValue) -> Vec<Option<String>> {
    let s = match value {
        CssValue::String(s) | CssValue::RawTokens(s) => s.as_str(),
        CssValue::Keyword(k) => k.as_str(),
        _ => return Vec::new(),
    };
    elidex_css::map_comma_list(s, MAX_LIST_ITEMS, |part| {
        let mut input = cssparser::ParserInput::new(part);
        let mut parser = cssparser::Parser::new(&mut input);
        match crate::parse::animation_name(&mut parser) {
            Ok(name) if parser.is_exhausted() => name,
            _ => Some(part.trim().to_owned()),
        }
    })
}

fn decode_identifier(part: &str) -> String {
    let mut input = cssparser::ParserInput::new(part);
    let mut parser = cssparser::Parser::new(&mut input);
    if let Ok(name) = parser.expect_ident_cloned() {
        if parser.is_exhausted() {
            return name.to_string();
        }
    }
    part.trim().to_owned()
}

/// Resolve a comma-separated string into iteration count list.
#[must_use]
pub fn resolve_iteration_counts(value: &CssValue) -> Vec<IterationCount> {
    let s = match value {
        CssValue::String(s) | CssValue::RawTokens(s) => s.as_str(),
        _ => return vec![IterationCount::default()],
    };
    elidex_css::map_comma_list(s, MAX_LIST_ITEMS, |part| {
        let part = part.trim();
        if part.eq_ignore_ascii_case("infinite") {
            IterationCount::Infinite
        } else {
            part.parse::<f32>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0)
                .map(IterationCount::Number)
                .unwrap_or_default()
        }
    })
}

/// Resolve a comma-separated string into animation direction list.
#[must_use]
pub fn resolve_animation_directions(value: &CssValue) -> Vec<AnimationDirection> {
    resolve_keyword_list(value, |kw| match kw {
        "reverse" => AnimationDirection::Reverse,
        "alternate" => AnimationDirection::Alternate,
        "alternate-reverse" => AnimationDirection::AlternateReverse,
        // "normal" and unknown keywords default to Normal
        _ => AnimationDirection::Normal,
    })
}

/// Resolve a comma-separated string into animation fill mode list.
#[must_use]
pub fn resolve_fill_modes(value: &CssValue) -> Vec<AnimationFillMode> {
    resolve_keyword_list(value, |kw| match kw {
        "forwards" => AnimationFillMode::Forwards,
        "backwards" => AnimationFillMode::Backwards,
        "both" => AnimationFillMode::Both,
        // "none" and unknown keywords default to None
        _ => AnimationFillMode::None,
    })
}

/// Resolve a comma-separated string into play state list.
#[must_use]
pub fn resolve_play_states(value: &CssValue) -> Vec<PlayState> {
    resolve_keyword_list(value, |kw| match kw {
        "paused" => PlayState::Paused,
        // "running" and unknown keywords default to Running
        _ => PlayState::Running,
    })
}

fn resolve_keyword_list<T: Default>(value: &CssValue, f: impl Fn(&str) -> T) -> Vec<T> {
    let s = match value {
        CssValue::String(s) | CssValue::RawTokens(s) => s.as_str(),
        CssValue::Keyword(k) => k.as_str(),
        _ => return vec![T::default()],
    };
    elidex_css::map_comma_list(s, MAX_LIST_ITEMS, |part| f(part.trim()))
}

/// Animation/transition longhand property names handled by this module.
///
/// Shared with `elidex-style` walk.rs to avoid duplicating the list.
pub const ANIM_LONGHAND_NAMES: &[&str] = crate::LONGHAND_NAMES;

/// Build an `AnimStyle` from resolved property values.
///
/// Called by the handler's `resolve()` to populate the ECS component.
pub fn resolve_anim_property(name: &str, value: &CssValue, style: &mut AnimStyle) {
    match name {
        "transition-property" => style.transition_property = resolve_transition_property(value),
        "transition-duration" => {
            style.transition_duration = resolve_times(value, crate::time::duration);
        }
        "transition-timing-function" => {
            style.transition_timing_function = resolve_timing_function_list(value);
        }
        "transition-delay" => style.transition_delay = resolve_time_list(value),
        "animation-name" => style.animation_name = resolve_animation_names(value),
        "animation-duration" => {
            style.animation_duration = resolve_times(value, crate::time::duration);
        }
        "animation-timing-function" => {
            style.animation_timing_function = resolve_timing_function_list(value);
        }
        "animation-delay" => style.animation_delay = resolve_time_list(value),
        "animation-iteration-count" => {
            style.animation_iteration_count = resolve_iteration_counts(value);
        }
        "animation-direction" => {
            style.animation_direction = resolve_animation_directions(value);
        }
        "animation-fill-mode" => style.animation_fill_mode = resolve_fill_modes(value),
        "animation-play-state" => style.animation_play_state = resolve_play_states(value),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_transition_property_all() {
        let props = resolve_transition_property(&CssValue::String("all".into()));
        assert_eq!(props, vec![TransitionProperty::All]);
    }

    #[test]
    fn resolve_transition_property_multiple() {
        let props = resolve_transition_property(&CssValue::String("opacity, width, color".into()));
        assert_eq!(props.len(), 3);
        assert_eq!(props[0], TransitionProperty::Property("opacity".into()));
        assert_eq!(props[1], TransitionProperty::Property("width".into()));
        assert_eq!(props[2], TransitionProperty::Property("color".into()));
    }

    #[test]
    fn nonfinite_and_adjacent_times_are_bounded_before_sampling() {
        use crate::time::{MAX_TIME, MIN_DURATION};
        for (v, duration, delay) in [
            (f32::INFINITY, MAX_TIME, MAX_TIME),
            (f32::NEG_INFINITY, 0.0, -MAX_TIME),
            (f32::NAN, 0.0, 0.0),
            (
                MIN_DURATION.next_down(),
                MIN_DURATION,
                MIN_DURATION.next_down(),
            ),
            (MAX_TIME.next_up(), MAX_TIME, MAX_TIME),
            (-MAX_TIME, 0.0, -MAX_TIME),
            ((-MAX_TIME).next_down(), 0.0, -MAX_TIME),
            ((-MAX_TIME).next_up(), 0.0, (-MAX_TIME).next_up()),
        ] {
            let mut style = AnimStyle::default();
            for property in [
                "animation-duration",
                "transition-duration",
                "animation-delay",
                "transition-delay",
            ] {
                resolve_anim_property(property, &CssValue::Time(v), &mut style);
            }
            assert_eq!(style.transition_duration, [duration]);
            assert_eq!(style.animation_duration, [duration]);
            assert_eq!(style.transition_delay, [delay]);
            assert_eq!(style.animation_delay, [delay]);
        }
    }

    #[test]
    fn resolve_time_list_single() {
        let times = resolve_time_list(&CssValue::Time(0.3));
        assert_eq!(times, vec![0.3]);
    }

    #[test]
    fn resolve_time_list_multiple() {
        let times = resolve_time_list(&CssValue::List(vec![
            CssValue::Time(0.3),
            CssValue::Time(0.5),
        ]));
        assert_eq!(times, vec![0.3, 0.5]);
    }

    #[test]
    fn timing_list_recovers_each_outer_item() {
        use crate::timing::StepPosition::{JumpEnd, JumpStart};
        use TimingFunction::{Linear, Steps};
        for (css, expected) in [
            (
                "\u{000b}linear junk,step-end",
                vec![Linear, Steps(1, JumpEnd)],
            ),
            ("\u{00a0}linear,step-end", vec![Linear, Steps(1, JumpEnd)]),
            (" linear,step-end", vec![Linear, Steps(1, JumpEnd)]),
            (
                "linear junk, steps(2,start)",
                vec![Linear, Steps(2, JumpStart)],
            ),
            (
                "linear, unknown(a,b), step-end",
                vec![Linear, TimingFunction::EASE, Steps(1, JumpEnd)],
            ),
            (
                "linear(0,1), step-end",
                vec![TimingFunction::EASE, Steps(1, JumpEnd)],
            ),
            ("", vec![TimingFunction::EASE]),
            ("linear,", vec![Linear, TimingFunction::EASE]),
            (" steps(3) /*,*/, linear", vec![Steps(3, JumpEnd), Linear]),
        ] {
            for value in [
                CssValue::RawTokens(css.into()),
                CssValue::String(css.into()),
            ] {
                assert_eq!(resolve_timing_function_list(&value), expected, "{css}");
            }
        }
        assert_eq!(
            resolve_timing_function_list(&CssValue::Number(1.0)),
            [TimingFunction::EASE]
        );
    }

    #[test]
    fn timing_list_cap_counts_outer_items() {
        let mut css = "linear,".repeat(MAX_LIST_ITEMS - 1);
        css.push_str("steps(2,start)");
        for suffix in ["", ",ease"] {
            let items =
                resolve_timing_function_list(&CssValue::RawTokens(format!("{css}{suffix}")));
            assert_eq!(items.len(), MAX_LIST_ITEMS);
            assert_eq!(
                items.last(),
                Some(&TimingFunction::Steps(
                    2,
                    crate::timing::StepPosition::JumpStart
                ))
            );
        }
    }

    #[test]
    fn scalar_lists_preserve_one_position_for_nested_commas() {
        let raw = |s: &str| CssValue::RawTokens(s.to_owned());
        assert_eq!(
            resolve_animation_names(&raw("a, f(1,2), b")),
            ["a", "f(1,2)", "b"].map(|s| Some(s.to_owned()))
        );
        assert_eq!(
            resolve_transition_property(&raw("f(1,2), opacity")).len(),
            2
        );
        assert_eq!(
            resolve_iteration_counts(&raw("f(1,2), infinite")),
            [IterationCount::default(), IterationCount::Infinite]
        );
        assert_eq!(
            resolve_animation_directions(&raw("f(1,2), reverse")),
            [AnimationDirection::Normal, AnimationDirection::Reverse]
        );
        assert_eq!(
            resolve_fill_modes(&raw("f(1,2), both")),
            [AnimationFillMode::None, AnimationFillMode::Both]
        );
        assert_eq!(
            resolve_play_states(&raw("f(1,2), paused")),
            [PlayState::Running, PlayState::Paused]
        );
    }

    #[test]
    fn resolve_timing_function_list_ease() {
        let fns = resolve_timing_function_list(&CssValue::String("ease".into()));
        assert_eq!(fns, vec![TimingFunction::EASE]);
    }

    #[test]
    fn resolve_animation_names_multiple() {
        let names = resolve_animation_names(&CssValue::String("fadeIn, slideUp".into()));
        assert_eq!(names, ["fadeIn", "slideUp"].map(|s| Some(s.to_owned())));
    }

    #[test]
    fn resolve_iteration_counts_mixed() {
        let counts = resolve_iteration_counts(&CssValue::String("3, infinite, 1.5".into()));
        assert_eq!(counts.len(), 3);
        assert_eq!(counts[0], IterationCount::Number(3.0));
        assert_eq!(counts[1], IterationCount::Infinite);
        assert_eq!(counts[2], IterationCount::Number(1.5));
    }

    #[test]
    fn resolve_directions() {
        let dirs = resolve_animation_directions(&CssValue::String("normal, reverse".into()));
        assert_eq!(
            dirs,
            vec![AnimationDirection::Normal, AnimationDirection::Reverse]
        );
    }

    #[test]
    fn resolve_fill_modes_both() {
        let modes = resolve_fill_modes(&CssValue::String("both".into()));
        assert_eq!(modes, vec![AnimationFillMode::Both]);
    }

    #[test]
    fn resolve_play_states_paused() {
        let states = resolve_play_states(&CssValue::String("paused".into()));
        assert_eq!(states, vec![PlayState::Paused]);
    }

    #[test]
    fn resolve_anim_property_transition_duration() {
        let mut style = AnimStyle::default();
        resolve_anim_property("transition-duration", &CssValue::Time(0.5), &mut style);
        assert_eq!(style.transition_duration, vec![0.5]);
    }

    #[test]
    fn resolve_anim_property_animation_name() {
        let mut style = AnimStyle::default();
        resolve_anim_property(
            "animation-name",
            &CssValue::String("fadeIn".into()),
            &mut style,
        );
        assert_eq!(style.animation_name, [Some("fadeIn".into())]);
    }
}
