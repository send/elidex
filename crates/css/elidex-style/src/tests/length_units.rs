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

#[test]
fn perspective_preserves_units_until_computed() {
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
            serialize_resolved_value("transform", &style),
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
            serialize_resolved_value("transform", &style),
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
