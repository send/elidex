use super::*;

const FUNCTIONS: [&str; 2] = ["nth-of-type", "nth-last-of-type"];

fn selector(css: &str) -> Selector {
    parse_selector_from_str(css)
        .unwrap_or_else(|()| panic!("invalid {css}"))
        .remove(0)
}

#[test]
fn typed_positions_parse_in_both_directions() {
    let inputs = ["span:nth-of-type(2)", "span:nth-last-of-type(1)"];
    assert!(parse_selector_from_str("span:first-of-type").is_ok());
    assert_eq!(
        inputs.map(|s| parse_selector_from_str(s).is_ok()),
        [true; 2],
        "{inputs:?}"
    );
    for (name, direction) in FUNCTIONS
        .into_iter()
        .zip([NthDirection::FromStart, NthDirection::FromEnd])
    {
        for (argument, a, b) in [
            ("odd", 2, 1),
            ("even", 2, 0),
            ("EVEN", 2, 0),
            ("1", 0, 1),
            ("+1", 0, 1),
            ("-1", 0, -1),
            ("5n", 5, 0),
            ("5N", 5, 0),
            ("+n", 1, 0),
            ("n", 1, 0),
            ("N", 1, 0),
            ("-n", -1, 0),
            ("-N", -1, 0),
            ("5n-5", 5, -5),
            ("5N-5", 5, -5),
            ("+n-5", 1, -5),
            ("n-5", 1, -5),
            ("-n-5", -1, -5),
            ("5n +5", 5, 5),
            ("5n -5", 5, -5),
            ("+n +5", 1, 5),
            ("n +5", 1, 5),
            ("+n -5", 1, -5),
            ("-n +5", -1, 5),
            ("-n -5", -1, -5),
            ("5n- 5", 5, -5),
            ("-5n- 5", -5, -5),
            ("+n- 5", 1, -5),
            ("n- 5", 1, -5),
            ("-n- 5", -1, -5),
            ("5n + 5", 5, 5),
            ("5n - 5", 5, -5),
            ("+n + 5", 1, 5),
            ("n + 5", 1, 5),
            ("+n - 5", 1, -5),
            ("-n + 5", -1, 5),
            ("-n - 5", -1, -5),
            ("-n + 2", -1, 2),
            ("2n/**/+/**/1", 2, 1),
        ] {
            let css = format!(":{name}({argument})");
            let parsed = selector(&css);
            assert_eq!(parsed.specificity, spec(0, 1, 0), "{css}");
            assert_eq!(
                parsed.components,
                [SelectorComponent::NthOfType {
                    direction,
                    formula: AnPlusB { a, b }
                }],
                "{css}"
            );
        }
        assert_eq!(
            selector(&format!("span:{name}(1)")).specificity,
            spec(0, 1, 1)
        );
        assert_eq!(
            selector(&format!(":not(:{name}(1))")).specificity,
            spec(0, 1, 0)
        );
    }
    assert_eq!(
        selector("span:nth-of-type(1):nth-last-of-type(1)").specificity,
        spec(0, 2, 1)
    );
    assert_eq!(selector(r":\6e th-OF-TyPe(1)"), selector(":nth-of-type(1)"));
}

#[test]
fn typed_positions_reject_partial_arguments_and_lists() {
    for name in FUNCTIONS {
        for argument in [
            "",
            " ",
            "+ n",
            "3 n",
            "+ 2",
            "2.0n",
            "1e2",
            "n 1",
            "1 - n",
            "n+",
            "n + -1",
            "n- +1",
            "2n--1",
            "odd extra",
            "2,3",
            "calc(2)",
            "2 of span",
            ":nth-of-type(1)",
            "+ n-5",
            "+ n +5",
            "n 5",
            "-n 5",
            "5n- -5",
            "5n- +5",
            "+ n- 5",
            "n- +5",
            "n- -5",
            "-n- +5",
            "-n- -5",
            "5n + +5",
            "5n + -5",
            "5n - +5",
            "+ n + 5",
            "+n + +5",
            "+n + -5",
            "+n - +5",
            "+n - -5",
            "-n + -5",
            "-n - +5",
            "-n - -5",
            "0 - n",
            "-1 + n",
            "2 n + 2",
            "-n + +5",
            "5n - -5",
            "- 2n",
            "+ 2n",
            "+2 n",
        ] {
            let css = format!(":{name}({argument})");
            assert!(parse_selector_from_str(&css).is_err(), "{css}");
        }
        for css in [
            format!(":{name}"),
            format!(": {name}(2)"),
            format!(":{name} (1)"),
            format!(":{name}(1))"),
            format!("span::before:{name}(2)"),
            format!("span.x:{name}(2 extra)"),
            format!("span, :{name}(2 of span)"),
            format!(":{name}(n+), span"),
            format!(":not(:{name}(n 1))"),
            format!(":{name}(1), :x-unknown"),
            format!(":{name}(1):not(:x-unknown)"),
            format!(":host(.x:{name}(1 b))"),
            format!("::slotted(:{name}(1 b))"),
        ] {
            assert!(parse_selector_from_str(&css).is_err(), "{css}");
            assert!(
                crate::parse_single_rule(&format!("{css} {{ color: red }}")).is_none(),
                "{css}"
            );
        }
    }
}

#[test]
fn typed_positions_select_ordered_ids() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes = [
        ('a', "span"),
        ('b', "em"),
        ('c', "span"),
        ('d', "span"),
        ('e', "em"),
        ('f', "span"),
    ]
    .map(|(id, tag)| {
        let node = elem(&mut dom, tag);
        let text = dom.create_text_ownerless_fixture("text");
        let comment = dom.create_comment_ownerless_fixture("comment");
        for child in [text, node, comment] {
            assert!(dom.append_child(parent, child));
        }
        (id, node)
    });
    for (argument, expected) in [
        ("1", ["a", "f"]),
        ("2", ["c", "d"]),
        ("0n+2", ["c", "d"]),
        ("odd", ["ad", "cf"]),
        ("2n-1", ["ad", "cf"]),
        ("even", ["cf", "ad"]),
        ("-n+2", ["ac", "df"]),
        ("-2n+4", ["cf", "ad"]),
        ("2n+3", ["d", "c"]),
        ("n", ["acdf"; 2]),
        ("+n", ["acdf"; 2]),
        ("0", [""; 2]),
        ("-2", [""; 2]),
        ("-n", [""; 2]),
        ("0n+0", [""; 2]),
        ("5", [""; 2]),
        ("-2147483648n+2", ["c", "d"]),
        ("2147483647n-2147483646", ["a", "f"]),
        ("-n+2147483647", ["acdf"; 2]),
        ("2n-2147483648", ["cf", "ad"]),
        ("2n -2147483648", ["cf", "ad"]),
        ("2n - 2147483648", ["cf", "ad"]),
        ("2n- 2147483648", ["cf", "ad"]),
        ("2n -/**/ 0002147483648", ["cf", "ad"]),
        ("2n - 2147483647", ["ad", "cf"]),
    ] {
        let actual = FUNCTIONS.map(|name| {
            let sel = selector(&format!("span:{name}({argument})"));
            nodes
                .iter()
                .filter_map(|&(id, node)| sel.matches(node, &dom).then_some(id))
                .collect::<String>()
        });
        assert_eq!(actual, expected, "{argument}");
    }
}

#[test]
fn typed_positions_use_host_and_slotted_subjects() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "main");
    let previous = elem(&mut dom, "div");
    let host = elem(&mut dom, "div");
    assert!(dom.append_child(parent, previous));
    assert!(dom.append_child(parent, host));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let assigned = elem(&mut dom, "span");
    let other = elem_with_attr(&mut dom, "span", "slot", "missing");
    assert!(dom.append_child(host, assigned));
    assert!(dom.append_child(host, other));
    assert_eq!(dom.assigned_nodes(slot, false), [assigned]);
    assert!(selector(":host(:nth-of-type(2))").matches_in_context(host, &dom, Some(host)));
    assert!(!selector(":host(:nth-of-type(1))").matches_in_context(host, &dom, Some(host)));
    assert!(selector("::slotted(span:nth-last-of-type(2))")
        .matches_slot_leaf(assigned, &dom, host, slot));
    assert!(!selector("::slotted(span:nth-last-of-type(1))")
        .matches_slot_leaf(assigned, &dom, host, slot));
}

#[test]
fn typed_positions_count_beyond_ten_thousand() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    for _ in 0..10_002 {
        let child = elem(&mut dom, "span");
        assert!(dom.append_child(parent, child));
    }
    // Exercise both position families on the same wide list.
    let first = dom.first_element_child(parent).unwrap();
    let last = dom.last_element_child(parent).unwrap();
    for (name, node) in [("nth-child", last), ("nth-last-child", first)] {
        assert!(selector(&format!(":{name}(10002 of span)")).matches(node, &dom));
        assert!(!selector(&format!(":{name}(10003)")).matches(node, &dom));
    }
    for (name, node) in FUNCTIONS.into_iter().zip([last, first]) {
        assert!(selector(&format!(":{name}(10002)")).matches(node, &dom));
        assert!(!selector(&format!(":{name}(10003)")).matches(node, &dom));
    }
}
