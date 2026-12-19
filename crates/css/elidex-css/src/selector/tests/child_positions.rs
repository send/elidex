use super::*;

mod ranks;

const NAMES: [&str; 2] = ["nth-child", "nth-last-child"];

fn selector(css: &str) -> Selector {
    parse_selector_from_str(css)
        .unwrap_or_else(|()| panic!("{css}"))
        .remove(0)
}

fn invalid(css: &str) {
    assert!(parse_selector_from_str(css).is_err(), "{css}");
    assert!(
        crate::parse_single_rule(&format!("{css} {{ color:red }}")).is_none(),
        "{css}"
    );
}

#[test]
fn admission() {
    let inputs = [
        ":nth-child(2)",
        ":nth-last-child(2)",
        ":nth-child(2 of .hit)",
        ":nth-last-child(2 of .hit)",
    ];
    for css in [":first-child", ":nth-of-type(2)"] {
        assert!(parse_selector_from_str(css).is_ok());
    }
    assert_eq!(
        inputs.map(|s| parse_selector_from_str(s).is_ok()),
        [true; 4],
        "{inputs:?}"
    );
    for name in NAMES {
        for (argument, specificity) in [
            ("2", spec(0, 1, 0)),
            ("2 of *", spec(0, 1, 0)),
            ("2 of.hit", spec(0, 2, 0)),
            ("2 OF[hidden]", spec(0, 2, 0)),
            ("2 of/**/span", spec(0, 1, 1)),
            (r"2 \6f f .hit", spec(0, 2, 0)),
            ("even of even", spec(0, 1, 1)),
            ("2 of of", spec(0, 1, 1)),
            ("2 of .hit.target", spec(0, 3, 0)),
            ("2 of .hit, #absent", spec(1, 1, 0)),
            ("2 of .hit.target, div#absent, .hit", spec(1, 1, 1)),
            (
                "2 of :nth-child(odd of #absent, .hit), .target",
                spec(1, 2, 0),
            ),
            ("1 of :nth-of-type(2)", spec(0, 2, 0)),
        ] {
            let css = format!(":{name}({argument})");
            assert_eq!(selector(&css).specificity, specificity, "{css}");
        }
    }
    assert_eq!(selector(r":\6e TH-cHiLd(1)"), selector(":nth-child(1)"));
    assert_eq!(
        selector(":not(:nth-child(2 of :not(.x)))").specificity,
        spec(0, 2, 0)
    );
    let before = selector(":nth-child(2 of .item)::before");
    assert_eq!(before.pseudo_element, Some(PseudoElement::Before));
    assert_eq!(before.specificity, spec(0, 2, 1));
}

#[test]
fn strict_lists_at_every_depth() {
    for name in NAMES {
        for arg in [
            "",
            "of .hit",
            "2of .hit",
            "n ofhit",
            "n + of .hit",
            "2 .hit",
            "2 of",
            "2 of .hit >",
            "2 of > span",
            "2 of .hit,,.x",
            "2 of ,span",
            "2 of .x,",
            "2 of .hit +",
            "2 of .hit, :x-unknown",
            "2 of :x-unknown, .hit",
            "2 of :not(:x-unknown)",
            "2 of :nth-child(1 of .x, ::after)",
            "2 of span:before",
            "2 of ::slotted(*)",
            "2 of div ::before",
            "2 of div > span::after",
            "2 of .x [a=b tail]",
            "2 of .x > [a=b tail]",
            "2 of [a=]",
            "1 2",
            "odd extra",
            "2 of .x ) junk(",
        ] {
            invalid(&format!(":{name}({arg})"));
        }
        invalid(&format!(":{name}"));
        invalid(&format!(":{name} (2)"));
        invalid(&format!(": {name}(2)"));
        invalid(&format!("span, :{name}(2 of .x,)"));
        invalid(&format!(":{name}(2 of .x,), span"));
        invalid(&format!(":not(:{name}(1 of :x-unknown))"));
    }
    invalid(":not(:not(.x))");
}

#[test]
fn filter_and_function_limits() {
    let nested = ":nth-child(1 of :nth-last-child(1 of .x))";
    selector(nested);
    invalid(&format!(":nth-child(1 of :not({nested}))"));
    selector(&format!("{nested},{nested}"));
    let hosts = |depth| format!("{}.x{}", ":host(".repeat(depth), ")".repeat(depth));
    selector(&hosts(16));
    invalid(&hosts(17));
    let branches = |n| format!(":nth-child(1 of {})", vec!["*"; n].join(","));
    let limit = branches(510);
    selector(&format!("{limit},{limit}"));
    invalid(&branches(511));
    invalid(&format!(".x{limit}"));
    invalid(&format!(":nth-child(2 of {})", ".x".repeat(511)));
    invalid(&format!(":nth-child(2 of {}:bad)", "*, ".repeat(509)));
}

#[test]
fn membership_and_formula() {
    let mut dom = EcsDom::new();
    let parent = elem_with_class(&mut dom, "div", "group");
    let children = ["hit", "", "hit target", "hit"].map(|class| {
        let child = elem_with_class(&mut dom, "span", class);
        let text = dom.create_text_ownerless_fixture("gap");
        let comment = dom.create_comment_ownerless_fixture("gap");
        for node in [text, child, comment] {
            assert!(dom.append_child(parent, node));
        }
        child
    });
    let ids = |css: &str| {
        let sel = selector(css);
        "abcd"
            .chars()
            .zip(children)
            .filter_map(|(id, node)| sel.matches(node, &dom).then_some(id))
            .collect::<String>()
    };
    for (css, expected) in [
        (":nth-child(2)", "b"),
        (":nth-last-child(2)", "c"),
        (".hit:nth-child(2)", ""),
        (":nth-child(2 of .hit)", "c"),
        (":nth-last-child(2 of .hit)", "c"),
        (":nth-child(3 of .hit,.target)", "d"),
        (":nth-child(2 of .group > .hit)", "c"),
        (":nth-child(2 of .group .hit)", "c"),
        (":nth-child(2 of .hit + span)", "d"),
        (":nth-child(2 of .hit ~ span)", "c"),
        (":nth-last-child(2 of [class])", "c"),
        (":nth-child(1 of .target)", "c"),
        (":nth-child(n of :not(.hit))", "b"),
        (":nth-child(1 of .hit):nth-last-child(3 of .hit)", "a"),
    ] {
        assert_eq!(ids(css), expected, "{css}");
    }
    for (arg, expected) in [
        ("odd", ["ac", "bd"]),
        ("even", ["bd", "ac"]),
        ("0", [""; 2]),
        ("-2", [""; 2]),
        ("-n", [""; 2]),
        ("-n+2", ["ab", "cd"]),
        ("-2n+4", ["bd", "ac"]),
        ("0n+2", ["b", "c"]),
        ("2n+3", ["c", "b"]),
        ("-2147483648n+2", ["b", "c"]),
        ("2147483647n-2147483646", ["a", "d"]),
        ("2n-2147483648", ["bd", "ac"]),
        ("2n -2147483648", ["bd", "ac"]),
        ("2n - 2147483648", ["bd", "ac"]),
        ("2n- 2147483648", ["bd", "ac"]),
        ("2n - 2147483647", ["ac", "bd"]),
    ] {
        for suffix in ["", " of span"] {
            assert_eq!(
                NAMES.map(|name| ids(&format!(":{name}({arg}{suffix})"))),
                expected,
                "{arg}{suffix}"
            );
        }
    }
}

#[test]
fn nested_positions_in_document_order() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes: Vec<_> = (1..=32)
        .map(|_| {
            let node = elem_with_class(&mut dom, "p", "target");
            assert!(dom.append_child(parent, node));
            node
        })
        .collect();
    for (css, expected) in [
        (
            ":nth-child(even of :nth-child(even))",
            vec![4, 8, 12, 16, 20, 24, 28, 32],
        ),
        (
            ":nth-child(odd of :nth-child(even of :nth-child(even)))",
            vec![4, 12, 20, 28],
        ),
        (
            ":nth-last-child(2n - 2 of :nth-last-child(n of .target))",
            (1..=32).step_by(2).collect(),
        ),
        (
            "p:nth-child(4n of div > p+p:not(empty), :not(*), p:not(p), span, .notthere)",
            vec![5, 9, 13, 17, 21, 25, 29],
        ),
        (":nth-child(3n-1 of [class])", (2..=32).step_by(3).collect()),
    ] {
        let sel = selector(css);
        let actual: Vec<_> = nodes
            .iter()
            .enumerate()
            .filter_map(|(i, &node)| sel.matches(node, &dom).then_some(i + 1))
            .collect();
        assert_eq!(actual, expected, "{css}");
    }
}

#[test]
fn selector_is_physical_tree_and_shadow_context() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "main");
    let previous = elem(&mut dom, "div");
    let host = elem_with_class(&mut dom, "div", "target");
    assert!(dom.append_child(parent, previous));
    assert!(dom.append_child(parent, host));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let leaf = elem_with_class(&mut dom, "span", "hit");
    let mut attrs = Attributes::default();
    attrs.set("class", "hit");
    attrs.set("slot", "missing");
    let other = dom.create_element_ownerless_fixture("span", attrs);
    assert!(dom.append_child(host, leaf));
    assert!(dom.append_child(host, other));
    assert_eq!(dom.assigned_nodes(slot, false), [leaf]);
    // CSS Shadow 1 §3.2.3: the argument is evaluated in the normal tree.
    for (css, expected) in [
        (":host(:nth-child(1 of :host))", false),
        (":host(:nth-child(1 of .target))", true),
    ] {
        for text in [
            css.to_owned(),
            format!(":is({css})"),
            format!(":where({css})"),
        ] {
            let sel = selector(&text);
            assert_eq!(
                sel.matches_in_context(host, &dom, Some(host)),
                expected,
                "{text}"
            );
            assert!(
                !sel.matches_in_context(host, &dom, Some(previous)),
                "{text}"
            );
            assert!(!sel.matches(host, &dom), "{text}");
        }
    }
    let slotted = selector("slot::slotted(span:nth-last-child(2 of .hit))");
    assert!(slotted.matches_slot_leaf(leaf, &dom, host, slot));
    assert!(selector(":nth-child(1 of slot)").matches(slot, &dom));
    assert!(!selector(":nth-child(1 of div slot)").matches(slot, &dom));
    for css in [
        ":not(:host)",
        ":nth-child(1 of .hit, :host)",
        ":nth-child(1 of :not(:host(.x)))",
    ] {
        let nested = selector(css);
        assert!(nested.has_shadow_pseudo());
        assert!(!nested.has_host() && !nested.has_slotted());
    }
}

#[test]
fn non_element_parents_and_detachment() {
    let mut dom = EcsDom::new();
    let child = elem_with_class(&mut dom, "span", "hit");
    assert!(selector(":nth-child(1 of .hit)").matches(child, &dom));
    assert!(!selector(":nth-last-child(1 of .other)").matches(child, &dom));
    for parent in [
        dom.create_document_fragment_ownerless_fixture(),
        dom.create_document_root(),
    ] {
        assert!(dom.append_child(parent, child));
        assert!(selector(":nth-last-child(1 of .hit)").matches(child, &dom));
        for css in [
            ":nth-child(1 of * > .hit)",
            ":nth-child(1 of :not(.x) .hit)",
        ] {
            assert!(!selector(css).matches(child, &dom), "{css}");
        }
    }
}

#[test]
fn preserve_nested_lists_on_reparse() {
    let css = r#":nth-child(2 of [data-x="a,b"], .g > :nth-child(odd of .a,.b)), div"#;
    let sheet = crate::parse_stylesheet(&format!("{css} {{color:red}}"), crate::Origin::Author);
    let rule = &sheet.rules[0];
    assert_eq!(rule.selector_text, css);
    assert_eq!(rule.selectors.len(), 2);
    let source = crate::serialize_stylesheet(&sheet);
    let reparsed = crate::parse_stylesheet(&source, crate::Origin::Author);
    assert_eq!(reparsed.rules[0].selectors, rule.selectors);
}

#[test]
fn signed_formulas_over_overlapping_filters() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..20)
        .map(|i| {
            let node = elem_with_class(&mut dom, "p", ["x", "y", "x y", ""][i % 4]);
            assert!(dom.append_child(parent, node));
            node
        })
        .collect();
    let members: Vec<_> = nodes
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(i, node)| (i % 4 != 3).then_some(node))
        .collect();
    for step in -5..=5 {
        for offset in -5..=5 {
            for name in NAMES {
                let css = format!(":{name}({step}n{offset:+} of .x,.y)");
                let sel = selector(&css);
                let actual: Vec<_> = nodes
                    .iter()
                    .copied()
                    .filter(|&node| sel.matches(node, &dom))
                    .collect();
                let expected: Vec<_> = members
                    .iter()
                    .copied()
                    .enumerate()
                    .filter_map(|(i, node)| {
                        let position = if name == "nth-child" {
                            i + 1
                        } else {
                            members.len() - i
                        };
                        (0..=25)
                            .any(|n| step * n + offset == i32::try_from(position).unwrap())
                            .then_some(node)
                    })
                    .collect();
                assert_eq!(actual, expected, "{css}");
            }
        }
    }
}

#[test]
fn complex_branches_keep_direction_and_order() {
    let parsed = selector(
        r#":nth-last-child(2n - 2147483648 of [data-x="a,b"], .g > :nth-child(odd of .a,.b))"#,
    );
    let [SelectorComponent::NthChild {
        direction,
        formula,
        filter: Some(list),
    }] = parsed.components.as_slice()
    else {
        panic!("{parsed:?}");
    };
    assert_eq!(*direction, NthDirection::FromEnd);
    assert_eq!(*formula, AnPlusB { a: 2, b: i32::MIN });
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], selector(r#"[data-x="a,b"]"#));
    let [SelectorComponent::NthChild {
        direction,
        formula,
        filter: Some(nested),
    }, SelectorComponent::Child, SelectorComponent::Class(group)] = list[1].components.as_slice()
    else {
        panic!("{list:?}");
    };
    assert_eq!(group, "g");
    assert_eq!(*direction, NthDirection::FromStart);
    assert_eq!(*formula, AnPlusB { a: 2, b: 1 });
    assert_eq!(nested, &[selector(".a"), selector(".b")]);
}

#[test]
fn selector_is_combined_limits_on_the_normal_stack() {
    let mut dom = EcsDom::new();
    let node = elem_with_class(&mut dom, "div", "x");
    let css = format!(
        "{}:nth-child(1 of :nth-child(1 of {})){}",
        ":host(".repeat(14),
        ".x".repeat(495),
        ")".repeat(14)
    );
    assert!(!selector(&css).matches_in_context(node, &dom, Some(node)));
    invalid(&format!(".x{css}"));
    for function in [":is(", ":where("] {
        let deep = |n, classes| {
            format!(
                ":host({}:nth-child(1 of :nth-child(1 of {})){})",
                function.repeat(n),
                ".x".repeat(classes),
                ")".repeat(n)
            )
        };
        let valid = deep(13, 495);
        assert!(selector(&valid).matches_in_context(node, &dom, Some(node)));
        invalid(&deep(13, 496));
        invalid(&deep(14, 494));
    }
    invalid(&format!(
        "{}:nth-child(1 of :nth-child(1 of {})){}",
        ":host(".repeat(15),
        ".x".repeat(494),
        ")".repeat(15)
    ));
    let chain = format!(":nth-child(1 of {}div)", "div > ".repeat(254));
    let mut parent = node;
    for _ in 0..254 {
        let next = elem(&mut dom, "div");
        assert!(dom.append_child(parent, next));
        parent = next;
    }
    assert!(selector(&chain).matches(parent, &dom));
    invalid(&format!("div > {chain}"));
}

mod strict_list_context {
    use super::*;

    fn valid(css: &str) -> Vec<Selector> {
        let parsed = parse_selector_from_str(css).unwrap_or_else(|()| panic!("{css}"));
        let rule = crate::parse_single_rule(&format!("{css} {{ color:red }}")).unwrap();
        assert_eq!(parsed, rule.selectors, "{css}");
        assert_eq!(rule.selector_text, css);
        parsed
    }

    #[test]
    fn list_and_compound_grammar() {
        for (name, expected) in [
            ("nth-child", NthDirection::FromStart),
            ("nth-last-child", NthDirection::FromEnd),
        ] {
            let parsed = valid(&format!(".a, :{name}(2 of .x, #y)::before"));
            assert_eq!(parsed.len(), 2);
            assert_eq!(parsed[0], selector(".a"));
            assert_eq!(parsed[0].specificity, spec(0, 1, 0));
            assert_eq!(parsed[1].specificity, spec(1, 1, 1));
            assert_eq!(parsed[1].pseudo_element, Some(PseudoElement::Before));
            let [SelectorComponent::NthChild {
                direction,
                formula,
                filter: Some(list),
            }] = parsed[1].components.as_slice()
            else {
                panic!("{parsed:?}");
            };
            assert_eq!(*direction, expected);
            assert_eq!(*formula, AnPlusB { a: 0, b: 2 });
            assert_eq!(list, &[selector(".x"), selector("#y")]);

            let nested = valid(&format!(":not(:{name}(1 of div > :not(.x)))"));
            assert_eq!(nested[0].specificity, spec(0, 2, 1));
            for pseudo in ["::before", ":after", "slot::slotted(*)"] {
                for prefix in ["", "div ", "div > "] {
                    invalid(&format!(":{name}(1 of {prefix}{pseudo})"));
                }
                for wrapper in ["not", "host"] {
                    invalid(&format!(":{wrapper}({pseudo})"));
                }
            }
            for bad in [
                "",
                ".x:unknown",
                ".x >",
                "[a=b tail]",
                ".x junk()",
                "::slotted(*).tail",
                ":host(.x .y)",
                ":nth-of-type(2 of .x)",
                ":x-unknown(.hit)",
            ] {
                for css in [
                    format!("{bad},.a"),
                    format!(".a,{bad},.b"),
                    format!(".a,{bad}"),
                ] {
                    invalid(&css);
                    invalid(&format!(":{name}(1 of {css})"));
                }
            }
        }
        let leaf = valid("::slotted(:not(.x))::after");
        assert_eq!(leaf[0].specificity, spec(0, 1, 2));
        assert_eq!(leaf[0].pseudo_element, Some(PseudoElement::After));
        assert_eq!(valid("::before, :after, slot::slotted(*)").len(), 3);
        invalid(":not(:not(.x))");
    }

    #[test]
    fn charge_boundaries() {
        let full = ".x".repeat(511);
        assert_eq!(valid(&format!("{full},{full}")).len(), 2);
        invalid(&format!("{full}.x,{full}"));
        invalid(&format!("{full},{full}.x"));
        for (n, suffix) in [
            (509, " div"),
            (509, ">div"),
            (509, "::slotted(*)::before"),
            (510, "::before"),
        ] {
            let css = format!("{}{suffix}", ".x".repeat(n));
            valid(&css);
            invalid(&format!(".x{css}"));
        }
        for name in NAMES {
            let branches = vec!["*"; 510].join(",");
            let css = format!(":{name}(1 of {branches})");
            assert_eq!(valid(&format!("{css},{css}")).len(), 2);
            invalid(&format!(".x{css}"));
            invalid(&format!(":{name}(1 of {branches},*)"));
        }
    }

    fn hosts(depth: usize) -> String {
        format!("{}.x{}", ":host(".repeat(depth), ")".repeat(depth))
    }

    #[test]
    fn sibling_paths() {
        valid(&hosts(16).repeat(2));
        for name in NAMES {
            let pair = |a: &str, b: &str| format!(":{name}(1 of {a},{b})");
            let good = hosts(15);
            let bad = hosts(16);
            valid(&pair(&good, &good));
            invalid(&pair(&good, &bad));
            invalid(&pair(&bad, &good));
            let left = ":nth-child(1 of :nth-child(1))";
            let right = ":nth-last-child(1 of .x)";
            valid(&pair(left, right));
            let extra = ":nth-child(1 of :not(:nth-child(1 of .x)))";
            invalid(&pair(extra, right));
            invalid(&pair(left, extra));
        }
    }

    #[test]
    fn rule_recovery() {
        let sheet = |middle: &str| {
            crate::parse_stylesheet(
                &format!(".first {{color:red}}  {middle}  {{color:blue}} .last {{color:green}}"),
                crate::Origin::Author,
            )
        };
        let reference = sheet(".middle");
        assert_eq!(reference.rules.len(), 3);
        let good = ".a, :nth-child(2 of .x, #y)::before";
        let kept = sheet(good);
        assert_eq!(kept.rules.len(), 3);
        assert_eq!(kept.rules[1].selector_text, good);
        assert_eq!(kept.rules[1].selectors, valid(good));
        for bad in [".x,:unknown".to_owned(), hosts(17), ".x".repeat(512)] {
            let parsed = sheet(&bad);
            assert_eq!(parsed.rules.len(), 2, "{bad}");
            for (rule, index) in parsed.rules.iter().zip([0, 2]) {
                let control = &reference.rules[index];
                assert_eq!(rule.selector_text, control.selector_text);
                assert_eq!(rule.declarations, control.declarations);
            }
        }
    }
}
