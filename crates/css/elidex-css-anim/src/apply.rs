//! Apply animated CSS values to `ComputedStyle` fields.
//!
//! Maps property names to the corresponding `ComputedStyle` fields,
//! applying interpolated values from active transitions and animations.

use elidex_plugin::{
    ComputedStyle, CssColor, CssValue, Dimension, FlexBasis, FontStyle, Gap, LengthUnit,
    LineHeight, ListStylePosition, ListStyleType, VerticalAlign, Visibility,
};

/// Range of an animated property backed by a computed dimension.
pub(crate) fn dimension_range(property: &str) -> Option<elidex_plugin::css_resolve::LengthRange> {
    use elidex_plugin::css_resolve::LengthRange;
    match property {
        "width" | "min-width" | "max-width" | "height" | "min-height" | "max-height"
        | "flex-basis" | "padding-left" | "padding-top" | "padding-right" | "padding-bottom"
        | "column-width" | "column-gap" | "row-gap" => Some(LengthRange::NonNegative),
        "margin-left" | "margin-right" | "margin-top" | "margin-bottom" | "left" | "top"
        | "right" | "bottom" => Some(LengthRange::All),
        _ => None,
    }
}

/// Apply an animated value to the corresponding `ComputedStyle` field.
///
/// Only handles animatable properties (those listed in [`crate::interpolate::is_animatable`]).
/// Unknown or non-animatable properties are silently ignored.
#[allow(clippy::too_many_lines)]
pub fn apply_animated_value(style: &mut ComputedStyle, property: &str, value: &CssValue) {
    match property {
        "transform" => {
            if let CssValue::TransformList(funcs) = value {
                style.transform.clone_from(funcs);
                style.has_transform = !funcs.is_empty();
            } else if let CssValue::Keyword(k) = value {
                if k == "none" {
                    style.transform.clear();
                    style.has_transform = false;
                }
            }
        }
        "perspective" => {
            if let CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) = value {
                if v.is_finite() && *v >= 0.0 {
                    style.perspective = Some(*v);
                    style.has_perspective = true;
                }
            } else if let CssValue::Keyword(k) = value {
                if k == "none" {
                    style.perspective = None;
                    style.has_perspective = false;
                }
            }
        }
        "opacity" => {
            if let CssValue::Number(n) = value {
                if n.is_finite() {
                    style.opacity = n.clamp(0.0, 1.0);
                }
            }
        }
        "color" => {
            if let CssValue::Color(c) = value {
                style.color = *c;
            }
        }
        "background-position" | "background-size" => {
            crate::interpolate::layers::apply(style, property, value);
        }
        "background-color" => {
            if let CssValue::Color(c) = value {
                style.background_color = *c;
            }
        }
        "border-top-color" => apply_color(&mut style.border_top.color, value),
        "border-right-color" => apply_color(&mut style.border_right.color, value),
        "border-bottom-color" => apply_color(&mut style.border_bottom.color, value),
        "border-left-color" => apply_color(&mut style.border_left.color, value),
        "width" => apply_dimension(&mut style.width, value),
        "height" => apply_dimension(&mut style.height, value),
        "min-width" => apply_dimension(&mut style.min_width, value),
        "min-height" => apply_dimension(&mut style.min_height, value),
        "max-width" => apply_dimension(&mut style.max_width, value),
        "max-height" => apply_dimension(&mut style.max_height, value),
        "margin-top" => apply_dimension(&mut style.margin_top, value),
        "margin-right" => apply_dimension(&mut style.margin_right, value),
        "margin-bottom" => apply_dimension(&mut style.margin_bottom, value),
        "margin-left" => apply_dimension(&mut style.margin_left, value),
        "padding-top" => apply_dimension(&mut style.padding.top, value),
        "padding-right" => apply_dimension(&mut style.padding.right, value),
        "padding-bottom" => apply_dimension(&mut style.padding.bottom, value),
        "padding-left" => apply_dimension(&mut style.padding.left, value),
        "border-top-width" => apply_px(&mut style.border_top.width, value),
        "border-right-width" => apply_px(&mut style.border_right.width, value),
        "border-bottom-width" => apply_px(&mut style.border_bottom.width, value),
        "border-left-width" => apply_px(&mut style.border_left.width, value),
        "font-size" => {
            if let CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) = value {
                if v.is_finite() {
                    // CSS Fonts §4: font-size must be non-negative.
                    style.font_size = v.max(0.0);
                }
            }
        }
        "font-weight" => {
            if let CssValue::Number(v) = value {
                let clamped = if v.is_finite() {
                    v.clamp(1.0, 1000.0)
                } else {
                    400.0
                };
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    style.font_weight = clamped as u16;
                }
            }
        }
        "letter-spacing" => apply_optional_px(&mut style.letter_spacing, value),
        "word-spacing" => apply_optional_px(&mut style.word_spacing, value),
        "line-height" => {
            if let CssValue::Length(v, LengthUnit::Px) = value {
                if v.is_finite() {
                    style.line_height = LineHeight::Px(*v);
                }
            } else if let CssValue::Number(v) = value {
                if v.is_finite() {
                    style.line_height = LineHeight::Number(*v);
                }
            } else if matches!(value, CssValue::Keyword(k) if k == "normal") {
                style.line_height = LineHeight::Normal;
            }
        }
        "border-radius" => {
            if let CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) = value {
                if v.is_finite() {
                    let r = v.max(0.0);
                    style.border_radii = [r; 4];
                }
            }
        }
        "border-top-left-radius" => apply_px(&mut style.border_radii[0], value),
        "border-top-right-radius" => apply_px(&mut style.border_radii[1], value),
        "border-bottom-right-radius" => apply_px(&mut style.border_radii[2], value),
        "border-bottom-left-radius" => apply_px(&mut style.border_radii[3], value),
        "row-gap" => apply_gap(&mut style.row_gap, value),
        // CSS Multicol 1 §§3.1–3.2, 4.2, 4.4. Rule widths arrive in
        // computed pixels, including inherited and implicit endpoints.
        "column-width" => apply_dimension(&mut style.column_width, value),
        "column-count" => match value {
            CssValue::Auto => style.column_count = None,
            CssValue::Integer(n) => style.column_count = Some((*n).max(1).unsigned_abs()),
            _ => {}
        },
        "column-rule-color" => apply_color(&mut style.column_rule_color, value),
        "column-rule-width" => apply_px(&mut style.column_rule_width, value),
        "column-gap" => apply_gap(&mut style.column_gap, value),
        "flex-basis" => apply_flex_basis(&mut style.flex_basis, value),
        "flex-grow" => apply_non_negative_number(&mut style.flex_grow, value),
        "flex-shrink" => apply_non_negative_number(&mut style.flex_shrink, value),
        "order" => {
            if let CssValue::Integer(v) = value {
                style.order = *v;
            }
        }
        "top" => apply_dimension(&mut style.top, value),
        "right" => apply_dimension(&mut style.right, value),
        "bottom" => apply_dimension(&mut style.bottom, value),
        "left" => apply_dimension(&mut style.left, value),
        "z-index" => {
            if let CssValue::Integer(v) = value {
                style.z_index = Some(*v);
            } else if matches!(value, CssValue::Auto) {
                style.z_index = None;
            }
        }
        "pointer-events" => {
            elidex_plugin::resolve_keyword!(
                value,
                style.pointer_events,
                elidex_plugin::PointerEvents
            );
        }
        "visibility" => {
            if let CssValue::Keyword(kw) = value {
                if let Some(v) = Visibility::from_keyword(kw) {
                    style.visibility = v;
                }
            }
        }
        "text-decoration-color" => {
            if let CssValue::Color(c) = value {
                style.text_decoration_color = Some(*c);
            }
        }
        "font-style" => {
            if let CssValue::Keyword(kw) = value {
                if let Some(v) = FontStyle::from_keyword(kw) {
                    style.font_style = v;
                }
            }
        }
        "list-style-position" => {
            elidex_plugin::resolve_keyword!(value, style.list_style_position, ListStylePosition);
        }
        "list-style-type" => {
            if let CssValue::Keyword(kw) = value {
                if let Some(v) = ListStyleType::from_keyword(kw) {
                    style.list_style_type = v;
                }
            }
        }
        "vertical-align" => {
            if let CssValue::Length(v, LengthUnit::Px) = value {
                style.vertical_align = VerticalAlign::Length(*v);
            } else if let CssValue::Percentage(p) = value {
                style.vertical_align = VerticalAlign::Percentage(*p);
            } else if let CssValue::Keyword(k) = value {
                if let Some(align) = VerticalAlign::from_keyword(k) {
                    style.vertical_align = align;
                }
            }
        }
        _ => {}
    }
}

fn apply_color(field: &mut CssColor, value: &CssValue) {
    if let CssValue::Color(c) = value {
        *field = *c;
    }
}

fn apply_dimension(field: &mut Dimension, value: &CssValue) {
    match value {
        CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) if v.is_finite() => {
            *field = Dimension::Length(f64::from(*v));
        }
        CssValue::Percentage(p) if p.is_finite() => {
            *field = Dimension::Percentage(f64::from(*p));
        }
        CssValue::ComputedLength(dim) => field.clone_from(dim),
        CssValue::Auto => {
            *field = Dimension::Auto;
        }
        _ => {}
    }
}

fn apply_gap(field: &mut Gap, value: &CssValue) {
    if matches!(value, CssValue::Keyword(k) if k == "normal") {
        *field = Gap::Normal;
    } else {
        let mut size = Dimension::Auto;
        apply_dimension(&mut size, value);
        if size != Dimension::Auto {
            *field = Gap::Value(size);
        }
    }
}

fn apply_flex_basis(field: &mut FlexBasis, value: &CssValue) {
    match value {
        CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) if v.is_finite() => {
            *field = FlexBasis::Length(f64::from(*v));
        }
        CssValue::Percentage(p) if p.is_finite() => {
            *field = FlexBasis::Percentage(f64::from(*p));
        }
        CssValue::ComputedLength(dim) => *field = FlexBasis::from(dim.clone()),
        CssValue::Auto => {
            *field = FlexBasis::Auto;
        }
        CssValue::Keyword(k) if k == "auto" => *field = FlexBasis::Auto,
        CssValue::Keyword(k) if k == "content" => {
            *field = FlexBasis::Content;
        }
        _ => {}
    }
}

fn apply_px(field: &mut f32, value: &CssValue) {
    if let CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) = value {
        if v.is_finite() {
            *field = v.max(0.0);
        }
    }
}

fn apply_optional_px(field: &mut Option<f32>, value: &CssValue) {
    if let CssValue::Length(v, LengthUnit::Px) | CssValue::Number(v) = value {
        if v.is_finite() {
            *field = Some(*v);
        }
    } else if matches!(value, CssValue::Keyword(k) if k == "normal") {
        *field = None;
    }
}

fn apply_non_negative_number(field: &mut f32, value: &CssValue) {
    if let CssValue::Number(v) = value {
        if v.is_finite() {
            *field = v.max(0.0);
        }
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn minimum_size_distinguishes_auto_from_zero() {
        let mut style = ComputedStyle::default();
        assert_eq!(style.min_width, Dimension::Auto);
        assert_eq!(style.min_height, Dimension::Auto);
        for property in ["min-width", "min-height"] {
            apply_animated_value(&mut style, property, &CssValue::Length(0., LengthUnit::Px));
        }
        assert_eq!(style.min_width, Dimension::ZERO);
        assert_eq!(style.min_height, Dimension::ZERO);
        for property in ["min-width", "min-height"] {
            apply_animated_value(&mut style, property, &CssValue::Auto);
        }
        assert_eq!(style.min_width, Dimension::Auto);
        assert_eq!(style.min_height, Dimension::Auto);
    }

    #[test]
    fn apply_opacity() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "opacity", &CssValue::Number(0.5));
        assert!((style.opacity - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_opacity_clamp() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "opacity", &CssValue::Number(1.5));
        assert!((style.opacity - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_color_value() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "color", &CssValue::Color(CssColor::RED));
        assert_eq!(style.color, CssColor::RED);
    }

    #[test]
    fn apply_width() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "width",
            &CssValue::Length(200.0, LengthUnit::Px),
        );
        assert_eq!(style.width, Dimension::Length(200.0));
    }

    #[test]
    fn apply_margin() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "margin-top",
            &CssValue::Length(10.0, LengthUnit::Px),
        );
        assert_eq!(style.margin_top, Dimension::Length(10.0));
    }

    #[test]
    fn apply_font_size() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "font-size",
            &CssValue::Length(24.0, LengthUnit::Px),
        );
        assert!((style.font_size - 24.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_visibility() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "visibility",
            &CssValue::Keyword("hidden".into()),
        );
        assert_eq!(style.visibility, Visibility::Hidden);
    }

    #[test]
    fn apply_unknown_property_ignored() {
        let mut style = ComputedStyle::default();
        let before = style.clone();
        apply_animated_value(&mut style, "display", &CssValue::Keyword("flex".into()));
        assert_eq!(style, before);
    }

    #[test]
    fn apply_flex_grow() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "flex-grow", &CssValue::Number(2.0));
        assert!((style.flex_grow - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_font_weight_non_finite_defaults_to_400() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "font-weight", &CssValue::Number(f32::NAN));
        assert_eq!(style.font_weight, 400);
        apply_animated_value(&mut style, "font-weight", &CssValue::Number(f32::INFINITY));
        assert_eq!(style.font_weight, 400);
        apply_animated_value(
            &mut style,
            "font-weight",
            &CssValue::Number(f32::NEG_INFINITY),
        );
        assert_eq!(style.font_weight, 400);
    }

    #[test]
    fn apply_font_weight_clamps() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "font-weight", &CssValue::Number(1500.0));
        assert_eq!(style.font_weight, 1000);
        apply_animated_value(&mut style, "font-weight", &CssValue::Number(-10.0));
        assert_eq!(style.font_weight, 1);
    }

    #[test]
    fn apply_flex_grow_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.flex_grow = 1.0;
        apply_animated_value(&mut style, "flex-grow", &CssValue::Number(f32::NAN));
        assert!((style.flex_grow - 1.0).abs() < f32::EPSILON);
        apply_animated_value(&mut style, "flex-grow", &CssValue::Number(f32::INFINITY));
        assert!((style.flex_grow - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_letter_spacing_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.letter_spacing = Some(1.0);
        apply_animated_value(
            &mut style,
            "letter-spacing",
            &CssValue::Length(f32::NAN, LengthUnit::Px),
        );
        assert_eq!(style.letter_spacing, Some(1.0));
    }

    #[test]
    fn apply_opacity_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.opacity = 0.5;
        apply_animated_value(&mut style, "opacity", &CssValue::Number(f32::NAN));
        assert!((style.opacity - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_font_size_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.font_size = 16.0;
        apply_animated_value(
            &mut style,
            "font-size",
            &CssValue::Length(f32::NAN, LengthUnit::Px),
        );
        assert!((style.font_size - 16.0).abs() < f32::EPSILON);
    }

    #[test]
    fn apply_line_height_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.line_height = LineHeight::Px(20.0);
        apply_animated_value(
            &mut style,
            "line-height",
            &CssValue::Length(f32::NAN, LengthUnit::Px),
        );
        assert_eq!(style.line_height, LineHeight::Px(20.0));

        apply_animated_value(&mut style, "line-height", &CssValue::Number(f32::INFINITY));
        assert_eq!(style.line_height, LineHeight::Px(20.0));
    }

    #[test]
    fn apply_padding_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.padding.top = Dimension::Length(10.0);
        apply_animated_value(
            &mut style,
            "padding-top",
            &CssValue::Length(f32::NAN, LengthUnit::Px),
        );
        assert_eq!(style.padding.top, Dimension::Length(10.0));
    }

    #[test]
    fn apply_width_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.width = Dimension::Length(100.0);
        apply_animated_value(
            &mut style,
            "width",
            &CssValue::Length(f32::NAN, LengthUnit::Px),
        );
        assert_eq!(style.width, Dimension::Length(100.0));
    }

    #[test]
    fn apply_width_percentage_nan_ignored() {
        let mut style = ComputedStyle::default();
        style.width = Dimension::Percentage(50.0);
        apply_animated_value(&mut style, "width", &CssValue::Percentage(f32::INFINITY));
        assert_eq!(style.width, Dimension::Percentage(50.0));
    }

    #[test]
    fn apply_letter_spacing_number() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "letter-spacing", &CssValue::Number(2.0));
        assert_eq!(style.letter_spacing, Some(2.0));
    }

    #[test]
    fn apply_border_radius() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "border-radius",
            &CssValue::Length(8.0, LengthUnit::Px),
        );
        assert_eq!(style.border_radii, [8.0; 4]);
    }

    #[test]
    fn gap_normal_is_discrete_and_does_not_start_a_length_transition() {
        use crate::interpolate::{interpolate, transitionable_pair};
        let normal = CssValue::Keyword("normal".into());
        let px = CssValue::Length(8., LengthUnit::Px);
        let mut style = ComputedStyle::default();
        for property in ["column-gap", "row-gap"] {
            assert!(!transitionable_pair(property, &normal, &px));
            assert!(!transitionable_pair(property, &px, &normal));
            for (time, expected) in [(0.49, &normal), (0.5, &px)] {
                let sample = interpolate(&normal, &px, time, property).unwrap();
                assert_eq!(&sample, expected);
                apply_animated_value(&mut style, property, &sample);
                let gap = if property == "column-gap" {
                    &style.column_gap
                } else {
                    &style.row_gap
                };
                assert_eq!(&gap.to_css_value(), expected);
            }
        }
    }

    #[test]
    fn apply_flex_basis() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "flex-basis",
            &CssValue::Length(100.0, LengthUnit::Px),
        );
        assert_eq!(style.flex_basis, FlexBasis::Length(100.0));
    }

    #[test]
    fn apply_flex_basis_percentage() {
        let mut style = ComputedStyle::default();
        apply_animated_value(&mut style, "flex-basis", &CssValue::Percentage(50.0));
        assert_eq!(style.flex_basis, FlexBasis::Percentage(50.0));
    }

    #[test]
    fn apply_font_style() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "font-style",
            &CssValue::Keyword("italic".into()),
        );
        assert_eq!(style.font_style, FontStyle::Italic);
    }

    #[test]
    fn apply_transform() {
        use elidex_plugin::TransformFunction;
        let mut style = ComputedStyle::default();
        let funcs = vec![TransformFunction::Rotate(45.0)];
        apply_animated_value(
            &mut style,
            "transform",
            &CssValue::TransformList(funcs.clone()),
        );
        assert_eq!(style.transform, funcs);
        assert!(style.has_transform);

        // Apply none
        apply_animated_value(&mut style, "transform", &CssValue::Keyword("none".into()));
        assert!(style.transform.is_empty());
        assert!(!style.has_transform);
    }

    #[test]
    fn apply_perspective() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "perspective",
            &CssValue::Length(500.0, LengthUnit::Px),
        );
        assert_eq!(style.perspective, Some(500.0));
        assert!(style.has_perspective);
    }

    #[test]
    fn apply_list_style_position() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "list-style-position",
            &CssValue::Keyword("inside".into()),
        );
        assert_eq!(style.list_style_position, ListStylePosition::Inside);
    }

    #[test]
    fn apply_list_style_type() {
        let mut style = ComputedStyle::default();
        apply_animated_value(
            &mut style,
            "list-style-type",
            &CssValue::Keyword("square".into()),
        );
        assert_eq!(style.list_style_type, ListStyleType::Square);
    }
}

#[cfg(test)]
mod coverage;
