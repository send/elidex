use super::*;

#[test]
fn factor_group_and_basis_expand_like_explicit_longhands() {
    for (input, grow, shrink, basis) in [
        ("max(1,2) min(50%,40px)", "max(1,2)", "1", "min(50%, 40px)"),
        ("0", "0", "1", "0px"),
        ("2", "2", "1", "0px"),
        ("2 0", "2", "0", "0px"),
        ("0px", "1", "1", "0px"),
        ("0%", "1", "1", "0%"),
        ("0 0 0", "0", "0", "0px"),
        ("auto", "1", "1", "auto"),
        ("none", "0", "0", "auto"),
        ("content", "1", "1", "content"),
        ("0 auto", "0", "1", "auto"),
        ("25% 2", "2", "1", "25%"),
        ("2 25%", "2", "1", "25%"),
        ("25% 2 3", "2", "3", "25%"),
        ("2 3 25%", "2", "3", "25%"),
        ("2 calc(50% - 1px)", "2", "1", "calc(50% - 1px)"),
        ("calc(50% - 1px) 2", "2", "1", "calc(50% - 1px)"),
        ("calc(1 + 1) 10px", "calc(1 + 1)", "1", "10px"),
        ("10px calc(1 + 1)", "calc(1 + 1)", "1", "10px"),
    ] {
        let short = parse_single("flex", &format!("{input} !important"));
        assert_eq!(short.len(), 3, "{input}");
        for (decl, (name, value)) in short.iter().zip([
            ("flex-grow", grow),
            ("flex-shrink", shrink),
            ("flex-basis", basis),
        ]) {
            assert!(decl.important);
            assert_eq!(decl.property, name);
            assert_eq!(decl.value, parse_single(name, value)[0].value, "{input}");
        }
    }
}

#[test]
fn invalid_group_or_unit_leaves_next_declaration_intact() {
    for value in [
        "2 10px 3",
        "2 3 4",
        "auto content",
        "none 1",
        "-1",
        "2 -3",
        "-1px",
        "2bogus",
        "2 0 -1px",
        "2 0 -5%",
        "2 0 2bogus",
        "stretch",
        "min-content",
        "max-content",
        "fit-content",
        "calc(1 + 1px)",
        "calc(1+ 2)",
        "calc(1 +2)",
        "calc(1/**/+ 2)",
    ] {
        let declarations = parse_decls(&format!("flex:{value}; width:3px"));
        assert_eq!(declarations.len(), 1, "{value}");
        assert_eq!(declarations[0].property, "width");
    }
}

#[test]
fn basis_range_agrees_across_block_grammars() {
    let registry = elidex_plugin::CssPropertyRegistry::default();
    for grammar in [None, Some(&registry)] {
        for (basis, valid) in [
            ("-1px", false),
            ("-5%", false),
            ("2bogus", false),
            ("0em", true),
            ("calc(10% + 2px)", true),
        ] {
            for (property, value, count) in [
                ("flex-basis", basis.to_string(), 1),
                ("flex", basis.to_string(), 3),
                ("flex", format!("2 0 {basis}"), 3),
            ] {
                let decls = crate::parse_declaration_block_with_registry(
                    &format!("{property}:{value}; width:1px"),
                    grammar,
                );
                assert_eq!(
                    decls.len(),
                    if valid { count + 1 } else { 1 },
                    "{property}:{value}"
                );
                assert_eq!(decls.last().unwrap().property, "width");
            }
        }
    }
}

#[test]
fn place_expands_both_axes_or_neither() {
    for (suffix, css, first, second) in [
        ("content", "baseline last", "last baseline", "start"),
        ("content", "first baseline right", "baseline", "right"),
        (
            "content",
            "safe center unsafe left",
            "safe center",
            "unsafe left",
        ),
        ("items", "safe center", "safe center", "safe center"),
        ("self", "auto end", "auto", "end"),
        ("items", "inherit", "inherit", "inherit"),
    ] {
        let pair = parse_single(&format!("place-{suffix}"), &format!("{css} !important"));
        assert_eq!(pair.len(), 2, "{css}");
        for (decl, (axis, value)) in pair.iter().zip([("align", first), ("justify", second)]) {
            let name = format!("{axis}-{suffix}");
            assert!(decl.important);
            assert_eq!(decl.property, name);
            assert_eq!(decl.value, parse_single(&name, value)[0].value);
        }
    }
    for (property, css) in [
        ("place-items", "center auto"),
        ("place-content", "center baseline"),
        ("place-items", "auto"),
        ("place-self", "start end center"),
        ("place-self", "safe"),
    ] {
        assert!(parse_single(property, css).is_empty(), "{css}");
    }
}

#[test]
fn place_inline_declarations_stop_at_their_own_semicolon() {
    for suffix in ["items", "content", "self"] {
        for priority in ["", " !important"] {
            let css = format!("place-{suffix}:center{priority}; width:100px");
            let declarations = parse_decls(&css);
            assert_eq!(declarations.len(), 3, "{css}");
            for (decl, axis) in declarations.iter().zip(["align", "justify"]) {
                assert_eq!(decl.property, format!("{axis}-{suffix}"));
                assert_eq!(decl.value.as_keyword(), Some("center"));
                assert_eq!(decl.important, !priority.is_empty());
            }
            assert_eq!(declarations[2].property, "width");
            assert!(!declarations[2].important);
            let style = parse_inline_style(&css, None);
            let round_trip = parse_inline_style(&style.css_text(), None);
            assert_eq!(round_trip.get("width"), Some("100px"));
            assert_eq!(round_trip.get(&format!("justify-{suffix}")), Some("center"));
        }
        let invalid = format!("place-{suffix}:center end extra; width:100px;");
        assert_eq!(parse_decls(&invalid), parse_decls("width:100px"));
    }
}

#[test]
fn item_alignment_keywords_and_baselines_round_trip() {
    for name in ["align-items", "align-self", "justify-items", "justify-self"] {
        for (css, expected) in [
            ("FLOW-start", "flow-start"),
            ("flow-end", "flow-end"),
            ("self-start", "self-start"),
            ("safe self-end", "safe self-end"),
            ("unsafe self-start", "unsafe self-start"),
            ("safe flow-end", "safe flow-end"),
            ("unsafe flow-start", "unsafe flow-start"),
            ("safe flex-start", "safe flex-start"),
            ("flex-end", "flex-end"),
            ("first baseline", "baseline"),
            ("baseline FIRST", "baseline"),
            ("last BASELINE", "last baseline"),
            ("baseline last", "last baseline"),
        ] {
            let values = parse_single(name, css);
            assert_eq!(values.len(), 1, "{name}: {css}");
            let stored = serialize_declaration_value_for_storage(name, &values[0].value, None);
            assert_eq!(stored, expected);
            assert_eq!(parse_single(name, &stored), values);
        }
        for css in [
            "first",
            "safe last baseline",
            "unsafe baseline",
            "unsafe stretch",
            "safe auto",
            "last flow-start",
            "baseline first last",
            r"last\ baseline",
        ] {
            assert!(parse_single(name, css).is_empty(), "{name}: {css}");
        }
    }
}
