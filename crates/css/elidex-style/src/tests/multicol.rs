//! Multi-column declarations through registered parsing, substitution and cascade.

use super::*;

fn columns(declarations: &str) -> ComputedStyle {
    let (mut dom, _, _, body) = build_simple_dom();
    let sheet = elidex_css::parse_stylesheet_with_registry(
        &format!("body {{ columns:3px 4; {declarations}; color:blue }}"),
        Origin::Author,
        default_css_property_registry(),
    );
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    get_style(&dom, body)
}

#[test]
fn multicol_3c3_calc_shorthands_and_longhands() {
    for css in [
        "columns:calc(12pt + 1px) 2",
        "columns:2 calc(12pt + 1px)",
        "--a:calc(12pt + 1px) 2; columns:var(--a)",
        "column-width:calc(12pt + 1px); column-count:2",
    ] {
        let s = columns(css);
        assert_eq!(s.column_width, Dimension::Length(17.), "{css}");
        assert_eq!(s.column_count, Some(2), "{css}");
    }
}

#[test]
fn multicol_3c3_auto_in_either_slot() {
    for (value, width, count) in [
        ("auto auto", Dimension::Auto, None),
        ("auto 2", Dimension::Auto, Some(2)),
        ("2 auto", Dimension::Auto, Some(2)),
        ("auto 12pt", Dimension::Length(16.), None),
        ("12pt auto", Dimension::Length(16.), None),
    ] {
        for css in [
            format!("columns:{value}"),
            format!("--x:{value}; columns:var(--x)"),
        ] {
            let s = columns(&css);
            assert_eq!(s.column_width, width, "{css}");
            assert_eq!(s.column_count, count, "{css}");
        }
    }
}

#[test]
fn multicol_3c3_invalid_shorthand_winners() {
    for value in ["auto 2 3px", "2 3", "2px 3px"] {
        let direct = columns(&format!("columns:{value}"));
        assert_eq!(direct.column_width, Dimension::Length(3.), "{value}");
        assert_eq!(direct.column_count, Some(4));
        assert_eq!(direct.color, CssColor::BLUE);
        let invalid = columns(&format!("--x:{value}; columns:var(--x)"));
        assert_eq!(invalid.column_width, Dimension::Auto, "{value}");
        assert_eq!(invalid.column_count, None);
    }
}

#[test]
fn multicol_3c3_preserves_computed_width_before_layout() {
    for (value, expected) in [
        ("-1px", 3.),
        ("0.5px", 0.5),
        ("calc(1px - 1px)", 0.),
        ("calc(1px - 2px)", 0.),
    ] {
        let s = columns(&format!("column-width:{value}"));
        assert_eq!(s.column_width, Dimension::Length(expected), "{value}");
    }
}

#[test]
fn multicol_3c3_priority_reaches_every_component() {
    let s = columns("columns:12pt 2 !important; columns:3px 4");
    assert_eq!(s.column_width, Dimension::Length(16.));
    assert_eq!(s.column_count, Some(2));
}

#[test]
fn multicol_3c3_computed_readback() {
    // WPT css/css-multicol/{zero-column-width-computed-style,parsing/column-width-computed}.html
    for (declaration, expected) in [
        ("column-width:0", "0px"),
        ("columns:0", "0px"),
        ("column-width:2lvw", "16px"),
        ("--w:2vw; column-width:var(--w)", "16px"),
        ("column-width:2vw", "16px"),
        ("--w:2lvw; column-width:var(--w)", "16px"),
        ("column-width:auto", "auto"),
        ("column-width:calc(10px + 0.5em)", "30px"),
        ("column-width:calc(10px - 0.5em)", "0px"),
    ] {
        let s = columns(&format!("font-size:40px; {declaration}"));
        assert_eq!(
            serialize_resolved_value("column-width", &s),
            expected,
            "{declaration}"
        );
    }
}

#[test]
fn multicol_3c3_explicit_count_with_zero_or_fractional_width() {
    for (value, width, count) in [("0 2", 0., 2), ("0.5px 20", 0.5, 20)] {
        let s = columns(&format!("columns:{value}"));
        assert_eq!(s.column_width, Dimension::Length(width));
        assert_eq!(s.column_count, Some(count));
    }
}

fn rules(root: &str, body: &str, scale: f64) -> (ComputedStyle, ComputedStyle) {
    let (mut dom, _, html, child) = build_simple_dom();
    let sheet = elidex_css::parse_stylesheet_with_registry(
        &format!("html {{ {root} }} body {{ {body}; color:blue }}"),
        Origin::Author,
        default_css_property_registry(),
    );
    let size = Size::new(800., 600.);
    let mut media = MediaEnvironment::for_viewport(size, Medium::Screen);
    media.resolution_dppx = scale;
    resolve_styles_with_compat(
        &mut dom,
        &StyleInputs {
            author_stylesheets: &[&sheet],
            extra_ua_sheets: &[],
            hint_generator: &no_hints,
            viewport: size,
            media,
            base: None,
        },
    );
    (get_style(&dom, html), get_style(&dom, child))
}

#[test]
fn rule_width_parsing_and_cascade() {
    for css in [
        "column-rule:solid calc(12pt + 1px)",
        "column-rule:calc(12pt + 1px) solid",
        "--r:solid calc(12pt + 1px); column-rule:var(--r)",
        "column-rule-style:solid; column-rule-width:calc(12pt + 1px)",
        "column-rule:solid calc(12pt + 1px) !important; column-rule:2px dotted red",
    ] {
        let (_, s) = rules("", css, 1.);
        assert_eq!(s.column_rule_width, 17., "{css}");
        assert_eq!(s.column_rule_style, BorderStyle::Solid);
        assert_eq!(s.column_rule_color, CssColor::BLUE);
    }
    for bad in [
        "solid 1px 2px",
        "solid -1px",
        "solid calc(1px + 0%)",
        "solid 10bogus",
    ] {
        let seed = "column-rule:solid 4px red";
        let (_, direct) = rules("", &format!("{seed}; column-rule:{bad}"), 1.5);
        assert_eq!(direct.column_rule_width, 4., "{bad}");
        assert_eq!(direct.column_rule_style, BorderStyle::Solid);
        assert_eq!(direct.column_rule_color, CssColor::RED);
        let (_, invalid) = rules("", &format!("{seed}; --r:{bad}; column-rule:var(--r)"), 1.5);
        assert_eq!(invalid.column_rule_width, 4. / 1.5, "{bad}");
        assert_eq!(invalid.column_rule_style, BorderStyle::None);
        assert_eq!(invalid.column_rule_color, CssColor::BLUE);
    }
}

#[test]
fn rule_width_scale_and_inheritance() {
    for css in [
        "",
        "column-rule-style:solid",
        "column-rule:solid",
        "column-rule:medium solid",
        "column-rule-width:initial",
        "column-rule-width:unset",
        "column-rule-width:var(--missing)",
    ] {
        let (root, child) = rules("column-rule-width:inherit", css, 1.5);
        assert_eq!(root.column_rule_width, 4. / 1.5);
        assert_eq!(child.column_rule_width, 4. / 1.5, "{css}");
    }
    let (root, child) = rules(
        "column-rule:hidden 3.5px",
        "column-rule-style:solid;column-rule-width:inherit",
        1.5,
    );
    for s in [root, child] {
        assert_eq!(s.column_rule_width, 5. / 1.5);
        assert_eq!(
            get_computed("column-rule-width", &s),
            CssValue::Length(5. / 1.5, elidex_plugin::LengthUnit::Px)
        );
    }
    for style in ["solid", "none", "hidden"] {
        for (scale, expected) in [(1., 1.), (2., 0.5)] {
            let (_, s) = rules(
                "",
                &format!("column-rule:{style} calc(.25px + .25px)"),
                scale,
            );
            assert_eq!(s.column_rule_width, expected, "{style}");
        }
    }
}

#[test]
fn rule_width_integer_boundary_after_font_conversion() {
    for (scale, device) in [(1.25, 35.), (1.5, 42.), (1.75, 49.), (2., 56.)] {
        let (_, em) = rules("", "font-size:40px; column-rule:solid .7em", scale);
        let (_, px) = rules("", "column-rule:solid 28px", scale);
        assert_eq!(em.column_rule_width, px.column_rule_width, "{scale}");
        assert_eq!(f64::from(em.column_rule_width) * scale, device);
    }
    let (_, below) = rules("", "column-rule:solid 4.99px", 1.);
    assert_eq!(below.column_rule_width, 4.);
}

#[test]
fn multicol_samples_use_computed_endpoints() {
    use elidex_css_anim::{
        apply::apply_animated_value,
        engine::{AnimationEngine, KeyframeTarget},
        parse::parse_keyframes_with_registry,
    };
    let registry = default_css_property_registry();
    let rule = parse_keyframes_with_registry(
        "columns",
        "from {column-count:2; column-width:2em; column-rule:solid calc(.5px) currentcolor}
         to {column-count:5; column-width:calc(60px); column-rule:solid .5px red}",
        Some(registry),
    );
    let mut engine = AnimationEngine::new();
    engine.register_keyframes_with_registry(rule, Some(registry));
    let ctx = elidex_plugin::ResolveContext {
        em_base: 10.,
        resolution_dppx: 1.5,
        ..Default::default()
    };
    let underlying =
        std::collections::HashMap::from([("color".into(), CssValue::Color(CssColor::BLUE))]);
    let target = KeyframeTarget {
        line_height: 12.,
        underlying: Some(&underlying),
        lengths: &ctx,
        font_lengths: &ctx,
        defaulted: &|_, _| panic!("no defaulting"),
    };
    for (progress, count, width, color) in [
        (0., 2, 20., CssColor::BLUE),
        (0.5, 4, 40., CssColor::rgb(128, 0, 128)),
        (1., 5, 60., CssColor::RED),
    ] {
        let mut style = ComputedStyle::default();
        let values = engine.keyframe_values_for_target("columns", progress, None, &target);

        for (name, value) in values {
            apply_animated_value(&mut style, &name, &value);
        }
        assert_eq!(style.column_count, Some(count));
        assert_eq!(style.column_width, Dimension::Length(width));
        assert_eq!(style.column_rule_width, 1. / 1.5);
        assert_eq!(style.column_rule_color, color);
    }
}

#[test]
fn multicol_samples_preserve_computed_rule_widths() {
    use elidex_css_anim::{
        engine::{AnimationEngine, KeyframeTarget},
        parse::parse_keyframes_with_registry,
    };
    let registry = default_css_property_registry();
    let rule =
        parse_keyframes_with_registry("widths", "to {column-rule-width:inherit}", Some(registry));
    let mut engine = AnimationEngine::new();
    engine.register_keyframes_with_registry(rule, Some(registry));
    let ctx = elidex_plugin::ResolveContext {
        resolution_dppx: 1.5,
        ..Default::default()
    };
    let name = "column-rule-width";
    let px = |width| CssValue::Length(width, elidex_plugin::LengthUnit::Px);
    let underlying = std::collections::HashMap::from([(name.into(), px(1.))]);
    let target = KeyframeTarget {
        line_height: 12.,
        underlying: Some(&underlying),
        lengths: &ctx,
        font_lengths: &ctx,
        defaulted: &|property, keyword| {
            assert_eq!(property, name);
            assert_eq!(keyword, &CssValue::Inherit);
            px(3.)
        },
    };
    for (progress, expected) in [(0., 1.), (0.5, 2.), (1., 3.)] {
        assert_eq!(
            engine.keyframe_values_for_target("widths", progress, None, &target),
            vec![(name.into(), px(expected))]
        );
    }
}

#[test]
fn positive_integer_declarations_survive_style_and_inheritance() {
    let registry = default_css_property_registry();
    for property in ["column-count", "orphans", "widows", "columns"] {
        let longhand = if property == "columns" {
            "column-count"
        } else {
            property
        };
        for n in [16_777_217, i32::MAX] {
            let css = format!("{property}:{n}");
            let declarations =
                elidex_css::parse_declaration_block_with_registry(&css, Some(registry));
            let specified = declarations
                .iter()
                .find(|d| d.property == longhand)
                .unwrap();
            assert_eq!(specified.value, CssValue::Integer(n), "{css}");
            let (mut dom, _, html, body) = build_simple_dom();
            let sheet = elidex_css::parse_stylesheet_with_registry(
                &format!("html {{{css}}} body {{{longhand}:inherit}}"),
                Origin::Author,
                registry,
            );
            resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
            for entity in [html, body] {
                let style = get_style(&dom, entity);
                assert_eq!(
                    serialize_resolved_value(longhand, &style),
                    n.to_string(),
                    "{css}"
                );
            }
        }
        // In columns, a lone zero can fill the width slot.
        let prefix = if property == "columns" { "1px " } else { "" };
        for invalid in ["0", "-1", "1.5"] {
            assert!(
                elidex_css::parse_declaration_block_with_registry(
                    &format!("{property}:{prefix}{invalid}"),
                    Some(registry)
                )
                .is_empty(),
                "{property}:{invalid}"
            );
        }
    }
}

#[test]
fn positive_integer_column_count_samples_keep_odd_midpoint() {
    use elidex_css_anim::{apply::apply_animated_value, interpolate::interpolate};
    let name = "column-count";
    let start = crate::get_computed(name, &columns("column-count:16777216"));
    let end = crate::get_computed(name, &columns("columns:16777218"));
    let sample = interpolate(&start, &end, 0.5, name).unwrap();
    let mut style = ComputedStyle::default();
    apply_animated_value(&mut style, name, &sample);
    assert_eq!(style.column_count, Some(16_777_217));
}
