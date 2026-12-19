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
fn selector_where_nested_members_and_weight() {
    let mut dom = EcsDom::new();
    let hit = elem_with_class(&mut dom, "span", "hit");
    let other = elem_with_class(&mut dom, "span", "other");
    let sel = parsed(":is(.other,:where(.hit))");
    assert!(sel.matches(hit, &dom));
    assert_eq!(branches(&sel), &[parsed(".other"), parsed(":where(.hit)")]);
    assert!(sel.matches(other, &dom));
    assert_ne!(parsed(":is(*)"), parsed(":where(*)"));
    assert_eq!(
        branches(&parsed(":where(#absent,.hit)")),
        &[parsed("#absent"), parsed(".hit")]
    );
    for (css, weight) in [
        (":WhErE(.hit,#absent)", spec(0, 0, 0)),
        (r":\77 here(/**/.hit)", spec(0, 0, 0)),
        (":is(.hit,#absent)", spec(1, 0, 0)),
        (":is(:where(#absent,.hit),span)", spec(0, 0, 1)),
        (":where(:is(#absent,.hit))", spec(0, 0, 0)),
        (".hit:where(#absent,span)", spec(0, 1, 0)),
        (":nth-child(1 of :where(#absent,.hit))", spec(0, 1, 0)),
        (":nth-last-child(1 of :is(#absent,.hit))", spec(1, 1, 0)),
        (":not(:where())", spec(0, 0, 0)),
        (":where(.hit", spec(0, 0, 0)),
        (":where(.hit,!,;)", spec(0, 0, 0)),
        (":where(,.hit,#bad:unknown,)", spec(0, 0, 0)),
    ] {
        let s = parsed(css);
        assert_eq!(s.specificity, weight, "{css}");
        assert!(s.matches(hit, &dom), "{css}");
        dom.set_attribute(hit, "id", "absent");
        assert!(s.matches(hit, &dom), "{css}");
        dom.remove_attribute(hit, "id");
    }
    assert_eq!(sel.specificity, spec(0, 1, 0));
}

#[test]
fn slotted_is_dropped_before_dom_admission() {
    for function in [":is(", ":where("] {
        let mut dom = EcsDom::new();
        let hit = elem_with_class(&mut dom, "span", "hit");
        for css in [
            ":is(.hit,::slotted(*))",
            ":is(.hit,slot > ::slotted(*))",
            ":not(:is(::slotted(*)))",
            ":nth-child(1 of :is(.hit,::slotted(*)))",
            ":is(.hit,::slotted(*)::before,:before,::after)",
        ] {
            let sel = parsed(&css.replace(":is(", function));
            assert!(!sel.has_shadow_pseudo(), "{css}");
            assert!(sel.matches(hit, &dom), "{css}");
        }
        assert!(!parsed(&":is(::slotted(*))".replace(":is(", function)).matches(hit, &dom));
        assert_eq!(
            parsed(&":is(.hit)::before".replace(":is(", function)).pseudo_element,
            Some(PseudoElement::Before)
        );
    }
}

#[test]
fn strict_and_bad_tokens() {
    for function in [":is(", ":where("] {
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
            let css = css.replace(":is", function.trim_end_matches('('));
            assert!(parse_selector_from_str(&css).is_err(), "{css:?}");
        }
    }
}

#[test]
fn attempts_and_components_are_independent() {
    for function in [":is(", ":where("] {
        let empty = |n: usize| format!("{function}{})", ",".repeat(n - 1));
        let wide = |n: usize| format!("{function}{}.hit)", ",".repeat(n));
        let many = |n| format!("{function}{})", vec!["*"; n].join(","));
        let nested = |n| format!("{function}{} junk(),.hit)", empty(n));
        let depth = |n| format!("{}.hit{}", function.repeat(n), ")".repeat(n));
        let blocks = |n| {
            format!(
                "{function}.hit,:unknown({}{}))",
                "[".repeat(n),
                "]".repeat(n)
            )
        };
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
}

#[test]
fn complete_branches_and_strict_recovery() {
    for function in [":is(", ":where("] {
        let mut dom = EcsDom::new();
        let node = elem_with_class(&mut dom, "span", "hit a,b");
        let good = r#":is(, .hit, :unknown(a,b), [x="a,b"], .bad >, > .x, )"#;
        for css in [
            good,
            r":is(.a\,b)",
            ":is(:unknown([a,b],{a,b},(a,b)),.hit)",
            ":is(.hit,:nth-of-type(2 of .x))",
        ] {
            assert!(
                parsed(&css.replace(":is(", function)).matches(node, &dom),
                "{css}"
            );
        }
        for name in ["nth-child", "nth-last-child"] {
            assert!(parsed(&format!(":{name}(1 of {function}.hit,:unknown))")).matches(node, &dom));
            assert!(
                parsed(&format!("{function}.hit,:{name}(1 of .hit,:unknown))")).matches(node, &dom)
            );
        }
        let good = good.replace(":is(", function);
        let sheet = crate::parse_stylesheet(
        &format!("{good} {{color:red}} {function}.hit),:unknown {{color:blue}} .next {{color:green}}"),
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
}

fn branches(sel: &Selector) -> &[Selector] {
    let [SelectorComponent::MatchesAny(_, list)] = sel.components.as_slice() else {
        panic!("{sel:?}")
    };
    list
}

#[test]
fn branch_order_and_function_limits() {
    for function in [":is(", ":where("] {
        let sel =
            parsed(&r#":is(,.hit,:unknown(a,b),[x="a,b"],.bad >,>.x,)"#.replace(":is(", function));
        assert_eq!(branches(&sel), &[parsed(".hit"), parsed(r#"[x="a,b"]"#)]);
        assert_eq!(
            branches(&parsed(&":is(.hit,::slotted(*))".replace(":is(", function))),
            &[parsed(".hit")]
        );
        for empty in [":is()", ":is(,,)", ":is(::slotted(*))", ":is(:unknown)"] {
            assert!(branches(&parsed(&empty.replace(":is(", function))).is_empty());
        }
        let discarded = |n| format!("{function}{}:unknown,.hit)", ".x".repeat(n));
        let unknown = |n| format!("{function}{}.hit)", ":unknown(a,b),".repeat(n));
        let shared = |n| {
            format!(
                ":nth-child(1 of {function}{}),:is({}))",
                ",".repeat(254),
                ",".repeat(n)
            )
        };
        let filters = |inner: &str| {
            format!("{function}.hit,:nth-child(1 of :is(:nth-last-child(1 of :is({inner})))))")
        };
        for (ok, bad) in [
            (discarded(509), discarded(510)),
            (unknown(510), unknown(511)),
            (shared(255), shared(256)),
            (filters(".x"), filters(":nth-child(1 of .x)")),
        ] {
            parsed(&ok);
            for css in [
                format!("{function}.hit,{bad})"),
                format!("{function}{bad},.hit)"),
                bad,
            ] {
                assert!(parse_selector_from_str(&css).is_err(), "{css}");
            }
        }
    }
}

#[test]
fn nested_hosts_and_reverse_filter() {
    for function in [":is(", ":where("] {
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
                parsed(&css.replace(":is(", function)).matches_in_context(host, &dom, Some(host)),
                expected,
                "{css}"
            );
        }
    }
}
