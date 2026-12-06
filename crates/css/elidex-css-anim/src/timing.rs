//! CSS easing / timing functions.
//!
//! Cubic-bezier inversion bisects the curve parameter. `steps()` implements all four
//! jump positions from CSS Easing Functions Level 2.

use num_bigint::BigUint;
use num_traits::Float;
use std::{cmp::Ordering, fmt};

/// A CSS `<easing-function>` value.
///
/// Used by `transition-timing-function` and `animation-timing-function`.
#[derive(Clone, Debug, PartialEq)]
pub enum TimingFunction {
    /// Cubic bezier curve `cubic-bezier(x1, y1, x2, y2)`.
    /// Per CSS Easing Functions L1 §2.2, x1 and x2 must be in [0, 1].
    /// Parsing validates the controls. The interior solver also checks their range.
    CubicBezier(f32, f32, f32, f32),
    /// `steps(count, position)`.
    Steps(u32, StepPosition),
    /// `linear` — equivalent to `cubic-bezier(0, 0, 1, 1)`.
    Linear,
}

impl Default for TimingFunction {
    fn default() -> Self {
        Self::EASE
    }
}

/// Step position for `steps()` function.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum StepPosition {
    /// `jump-start` / `start` — first rise at input 0.
    JumpStart,
    /// `jump-end` / `end` (default) — last rise at input 1.
    #[default]
    JumpEnd,
    /// `jump-none` — neither first nor last rise.
    JumpNone,
    /// `jump-both` — both first and last rise.
    JumpBoth,
}

impl TimingFunction {
    /// `ease` — `cubic-bezier(0.25, 0.1, 0.25, 1.0)`.
    pub const EASE: Self = Self::CubicBezier(0.25, 0.1, 0.25, 1.0);
    /// `ease-in` — `cubic-bezier(0.42, 0, 1, 1)`.
    pub const EASE_IN: Self = Self::CubicBezier(0.42, 0.0, 1.0, 1.0);
    /// `ease-out` — `cubic-bezier(0, 0, 0.58, 1)`.
    pub const EASE_OUT: Self = Self::CubicBezier(0.0, 0.0, 0.58, 1.0);
    /// `ease-in-out` — `cubic-bezier(0.42, 0, 0.58, 1)`.
    pub const EASE_IN_OUT: Self = Self::CubicBezier(0.42, 0.0, 0.58, 1.0);

    /// Sample the timing function at progress `t` (0.0..=1.0).
    ///
    /// Returns the output progress (may overshoot for cubic-bezier per CSS
    /// Easing Functions Level 1 §2.2).
    #[must_use]
    pub fn sample(&self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::CubicBezier(x1, y1, x2, y2) => {
                cubic_bezier_sample((*x1).into(), (*y1).into(), (*x2).into(), (*y2).into(), t)
            }
            Self::Steps(count, position) => steps_sample(*count, *position, t),
        }
    }

    /// Sample a transition known to be active, preserving binary64 through step selection.
    pub(crate) fn sample_active_transition(&self, t: f64) -> f64 {
        match self {
            // The clock comparison can distinguish an active sample even when t rounded to 1.
            Self::Steps(count, position) => {
                steps_sample(*count, *position, t.min(1.0_f64.next_down()))
            }
            _ => self.sample(t),
        }
    }
}

impl fmt::Display for TimingFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Linear => f.write_str("linear"),
            Self::CubicBezier(x1, y1, x2, y2) => {
                // Check named curves using epsilon comparison
                if let Some(name) = match_named_bezier(*x1, *y1, *x2, *y2) {
                    return f.write_str(name);
                }
                write!(f, "cubic-bezier({x1}, {y1}, {x2}, {y2})")
            }
            Self::Steps(count, pos) => {
                let pos_str = match pos {
                    StepPosition::JumpEnd => "end",
                    StepPosition::JumpStart => "start",
                    StepPosition::JumpNone => "jump-none",
                    StepPosition::JumpBoth => "jump-both",
                };
                write!(f, "steps({count}, {pos_str})")
            }
        }
    }
}

/// Match a cubic-bezier against named easing keywords.
///
/// Returns the keyword name if the control points match a named curve
/// within epsilon tolerance, or `None` for custom curves.
fn match_named_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Option<&'static str> {
    for &(name, nx1, ny1, nx2, ny2) in NAMED_CURVES {
        if (x1 - nx1).abs() < f32::EPSILON
            && (y1 - ny1).abs() < f32::EPSILON
            && (x2 - nx2).abs() < f32::EPSILON
            && (y2 - ny2).abs() < f32::EPSILON
        {
            return Some(name);
        }
    }
    None
}

/// Named cubic-bezier curves for Display serialization.
/// Values must match `TimingFunction::EASE` / `EASE_IN` / `EASE_OUT` / `EASE_IN_OUT`.
const NAMED_CURVES: &[(&str, f32, f32, f32, f32)] = &[
    ("ease", 0.25, 0.1, 0.25, 1.0),
    ("ease-in", 0.42, 0.0, 1.0, 1.0),
    ("ease-out", 0.0, 0.0, 0.58, 1.0),
    ("ease-in-out", 0.42, 0.0, 0.58, 1.0),
];

/// CSS Easing 1 §2.2.1. Invert the monotone x curve before evaluating y.
fn cubic_bezier_sample(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return if x1 > 0.0 {
            x * (y1 / x1)
        } else if x2 > 0.0 {
            x * (y2 / x2)
        } else {
            0.0
        };
    }
    if x >= 1.0 {
        let slope = if x2 < 1.0 {
            (1.0 - y2) / (1.0 - x2)
        } else if x1 < 1.0 {
            (1.0 - y1) / (1.0 - x1)
        } else {
            0.0
        };
        return 1.0 + (x - 1.0) * slope;
    }
    if x1 == y1 && x2 == y2 {
        return x;
    }

    if x.is_nan() || !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
        return f64::NAN;
    }
    // Near the upper endpoint, invert its distance from 1.
    let reflected = x > 0.5;
    let (a, b, target) = if reflected {
        (1.0 - x2, 1.0 - x1, 1.0 - x)
    } else {
        (x1, x2, x)
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let u = loop {
        let mid = lo.midpoint(hi);
        // No representable parameter remains inside the bracket. The curve
        // at the exact halfway point tells us which endpoint is nearest.
        if mid == lo || mid == hi {
            break match exact_curve_cmp([lo, hi], x1, x2, target, reflected) {
                Ordering::Less => hi,
                Ordering::Greater => lo,
                Ordering::Equal => mid, // f64::midpoint rounded the tie to even.
            };
        }
        let v = 1.0 - mid;
        let estimate = mid * (3.0 * v * (v * a + mid * b) + mid * mid);
        // All Bernstein terms are nonnegative. Including complements, each
        // term accumulates fewer than 12 roundings. Allow for subnormals too.
        let error = 16.0 * f64::EPSILON * estimate + f64::from_bits(32);
        let residual = estimate - target;
        let sign = if residual.abs() > error {
            estimate.total_cmp(&target)
        } else {
            exact_curve_cmp([mid, mid], x1, x2, target, reflected)
        };
        match sign {
            Ordering::Equal => break mid,
            Ordering::Less => lo = mid,
            Ordering::Greater => hi = mid,
        }
    };
    let (u, v) = if reflected {
        (1.0 - u, u)
    } else {
        (u, 1.0 - u)
    };
    u * (3.0 * v * (v * y1 + u * y2) + u * u)
}

/// Compare the Bernstein polynomial at the exact midpoint of the endpoints
/// with the target on a common dyadic grid. Equal endpoints sample a single point.
/// Form reflected controls here too: their binary64 complements can be rounded.
fn exact_curve_cmp([lo, hi]: [f64; 2], x1: f64, x2: f64, target: f64, reflected: bool) -> Ordering {
    let parts = [lo, hi, x1, x2, target].map(|x| x.integer_decode());
    let unit = parts
        .iter()
        .filter(|p| p.0 != 0)
        .map(|p| p.1)
        .min()
        .unwrap_or(0)
        - 1; // One extra fractional bit represents the midpoint exactly.
    let one = BigUint::from(1u8) << u32::from(unit.unsigned_abs());
    let [lo, hi, a, b, target] = parts.map(|(mantissa, exponent, _)| {
        BigUint::from(mantissa) << u32::try_from(exponent - unit).unwrap_or(0)
    });
    let u = (lo + hi) >> 1u8;
    let (a, b) = if reflected {
        (&one - b, &one - a)
    } else {
        (a, b)
    };
    let v = &one - &u;
    // After multiplying both sides by one⁴, all terms are integers.
    let curve = &u * (3u8 * &v * (&v * a + &u * b) + &u * &u * &one);
    curve.cmp(&(target * one.pow(3)))
}

/// Evaluate `steps()` at progress `t`.
///
/// Per CSS Easing Functions Level 1, clamping is applied to the output
/// rather than the input so that before/after phase calculations work
/// correctly (e.g. negative output for `jump-start`/`jump-both` when `t < 0`).
fn steps_sample(count: u32, position: StepPosition, t: f64) -> f64 {
    let steps = f64::from(count.max(1));

    let (intervals, start_offset) = match position {
        StepPosition::JumpStart => (steps, 1.0),
        StepPosition::JumpEnd => (steps, 0.0),
        StepPosition::JumpNone => ((steps - 1.0).max(1.0), 0.0),
        StepPosition::JumpBoth => (steps + 1.0, 1.0),
    };

    let current_step = (t * steps).floor() + start_offset;
    // NOTE: Clamped to [0, 1] since the animation engine always provides
    // progress values within [0, 1]. If cubic-bezier overshoot feeding into
    // steps() is needed in the future, remove this clamp.
    (current_step / intervals).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_timing() {
        let tf = TimingFunction::Linear;
        assert_eq!(tf.sample(0.0), 0.0);
        assert_eq!(tf.sample(0.5), 0.5);
        assert_eq!(tf.sample(1.0), 1.0);
    }

    #[test]
    fn ease_endpoints() {
        let tf = TimingFunction::EASE;
        assert_eq!(tf.sample(0.0), 0.0);
        assert_eq!(tf.sample(1.0), 1.0);
    }

    #[test]
    fn ease_midpoint_faster_than_linear() {
        // ease starts slow, accelerates — at 0.5 input, output > 0.5
        let tf = TimingFunction::EASE;
        assert!(tf.sample(0.5) > 0.5);
    }

    #[test]
    fn ease_in_starts_slow() {
        let tf = TimingFunction::EASE_IN;
        // At 0.25, ease-in should be below linear
        assert!(tf.sample(0.25) < 0.25);
    }

    #[test]
    fn ease_out_starts_fast() {
        let tf = TimingFunction::EASE_OUT;
        // At 0.25, ease-out should be above linear
        assert!(tf.sample(0.25) > 0.25);
    }

    #[test]
    fn ease_in_out_symmetric() {
        let tf = TimingFunction::EASE_IN_OUT;
        // ease-in-out is symmetric around 0.5
        let a = tf.sample(0.25);
        let b = tf.sample(0.75);
        assert!((a + b - 1.0).abs() < 0.01);
    }

    #[test]
    fn cubic_bezier_custom() {
        let tf = TimingFunction::CubicBezier(0.0, 0.0, 1.0, 1.0);
        // This is effectively linear
        assert!((tf.sample(0.5) - 0.5).abs() < 0.01);
    }

    #[test]
    fn steps_jump_end() {
        let tf = TimingFunction::Steps(4, StepPosition::JumpEnd);
        assert_eq!(tf.sample(0.0), 0.0);
        assert_eq!(tf.sample(0.24), 0.0);
        assert_eq!(tf.sample(0.25), 0.25);
        assert_eq!(tf.sample(0.49), 0.25);
        assert_eq!(tf.sample(0.5), 0.5);
        assert_eq!(tf.sample(1.0), 1.0);
    }

    #[test]
    fn steps_jump_start() {
        let tf = TimingFunction::Steps(4, StepPosition::JumpStart);
        // At 0.0, already at first step
        assert_eq!(tf.sample(0.0), 0.25);
    }

    #[test]
    fn steps_jump_both() {
        let tf = TimingFunction::Steps(3, StepPosition::JumpBoth);
        // 4 intervals (count+1), starts at 1/4
        assert_eq!(tf.sample(0.0), 0.25);
        assert_eq!(tf.sample(1.0), 1.0);
    }

    #[test]
    fn steps_jump_none() {
        let tf = TimingFunction::Steps(3, StepPosition::JumpNone);
        // 2 intervals (count-1), starts at 0
        assert_eq!(tf.sample(0.0), 0.0);
        assert_eq!(tf.sample(1.0), 1.0);
    }

    #[test]
    fn timing_function_display() {
        assert_eq!(TimingFunction::Linear.to_string(), "linear");
        assert_eq!(TimingFunction::EASE.to_string(), "ease");
        assert_eq!(
            TimingFunction::CubicBezier(0.1, 0.2, 0.3, 0.4).to_string(),
            "cubic-bezier(0.1, 0.2, 0.3, 0.4)"
        );
        assert_eq!(
            TimingFunction::Steps(4, StepPosition::JumpEnd).to_string(),
            "steps(4, end)"
        );
    }

    #[test]
    fn timing_function_default_is_ease() {
        assert_eq!(TimingFunction::default(), TimingFunction::EASE);
    }

    #[test]
    fn linear_passes_through_out_of_range() {
        // Linear passes t through unchanged (no clamping).
        let tf = TimingFunction::Linear;
        assert_eq!(tf.sample(-0.5), -0.5);
        assert_eq!(tf.sample(1.5), 1.5);
    }

    #[test]
    fn steps_clamps_out_of_range() {
        // Steps clamps t to [0, 1] internally.
        let tf = TimingFunction::Steps(4, StepPosition::JumpEnd);
        assert_eq!(tf.sample(-0.5), 0.0);
        assert_eq!(tf.sample(1.5), 1.0);
    }

    #[test]
    fn step_position_default() {
        assert_eq!(StepPosition::default(), StepPosition::JumpEnd);
    }
}
