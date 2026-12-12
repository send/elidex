use super::*;

fn parsed(css: &str) -> Selector {
    let selectors = parse_selector_from_str(css).unwrap_or_else(|()| panic!("{css}"));
    assert_eq!(selectors.len(), 1);
    selectors.into_iter().next().unwrap()
}

#[test]
fn forgiving_boundary_and_weight() {
    let mut dom = EcsDom::new();
    let hit = elem_with_class(&mut dom, "div", "hit");
    for (css, matches, weight) in [
        (":IS(.hit,#absent)", true, spec(1, 0, 0)),
        (r":\69 s(/**/.hit)", true, spec(0, 1, 0)),
        (":is(.hit,#bad:unknown)", true, spec(0, 1, 0)),
        (":is(#kept:is())", false, spec(1, 0, 0)),
        (":is(:is(),.hit)", true, spec(0, 1, 0)),
        (":not(:is())", true, spec(0, 0, 0)),
        (":is(,,)", false, spec(0, 0, 0)),
        (":is(:unknown)", false, spec(0, 0, 0)),
        (":is(::before)", false, spec(0, 0, 0)),
        (":is(.hit,!,;)", true, spec(0, 1, 0)),
        (":is(.hit", true, spec(0, 1, 0)),
        (
            ":is(.hit,:nth-child(2 of .hit,:unknown))",
            true,
            spec(0, 1, 0),
        ),
        (".x:is(.hit,#absent):is(div,.y)", false, spec(1, 2, 0)),
        (":nth-child(2 of :is(.hit,#absent))", false, spec(1, 1, 0)),
    ] {
        let sel = parsed(css);
        assert_eq!(sel.specificity, weight, "{css}");
        assert_eq!(sel.matches(hit, &dom), matches, "{css}");
    }
}

#[test]
fn where_is_still_unsupported() {
    assert!(parse_selector_from_str(":where(.hit)").is_err());
    let mut dom = EcsDom::new();
    let hit = elem_with_class(&mut dom, "span", "hit");
    let other = elem_with_class(&mut dom, "span", "other");
    let sel = parsed(":is(.other,:where(.hit))");
    assert_eq!(branches(&sel), &[parsed(".other")]);
    assert!(!sel.matches(hit, &dom));
    assert!(sel.matches(other, &dom));
    assert_eq!(sel.specificity, spec(0, 1, 0));
}

#[test]
fn slotted_is_dropped_before_dom_admission() {
    let mut dom = EcsDom::new();
    let hit = elem_with_class(&mut dom, "span", "hit");
    for css in [
        ":is(.hit,::slotted(*))",
        ":is(.hit,slot > ::slotted(*))",
        ":not(:is(::slotted(*)))",
        ":nth-child(1 of :is(.hit,::slotted(*)))",
        ":is(.hit,::slotted(*)::before,:before,::after)",
    ] {
        let sel = parsed(css);
        assert!(!sel.has_shadow_pseudo(), "{css}");
        assert!(sel.matches(hit, &dom), "{css}");
    }
    assert!(!parsed(":is(::slotted(*))").matches(hit, &dom));
    assert_eq!(
        parsed(":is(.hit)::before").pseudo_element,
        Some(PseudoElement::Before)
    );
}

#[test]
fn strict_and_bad_tokens() {
    for css in [
        ":is",
        ": is(.hit)",
        ":is (.hit)",
        ":matches(.hit)",
        ":not(.x,.y)",
        ".hit,:unknown",
        ":nth-child(2 of :is(.hit),:unknown)",
        ":nth-last-child(2 of :is(.hit),:unknown)",
        ":is(.hit,:unknown(]))",
        ":is(.hit,:unknown({[(}]}))",
        ":is(.hit,:unknown(url(a b)))",
        ":is(.hit,:unknown(\"x\n))",
        ":is(.hit,:is(.x,:unknown(])))",
        ":is(.hit)]",
    ] {
        assert!(parse_selector_from_str(css).is_err(), "{css:?}");
    }
}

#[test]
fn attempts_and_components_are_independent() {
    let empty = |n: usize| format!(":is({})", ",".repeat(n - 1));
    let wide = |n: usize| format!(":is({}.hit)", ",".repeat(n));
    let many = |n| format!(":is({})", vec!["*"; n].join(","));
    let nested = |n| format!(":is({} junk(),.hit)", empty(n));
    let depth = |n| format!("{}.hit{}", ":is(".repeat(n), ")".repeat(n));
    let blocks = |n| format!(":is(.hit,:unknown({}{}))", "[".repeat(n), "]".repeat(n));
    for (ok, bad) in [
        (wide(510), wide(511)),
        (
            format!("{}{}", empty(255), empty(256)),
            empty(256).repeat(2),
        ),
        (nested(509), nested(510)),
        (many(510), many(511)),
        (depth(16), depth(17)),
        (blocks(31), blocks(32)),
    ] {
        parsed(&ok);
        assert!(parse_selector_from_str(&bad).is_err(), "{bad}");
        assert!(parse_selector_from_str(&format!("{bad},.hit")).is_err());
    }
    assert_eq!(
        parse_selector_from_str(&format!("{0},{0}", wide(510)))
            .unwrap()
            .len(),
        2
    );
    assert!(parse_selector_from_str(&blocks(10_000)).is_err());
    let near_limit = |n| format!("{}{}{}", ":host(".repeat(15), blocks(n), ")".repeat(15));
    parsed(&near_limit(31));
    assert!(parse_selector_from_str(&near_limit(32)).is_err());
}

#[test]
fn complete_branches_and_strict_recovery() {
    let mut dom = EcsDom::new();
    let node = elem_with_class(&mut dom, "span", "hit a,b");
    let good = r#":is(, .hit, :unknown(a,b), [x="a,b"], .bad >, > .x, )"#;
    for css in [
        good,
        r":is(.a\,b)",
        ":is(:unknown([a,b],{a,b},(a,b)),.hit)",
        ":is(.hit,:nth-of-type(2 of .x))",
    ] {
        assert!(parsed(css).matches(node, &dom), "{css}");
    }
    for name in ["nth-child", "nth-last-child"] {
        assert!(parsed(&format!(":{name}(1 of :is(.hit,:unknown))")).matches(node, &dom));
        assert!(parsed(&format!(":is(.hit,:{name}(1 of .hit,:unknown))")).matches(node, &dom));
    }
    let sheet = crate::parse_stylesheet(
        &format!("{good} {{color:red}} :is(.hit),:unknown {{color:blue}} .next {{color:green}}"),
        crate::Origin::Author,
    );
    assert_eq!(sheet.rules.len(), 2);
    assert_eq!(sheet.rules[0].selector_text, good);
    assert_eq!(sheet.rules[1].selector_text, ".next");
    assert_eq!(
        crate::parse_single_rule(&format!("{good} {{color:red}}"))
            .unwrap()
            .selectors,
        sheet.rules[0].selectors
    );
}

fn branches(sel: &Selector) -> &[Selector] {
    let [SelectorComponent::Is(list)] = sel.components.as_slice() else {
        panic!("{sel:?}")
    };
    list
}

#[test]
fn branch_order_and_function_limits() {
    let sel = parsed(r#":is(,.hit,:unknown(a,b),[x="a,b"],.bad >,>.x,)"#);
    assert_eq!(branches(&sel), &[parsed(".hit"), parsed(r#"[x="a,b"]"#)]);
    assert_eq!(
        branches(&parsed(":is(.hit,::slotted(*))")),
        &[parsed(".hit")]
    );
    for empty in [":is()", ":is(,,)", ":is(::slotted(*))", ":is(:unknown)"] {
        assert!(branches(&parsed(empty)).is_empty());
    }
    let discarded = |n| format!(":is({}:unknown,.hit)", ".x".repeat(n));
    let unknown = |n| format!(":is({}.hit)", ":unknown(a,b),".repeat(n));
    let shared = |n| {
        format!(
            ":nth-child(1 of :is({}),:is({}))",
            ",".repeat(254),
            ",".repeat(n)
        )
    };
    let filters =
        |inner: &str| format!(":is(.hit,:nth-child(1 of :is(:nth-last-child(1 of :is({inner})))))");
    for (ok, bad) in [
        (discarded(509), discarded(510)),
        (unknown(510), unknown(511)),
        (shared(255), shared(256)),
        (filters(".x"), filters(":nth-child(1 of .x)")),
    ] {
        parsed(&ok);
        for css in [format!(":is(.hit,{bad})"), format!(":is({bad},.hit)"), bad] {
            assert!(parse_selector_from_str(&css).is_err(), "{css}");
        }
    }
}

#[test]
fn nested_hosts_and_reverse_filter() {
    let mut dom = EcsDom::new();
    let outer = elem(&mut dom, "div");
    let root = dom
        .attach_shadow(outer, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let host = elem_with_class(&mut dom, "div", "hit");
    assert!(dom.append_child(root, host));
    dom.attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    for (css, expected) in [
        (":is(:host(:nth-last-child(1 of :is(.hit))))", true),
        (":is(:host(:nth-last-child(1 of :is(:host))))", false),
        (":host(:is(:host,.hit)):is(:host)", true),
        (":is(:host(.absent),.hit)", false),
        (":is(:host(.hit),.absent)", true),
    ] {
        assert_eq!(
            parsed(css).matches_in_context(host, &dom, Some(host)),
            expected,
            "{css}"
        );
    }
}
