//! Endpoint compatibility shared by detection and sampling.
use super::{transform_transitionable, CssColor, CssValue};
use elidex_plugin::{css_resolve::LengthRange, Dimension, LengthUnit};

// Use the same endpoint classification for transition creation, retargeting
// and sampling. A discrete pair can still be sampled by a keyframe effect.
pub(super) enum Pair<'a> {
    Computed(Dimension, Dimension, LengthRange),
    Number(f32, f32),
    Integer(i32, i32),
    Length(f32, f32, elidex_plugin::LengthUnit),
    Percentage(f32, f32),
    Color(&'a CssColor, &'a CssColor),
    Time(f32, f32),
    FromVisible,
    ToVisible,
    Transform,
    ZeroMixed,
    // A valid transition whose intermediate value still needs calc() or
    // component-wise list sampling. Keep timing and events until then.
    UnsupportedSample,
    Layers(usize),
    Discrete,
}

pub(super) fn classify<'a>(property: &str, from: &'a CssValue, to: &'a CssValue) -> Pair<'a> {
    if matches!(property, "background-position" | "background-size") {
        return super::layers::compatible_period(from, to).map_or(Pair::Discrete, Pair::Layers);
    }
    if let Some(range) = crate::apply::dimension_range(property) {
        let scalar = |v: &CssValue| match v {
            CssValue::Length(px, LengthUnit::Px) => Some(Dimension::Length(f64::from(*px))),
            CssValue::Percentage(p) => Some(Dimension::Percentage(f64::from(*p))),
            CssValue::ComputedLength(d) if !d.is_auto() => Some(d.clone()),
            _ => None,
        };
        if let (Some(a), Some(b)) = (scalar(from), scalar(to)) {
            return Pair::Computed(a, b, range);
        }
    }
    match (from, to) {
        (CssValue::Number(a), CssValue::Number(b)) => Pair::Number(*a, *b),
        (CssValue::Integer(a), CssValue::Integer(b)) => Pair::Integer(*a, *b),
        (CssValue::Length(a, ua), CssValue::Length(b, ub)) if ua == ub => Pair::Length(*a, *b, *ua),
        (CssValue::Percentage(a), CssValue::Percentage(b)) => Pair::Percentage(*a, *b),
        (CssValue::Length(0., _), CssValue::Percentage(_))
        | (CssValue::Percentage(_), CssValue::Length(0., _))
        | (CssValue::Percentage(0.), CssValue::Length(..))
        | (CssValue::Length(..), CssValue::Percentage(0.)) => Pair::ZeroMixed,
        (CssValue::Length(..), CssValue::Percentage(_) | CssValue::Length(..))
        | (CssValue::Percentage(_), CssValue::Length(..)) => Pair::UnsupportedSample,
        (CssValue::Color(a), CssValue::Color(b)) => Pair::Color(a, b),
        (CssValue::Time(a), CssValue::Time(b)) => Pair::Time(*a, *b),
        (CssValue::TransformList(_), _) | (_, CssValue::TransformList(_)) => Pair::Transform,
        // Web Animations 1 #animating-visibility: if neither endpoint is
        // visible the ordinary discrete rule applies.
        (CssValue::Keyword(a), CssValue::Keyword(b)) if property == "visibility" && a != b => {
            if a == "visible" {
                Pair::FromVisible
            } else if b == "visible" {
                Pair::ToVisible
            } else {
                Pair::Discrete
            }
        }
        // Paired radii may carry several numeric
        // components. A changed keyword or auto component still blocks them.
        (CssValue::List(_) | CssValue::SpaceList(_), _)
        | (_, CssValue::List(_) | CssValue::SpaceList(_))
            if matches!(
                property,
                "border-radius"
                    | "border-top-left-radius"
                    | "border-top-right-radius"
                    | "border-bottom-left-radius"
                    | "border-bottom-right-radius"
            ) && compatible_components(from, to) =>
        {
            Pair::UnsupportedSample
        }
        _ => Pair::Discrete,
    }
}

/// CSS Transitions 1 §3 and CSS Transitions 2 §2.5: normal transitions exclude discrete
/// pairs even when the property admits other, interpolable values.
pub(crate) fn transitionable_pair(property: &str, from: &CssValue, to: &CssValue) -> bool {
    let pair = classify(property, from, to);
    match property {
        "transform" => transform_transitionable(from, to),
        "z-index" => matches!(pair, Pair::Integer(..)),
        _ => !matches!(pair, Pair::Discrete | Pair::Transform),
    }
}

pub(super) fn compatible_components(a: &CssValue, b: &CssValue) -> bool {
    use CssValue::{Calc, ComputedLength, Length, List, Percentage, SpaceList};
    // Computed axes include percentage-plus-length offsets (right/bottom)
    // and comparisons deferred until the image size is known.
    let numeric = |value: &CssValue| match value {
        Length(..) | Percentage(_) | Calc(_) => true,
        ComputedLength(d) => !d.is_auto(),
        _ => false,
    };
    match (a, b) {
        (List(left), List(right)) if left.len() != right.len() => {
            compatible_repeated_layers(left, right)
        }
        // Compare axes within one layer before considering repetition of layers.
        (SpaceList(left), SpaceList(right)) | (List(left), List(right))
            if left.len() == right.len() =>
        {
            left.iter()
                .zip(right)
                .all(|(x, y)| compatible_components(x, y))
        }
        (List(values), value) | (value, List(values)) => {
            values.iter().all(|item| compatible_components(item, value))
        }
        _ if numeric(a) && numeric(b) => true,
        _ => a == b,
    }
}

/// Web Animations 1 #repeatable-list. Indices align in the repeated lists
/// exactly when they have the same residue modulo gcd(m, n). Within each
/// residue, compatibility is equality of axis kinds (numeric or the same
/// keyword), so compare to one representative on each side in linear time.
fn compatible_repeated_layers(left: &[CssValue], right: &[CssValue]) -> bool {
    if left.is_empty() || right.is_empty() {
        return false;
    }
    let period = gcd(left.len(), right.len());
    left.iter()
        .zip(right.iter().take(period).cycle())
        .all(|(a, b)| compatible_components(a, b))
        && right
            .iter()
            .zip(left.iter().take(period).cycle())
            .skip(period)
            .all(|(b, a)| compatible_components(a, b))
}

pub(super) fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
