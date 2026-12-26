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
