//! Author declaration grammar and computed lengths through the registered cascade.
use super::*;

fn style_for(declarations: &str) -> ComputedStyle {
    let sheet = elidex_css::parse_stylesheet_with_registry(
        &format!("body {{ {declarations} }}"),
        Origin::Author,
        default_css_property_registry(),
    );
    let (mut dom, _, _, body) = build_simple_dom();
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    get_style(&dom, body)
}

#[test]
fn column_width_keeps_the_computed_coefficient_through_inheritance() {
    let sheet = elidex_css::parse_stylesheet_with_registry(
        "html {column-width:1cm} body {column-width:inherit}",
        Origin::Author,
        default_css_property_registry(),
    );
    let (mut dom, _, html, body) = build_simple_dom();
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    let parent = get_style(&dom, html);
    let child = get_style(&dom, body);
    assert_eq!(parent.column_width, child.column_width);
    assert!(matches!(
        get_computed("column-width", &child),
        CssValue::ComputedLength(_)
    ));
    assert_eq!(child.column_width.used_value(None), Some(96. / 2.54));
}

#[test]
fn unknown_length_units_do_not_override_valid_declarations() {
    for unit in ["ch", "ex", "lh", "dvi", "svb", "s", "deg", "bogus"] {
        for (name, pattern) in [
            ("column-width", "@"),
            ("column-rule-width", "@"),
            ("transform-origin", "left top @"),
            ("transform", "perspective(@)"),
            ("border-spacing-h", "@"),
        ] {
            let valid = pattern.replace('@', "12px");
            let invalid = pattern.replace('@', &format!("1{unit}"));
            let style = elidex_css::parse_inline_style(
                &format!("{name}:{valid};{name}:{invalid}"),
                Some(default_css_property_registry()),
            );
            let control = elidex_css::parse_inline_style(
                &format!("{name}:{valid}"),
                Some(default_css_property_registry()),
            );
            assert!(control.get(name).is_some(), "{name}");
            assert_eq!(style.get(name), control.get(name), "{name}:{invalid}");
        }
    }
}

// Inspect computed functions here. CSSOM resolved transforms use a matrix.
#[test]
fn perspective_computed_functions_preserve_units_until_computed() {
    for (specified, px) in [
        ("2em", "40px"),
        ("72pt", "96px"),
        ("1in", "96px"),
        ("10dvh", "60px"),
        ("10svw", "80px"),
        ("calc(1em + 10px)", "30px"),
    ] {
        let value = format!("perspective({specified})");
        let inline = elidex_css::parse_inline_style(
            &format!("transform:{value}"),
            Some(default_css_property_registry()),
        );
        assert_eq!(inline.get("transform"), Some(value.as_str()));
        let style = style_for(&format!("font-size:20px;transform:{value}"));
        assert_eq!(
            get_computed("transform", &style).to_css_string(),
            format!("perspective({px})")
        );
    }
}

#[test]
fn perspective_zero_and_none_have_distinct_projections() {
    for (specified, computed, coefficient) in [
        ("none", "none", 0.),
        ("0px", "0px", -1.),
        ("0.5px", "0.5px", -1.),
        ("calc(-1px)", "0px", -1.),
        ("calc(1in)", "96px", -1. / 96.),
    ] {
        let style = style_for(&format!(
            "perspective:{specified}; transform:perspective({specified})"
        ));
        assert_eq!(serialize_resolved_value("perspective", &style), computed);
        assert_eq!(
            get_computed("transform", &style).to_css_string(),
            format!("perspective({computed})")
        );
        let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
        assert!((matrix[11] - coefficient).abs() < 1e-12);
    }
    let invalid = style_for("perspective:10px;perspective:-1px;transform:perspective(-1px)");
    assert_eq!(invalid.perspective, Some(10.));
    assert!(!invalid.has_transform);
}

#[test]
fn viewport_families_keep_their_spelling_and_use_the_screen() {
    for prefix in ["", "s", "l", "d"] {
        for (axis, expected) in [("w", 800.), ("h", 600.), ("min", 600.), ("max", 800.)] {
            let value = format!("100{prefix}v{axis}");
            let css = format!("width:{value}");
            let inline =
                elidex_css::parse_inline_style(&css, Some(default_css_property_registry()));
            assert_eq!(inline.get("width"), Some(value.as_str()));
            assert_eq!(style_for(&css).width, Dimension::Length(expected));
        }
    }
}

#[test]
fn calc_nested_functions_and_zero_divisors() {
    let style = style_for("background:red; background:0 0 / calc(calc(2px + 3px) * 4) blue");
    assert_eq!(style.background_color, CssColor::BLUE);
    assert_eq!(
        serialize_resolved_value("background-size", &style),
        "20px auto"
    );
    for (expr, px) in [
        ("0px / 0 + 12px", 0.),
        ("1px / 0 + 12px", f32::MAX),
        ("(0 / 0 + 2) * 6px", 0.),
        ("1px / 0 - 1px / 0", 0.),
    ] {
        let style = style_for(&format!("background-size:calc({expr})"));
        assert_eq!(
            get_computed("background-size", &style),
            CssValue::SpaceList(vec![
                CssValue::Length(px, elidex_plugin::LengthUnit::Px),
                CssValue::Auto
            ]),
            "{expr}"
        );
    }
}

#[test]
fn literal_ranges_precede_cascade_and_calc_ranges_follow_evaluation() {
    let style = style_for("font-size:20px;font-size:-1svh;line-height:30px;line-height:-1dvh;width:80px;width:-1svw;padding-left:8px;padding:-1dvw");
    assert_eq!(style.font_size, 20.);
    assert_eq!(style.line_height, elidex_plugin::LineHeight::Px(30.));
    assert_eq!(style.width, Dimension::Length(80.));
    assert_eq!(style.padding.left, Dimension::Length(8.));
    let style=style_for("width:calc(-1px / 0);height:calc(calc(-5px));min-width:calc(-1in);max-height:calc(-1px);margin-left:calc(-1px)");
    for size in [style.width, style.height, style.min_width, style.max_height] {
        assert_eq!(size, Dimension::ZERO);
    }
    assert_eq!(style.margin_left, Dimension::Length(-1.));
}

#[test]
fn signed_zero_is_internal_to_math() {
    let style = style_for(
        "padding-left:calc(1px / -0);padding-right:calc(1px / (-1 * 0));margin-left:calc(-1px * 0)",
    );
    assert_eq!(style.padding.left, Dimension::Length(f64::from(f32::MAX)));
    assert_eq!(style.padding.right, Dimension::ZERO);
    let Dimension::Length(px) = style.margin_left else {
        panic!()
    };
    assert_eq!(px.to_bits(), 0);
}

#[test]
fn math_uses_parent_then_element_font_size() {
    let style =
        style_for("font-size:calc(5svh);line-height:calc(calc(40px));transform:perspective(2em)");
    assert_eq!(style.font_size, 30.);
    assert_eq!(style.line_height, elidex_plugin::LineHeight::Px(40.));
    assert_eq!(
        get_computed("transform", &style).to_css_string(),
        "perspective(60px)"
    );
    let style = style_for("font-size:calc(50% + 1em);line-height:calc(1em + 50%)");
    assert_eq!(style.font_size, 24.);
    assert_eq!(style.line_height, elidex_plugin::LineHeight::Px(36.));
}

#[test]
fn computed_tracks_and_basis_match_absolute_lengths() {
    let style=style_for("flex:0 0 calc(10svw);grid-template-columns:calc(calc(80px)) minmax(calc(-1px),calc(5dvh)) 1fr");
    assert_eq!(style.flex_basis, elidex_plugin::FlexBasis::Length(80.));
    let control = style_for("grid-template-columns:80px minmax(0px,30px) 1fr");
    assert_ne!(
        control.grid_template_columns,
        elidex_plugin::GridTrackList::default()
    );
    assert_eq!(style.grid_template_columns, control.grid_template_columns);
}

#[test]
fn unknown_gradient_units_invalidate_the_declaration() {
    for image in [
        "linear-gradient(red 1bogus,blue)",
        "radial-gradient(at 1bogus 0,red,blue)",
    ] {
        let style = style_for(&format!(
            "background-image:url(a.png);background-image:{image}"
        ));
        assert_eq!(
            get_computed("background-image", &style),
            get_computed(
                "background-image",
                &style_for("background-image:url(a.png)")
            )
        );
    }
}

#[test]
fn calculated_keyframes_compute_before_interpolation_and_apply() {
    use elidex_css_anim::{
        engine::{AnimationEngine, KeyframeTarget},
        instance::KeyframeSample,
        timing::TimingFunction,
    };
    let registry = Some(default_css_property_registry());
    let mut engine = AnimationEngine::new();
    engine.register_keyframes_with_registry(
        elidex_css_anim::parse::parse_keyframes_with_registry(
            "depth",
            "from {perspective:calc(100px);margin-left:calc(-30px);flex-grow:calc(1 + 1)}
         to {perspective:calc(300px);margin-left:calc(10px);flex-grow:calc(2 + 2)}",
            registry,
        ),
        registry,
    );
    let ctx = elidex_plugin::ResolveContext::default();
    let target = KeyframeTarget {
        line_height: ctx.em_base * 1.2,
        underlying: None,
        lengths: &ctx,
        font_lengths: &ctx,
        defaulted: &|_, _| unreachable!(),
    };
    let mut style = style_for("perspective:50px");
    for (name, value) in engine.keyframe_values_for_target(
        "depth",
        KeyframeSample::Progress(0.5),
        Some(&TimingFunction::Linear),
        &target,
    ) {
        elidex_css_anim::apply::apply_animated_value(&mut style, &name, &value);
    }
    assert_eq!(style.perspective, Some(200.));
    assert_eq!(style.margin_left, Dimension::Length(-10.));
    assert_eq!(style.flex_grow, 3.);
}

#[test]
fn comparisons_reduce_only_at_the_property_boundary() {
    let s=style_for("width:min(100%,1200px);max-width:min(100%,1200px);font-size:clamp(1rem,2vw,2rem);height:min(1px,0px / 0);padding-left:calc(1px / min(0,-1 * 0));padding-right:calc(1px / max(0,-1 * 0));flex-grow:max(2,3)");
    assert_eq!(s.width.used_value(Some(1400.)), Some(1200.));
    assert_eq!(s.max_width.used_value(Some(300.)), Some(300.));
    assert_eq!(s.font_size, 16.);
    assert_eq!(s.height, Dimension::ZERO);
    assert_eq!(s.padding.left, Dimension::ZERO);
    assert_eq!(s.padding.right, Dimension::Length(f64::from(f32::MAX)));
    assert_eq!(s.flex_grow, 3.);
}

#[test]
fn auto_repeat_resolves_fixed_comparisons() {
    for mode in ["auto-fill", "auto-fit"] {
        let tracks = |track: &str| {
            style_for(&format!("grid-template-columns:repeat({mode},{track})"))
                .grid_template_columns
        };
        for (expr, px) in [
            ("max(10px,2em)", "32px"),
            ("minmax(max(10px,2em),1fr)", "minmax(32px,1fr)"),
        ] {
            assert_ne!(tracks(px), elidex_plugin::GridTrackList::default());
            assert_eq!(tracks(expr), tracks(px));
        }
    }
}
