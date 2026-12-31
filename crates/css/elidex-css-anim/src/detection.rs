//! Transition detection — detects style changes that should trigger transitions.

use crate::interpolate::{is_animatable, transitionable_pair};
use crate::style::{AnimStyle, TransitionProperty};
use crate::timing::TimingFunction;
use elidex_plugin::{CssPropertyRegistry, CssValue};
use std::collections::HashMap;

/// Maximum number of transitions detected per style change.
const MAX_DETECTED_TRANSITIONS: usize = 1024;

/// A detected transition that should be started.
#[derive(Clone, Debug)]
pub struct DetectedTransition {
    /// The property name.
    pub property: String,
    /// The old computed value.
    pub from: CssValue,
    /// The new computed value.
    pub to: CssValue,
    /// Duration in seconds.
    pub duration: f32,
    /// Delay in seconds.
    pub delay: f32,
    /// Timing function.
    pub timing_function: TimingFunction,
}

/// CSS Transitions 1 §2.1. Resolve shorthand membership once without
/// changing the positions used to cycle the other transition lists.
pub struct TransitionList<'a> {
    style: &'a AnimStyle,
    all: Option<usize>,
    named: HashMap<String, usize>,
}

impl<'a> TransitionList<'a> {
    /// Use the same property grammar that admitted the declarations.
    #[must_use]
    pub fn new(style: &'a AnimStyle, registry: Option<&CssPropertyRegistry>) -> Self {
        let mut all = None;
        let mut named = HashMap::new();
        for (index, entry) in style.transition_property.iter().enumerate() {
            match entry {
                TransitionProperty::None => {}
                TransitionProperty::All => all = Some(index),
                TransitionProperty::Property(name) => {
                    if let Some(family) = elidex_css::shorthand_family(name, registry) {
                        for member in family.members {
                            named.insert(member, index);
                        }
                    } else {
                        named.insert(name.clone(), index);
                    }
                }
            }
        }
        Self { style, all, named }
    }

    /// Last matching position in the authored list, even for zero duration.
    #[must_use]
    pub fn index(&self, longhand: &str) -> Option<usize> {
        self.all.max(self.named.get(longhand).copied())
    }

    pub(crate) fn timing(&self, index: usize) -> Option<(f32, f32)> {
        positive_timing(self.style, index)
    }

    /// CSS Transitions 1 §3. Only a possible start or an existing endpoint
    /// needs the before-change and after-change computed values.
    pub fn candidates<'b>(
        &'b self,
        effects: Option<&'b crate::engine::ActiveAnimations>,
    ) -> impl Iterator<Item = &'static str> + 'b {
        crate::interpolate::ANIMATABLE_PROPERTIES
            .iter()
            .copied()
            .filter(move |name| {
                self.index(name).and_then(|i| self.timing(i)).is_some()
                    || effects.is_some_and(|target| target.has_endpoint(name))
            })
    }

    /// Whether any supported longhand could start on a value change.
    #[must_use]
    pub fn can_start(&self) -> bool {
        if self.named.is_empty() {
            return self.all.and_then(|i| self.timing(i)).is_some();
        }
        self.candidates(None).next().is_some()
    }
}

/// Detect transitions that should be triggered when computed values change.
///
/// Compares old and new values for properties listed in `transition-property`.
/// Returns a list of transitions that should be started.
#[must_use]
pub fn detect_transitions(
    list: &TransitionList<'_>,
    changed_properties: &[(String, CssValue, CssValue)],
) -> Vec<DetectedTransition> {
    let mut detected = Vec::new();

    for (property, old_value, new_value) in changed_properties {
        if old_value == new_value {
            continue;
        }
        if !is_animatable(property) || !transitionable_pair(property, old_value, new_value) {
            continue;
        }
        // Find the index for this property in the transition lists (also checks membership)
        let Some(idx) = list.index(property) else {
            continue;
        };
        let Some((duration, delay)) = list.timing(idx) else {
            continue;
        };
        let timing = get_cyclic(&list.style.transition_timing_function, idx)
            .cloned()
            .unwrap_or_default();

        detected.push(DetectedTransition {
            property: property.clone(),
            from: old_value.clone(),
            to: new_value.clone(),
            duration,
            delay,
            timing_function: timing,
        });

        if detected.len() >= MAX_DETECTED_TRANSITIONS {
            break;
        }
    }

    detected
}

/// CSS Transitions 1 §3 #starting, steps 1 and 4.2. A matching property
/// can keep its endpoint even if the new timing would not start a transition.
fn positive_timing(style: &AnimStyle, index: usize) -> Option<(f32, f32)> {
    let duration = crate::time::duration(
        get_cyclic(&style.transition_duration, index)
            .copied()
            .unwrap_or_default(),
    );
    let delay = crate::time::delay(
        get_cyclic(&style.transition_delay, index)
            .copied()
            .unwrap_or_default(),
    );
    (duration + delay > 0.0).then_some((duration, delay))
}

/// Get a value from a list with CSS cycling behavior.
fn get_cyclic<T>(list: &[T], index: usize) -> Option<&T> {
    if list.is_empty() {
        None
    } else {
        Some(&list[index % list.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::{CssColor, CssValue, LengthUnit};

    fn make_anim_style(prop: &str, duration: f32) -> AnimStyle {
        AnimStyle {
            transition_property: vec![TransitionProperty::Property(prop.into())],
            transition_duration: vec![duration],
            transition_timing_function: vec![TimingFunction::Linear],
            transition_delay: vec![0.0],
            ..AnimStyle::default()
        }
    }

    #[test]
    fn normal_transitions_require_interpolable_endpoints() {
        let kw = |s: &str| CssValue::Keyword(s.into());
        let px = |v| CssValue::Length(v, LengthUnit::Px);
        for (name, a, b, starts) in [
            ("list-style-type", kw("circle"), kw("disc"), false),
            ("list-style-position", kw("outside"), kw("inside"), false),
            ("font-style", kw("normal"), kw("italic"), false),
            ("width", px(10.0), CssValue::Auto, false),
            ("width", px(10.0), px(20.0), true),
            ("width", px(100.0), CssValue::Percentage(50.0), true),
            ("height", px(0.0), CssValue::Percentage(100.0), true),
            (
                "background-position",
                CssValue::SpaceList(vec![px(10.0), px(5.0)]),
                CssValue::SpaceList(vec![px(30.0), px(15.0)]),
                true,
            ),
            (
                "background-size",
                CssValue::SpaceList(vec![px(10.), CssValue::Auto]),
                CssValue::SpaceList(vec![px(20.), CssValue::Auto]),
                true,
            ),
            (
                "background-size",
                CssValue::SpaceList(vec![px(10.), CssValue::Auto]),
                CssValue::SpaceList(vec![px(20.), px(5.)]),
                false,
            ),
            (
                "background-position",
                CssValue::List(vec![CssValue::SpaceList(vec![px(1.), px(2.)]); 2]),
                CssValue::List(vec![CssValue::SpaceList(vec![px(3.), px(4.)]); 2]),
                true,
            ),
            ("background-size", kw("cover"), kw("contain"), false),
            ("z-index", CssValue::Integer(1), CssValue::Auto, false),
            ("z-index", CssValue::Integer(1), CssValue::Integer(2), true),
            ("pointer-events", kw("auto"), kw("none"), false),
            ("visibility", kw("hidden"), kw("collapse"), false),
            ("visibility", kw("hidden"), kw("visible"), true),
            ("visibility", kw("visible"), kw("collapse"), true),
        ] {
            assert!(is_animatable(name));
            for property in [
                TransitionProperty::Property(name.into()),
                TransitionProperty::All,
            ] {
                let mut style = make_anim_style(name, 1.0);
                style.transition_property = vec![property];
                for (from, to) in [(&a, &b), (&b, &a)] {
                    let changes = [(name.into(), from.clone(), to.clone())];
                    assert_eq!(
                        detect_transitions(&TransitionList::new(&style, None), &changes).len(),
                        usize::from(starts),
                        "{name} {from:?} -> {to:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn computed_edge_offsets_keep_background_position_transition_timing() {
        use elidex_plugin::CalcExpr;
        let property = "background-position";
        let position = |x| CssValue::SpaceList(vec![x, CssValue::Percentage(50.)]);
        let from = position(CssValue::Percentage(0.));
        let to = position(CssValue::Calc(Box::new(CalcExpr::Sub(
            Box::new(CalcExpr::Percentage(100.)),
            Box::new(CalcExpr::Length(10., LengthUnit::Px)),
        ))));
        let changes = [(property.to_owned(), from, to)];
        assert_eq!(
            detect_transitions(
                &TransitionList::new(&make_anim_style(property, 1.), None),
                &changes
            )
            .len(),
            1
        );
    }

    #[test]
    fn repeated_background_layers_compare_only_aligned_axes() {
        use crate::interpolate::interpolate;
        let name = "background-size";
        let style = make_anim_style(name, 1.0);
        let px = |v| CssValue::Length(v, LengthUnit::Px);
        let auto = |v| CssValue::SpaceList(vec![px(v), CssValue::Auto]);
        let size = |v| CssValue::SpaceList(vec![px(v), px(v + 10.)]);
        let two = CssValue::List(vec![auto(10.), size(20.)]);
        let four = CssValue::List(vec![auto(30.), size(40.), auto(30.), size(40.)]);
        let mismatch = CssValue::List(vec![auto(30.), size(40.), size(30.), size(40.)]);
        let three = CssValue::List(vec![size(1.), size(2.), size(3.)]);
        let numeric = CssValue::List(vec![size(4.), size(5.)]);
        for (left, right, starts) in [
            (&two, &four, true),
            (&two, &mismatch, false),
            (&three, &numeric, true),
            (&three, &two, false),
        ] {
            for (from, to) in [(left, right), (right, left)] {
                let changes = [(name.into(), from.clone(), to.clone())];
                assert_eq!(
                    detect_transitions(&TransitionList::new(&style, None), &changes).len(),
                    usize::from(starts)
                );
                assert_eq!(transitionable_pair(name, from, to), starts);
                if starts {
                    let Some(CssValue::List(items)) = interpolate(from, to, 0.5, name) else {
                        panic!("expected sampled layers");
                    };
                    if left == &two {
                        assert_eq!(items, vec![auto(20.), size(30.), auto(20.), size(30.)]);
                    } else {
                        assert_eq!(
                            items,
                            vec![
                                size(2.5),
                                size(3.5),
                                size(3.5),
                                size(3.),
                                size(3.),
                                size(4.)
                            ]
                        );
                    }
                } else {
                    assert_eq!(interpolate(from, to, 0.49, name).as_ref(), Some(from));
                    assert_eq!(interpolate(from, to, 0.5, name).as_ref(), Some(to));
                }
            }
        }
    }

    #[test]
    fn mixed_dimensions_preserve_transition_sampling() {
        use crate::interpolate::interpolate;
        let px = |v| CssValue::Length(v, LengthUnit::Px);
        let pct = CssValue::Percentage;
        for (from, to, expected) in [
            (px(0.), pct(100.), 50.),
            (pct(100.), px(0.), 150.),
            (pct(0.), px(100.), 25.),
            (px(100.), pct(0.), 75.),
            (px(100.), pct(50.), 100.),
        ] {
            assert!(transitionable_pair("height", &from, &to));
            let sample = interpolate(&from, &to, 0.25, "height").unwrap();
            let value = elidex_plugin::css_resolve::resolve_dimension(
                &sample,
                &elidex_plugin::ResolveContext::default(),
            );
            assert_eq!(value.used_value(Some(200.)), Some(expected));
        }
        let size = |w, h| CssValue::SpaceList(vec![px(w), px(h)]);
        assert_eq!(
            interpolate(&size(10., 5.), &size(20., 10.), 0.5, "background-size"),
            Some(size(15., 7.5))
        );
        let name = "border-top-left-radius";
        let from = CssValue::List(vec![px(2.), px(4.)]);
        let to = CssValue::List(vec![px(4.), px(8.)]);
        assert!(transitionable_pair(name, &from, &to));
        assert_eq!(interpolate(&from, &to, 0.49, name).as_ref(), Some(&from));
        assert_eq!(interpolate(&from, &to, 0.5, name).as_ref(), Some(&to));
    }

    #[test]
    fn repeated_background_layers_bound_the_common_period() {
        use crate::interpolate::interpolate;
        let name = "background-position";
        let list = |n, p| {
            CssValue::List(vec![
                CssValue::SpaceList(vec![CssValue::Percentage(p); 2]);
                n
            ])
        };
        let left = list(32, 0.);
        let allowed = list(crate::MAX_LIST_ITEMS, 100.);
        assert_eq!(
            interpolate(&left, &allowed, 0.5, name),
            Some(list(crate::MAX_LIST_ITEMS, 50.))
        );
        let right = list(33, 100.);
        assert!(!transitionable_pair(name, &left, &right));
        assert!(detect_transitions(
            &TransitionList::new(&make_anim_style(name, 1.), None),
            &[(name.into(), left.clone(), right.clone())]
        )
        .is_empty());
        assert_eq!(interpolate(&left, &right, 0.49, name).as_ref(), Some(&left));
        assert_eq!(interpolate(&left, &right, 0.5, name).as_ref(), Some(&right));
    }

    #[test]
    fn detect_opacity_transition() {
        let style = make_anim_style("opacity", 0.3);
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.5),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].property, "opacity");
        assert_eq!(detected[0].duration, 0.3);
    }

    #[test]
    fn detect_no_transition_same_value() {
        let style = make_anim_style("opacity", 0.3);
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(1.0),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert!(detected.is_empty());
    }

    #[test]
    fn detect_no_transition_non_animatable() {
        let style = make_anim_style("display", 0.3);
        let changes = vec![(
            "display".into(),
            CssValue::Keyword("block".into()),
            CssValue::Keyword("none".into()),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert!(detected.is_empty());
    }

    #[test]
    fn detect_no_transition_negative_duration() {
        let style = make_anim_style("opacity", -1.0);
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.0),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert!(detected.is_empty());
    }

    #[test]
    fn detect_transition_all() {
        let style = AnimStyle {
            transition_property: vec![TransitionProperty::All],
            transition_duration: vec![0.5],
            transition_timing_function: vec![TimingFunction::EASE],
            transition_delay: vec![0.0],
            ..AnimStyle::default()
        };
        let changes = vec![
            (
                "opacity".into(),
                CssValue::Number(1.0),
                CssValue::Number(0.0),
            ),
            (
                "color".into(),
                CssValue::Color(CssColor::RED),
                CssValue::Color(CssColor::BLUE),
            ),
        ];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert_eq!(detected.len(), 2);
    }

    #[test]
    fn detect_transition_with_delay() {
        let style = AnimStyle {
            transition_property: vec![TransitionProperty::Property("width".into())],
            transition_duration: vec![1.0],
            transition_timing_function: vec![TimingFunction::Linear],
            transition_delay: vec![0.5],
            ..AnimStyle::default()
        };
        let changes = vec![(
            "width".into(),
            CssValue::Length(100.0, LengthUnit::Px),
            CssValue::Length(200.0, LengthUnit::Px),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].delay, 0.5);
    }

    #[test]
    fn cyclic_list_access() {
        let list = vec![0.3_f32, 0.5];
        assert_eq!(get_cyclic(&list, 0), Some(&0.3));
        assert_eq!(get_cyclic(&list, 1), Some(&0.5));
        // Wraps around
        assert_eq!(get_cyclic(&list, 2), Some(&0.3));
    }

    // S4-3: transition-property:none should disable all transitions.
    #[test]
    fn transition_property_none_disables_all() {
        let style = AnimStyle {
            transition_property: vec![TransitionProperty::None],
            transition_duration: vec![0.5],
            transition_timing_function: vec![TimingFunction::Linear],
            transition_delay: vec![0.0],
            ..AnimStyle::default()
        };
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.0),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert!(
            detected.is_empty(),
            "transition-property:none should prevent transitions"
        );
    }

    #[test]
    fn transition_requires_positive_combined_duration() {
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.0),
        )];
        for (duration, delay, starts) in [
            (0.0, 0.0, false),
            (0.0, 0.5, true),
            (1.0, -1.0, false),
            (1.0, -1.5, false),
            (1.0, -0.5, true),
            (-1.0, 0.5, true),
        ] {
            let mut style = make_anim_style("opacity", duration);
            style.transition_delay = vec![delay];
            let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
            assert_eq!(detected.len(), usize::from(starts), "{duration} + {delay}");
        }
    }

    #[test]
    fn duplicate_transition_property_uses_last() {
        // When a property appears multiple times in transition-property,
        // the last occurrence's parameters should be used (rposition).
        let style = AnimStyle {
            transition_property: vec![
                TransitionProperty::Property("opacity".into()),
                TransitionProperty::Property("opacity".into()),
            ],
            transition_duration: vec![0.3, 0.7],
            transition_timing_function: vec![TimingFunction::Linear, TimingFunction::EASE],
            transition_delay: vec![0.0, 0.1],
            ..AnimStyle::default()
        };
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.0),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert_eq!(detected.len(), 1);
        // Should use index 1 (the last match): duration=0.7, delay=0.1
        assert_eq!(detected[0].duration, 0.7);
        assert_eq!(detected[0].delay, 0.1);
    }

    #[test]
    fn initial_duration_does_not_start_a_transition() {
        let style = AnimStyle::default();
        let changes = vec![(
            "opacity".into(),
            CssValue::Number(1.0),
            CssValue::Number(0.0),
        )];
        let detected = detect_transitions(&TransitionList::new(&style, None), &changes);
        assert!(detected.is_empty());
    }
}

#[cfg(test)]
mod indent_tests {
    use super::*;
    use elidex_plugin::{ComputedStyle, LengthUnit};

    // Until CSS Text 3 §8.1 interpolation is connected, parsing the
    // property must not accidentally start a transition or mutate layout.
    #[test]
    fn text_indent_transition_and_keyframe_before_interpolation() {
        let name = "text-indent";
        let style = AnimStyle {
            transition_property: vec![TransitionProperty::Property(name.into())],
            transition_duration: vec![1.],
            ..AnimStyle::default()
        };
        let px = |n| CssValue::Length(n, LengthUnit::Px);
        assert!(detect_transitions(
            &TransitionList::new(&style, None),
            &[(name.into(), px(0.), px(20.))]
        )
        .is_empty());
        let mut engine = crate::engine::AnimationEngine::new();
        engine.register_keyframes(crate::parse::parse_keyframes(
            "indent",
            "from {text-indent:0px} to {text-indent:20px}",
        ));
        let values = engine.keyframe_values("indent", 0.5, Some(&TimingFunction::Linear), None);
        assert_eq!(values, vec![(name.into(), px(10.))]);
        let mut target = ComputedStyle::default();
        crate::apply::apply_animated_value(&mut target, name, &values[0].1);
        assert_eq!(target.text_indent.amount, elidex_plugin::Dimension::ZERO);
    }
}
