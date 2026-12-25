use super::{elem_with_class, parse_list, serialize_group, EcsDom, SelectorComponent};
use crate::{parse_stylesheet, serialize_stylesheet, Origin};

fn check(input: &str, expected: &str) {
    let parsed = parse_list(input).unwrap_or_else(|()| panic!("parse {input:?}"));
    let text = serialize_group(&parsed).unwrap();
    assert_eq!(text, expected, "{input:?}");
    let again = parse_list(&text).unwrap();
    assert_eq!(again, parsed);
    assert_eq!(serialize_group(&again).unwrap(), text);

    let owner = parse_stylesheet(&format!("{input} {{ color:red }}"), Origin::Author);
    let leaf = &owner.rules[0];
    assert_eq!(leaf.selectors, parsed);
    for css in [
        leaf.standalone_css_text().unwrap(),
        serialize_stylesheet(&owner),
    ] {
        let sheet = parse_stylesheet(&css, Origin::Author);
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(sheet.rules[0].selectors, parsed);
        assert_eq!(sheet.rules[0].declarations, leaf.declarations);
    }
}

#[test]
fn selector_serialization_compounds() {
    for (input, expected) in [
        ("*,*.a,*:host,*::before", "*, *.a, *:host, *::before"),
        (
            "DIV.x#Id>p ~ b+i   a:after",
            "DIV.x#Id > p ~ b + i a::after",
        ),
        (":before,::after", "::before, ::after"),
        (":not(DIV.X#y)", ":not(DIV.X#y)"),
        (":host(div.a:is(.b>.c,.d))", ":host(div.a:is(.b > .c, .d))"),
        ("::slotted(span.x)::after", "::slotted(span.x)::after"),
        (":is(:unknown(a,b))", ":is()"),
        (":where(.a,:unknown,.b)", ":where(.a, .b)"),
        (
            "linearGradient[viewBox='0 0 1 1']",
            r#"linearGradient[viewBox="0 0 1 1"]"#,
        ),
        (r"a\|b", r"a\|b"),
    ] {
        check(input, expected);
    }
    let mut dom = EcsDom::new();
    let host = elem_with_class(&mut dom, "div", "a");
    for (input, eligible) in [("*:host", false), (":host", true)] {
        let text = serialize_group(&parse_list(input).unwrap()).unwrap();
        let selector = &parse_list(&text).unwrap()[0];
        assert_eq!(selector.allows_shadow_host(), eligible);
        assert!(selector.matches_in_context(host, &dom, Some(host)) || !eligible);
    }
}

#[test]
fn selector_serialization_identifier_pseudos() {
    for name in [
        "root",
        "first-child",
        "last-child",
        "only-child",
        "first-of-type",
        "last-of-type",
        "only-of-type",
        "empty",
        "hover",
        "focus",
        "active",
        "link",
        "visited",
        "disabled",
        "enabled",
        "indeterminate",
        "valid",
        "invalid",
        "checked",
        "required",
        "optional",
        "read-only",
        "read-write",
        "defined",
    ] {
        let expected = format!(":{name}");
        check(&expected.to_ascii_uppercase(), &expected);
    }
}

#[test]
fn selector_serialization_attributes_and_escapes() {
    for (input, expected) in [
        (
            "[A][B=V][c~=v I][d|='v' S]",
            r#"[A][B="V"][c~="v" i][d|="v" s]"#,
        ),
        ("[x^=v][y$=v][z*=v]", r#"[x^="v"][y$="v"][z*="v"]"#),
        (r#"[data-x='{"\\\a \7f ']"#, r#"[data-x="{\"\\\a \7f "]"#),
        (r".\31 a,.\31  a,.\31 \ a", r".\31 a, .\31  a, .\31 \ a"),
        (r".\-,-\31 .é", r".\-, -\31 .é"),
        (".a\\\t", r".a\9 "),
        (".a\\ ", ".a\\ "),
        (".a\0", ".a\u{fffd}"),
    ] {
        check(input, expected);
    }
}

#[test]
fn selector_serialization_positions() {
    for (input, expected) in [
        (":nth-child(odd of .a,.b)", ":nth-child(2n+1 of .a, .b)"),
        (":nth-last-child(even)", ":nth-last-child(2n)"),
        (":nth-last-of-type(-n + 2)", ":nth-last-of-type(-n+2)"),
        (":nth-of-type(1n - 1)", ":nth-of-type(n-1)"),
        (
            ":nth-child(-2147483648n - 2147483648)",
            ":nth-child(-2147483648n-2147483648)",
        ),
        (":nth-child(0n+2147483647)", ":nth-child(2147483647)"),
    ] {
        check(input, expected);
    }
}

#[test]
fn selector_serialization_excludes_ua_guards() {
    let mut selectors = parse_list("div").unwrap();
    selectors[0]
        .components
        .push(SelectorComponent::HtmlNamespace);
    assert_eq!(serialize_group(&selectors), None);
    for input in ["ns|x", "*|x", "|x", "[ns|x]"] {
        assert!(parse_list(input).is_err(), "{input}");
    }
}

#[test]
fn selector_serialization_respects_parser_limits() {
    let hosts = |n| format!("{}.x{}", ":host(".repeat(n), ")".repeat(n));
    check(&hosts(16), &hosts(16));
    assert!(parse_list(&hosts(17)).is_err());
    let branches = |n| format!(":nth-child(1 of {})", vec!["*"; n].join(", "));
    check(&branches(510), &branches(510));
    assert!(parse_list(&branches(511)).is_err());
}

#[test]
fn selector_serialization_matching_keeps_html_name_folding() {
    let mut dom = EcsDom::new();
    let div = super::elem_with_attr(&mut dom, "div", "a", "x");
    assert!(parse_list("DIV[A=x]").unwrap()[0].matches(div, &dom));
    check("DIV[A]:HoVeR", "DIV[A]:hover");
}
