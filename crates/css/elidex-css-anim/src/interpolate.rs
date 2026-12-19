//! CSS value interpolation for animations and transitions.
//!
//! Implements interpolation between CSS computed values for animatable
//! properties (CSS Transitions Level 1 §4).

use elidex_plugin::transform_math::MatrixPair;
mod transform_lists;
use elidex_plugin::{weighted_sum, CssColor, CssValue, TransformFunction};
use transform_lists::transform_transitionable;

// Use the same endpoint classification for transition creation, retargeting
// and sampling. A discrete pair can still be sampled by a keyframe effect.
enum Pair<'a> {
    Number(f32, f32),
    Integer(i32, i32),
    Length(f32, f32, elidex_plugin::LengthUnit),
    Percentage(f32, f32),
    Color(&'a CssColor, &'a CssColor),
    Time(f32, f32),
    FromVisible,
    ToVisible,
    Transform,
    Discrete,
}

fn classify<'a>(property: &str, from: &'a CssValue, to: &'a CssValue) -> Pair<'a> {
    match (from, to) {
        (CssValue::Number(a), CssValue::Number(b)) => Pair::Number(*a, *b),
        (CssValue::Integer(a), CssValue::Integer(b)) => Pair::Integer(*a, *b),
        (CssValue::Length(a, ua), CssValue::Length(b, ub)) if ua == ub => Pair::Length(*a, *b, *ua),
        (CssValue::Percentage(a), CssValue::Percentage(b)) => Pair::Percentage(*a, *b),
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

/// Sample a pair of computed values, including discrete keyframe pairs.
#[must_use]
pub fn interpolate(from: &CssValue, to: &CssValue, t: f64, property: &str) -> Option<CssValue> {
    Some(match classify(property, from, to) {
        Pair::Number(a, b) => CssValue::Number(lerp(a, b, t)),
        Pair::Integer(a, b) => {
            let n = weighted_sum(f64::from(a), f64::from(b), t);
            // CSS Values 4 §§5.2–5.2.1: round to nearest, with ties toward +∞.
            let rounded = if n.fract() == -0.5 {
                n.ceil()
            } else {
                n.round()
            };
            // Conversion saturates at the i32 limits of computed integer fields.
            #[allow(clippy::cast_possible_truncation)]
            CssValue::Integer(rounded as i32)
        }
        Pair::Length(a, b, unit) => CssValue::Length(lerp(a, b, t), unit),
        Pair::Percentage(a, b) => CssValue::Percentage(lerp(a, b, t)),
        Pair::Color(a, b) => CssValue::Color(interpolate_color(a, b, t)),
        Pair::Time(a, b) => CssValue::Time(lerp(a, b, t)),
        Pair::FromVisible => {
            if t < 1.0 {
                from.clone()
            } else {
                to.clone()
            }
        }
        Pair::ToVisible => {
            if t > 0.0 {
                to.clone()
            } else {
                from.clone()
            }
        }
        Pair::Transform => transform_lists::sample(from, to, t),
        Pair::Discrete => discrete(from, to, t),
    })
}

/// Discrete interpolation: returns `from` before 50%, `to` at/after 50%.
fn discrete(from: &CssValue, to: &CssValue, t: f64) -> CssValue {
    if t < 0.5 {
        from.clone()
    } else {
        to.clone()
    }
}

/// Combine endpoints before converting the weighted result to binary32.
///
/// Returns `a` if the result is not finite (NaN or infinity), which can
/// happen when inputs are NaN or extreme values near `f32::MAX` overflow.
fn lerp(a: f32, b: f32, t: f64) -> f32 {
    output_number(weighted_sum(f64::from(a), f64::from(b), t), a)
}

#[allow(clippy::cast_possible_truncation)]
fn output_number(value: f64, fallback: f32) -> f32 {
    let result = value as f32;
    if result.is_finite() {
        result
    } else {
        fallback
    }
}

/// Interpolate two RGBA colors component-wise with premultiplied alpha.
///
/// Per CSS Color Level 4 §12, color interpolation uses premultiplied alpha
/// to avoid darkening artifacts at semi-transparent midpoints.
#[must_use]
#[allow(clippy::many_single_char_names)]
pub fn interpolate_color(from: &CssColor, to: &CssColor, t: f64) -> CssColor {
    let from_alpha = f64::from(from.a) / 255.0;
    let to_alpha = f64::from(to.a) / 255.0;
    // Premultiply
    let from_r = f64::from(from.r) * from_alpha;
    let from_g = f64::from(from.g) * from_alpha;
    let from_b = f64::from(from.b) * from_alpha;
    let to_r = f64::from(to.r) * to_alpha;
    let to_g = f64::from(to.g) * to_alpha;
    let to_b = f64::from(to.b) * to_alpha;
    // Interpolate in premultiplied space
    let alpha = weighted_sum(from_alpha, to_alpha, t);
    let red = weighted_sum(from_r, to_r, t);
    let green = weighted_sum(from_g, to_g, t);
    let blue = weighted_sum(from_b, to_b, t);
    // Un-premultiply
    if alpha < 1e-3 {
        CssColor::new(0, 0, 0, 0)
    } else {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        CssColor::new(
            (red / alpha).round().clamp(0.0, 255.0) as u8,
            (green / alpha).round().clamp(0.0, 255.0) as u8,
            (blue / alpha).round().clamp(0.0, 255.0) as u8,
            (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }
}

/// All animatable CSS property names (CSS Transitions Level 1 §3).
///
/// Used by the transition detection system to compare old vs new computed values.
/// Includes all properties that can be interpolated with the current `CssValue` types
/// (lengths, colors, numbers, percentages, keywords).
///
/// Properties not yet interpolatable:
/// - `filter`, `clip-path`: require dedicated `ComputedStyle` fields
/// - `background-position`, `background-size`: stored in `BackgroundLayer`, not as `CssValue`
pub const ANIMATABLE_PROPERTIES: &[&str] = &[
    // Transforms
    "transform",
    "perspective",
    // Opacity & color
    "opacity",
    "color",
    "background-color",
    "background-position",
    "background-size",
    // Border colors
    "border-top-color",
    "border-right-color",
    "border-bottom-color",
    "border-left-color",
    // Sizing
    "width",
    "height",
    "min-width",
    "min-height",
    "max-width",
    "max-height",
    // Margins
    "margin-top",
    "margin-right",
    "margin-bottom",
    "margin-left",
    // Padding
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    // Border widths
    "border-top-width",
    "border-right-width",
    "border-bottom-width",
    "border-left-width",
    // Border radius
    "border-radius",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-right-radius",
    "border-bottom-left-radius",
    // Outline (color and width can be interpolated with current types)
    "outline-color",
    "outline-width",
    "outline-offset",
    // Typography
    "font-size",
    "font-weight",
    "font-style",
    "letter-spacing",
    "word-spacing",
    "line-height",
    "text-indent",
    "text-decoration-color",
    // Positioning
    "top",
    "right",
    "bottom",
    "left",
    "z-index",
    // Flex
    "flex-basis",
    "flex-grow",
    "flex-shrink",
    "order",
    // Grid / gap
    "row-gap",
    "column-gap",
    // Miscellaneous
    "list-style-type",
    "list-style-position",
    "visibility",
    "vertical-align",
    "column-count",
    "column-width",
    "column-rule-color",
    "column-rule-width",
    "tab-size",
];

/// Returns `true` if the given CSS property name is animatable.
///
/// Based on CSS Transitions Level 1 §3 animatable properties list.
#[must_use]
pub fn is_animatable(property: &str) -> bool {
    ANIMATABLE_PROPERTIES.contains(&property)
}

// ---------------------------------------------------------------------------
// Transform list interpolation (CSS Transforms L1 §9)
// ---------------------------------------------------------------------------

/// CSS Transforms 2 §§12.2–12.3: express rotation derivatives as rotate3d.
fn rotation(function: &TransformFunction) -> Option<([f64; 3], f32)> {
    use TransformFunction::{Rotate, Rotate3d, RotateX, RotateY, RotateZ};
    let z_axis = [0., 0., 1.];
    Some(match *function {
        Rotate(a) | RotateZ(a) => (z_axis, a),
        RotateX(a) => ([1., 0., 0.], a),
        RotateY(a) => ([0., 1., 0.], a),
        Rotate3d(x, y, z, a) => elidex_plugin::transform_math::mat4::rotation_axis([x, y, z])
            .map_or((z_axis, 0.), |axis| (axis, a)),
        _ => return None,
    })
}

/// Interpolate a single pair of matching transform functions.
fn interpolate_function(a: &TransformFunction, b: &TransformFunction, t: f64) -> TransformFunction {
    match (a, b) {
        (TransformFunction::Translate(ax, ay), TransformFunction::Translate(bx, by)) => {
            TransformFunction::Translate(lerp_css_value(ax, bx, t), lerp_css_value(ay, by, t))
        }
        (TransformFunction::TranslateX(ax), TransformFunction::TranslateX(bx)) => {
            TransformFunction::TranslateX(lerp_css_value(ax, bx, t))
        }
        (TransformFunction::TranslateY(ay), TransformFunction::TranslateY(by)) => {
            TransformFunction::TranslateY(lerp_css_value(ay, by, t))
        }
        (TransformFunction::TranslateZ(az), TransformFunction::TranslateZ(bz)) => {
            TransformFunction::TranslateZ(lerp_css_value(az, bz, t))
        }
        (
            TransformFunction::Translate3d(ax, ay, az),
            TransformFunction::Translate3d(bx, by, bz),
        ) => TransformFunction::Translate3d(
            lerp_css_value(ax, bx, t),
            lerp_css_value(ay, by, t),
            lerp_css_value(az, bz, t),
        ),
        (TransformFunction::Rotate(ad), TransformFunction::Rotate(bd)) => {
            TransformFunction::Rotate(lerp(*ad, *bd, t))
        }
        (TransformFunction::RotateX(ad), TransformFunction::RotateX(bd)) => {
            TransformFunction::RotateX(lerp(*ad, *bd, t))
        }
        (TransformFunction::RotateY(ad), TransformFunction::RotateY(bd)) => {
            TransformFunction::RotateY(lerp(*ad, *bd, t))
        }
        (TransformFunction::RotateZ(ad), TransformFunction::RotateZ(bd)) => {
            TransformFunction::RotateZ(lerp(*ad, *bd, t))
        }
        (TransformFunction::Scale(asx, asy), TransformFunction::Scale(bsx, bsy)) => {
            TransformFunction::Scale(lerp(*asx, *bsx, t), lerp(*asy, *bsy, t))
        }
        (TransformFunction::ScaleX(as_), TransformFunction::ScaleX(bs)) => {
            TransformFunction::ScaleX(lerp(*as_, *bs, t))
        }
        (TransformFunction::ScaleY(as_), TransformFunction::ScaleY(bs)) => {
            TransformFunction::ScaleY(lerp(*as_, *bs, t))
        }
        (TransformFunction::ScaleZ(as_), TransformFunction::ScaleZ(bs)) => {
            TransformFunction::ScaleZ(lerp(*as_, *bs, t))
        }
        (TransformFunction::Scale3d(asx, asy, asz), TransformFunction::Scale3d(bsx, bsy, bsz)) => {
            TransformFunction::Scale3d(
                lerp(*asx, *bsx, t),
                lerp(*asy, *bsy, t),
                lerp(*asz, *bsz, t),
            )
        }
        (TransformFunction::Skew(aax, aay), TransformFunction::Skew(bax, bay)) => {
            TransformFunction::Skew(lerp(*aax, *bax, t), lerp(*aay, *bay, t))
        }
        (TransformFunction::SkewX(aa), TransformFunction::SkewX(ba)) => {
            TransformFunction::SkewX(lerp(*aa, *ba, t))
        }
        (TransformFunction::SkewY(aa), TransformFunction::SkewY(ba)) => {
            TransformFunction::SkewY(lerp(*aa, *ba, t))
        }
        (TransformFunction::PerspectiveFunc(ad), TransformFunction::PerspectiveFunc(bd)) => {
            TransformFunction::PerspectiveFunc(lerp(*ad, *bd, t))
        }
        _ => interpolate_rotation(a, b, t),
    }
}

fn interpolate_rotation(a: &TransformFunction, b: &TransformFunction, t: f64) -> TransformFunction {
    let (Some((axis_a, angle_a)), Some((axis_b, angle_b))) = (rotation(a), rotation(b)) else {
        return a.clone();
    };
    // CSS Transforms 2 §14: a zero angle adopts the other direction;
    // distinct axes with two nonzero angles interpolate as matrices.
    let axis = if angle_a == 0. && angle_b == 0. {
        [0., 0., 1.]
    } else if angle_a == 0. {
        axis_b
    } else if angle_b == 0.
        || elidex_plugin::transform_math::mat4::same_rotation_direction(axis_a, axis_b)
    {
        axis_a
    } else {
        if t == 0. {
            return a.clone();
        }
        if t == 1. {
            return b.clone();
        }
        let matrix = |f| {
            TransformFunction::Matrix3d(elidex_plugin::transform_math::function_to_4x4_no_resolve(
                f,
            ))
        };
        return MatrixPair::new(&matrix(a), &matrix(b)).map_or_else(
            || if t < 0.5 { a.clone() } else { b.clone() },
            |pair| pair.sample(t),
        );
    };
    TransformFunction::Rotate3d(axis[0], axis[1], axis[2], lerp(angle_a, angle_b, t))
}

/// Lerp a `CssValue` that is a Length or Percentage (for translate args).
///
/// **Known limitation (M3):** A nonzero length paired with a nonzero percentage uses a
/// discrete flip at t=0.5 (each side lerps toward 0, then switches). The CSS spec
/// says this should produce `calc(lerp(length) + lerp(percentage))` intermediate
/// values, but `CssValue` does not support `calc()` expressions. This causes a
/// visual discontinuity at the midpoint.
fn lerp_css_value(a: &CssValue, b: &CssValue, t: f64) -> CssValue {
    match (a, b) {
        (CssValue::Length(av, au), CssValue::Length(bv, bu)) if au == bu => {
            CssValue::Length(lerp(*av, *bv, t), *au)
        }
        (CssValue::Percentage(av), CssValue::Percentage(bv)) => {
            CssValue::Percentage(lerp(*av, *bv, t))
        }
        // A zero coordinate (including an omitted translate Y parsed as 0px)
        // contributes nothing in either unit. Keep the other term throughout.
        (CssValue::Length(0., _), CssValue::Percentage(v)) => CssValue::Percentage(lerp(0., *v, t)),
        (CssValue::Percentage(v), CssValue::Length(0., _)) => CssValue::Percentage(lerp(*v, 0., t)),
        (CssValue::Percentage(0.), CssValue::Length(v, unit)) => {
            CssValue::Length(lerp(0., *v, t), *unit)
        }
        (CssValue::Length(v, unit), CssValue::Percentage(0.)) => {
            CssValue::Length(lerp(*v, 0., t), *unit)
        }
        // Two nonzero terms with mixed units still require calc().
        (CssValue::Length(av, au), CssValue::Percentage(bv)) => {
            if t < 0.5 {
                CssValue::Length(lerp(*av, 0.0, t), *au)
            } else {
                CssValue::Percentage(lerp(0.0, *bv, t))
            }
        }
        (CssValue::Percentage(av), CssValue::Length(bv, bu)) => {
            if t < 0.5 {
                CssValue::Percentage(lerp(*av, 0.0, t))
            } else {
                CssValue::Length(lerp(0.0, *bv, t), *bu)
            }
        }
        _ => a.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::LengthUnit;

    #[test]
    fn explicit_matrix_quarter_turn_preserves_unit_length_at_midpoint() {
        let start = CssValue::TransformList(vec![TransformFunction::Matrix(
            elidex_plugin::transform_math::IDENTITY,
        )]);
        let end = CssValue::TransformList(vec![TransformFunction::Matrix([
            0.0, 1.0, -1.0, 0.0, 0.0, 0.0,
        ])]);
        let Some(CssValue::TransformList(sample)) = interpolate(&start, &end, 0.5, "transform")
        else {
            panic!("expected a transform list");
        };
        let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&sample[0]);
        let expected = std::f64::consts::FRAC_1_SQRT_2;
        assert!((matrix[0] - expected).abs() < 1e-12);
        assert!((matrix[1] - expected).abs() < 1e-12);
    }

    #[test]
    fn rotation_axes_preserve_extreme_directions_and_null_identity() {
        for (size, expected_z) in [(1e-12, 1.), (1e-300, 1.), (1e300, 1.), (0., 0.)] {
            let f = TransformFunction::Rotate3d(size, 0., 0., 90.);
            for t in [0., 0.5, 1.] {
                let sample = interpolate_function(&f, &f, t);
                assert!(matches!(sample, TransformFunction::Rotate3d(..)));
                let m = elidex_plugin::transform_math::function_to_4x4_no_resolve(&sample);
                assert!(
                    (m[5] - (1. - expected_z)).abs() < 1e-12 && (m[6] - expected_z).abs() < 1e-12,
                    "{size}, {t}: {m:?}"
                );
            }
        }
    }

    #[test]
    fn distinct_rotation_axes_with_equal_rounded_ratios_use_matrix_interpolation() {
        // The exact XY determinant is n*(n+2) - (n+1)^2 = -1.
        let n = 100_000_220.;
        let from = CssValue::TransformList(vec![TransformFunction::Rotate3d(n, n + 1., 0., 90.)]);
        let to =
            CssValue::TransformList(vec![TransformFunction::Rotate3d(n + 1., n + 2., 0., 450.)]);
        for (a, b) in [(&from, &to), (&to, &from)] {
            let Some(CssValue::TransformList(sample)) = interpolate(a, b, 0.5, "transform") else {
                panic!("expected a transform list");
            };
            let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&sample[0]);
            // Both endpoints send X toward negative Z at an almost identical angle.
            let expected_z = -(n + 1.) / n.hypot(n + 1.);
            assert!((matrix[2] - expected_z).abs() < 1e-12, "{matrix:?}");
        }
    }

    #[test]
    fn proportional_rotation_axes_preserve_turns_across_binary64_scales() {
        // A shared power-of-two scale preserves every ratio exactly.
        let small = f64::from_bits(1);
        let large = 2_f64.powi(1019);
        for axis in [[0., -2., 3.], [3., 0., -2.], [-2., 3., 0.]] {
            let rotation = |scale, angle| {
                let [x, y, z] = axis.map(|v| v * scale);
                TransformFunction::Rotate3d(x, y, z, angle)
            };
            for (start, end) in [(small, large), (large, small)] {
                assert_eq!(
                    interpolate_function(&rotation(start, 90.), &rotation(end, 450.), 0.5),
                    rotation(start, 270.)
                );
            }
        }
    }

    #[test]
    fn rotation_axes_select_direction_before_interpolating_angles() {
        use TransformFunction::{Rotate3d, RotateX, RotateY};
        let x = Rotate3d(1e-300, 0., 0., 720.);
        let zero = RotateY(0.);
        for (a, b) in [(&x, &zero), (&zero, &x), (&x, &Rotate3d(1e300, 0., 0., 0.))] {
            assert_eq!(
                interpolate_function(a, b, 0.25),
                Rotate3d(1., 0., 0., if *a == x { 540. } else { 180. })
            );
        }
        assert_eq!(
            interpolate_function(&RotateX(0.), &zero, 0.5),
            Rotate3d(0., 0., 1., 0.)
        );
        assert_eq!(
            interpolate_function(&x, &Rotate3d(1e300, 0., 0., 360.), 0.5),
            Rotate3d(1., 0., 0., 540.)
        );
        assert!(matches!(
            interpolate_function(&x, &Rotate3d(-1., 0., 0., 90.), 0.5),
            TransformFunction::Matrix3d(_)
        ));
    }

    #[test]
    fn weighted_angle_in_matching_rotate3d() {
        let rotation = |angle| TransformFunction::Rotate3d(0.0, 0.0, 1.0, angle);
        let TransformFunction::Rotate3d(x, y, z, angle) = interpolate_function(
            &rotation(1.0),
            &rotation(2.0_f32.powi(-54)),
            1.0_f64.next_down(),
        ) else {
            panic!("expected matching rotate3d functions to produce rotate3d");
        };
        assert_eq!([x, y, z], [0.0, 0.0, 1.0]);
        assert_eq!(angle.to_bits(), 0x2540_0000);
    }

    #[test]
    fn weighted_translation_in_matching_matrices() {
        let check = |translation: fn(f64) -> TransformFunction| {
            let start = translation(1.0);
            let end = translation(2.0_f64.powi(-54));
            let expected = translation(3.0 * 2.0_f64.powi(-54));
            assert_eq!(
                interpolate(
                    &CssValue::TransformList(vec![start]),
                    &CssValue::TransformList(vec![end]),
                    1.0_f64.next_down(),
                    "transform"
                ),
                Some(CssValue::TransformList(vec![expected]))
            );
        };
        check(|x| {
            let mut m = elidex_plugin::transform_math::IDENTITY;
            m[4] = x;
            TransformFunction::Matrix(m)
        });
        check(|x| {
            let mut m = elidex_plugin::transform_math::IDENTITY_4X4;
            m[12] = x;
            TransformFunction::Matrix3d(m)
        });
    }

    #[test]
    fn weighted_output_preserves_subnormals_and_handles_overflow() {
        assert_eq!(lerp(0.0, f32::from_bits(2), 0.5).to_bits(), 1);
        assert_eq!(lerp(0.0, f32::MAX, 2.0), 0.0);
    }

    #[test]
    fn interpolate_numbers() {
        let from = CssValue::Number(0.0);
        let to = CssValue::Number(1.0);
        assert_eq!(
            interpolate(&from, &to, 0.5, ""),
            Some(CssValue::Number(0.5))
        );
    }

    #[test]
    fn interpolation_preserves_progress_until_property_output() {
        let before_half = 0.5 - 2.0_f64.powi(-28);
        assert_eq!(
            interpolate(
                &CssValue::Number(1.0),
                &CssValue::Number(-1.0),
                before_half,
                "opacity"
            ),
            Some(CssValue::Number(2.0_f32.powi(-27)))
        );
        assert_eq!(
            interpolate(
                &CssValue::Integer(0),
                &CssValue::Integer(1),
                before_half,
                "order"
            ),
            Some(CssValue::Integer(0))
        );
    }

    #[test]
    fn integer_rounding_and_storage_bounds() {
        for (a, b, p, expected) in [
            (0, 1, 0.5_f64.next_down(), 0),
            (0, 1, 0.5_f64.next_up(), 1),
            (0, -3, 0.5, -1),
            (0, i32::MAX, 2.0, i32::MAX),
            (0, i32::MIN, 2.0, i32::MIN),
        ] {
            assert_eq!(
                interpolate(&CssValue::Integer(a), &CssValue::Integer(b), p, "order"),
                Some(CssValue::Integer(expected))
            );
        }
    }

    #[test]
    fn interpolate_lengths_px() {
        let from = CssValue::Length(10.0, LengthUnit::Px);
        let to = CssValue::Length(20.0, LengthUnit::Px);
        assert_eq!(
            interpolate(&from, &to, 0.5, ""),
            Some(CssValue::Length(15.0, LengthUnit::Px))
        );
    }

    #[test]
    fn interpolate_lengths_em() {
        let from = CssValue::Length(1.0, LengthUnit::Em);
        let to = CssValue::Length(3.0, LengthUnit::Em);
        assert_eq!(
            interpolate(&from, &to, 0.25, ""),
            Some(CssValue::Length(1.5, LengthUnit::Em))
        );
    }

    #[test]
    fn interpolate_percentages() {
        let from = CssValue::Percentage(0.0);
        let to = CssValue::Percentage(100.0);
        assert_eq!(
            interpolate(&from, &to, 0.5, ""),
            Some(CssValue::Percentage(50.0))
        );
    }

    #[test]
    fn interpolate_colors() {
        let from = CssValue::Color(CssColor::BLACK);
        let to = CssValue::Color(CssColor::WHITE);
        let result = interpolate(&from, &to, 0.5, "");
        let Some(CssValue::Color(c)) = result else {
            panic!("expected Color, got {result:?}");
        };
        assert_eq!(c.r, 128);
        assert_eq!(c.g, 128);
        assert_eq!(c.b, 128);
        assert_eq!(c.a, 255);
    }

    #[test]
    fn interpolate_colors_with_alpha() {
        // With premultiplied alpha: from is fully transparent red, to is opaque red.
        // At t=0.5: alpha=0.5, premul_r=lerp(0, 255, 0.5)=127.5, unpremul_r=127.5/0.5=255
        let from = CssColor::new(255, 0, 0, 0);
        let to = CssColor::new(255, 0, 0, 255);
        let result = interpolate_color(&from, &to, 0.5);
        assert_eq!(result.a, 128);
        assert_eq!(result.r, 255); // red stays 255 with premultiplied
    }

    #[test]
    fn interpolate_time() {
        let from = CssValue::Time(0.0);
        let to = CssValue::Time(1.0);
        assert_eq!(interpolate(&from, &to, 0.5, ""), Some(CssValue::Time(0.5)));
    }

    #[test]
    fn list_style_position_is_discrete() {
        let property = "list-style-position";
        assert!(is_animatable(property));
        let from = CssValue::Keyword("outside".into());
        let to = CssValue::Keyword("inside".into());
        assert_eq!(
            interpolate(&from, &to, 0.49, property).as_ref(),
            Some(&from)
        );
        assert_eq!(interpolate(&from, &to, 0.5, property).as_ref(), Some(&to));
    }

    #[test]
    fn interpolate_keywords_discrete() {
        let from = CssValue::Keyword("block".into());
        let to = CssValue::Keyword("none".into());
        // Before 50%: from
        assert_eq!(
            interpolate(&from, &to, 0.3, ""),
            Some(CssValue::Keyword("block".into()))
        );
        // At/after 50%: to
        assert_eq!(
            interpolate(&from, &to, 0.5, ""),
            Some(CssValue::Keyword("none".into()))
        );
    }

    #[test]
    fn interpolate_auto_discrete() {
        let from = CssValue::Auto;
        let to = CssValue::Length(100.0, LengthUnit::Px);
        assert_eq!(interpolate(&from, &to, 0.3, ""), Some(CssValue::Auto));
        assert_eq!(
            interpolate(&from, &to, 0.7, ""),
            Some(CssValue::Length(100.0, LengthUnit::Px))
        );
    }

    #[test]
    fn is_animatable_properties() {
        assert!(is_animatable("opacity"));
        assert!(is_animatable("color"));
        assert!(is_animatable("width"));
        assert!(is_animatable("margin-top"));
        assert!(is_animatable("flex-basis"));
        assert!(is_animatable("font-style"));
        assert!(is_animatable("list-style-type"));
        assert!(is_animatable("top"));
        assert!(is_animatable("z-index"));
        assert!(is_animatable("border-top-left-radius"));
        // Newly added properties
        assert!(is_animatable("outline-color"));
        assert!(is_animatable("outline-width"));
        assert!(is_animatable("outline-offset"));
        assert!(is_animatable("text-indent"));
        assert!(is_animatable("column-count"));
        assert!(is_animatable("column-width"));
        assert!(is_animatable("column-rule-color"));
        assert!(is_animatable("column-rule-width"));
        assert!(is_animatable("tab-size"));
        // Non-animatable
        assert!(!is_animatable("display"));
        assert!(!is_animatable("position"));
        assert!(!is_animatable("text-align"));
    }

    #[test]
    fn is_animatable_matches_constant() {
        // Verify is_animatable() returns true for every entry in ANIMATABLE_PROPERTIES
        // and false for known non-animatable properties.
        for &prop in ANIMATABLE_PROPERTIES {
            assert!(is_animatable(prop), "{prop} should be animatable");
        }
        assert!(!is_animatable("display"));
        assert!(!is_animatable("position"));
        assert!(!is_animatable("text-align"));
        assert!(!is_animatable("border-spacing"));
        // Verify specific properties are animatable.
        assert!(is_animatable("top"));
        assert!(is_animatable("z-index"));
        assert!(is_animatable("border-top-left-radius"));
        assert!(is_animatable("outline-color"));
        assert!(is_animatable("column-rule-color"));
    }

    #[test]
    fn interpolate_transparent_colors() {
        // Both fully transparent → should produce transparent
        let from = CssColor::new(255, 0, 0, 0);
        let to = CssColor::new(0, 255, 0, 0);
        let result = interpolate_color(&from, &to, 0.5);
        assert_eq!(result.a, 0);
    }

    #[test]
    fn transform_is_animatable() {
        assert!(is_animatable("transform"));
        assert!(is_animatable("perspective"));
    }

    #[test]
    fn primitive_pairing_preserves_percentage_translation_and_later_spin() {
        use TransformFunction::{Rotate, Translate, TranslateX, TranslateY};
        let from = CssValue::TransformList(vec![TranslateX(CssValue::Percentage(80.)), Rotate(0.)]);
        let to = CssValue::TransformList(vec![TranslateY(CssValue::Percentage(40.)), Rotate(720.)]);
        for (a, b) in [(&from, &to), (&to, &from)] {
            assert_eq!(
                interpolate(a, b, 0.5, "transform"),
                Some(CssValue::TransformList(vec![
                    Translate(CssValue::Percentage(40.), CssValue::Percentage(20.)),
                    Rotate(360.)
                ]))
            );
        }
    }

    #[test]
    fn primitive_pairing_pads_each_function_after_the_end_of_a_list() {
        use TransformFunction::{PerspectiveFunc, Rotate};
        let none = CssValue::Keyword("none".into());
        let target = CssValue::TransformList(vec![PerspectiveFunc(200.), Rotate(720.)]);
        for (from, to, t) in [(&none, &target, 0.25), (&target, &none, 0.75)] {
            let Some(CssValue::TransformList(sample)) = interpolate(from, to, t, "transform")
            else {
                panic!("missing transform list")
            };
            assert_eq!(sample.len(), 2);
            assert_eq!(sample[1], Rotate(180.));
            let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&sample[0]);
            assert!((matrix[11] + 0.25 / 200.).abs() < 1e-12);
        }
    }

    #[test]
    fn primitive_pairing_rejects_singular_matrix_padded_from_none() {
        let none = CssValue::Keyword("none".into());
        let singular =
            CssValue::TransformList(vec![TransformFunction::Matrix([1., 2., 1., 2., 0., 0.])]);
        for (a, b) in [(&none, &singular), (&singular, &none)] {
            assert!(!transform_transitionable(a, b));
            for t in [0.49, 0.5, 0.51] {
                assert_eq!(
                    interpolate(a, b, t, "transform").as_ref(),
                    Some(if t < 0.5 { a } else { b })
                );
            }
        }
    }

    #[test]
    fn interpolate_matching_translate() {
        let from = CssValue::TransformList(vec![TransformFunction::Translate(
            CssValue::Length(0.0, LengthUnit::Px),
            CssValue::Length(0.0, LengthUnit::Px),
        )]);
        let to = CssValue::TransformList(vec![TransformFunction::Translate(
            CssValue::Length(100.0, LengthUnit::Px),
            CssValue::Length(200.0, LengthUnit::Px),
        )]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &result {
            assert_eq!(funcs.len(), 1);
            if let TransformFunction::Translate(CssValue::Length(x, _), CssValue::Length(y, _)) =
                &funcs[0]
            {
                assert!((x - 50.0).abs() < 0.01, "x={x}");
                assert!((y - 100.0).abs() < 0.01, "y={y}");
            } else {
                panic!("expected Translate with lengths");
            }
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_matching_rotate() {
        let from = CssValue::TransformList(vec![TransformFunction::Rotate(0.0)]);
        let to = CssValue::TransformList(vec![TransformFunction::Rotate(90.0)]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &result {
            if let TransformFunction::Rotate(d) = &funcs[0] {
                assert!((*d - 45.0).abs() < 0.01, "d={d}");
            } else {
                panic!("expected Rotate");
            }
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_matching_scale() {
        let from = CssValue::TransformList(vec![TransformFunction::Scale(1.0, 1.0)]);
        let to = CssValue::TransformList(vec![TransformFunction::Scale(3.0, 5.0)]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &result {
            if let TransformFunction::Scale(sx, sy) = &funcs[0] {
                assert!((*sx - 2.0).abs() < 0.01);
                assert!((*sy - 3.0).abs() < 0.01);
            } else {
                panic!("expected Scale");
            }
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_matching_multi_function() {
        // translate(0) rotate(0) → translate(100px) rotate(90deg)
        let from = CssValue::TransformList(vec![
            TransformFunction::Translate(
                CssValue::Length(0.0, LengthUnit::Px),
                CssValue::Length(0.0, LengthUnit::Px),
            ),
            TransformFunction::Rotate(0.0),
        ]);
        let to = CssValue::TransformList(vec![
            TransformFunction::Translate(
                CssValue::Length(100.0, LengthUnit::Px),
                CssValue::Length(0.0, LengthUnit::Px),
            ),
            TransformFunction::Rotate(90.0),
        ]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &result {
            assert_eq!(funcs.len(), 2);
            // Both functions should be interpolated individually
            assert!(matches!(&funcs[0], TransformFunction::Translate(..)));
            assert!(matches!(&funcs[1], TransformFunction::Rotate(_)));
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_mismatched_uses_decomposition() {
        // translate(100px) vs rotate(90deg) → must use matrix decomposition
        let from = CssValue::TransformList(vec![TransformFunction::Translate(
            CssValue::Length(100.0, LengthUnit::Px),
            CssValue::Length(0.0, LengthUnit::Px),
        )]);
        let to = CssValue::TransformList(vec![TransformFunction::Rotate(90.0)]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &result {
            assert_eq!(funcs.len(), 1);
            assert!(matches!(&funcs[0], TransformFunction::Matrix(_)));
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_none_to_transform() {
        // none → rotate(90deg)
        let from = CssValue::Keyword("none".into());
        let to = CssValue::TransformList(vec![TransformFunction::Rotate(90.0)]);
        let result = interpolate(&from, &to, 0.5, "transform").unwrap();
        // The empty list is padded with the identity rotation.
        if let CssValue::TransformList(funcs) = &result {
            assert_eq!(funcs, &[TransformFunction::Rotate(45.)]);
        } else {
            panic!("expected TransformList");
        }
    }

    #[test]
    fn interpolate_transform_at_endpoints() {
        let from = CssValue::TransformList(vec![TransformFunction::Scale(1.0, 1.0)]);
        let to = CssValue::TransformList(vec![TransformFunction::Scale(2.0, 2.0)]);
        // t=0 → from
        let r0 = interpolate(&from, &to, 0.0, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &r0 {
            if let TransformFunction::Scale(sx, _) = &funcs[0] {
                assert!((*sx - 1.0).abs() < 0.01);
            }
        }
        // t=1 → to
        let r1 = interpolate(&from, &to, 1.0, "transform").unwrap();
        if let CssValue::TransformList(funcs) = &r1 {
            if let TransformFunction::Scale(sx, _) = &funcs[0] {
                assert!((*sx - 2.0).abs() < 0.01);
            }
        }
    }
}
