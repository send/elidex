use super::*;
use elidex_plugin::CounterResetEntry as Reset;

#[test]
fn typed_entries_keep_case_defaults_and_explicit_zero() {
    for (prop, input, value) in [
        (
            "counter-reset",
            "Chapter 0 reversed(a) reversed(A) 0 b 2",
            CssValue::CounterReset(vec![
                Reset::new("Chapter", 0),
                Reset::reversed_without_start("a"),
                Reset::reversed("A", 0),
                Reset::new("b", 2),
            ]),
        ),
        (
            "counter-increment",
            "section Section 2",
            CssValue::CounterIncrement(vec![("section".into(), 1), ("Section".into(), 2)]),
        ),
        (
            "counter-set",
            "page 5 Page",
            CssValue::CounterSet(vec![("page".into(), 5), ("Page".into(), 0)]),
        ),
        ("counter-reset", "none", CssValue::CounterReset(vec![])),
        (
            "counter-increment",
            "NONE",
            CssValue::CounterIncrement(vec![]),
        ),
        ("counter-set", "none", CssValue::CounterSet(vec![])),
    ] {
        let decls = parse_single(prop, input);
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].property, prop);
        assert_eq!(decls[0].value, value);
    }
}

#[test]
fn invalid_entries_reject_the_whole_property() {
    for prop in ["counter-reset", "counter-increment", "counter-set"] {
        for invalid in [
            "none other",
            "a None",
            "a DEFAULT",
            "a initial",
            "a 2.5",
            "a 2, b",
            "reversed(a b)",
            "reversed()",
        ] {
            assert!(parse_single(prop, invalid).is_empty(), "{prop}: {invalid}");
        }
        if prop != "counter-reset" {
            assert!(parse_single(prop, "a reversed(b) 2").is_empty());
        }
    }
    for name in ["None", "default", "initial", "INHERIT", "unset", "revert"] {
        assert!(parse_single("counter-reset", &format!("a reversed({name})")).is_empty());
    }
    for name in ["revert-layer", "ReVeRt-RuLe"] {
        assert_eq!(
            parse_single("counter-reset", &format!("reversed({name})")).len(),
            1
        );
    }
}

#[test]
fn inline_values_are_shortest_and_round_trip() {
    for (prop, input, expected) in [
        (
            "counter-reset",
            "reversed(a) b 2 reversed(a) 0 C 0",
            "reversed(a) b 2 reversed(a) 0 C",
        ),
        (
            "counter-reset",
            r"reversed(\31 a) a\:b 1",
            r"reversed(\31 a) a\:b 1",
        ),
        ("counter-increment", "a 1 A 0 b -3", "a A 0 b -3"),
        ("counter-set", "a 0 b 1", "a b 1"),
        ("counter-set", "none", "none"),
    ] {
        let style =
            parse_inline_style(&format!("{prop}: {input} !important; display: block"), None);
        assert_eq!(style.get(prop), Some(expected));
        let css = style.css_text();
        assert!(css.contains("!important"));
        let reparsed = parse_inline_style(&css, None);
        assert_eq!(reparsed.get(prop), Some(expected));
        assert_eq!(reparsed.get("display"), Some("block"));
        assert_eq!(parse_single(prop, input), parse_single(prop, expected));
    }
}

#[test]
fn counter_integers_never_pass_through_float() {
    let value = "a 16777217 b -16777217 c -2147483648 d 2147483647";
    for prop in ["counter-reset", "counter-increment", "counter-set"] {
        let decls = parse_single(prop, value);
        assert_eq!(decls[0].value.to_css_string(), value);
    }
}
