//! Exercise the complete transition inventory against actual style writes.
use super::*;
use crate::interpolate::{interpolate, ANIMATABLE_PROPERTIES};
use elidex_plugin::{PointerEvents, TransformFunction};

#[test]
fn advertised_samples_reach_their_style_fields() {
    use elidex_plugin::background::{
        BackgroundList, BackgroundLists, BgPosition, BgPositionAxis, BgSize,
    };
    let keyword = |s: &str| CssValue::Keyword(s.into());
    let number = (CssValue::Number(6.), CssValue::Number(10.));
    let integer = (CssValue::Integer(6), CssValue::Integer(10));
    let mut remaining = ANIMATABLE_PROPERTIES
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(remaining.len(), ANIMATABLE_PROPERTIES.len());
    let mut check = |name: &str, (from, to): &(CssValue, CssValue), set: fn(&mut ComputedStyle)| {
        assert!(
            remaining.remove(name),
            "unlisted or duplicate fixture: {name}"
        );
        let progress = if matches!(to, CssValue::Color(_) | CssValue::Keyword(_)) {
            1.
        } else {
            0.5
        };
        let sample = interpolate(from, to, progress, name).unwrap();
        let mut actual = ComputedStyle::default();
        let mut expected = actual.clone();
        set(&mut expected);
        assert!(actual != expected, "ineffective fixture for {name}");
        apply_animated_value(&mut actual, name, &sample);
        assert!(actual == expected, "incorrect write for {name}: {sample:?}");
    };
    check_lengths(&mut check);
    check_colors(&mut check);
    check("order", &integer, |s| s.order = 8);
    check("z-index", &integer, |s| s.z_index = Some(8));
    check("font-weight", &number, |s| s.font_weight = 8);
    check("column-count", &integer, |s| s.column_count = Some(8));
    check("flex-grow", &number, |s| s.flex_grow = 8.);
    check("flex-shrink", &number, |s| s.flex_shrink = 8.);
    check(
        "opacity",
        &(CssValue::Number(0.25), CssValue::Number(0.75)),
        |s| s.opacity = 0.5,
    );
    check("pointer-events", &(keyword("auto"), keyword("none")), |s| {
        s.pointer_events = PointerEvents::None;
    });
    check(
        "visibility",
        &(keyword("visible"), keyword("hidden")),
        |s| s.visibility = Visibility::Hidden,
    );
    check("font-style", &(keyword("normal"), keyword("italic")), |s| {
        s.font_style = FontStyle::Italic;
    });
    check(
        "list-style-position",
        &(keyword("outside"), keyword("inside")),
        |s| s.list_style_position = ListStylePosition::Inside,
    );
    check(
        "list-style-type",
        &(keyword("disc"), keyword("decimal")),
        |s| s.list_style_type = ListStyleType::Decimal,
    );
    let layer = |v| CssValue::SpaceList(vec![CssValue::Percentage(v); 2]);
    let endpoints = (layer(10.), layer(30.));
    check("background-position", &endpoints, |s| {
        s.background_lists = Some(std::sync::Arc::new(BackgroundLists {
            positions: BackgroundList::single(BgPosition {
                x: BgPositionAxis::Percentage(20.),
                y: BgPositionAxis::Percentage(20.),
            }),
            ..BackgroundLists::initial().clone()
        }));
    });
    check("background-size", &endpoints, |s| {
        let axis = Some(BgPositionAxis::Percentage(20.));
        s.background_lists = Some(std::sync::Arc::new(BackgroundLists {
            sizes: BackgroundList::single(BgSize::Explicit(axis.clone(), axis)),
            ..BackgroundLists::initial().clone()
        }));
    });
    assert!(remaining.is_empty(), "uncovered properties: {remaining:?}");
}

#[test]
fn multicol_samples_round_before_narrowing_and_reset_auto() {
    let mut style = ComputedStyle::default();
    let count = |progress| {
        interpolate(
            &CssValue::Integer(2),
            &CssValue::Integer(3),
            progress,
            "column-count",
        )
        .unwrap()
    };
    for (progress, expected) in [(-4., 1), (0.5 - 2.0_f64.powi(-28), 2), (0.5, 3)] {
        apply_animated_value(&mut style, "column-count", &count(progress));
        assert_eq!(style.column_count, Some(expected));
    }
    apply_animated_value(
        &mut style,
        "column-width",
        &CssValue::Length(10., LengthUnit::Px),
    );
    for name in ["column-count", "column-width"] {
        apply_animated_value(&mut style, name, &CssValue::Auto);
    }
    assert_eq!(style.column_count, None);
    assert_eq!(style.column_width, Dimension::Auto);
}

fn check_lengths(mut check: impl FnMut(&str, &(CssValue, CssValue), fn(&mut ComputedStyle))) {
    let px = |n| CssValue::Length(n, LengthUnit::Px);
    let length = (px(6.), px(10.));
    check("width", &length, |s| s.width = Dimension::Length(8.));
    check("height", &length, |s| s.height = Dimension::Length(8.));
    check("min-width", &length, |s| {
        s.min_width = Dimension::Length(8.);
    });
    check("min-height", &length, |s| {
        s.min_height = Dimension::Length(8.);
    });
    check("max-width", &length, |s| {
        s.max_width = Dimension::Length(8.);
    });
    check("max-height", &length, |s| {
        s.max_height = Dimension::Length(8.);
    });
    check("left", &length, |s| s.left = Dimension::Length(8.));
    check("right", &length, |s| s.right = Dimension::Length(8.));
    check("top", &length, |s| s.top = Dimension::Length(8.));
    check("bottom", &length, |s| s.bottom = Dimension::Length(8.));
    check("row-gap", &length, |s| {
        s.row_gap = elidex_plugin::Gap::Value(Dimension::Length(8.));
    });
    check("column-gap", &length, |s| {
        s.column_gap = elidex_plugin::Gap::Value(Dimension::Length(8.));
    });
    check("column-width", &length, |s| {
        s.column_width = Dimension::Length(8.);
    });
    check("margin-top", &length, |s| {
        s.margin_top = Dimension::Length(8.);
    });
    check("margin-right", &length, |s| {
        s.margin_right = Dimension::Length(8.);
    });
    check("margin-bottom", &length, |s| {
        s.margin_bottom = Dimension::Length(8.);
    });
    check("margin-left", &length, |s| {
        s.margin_left = Dimension::Length(8.);
    });
    check("padding-top", &length, |s| {
        s.padding.top = Dimension::Length(8.);
    });
    check("padding-right", &length, |s| {
        s.padding.right = Dimension::Length(8.);
    });
    check("padding-bottom", &length, |s| {
        s.padding.bottom = Dimension::Length(8.);
    });
    check("padding-left", &length, |s| {
        s.padding.left = Dimension::Length(8.);
    });
    check("border-top-width", &length, |s| s.border_top.width = 8.);
    check("border-right-width", &length, |s| s.border_right.width = 8.);
    check("border-bottom-width", &length, |s| {
        s.border_bottom.width = 8.;
    });
    check("border-left-width", &length, |s| s.border_left.width = 8.);
    check("border-top-left-radius", &length, |s| {
        s.border_radii[0] = 8.;
    });
    check("border-top-right-radius", &length, |s| {
        s.border_radii[1] = 8.;
    });
    check("border-bottom-right-radius", &length, |s| {
        s.border_radii[2] = 8.;
    });
    check("border-bottom-left-radius", &length, |s| {
        s.border_radii[3] = 8.;
    });
    check("border-radius", &length, |s| {
        s.border_radii = [8.; 4];
    });
    check("column-rule-width", &length, |s| s.column_rule_width = 8.);
    check("letter-spacing", &length, |s| s.letter_spacing = Some(8.));
    check("word-spacing", &length, |s| s.word_spacing = Some(8.));
    check("line-height", &length, |s| {
        s.line_height = LineHeight::Px(8.);
    });
    check("vertical-align", &length, |s| {
        s.vertical_align = VerticalAlign::Length(8.);
    });
    check("font-size", &length, |s| s.font_size = 8.);
    check("flex-basis", &length, |s| {
        s.flex_basis = FlexBasis::Length(8.);
    });
    check("perspective", &length, |s| {
        s.perspective = Some(8.);
        s.has_perspective = true;
    });
    let rotate = |n| CssValue::TransformList(vec![TransformFunction::Rotate(n)]);
    check("transform", &(rotate(6.), rotate(10.)), |s| {
        s.transform = vec![TransformFunction::Rotate(8.)];
        s.has_transform = true;
    });
}
fn check_colors(mut check: impl FnMut(&str, &(CssValue, CssValue), fn(&mut ComputedStyle))) {
    let color = (
        CssValue::Color(CssColor::BLUE),
        CssValue::Color(CssColor::RED),
    );
    check("color", &color, |s| s.color = CssColor::RED);
    check("background-color", &color, |s| {
        s.background_color = CssColor::RED;
    });
    check("column-rule-color", &color, |s| {
        s.column_rule_color = CssColor::RED;
    });
    check("text-decoration-color", &color, |s| {
        s.text_decoration_color = Some(CssColor::RED);
    });
    check("border-top-color", &color, |s| {
        s.border_top.color = CssColor::RED;
    });
    check("border-right-color", &color, |s| {
        s.border_right.color = CssColor::RED;
    });
    check("border-bottom-color", &color, |s| {
        s.border_bottom.color = CssColor::RED;
    });
    check("border-left-color", &color, |s| {
        s.border_left.color = CssColor::RED;
    });
}
