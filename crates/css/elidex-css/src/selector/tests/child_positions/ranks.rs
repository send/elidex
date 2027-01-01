use super::*;
use crate::selector::rank::stats::{measure, Counts};
use elidex_ecs::{Namespace, NewNodeOwner};

fn siblings(m: usize, hit: impl Fn(usize) -> bool) -> (EcsDom, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes = (1..=m)
        .map(|i| {
            let child = elem_with_class(&mut dom, "span", if hit(i) { "hit active" } else { "" });
            assert!(dom.append_child(parent, child));
            child
        })
        .collect();
    (dom, nodes)
}

fn ids(dom: &EcsDom, nodes: &[Entity], sel: &Selector) -> Vec<usize> {
    nodes
        .iter()
        .enumerate()
        .filter_map(|(i, &node)| sel.matches(node, dom).then_some(i + 1))
        .collect()
}

fn compare(dom: &EcsDom, nodes: &[Entity], css: &str) -> (Vec<usize>, Counts) {
    let sel = selector(css);
    let (actual, c) = measure(false, || ids(dom, nodes, &sel));
    let (expected, _) = measure(true, || ids(dom, nodes, &sel));
    assert_eq!(actual, expected, "{css} {c:?}");
    (actual, c)
}

fn visits(c: Counts) -> usize {
    c.root + c.total + c.replay + c.independent + c.adjacent + c.general
}

// The release timing probe uses this same fixture and logs its input key.
const MIXED: &str = ":nth-child(odd of :nth-last-child(odd of :nth-last-child(odd)))";
const TYPED: &str = ":nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))";
const RANK_INPUTS: [(&str, &str); 3] = [("mixed", MIXED), ("typed", TYPED), ("names", TYPED)];

fn rank_input(case: &str, width: usize) -> (EcsDom, Entity, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut parent = doc;
    for tag in ["html", "body", "div"] {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        parent = node;
    }
    let nodes: Vec<_> = (1..=width)
        .map(|i| {
            let tag = if case == "names" && i % 2 == 0 {
                "b"
            } else {
                "span"
            };
            let mut attrs = Attributes::default();
            attrs.set("class", "hit");
            let child = dom.create_element_ownerless_fixture(tag, attrs);
            assert!(dom.append_child(parent, child));
            child
        })
        .collect();
    (dom, parent, nodes)
}

fn rank_input_key(case: &str, css: &str, dom: &EcsDom, nodes: &[Entity]) -> String {
    let m = nodes.len();
    let mut spans = 0;
    for (i, &node) in nodes.iter().enumerate() {
        let span = dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Local("span"));
        assert_eq!(span, case != "names" || i % 2 == 0);
        assert_eq!(
            dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Local("b")),
            !span
        );
        spans += usize::from(span);
    }
    format!(
        "{case} m={m} css={css} tags={} span={spans} b={}",
        if case == "names" {
            "(span,b)*"
        } else {
            "span*"
        },
        m - spans
    )
}

#[test]
fn mixed_direction_counts() {
    for m in [32usize, 64, 128, 256] {
        for (case, css) in RANK_INPUTS {
            let (dom, _, nodes) = rank_input(case, m);
            let filter = css
                .strip_prefix(":nth-child(odd of ")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            let wrappers = ["is", "where"]
                .map(|kind| selector(&format!(":nth-child(odd of :{kind}({filter}))")));
            let key = rank_input_key(case, css, &dom, &nodes);
            let sel = selector(css);
            let mut matched = Vec::new();
            let first = if case == "names" { 3 } else { 2 };
            let mut roots = 0;
            let mut totals = 0;
            for (i, &node) in (1..=m).zip(&nodes) {
                let (hit, c) = measure(false, || sel.matches(node, &dom));
                // Each read needs the terminal reverse population. Only
                // a successful terminal test requests the middle total.
                let expected = Counts {
                    root: i,
                    total: if i < first { m } else { 2 * m },
                    ..Counts::default()
                };
                assert_eq!(c, expected, "{key} subject {i}");
                for wrapped in &wrappers {
                    assert_eq!(
                        measure(false, || wrapped.matches(node, &dom)),
                        (hit, c),
                        "{key} {wrapped:?} subject {i}"
                    );
                }
                roots += c.root;
                totals += c.total;
                if hit {
                    matched.push(i);
                }
            }
            let expected: Vec<_> = (4..=m).step_by(8).collect();
            assert_eq!(matched, expected, "{key}");
            if m == 32 {
                assert_eq!(measure(true, || ids(&dom, &nodes, &sel)).0, expected);
            }
            assert_eq!(roots, m * (m + 1) / 2);
            assert_eq!(totals, m * (2 * m + 1 - first));
            println!(
                "COUNTS {key} hits={} root={roots} total={totals} replay=0 independent=0",
                matched.len()
            );
        }
    }
}

#[test]
fn dense_chains() {
    for m in [32, 64, 128, 256] {
        let (dom, nodes) = siblings(m, |_| true);
        for name in NAMES {
            let css = format!(":{name}(odd of :{name}(even of :{name}(even)))");
            let sel = selector(&css);
            let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
            let expected: Vec<_> = (1..=m)
                .filter(|&i| {
                    let rank = if name == NAMES[0] { i } else { m + 1 - i };
                    rank % 8 == 4
                })
                .collect();
            assert_eq!(actual, expected);
            assert_eq!(
                c,
                Counts {
                    root: m * (m + 1) / 2,
                    ..Counts::default()
                }
            );
            let far = if name == NAMES[0] { m - 1 } else { 0 };
            assert_eq!(measure(false, || sel.matches(nodes[far], &dom)).1.root, m);
        }
        for (css, expected) in [
            (
                ":nth-last-child(odd of :nth-child(even of :nth-of-type(odd)))",
                (7..=m).step_by(8).collect(),
            ),
            (":nth-child(odd of :first-of-type)", vec![1]),
            (":nth-child(odd of :last-of-type)", vec![m]),
            (":nth-child(odd of :only-of-type)", vec![]),
        ] {
            let sel = selector(css);
            let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
            assert_eq!(actual, expected, "{css} at {m}");
            if m == 32 {
                assert_eq!(actual, measure(true, || ids(&dom, &nodes, &sel)).0);
            }
            assert_eq!((c.replay, c.independent), (0, 0));
            assert!(visits(c) <= 3 * m * m);
            assert!(visits(measure(false, || sel.matches(nodes[m - 1], &dom)).1) <= 3 * m);
        }
    }
}

#[test]
fn late_reverse_type_demand() {
    for m in [32, 64, 128, 256] {
        let prefix = 199 * m / 256;
        let (dom, nodes) = siblings(m, |i| i <= prefix);
        let sel =
            selector(":nth-child(odd of .hit, :nth-last-child(odd of :nth-last-of-type(odd)))");
        let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
        let expected: Vec<_> = (1..=m)
            .filter(|&i| i <= prefix || (m - i) % 4 == 0)
            .step_by(2)
            .collect();
        assert_eq!(actual, expected);
        assert!(visits(c) <= 6 * m * m);
        let (hit, last) = measure(false, || sel.matches(nodes[m - 1], &dom));
        assert_eq!(hit, expected.contains(&m));
        assert_eq!(
            (last.root, last.replay, last.total, last.independent),
            (m, prefix, 2 * m, 0)
        );
        if m == 256 {
            assert!(!hit);
            assert_eq!(visits(last), 967);
        }
    }
}

#[test]
fn identity_needs_only_membership() {
    let (dom, nodes) = siblings(256, |i| i < 256);
    for name in NAMES {
        let inner = format!(":{name}(n of :nth-child(4) ~ span)");
        for (css, want, outer) in [
            (inner.clone(), true, 0),
            (format!(":nth-child(odd of .hit, {inner})"), false, 256),
            (format!(":nth-last-child(odd of .hit, {inner})"), true, 1),
        ] {
            let sel = selector(&css);
            let (hit, c) = measure(false, || sel.matches(nodes[255], &dom));
            assert_eq!(hit, want, "{css}");
            assert_eq!((c.identity, c.root, c.filtered), (1, outer, 0));
            let counts = (c.starts, c.independent, c.general, c.replay, c.total);
            match outer {
                0 => assert_eq!(counts, (252, 32634, 0, 0, 0)),
                1 => assert_eq!(counts, (0, 0, 252, 1, 256)),
                _ => assert_eq!(counts, (0, 0, 4, 0, 0)),
            }
        }
        let (hit, c) = measure(false, || selector(&inner).matches(nodes[3], &dom));
        assert!(!hit);
        assert_eq!((c.starts, c.independent, c.identity), (3, 6, 1));
        for (i, expected) in [(0, true), (255, false)] {
            let sel = selector(&format!(":{name}(n of .hit)"));
            let (hit, c) = measure(false, || sel.matches(nodes[i], &dom));
            assert_eq!(hit, expected);
            assert_eq!(visits(c), 0);
        }
    }
}

#[test]
fn subject_guard_rejects_before_any_walk() {
    for (name, subject) in [(NAMES[0], 256), (NAMES[1], 1)] {
        let (dom, nodes) = siblings(256, |i| i != subject);
        for guard in [
            ":nth-child(even of :nth-child(4) ~ span).active",
            ":nth-child(even of :nth-child(4) ~ span.active)",
            ":host(:nth-child(even of :nth-child(4) ~ span))",
        ] {
            let sel = selector(&format!(":{name}(odd of {guard})"));
            let (hit, c) = measure(false, || sel.matches(nodes[subject - 1], &dom));
            assert!(!hit);
            assert_eq!(c, Counts::default(), "{guard}");
        }
        let alt = selector(&format!(
            ":{name}(even of :nth-child(even of .missing),span)"
        ));
        assert!(alt.matches(nodes[subject - 1], &dom));
    }
}

#[test]
fn shifted_alternative_counts() {
    for m in [32, 64, 128, 256] {
        let t = m / 2 + 1;
        for gaps in [false, true] {
            let (dom, nodes) = siblings(m, |i| !gaps || !(t..=t + 1).contains(&i));
            for expensive_first in [false, true] {
                let expensive = ":nth-child(even of :nth-child(4) ~ span)";
                let list = if expensive_first {
                    format!("{expensive}, .hit")
                } else {
                    format!(".hit, {expensive}")
                };
                let sel = selector(&format!(":nth-child(odd of {list})"));
                let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
                let expected: Vec<_> = (1..=m).filter(|&i| !gaps || i != t).step_by(2).collect();
                assert_eq!(actual, expected);
                let (mut entries, mut second) = (0, 0);
                for i in 1..=m {
                    let h = if expensive_first {
                        i
                    } else if gaps && i >= t {
                        i.min(t + 1)
                    } else {
                        0
                    };
                    entries += h.saturating_sub(1).min(4);
                    for j in 1..=h {
                        second += usize::from(if expensive_first {
                            j <= 4 || j % 2 == 1
                        } else {
                            j >= t
                        });
                    }
                }
                assert_eq!(
                    (c.starts, c.independent, c.second, c.general),
                    (0, 0, second, entries),
                    "{m} {list}"
                );
                assert_eq!(c.root, m * (m + 1) / 2);
                assert_eq!(
                    c.replay,
                    if !expensive_first && gaps {
                        (t - 1) * (m - t + 1)
                    } else {
                        0
                    }
                );
                assert!(visits(c) <= 4 * m * m);
                if !expensive_first && !gaps {
                    assert_eq!((c.replay, c.total), (0, 0));
                }
                if !expensive_first && gaps {
                    let (_, far) = measure(false, || sel.matches(nodes[m - 1], &dom));
                    assert_eq!((far.second, far.replay), (2, t - 1));
                }
            }
        }
    }
}

#[test]
fn sparse_gaps_and_reordered_branches() {
    for gap in [3, 9] {
        let (dom, nodes) = siblings(16, |i| ![gap, gap + 1, gap + 5].contains(&i));
        for name in NAMES {
            for list in [
                ".hit, :nth-child(even of :nth-child(4) ~ span)",
                ":nth-child(even of :nth-child(4) ~ span),.hit",
                ".hit, :nth-last-child(even of :nth-child(4) ~ span)",
                ":nth-child(odd):nth-of-type(odd),:not(:nth-last-child(even)),:nth-last-of-type(odd)",
                ".hit,:nth-last-child(odd of :nth-last-of-type(odd)),:nth-of-type(even)",
                ":not(:nth-child(even of .hit))",
                ":nth-child(odd of :nth-child(n))",
                ":nth-child(n of :nth-last-of-type(odd))",
                ":nth-child(-2147483648n+2 of .hit)",
                ":nth-child(2147483647n-2147483646 of .hit)",
                ":nth-of-type(0n+2):nth-last-of-type(-n+15)",
            ]{
                let (_,c)=compare(&dom,&nodes,&format!(":{name}(odd of {list})"));
                if !list.contains('~'){assert!(visits(c)<=15*16*16);}
            }
        }
    }
    let (dom, nodes) = siblings(32, |_| true);
    for branch in [
        ":nth-last-child(even of :nth-child(4) ~ span)",
        ":nth-child(even of :nth-child(4) ~ span).missing",
        ":host(:nth-child(even of :nth-child(4) ~ span))",
    ] {
        let (_, c) = compare(&dom, &nodes, &format!(":nth-child(odd of .hit, {branch})"));
        assert_eq!(
            (c.second, c.total, c.replay, c.starts, c.independent),
            (0, 0, 0, 0, 0)
        );
    }
}

#[test]
fn shifts_start_fresh_and_restore_the_outer_stream() {
    let (mut dom, nodes) = siblings(8, |_| true);
    let parent = dom.get_parent(nodes[0]).unwrap();
    for &node in &nodes {
        let text = dom.create_text_ownerless_fixture("gap");
        let comment = dom.create_comment_ownerless_fixture("gap");
        assert!(dom.insert_before(parent, text, node));
        assert!(dom.insert_before(parent, comment, node));
    }
    for (css, want) in [
        (":nth-child(2 of :nth-child(even) + span)", vec![5]),
        (":nth-last-child(2 of :nth-child(4) ~ span)", vec![7]),
        (
            ":nth-child(odd of :nth-child(even of :nth-child(even)) + span)",
            vec![5],
        ),
        (
            ":nth-child(odd of :nth-child(even) + span,:nth-child(even))",
            vec![2, 4, 6, 8],
        ),
        (
            ":nth-child(odd of :nth-child(even),:nth-child(even) + span)",
            vec![2, 4, 6, 8],
        ),
        (
            ":nth-child(odd of :not(:nth-child(odd)),:nth-child(even) + span)",
            vec![2, 4, 6, 8],
        ),
    ] {
        let (actual, c) = compare(&dom, &nodes, css);
        assert_eq!(actual, want, "{css}");
        assert!(visits(c) > 0);
    }
    let outer = elem(&mut dom, "main");
    let groups = ["group", "group"].map(|class| {
        let group = elem_with_class(&mut dom, "div", class);
        assert!(dom.append_child(outer, group));
        group
    });
    for &node in &nodes[..4] {
        assert!(dom.append_child(groups[0], node));
    }
    for &node in &nodes[4..] {
        assert!(dom.append_child(groups[1], node));
    }
    for stage in 0..4 {
        for axis in [">", ""] {
            let shifted = format!(".group:nth-child(2) {axis} span");
            for list in [
                shifted.clone(),
                ":nth-child(even)".into(),
                format!("{shifted},:nth-child(even)"),
                format!(":nth-child(even),{shifted}"),
            ] {
                let (actual, c) = compare(&dom, &nodes, &format!(":nth-child(odd of {list})"));
                if stage == 0 && list == shifted {
                    assert_eq!(actual, [5, 7]);
                }
                if stage != 3 || axis != ">" || list != shifted {
                    assert!(visits(c) > 0);
                }
            }
        }
        match stage {
            0 => assert!(dom.insert_before(outer, groups[1], groups[0])),
            1 => assert!(dom.append_child(groups[0], nodes[4])),
            2 => {
                let wrapper = elem(&mut dom, "div");
                assert!(dom.append_child(groups[0], wrapper));
                for &node in &nodes[..5] {
                    assert!(dom.append_child(wrapper, node));
                }
            }
            _ => {}
        }
    }
}

#[test]
fn expanded_names_detachment_and_fresh_reads() {
    let mut dom = EcsDom::new();
    let parent = dom.create_document_fragment_ownerless_fixture();
    let nodes = [
        ("a", Namespace::Html),
        ("a", Namespace::Svg),
        ("linearGradient", Namespace::Svg),
        ("lineargradient", Namespace::Svg),
        ("a", Namespace::Html),
        ("a", Namespace::Svg),
    ]
    .map(|(tag, ns)| {
        dom.create_element_ns(
            tag,
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        )
    });
    for stage in 0..3 {
        for list in [
            ":nth-last-of-type(even)",
            ":only-of-type",
            ":first-of-type,:last-of-type",
            ":nth-last-of-type(odd) + *",
            ":nth-of-type(even) ~ *",
            ":nth-child(odd of :nth-of-type(odd)):last-of-type,:nth-last-of-type(even)",
        ] {
            let css = format!(":nth-last-child(odd of {list})");
            let (hits, c) = compare(&dom, &nodes, &css);
            assert_eq!(c.independent, 0);
            for kind in ["is", "where"] {
                let wrapped = format!(":nth-last-child(odd of :{kind}({list}))");
                let (via, work) = compare(&dom, &nodes, &wrapped);
                assert_eq!(via, hits);
                assert_eq!(work, c);
            }
            let mut reversed = nodes;
            reversed.reverse();
            compare(&dom, &reversed, &css);
        }
        if stage == 0 {
            for node in nodes {
                assert!(dom.append_child(parent, node));
            }
        }
        if stage == 1 {
            assert!(dom.insert_before(parent, nodes[5], nodes[0]));
        }
    }
}

#[test]
fn host_and_slot_keep_separate_populations() {
    let (mut dom, hosts) = siblings(2, |_| true);
    let host = hosts[1];
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let leaves = ["a", "b"].map(|class| {
        let leaf = elem_with_class(&mut dom, "span", class);
        assert!(dom.append_child(host, leaf));
        leaf
    });
    let guard = selector(":nth-child(1 of :not(:nth-child(odd)):host)");
    for context in [Some(host), Some(hosts[0]), None] {
        let (hit, c) = measure(false, || guard.matches_in_context(host, &dom, context));
        assert_eq!(hit, context == Some(host));
        assert_eq!(c.root, if hit { 2 } else { 0 });
    }
    let sel=selector("slot:nth-child(1 of :not(:nth-child(even)))::slotted(span:nth-last-child(1 of :not(:nth-child(odd))))");
    let shifted = selector("slot::slotted(span:nth-last-child(1 of :host > span + span))");
    for expected in [leaves[1], leaves[0]] {
        for leaf in leaves {
            let (hit, c) = measure(false, || sel.matches_slot_leaf(leaf, &dom, host, slot));
            assert_eq!(hit, leaf == expected);
            assert_eq!(
                shifted.matches_slot_leaf(leaf, &dom, host, slot),
                leaf == expected
            );
            assert!(!shifted.matches_slot_leaf(leaf, &dom, hosts[0], slot));
            assert!(c.root > 0);
        }
        assert!(dom.insert_before(host, leaves[1], leaves[0]));
    }
}
#[test]
fn shifted_walk_costs() {
    for m in [32usize, 64, 128, 256] {
        let (dom, nodes) = siblings(m, |_| true);
        for (axis, css) in [
            ("adjacent", ":nth-child(2 of :nth-child(even) + span)"),
            ("general", ":nth-last-child(2 of :nth-child(4) ~ span)"),
            (
                "nested",
                ":nth-child(odd of :nth-child(even of :nth-child(even)) + span)",
            ),
        ] {
            let sel = selector(css);
            let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
            let expected = match axis {
                "adjacent" => vec![5],
                "general" => vec![m - 1],
                _ => (5..=m).step_by(8).collect(),
            };
            assert_eq!(actual, expected);
            assert_eq!(c.root, m * (m + 1) / 2);
            assert_eq!((c.starts, c.independent), (0, 0));
            if axis == "general" {
                assert_eq!((c.general, c.replay, c.total), (m * (m - 4) + 12, m, m * m));
            } else {
                assert_eq!((c.adjacent, c.replay, c.total), (m * (m - 1) / 2, 0, 0));
            }
            assert!(visits(c) <= 4 * m * m);
            if m == 32 {
                assert_eq!(measure(true, || ids(&dom, &nodes, &sel)).0, expected);
            }
        }
    }
}
#[test]
fn sibling_demand_intervals() {
    use crate::selector::rank::stats::trace;
    for (name, demands, expected) in [
        ("nth-child", &[1usize, 2, 5, 12][..], vec![1, 2]),
        (
            "nth-last-child",
            &[12, 10, 9, 4, 2, 1][..],
            vec![11, 10, 9, 8, 7, 6, 5, 3, 2, 1],
        ),
    ] {
        let (dom, nodes) = siblings(12, |i| !demands.contains(&i));
        let css = format!(":{name}(odd of .hit,:nth-child(2) ~ span)");
        let sel = selector(&css);
        let subject = if name == NAMES[0] {
            nodes[11]
        } else {
            nodes[0]
        };
        // Use a separate fixture with three witnesses, including gaps
        // that cross one witness without requesting the skipped candidates.
        let mut witnesses = EcsDom::new();
        let parent = elem(&mut witnesses, "div");
        let mut peers = Vec::new();
        for i in 1..=12 {
            let class = match (demands.contains(&i), [2, 5, 9].contains(&i)) {
                (true, true) => "w",
                (true, false) => "",
                (false, true) => "w hit",
                (false, false) => "hit",
            };
            let node = elem_with_class(&mut witnesses, "span", class);
            assert!(witnesses.append_child(parent, node));
            peers.push(node);
        }
        let with_witness = selector(&format!(":{name}(odd of .hit,.w ~ span)"));
        let peer = if name == NAMES[0] {
            peers[11]
        } else {
            peers[0]
        };
        let actual = trace(|| {
            let _ = with_witness.matches(peer, &witnesses);
        });
        let doc: Vec<_> = actual
            .iter()
            .map(|&i| if name == NAMES[0] { i } else { 13 - i })
            .collect();
        assert_eq!(doc, expected);
        assert_eq!(
            measure(false, || ids(&witnesses, &peers, &with_witness)).0,
            measure(true, || ids(&witnesses, &peers, &with_witness)).0
        );
        assert_eq!(
            measure(false, || sel.matches(subject, &dom)).0,
            measure(true, || sel.matches(subject, &dom)).0
        );
    }
    let (dom, nodes) = siblings(12, |i| i != 12);
    for left in [":nth-child(11)", ".absent"] {
        let sel = selector(&format!(":nth-child(odd of .hit,{left} ~ span)"));
        assert_eq!(
            trace(|| {
                let _ = sel.matches(nodes[11], &dom);
            }),
            (1..12).collect::<Vec<_>>()
        );
    }
}

#[test]
fn completed_parent_search_is_shared_only_within_one_read() {
    for m in [32usize, 64, 128, 256] {
        let mut dom = EcsDom::new();
        let container = elem(&mut dom, "main");
        let divs: Vec<_> = (0..m)
            .map(|_| {
                let div = elem(&mut dom, "div");
                assert!(dom.append_child(container, div));
                div
            })
            .collect();
        let nodes: Vec<_> = (0..m)
            .map(|_| {
                let child = elem_with_class(&mut dom, "span", "hit");
                assert!(dom.append_child(divs[m - 1], child));
                child
            })
            .collect();
        for axis in [">", ""] {
            if axis.is_empty() {
                let wrapper = elem(&mut dom, "section");
                assert!(dom.append_child(divs[m - 1], wrapper));
                for &node in &nodes {
                    assert!(dom.append_child(wrapper, node));
                }
            }
            for left in [257, 4] {
                let css = format!(":nth-child(odd of :nth-child({left}) ~ div {axis} span + span)");
                let sel = selector(&css);
                let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
                for kind in ["is", "where"] {
                    let wrapped = selector(&format!(
                        ":nth-child(odd of :{kind}(:nth-child({left}) ~ div {axis} span + span))"
                    ));
                    let (via, work) = measure(false, || ids(&dom, &nodes, &wrapped));
                    assert_eq!(via, actual);
                    assert_eq!(work, c);
                }
                let expected: Vec<_> = if left == 257 {
                    Vec::new()
                } else {
                    (2..=m).step_by(2).collect()
                };
                assert_eq!(actual, expected);
                assert_eq!(
                    (c.parents, c.root, c.adjacent),
                    (m - 1, m * (m + 1) / 2, m * (m - 1) / 2)
                );
                assert_eq!(
                    c.general,
                    if left == 257 {
                        (m - 1) * (m - 1)
                    } else {
                        4 * (m - 1)
                    }
                );
                assert_eq!(
                    c.ancestors,
                    (m - 1)
                        * if axis.is_empty() {
                            if left == 257 {
                                3
                            } else {
                                2
                            }
                        } else {
                            1
                        }
                );
                assert_eq!((c.starts, c.independent, c.total, c.replay), (0, 0, 0, 0));
                if m == 32 {
                    assert_eq!(measure(true, || ids(&dom, &nodes, &sel)).0, expected);
                }
            }
        }
        let skipped = selector(":nth-child(odd of .hit,:nth-child(257) ~ div span + span)");
        let (_, c) = measure(false, || ids(&dom, &nodes, &skipped));
        assert_eq!((c.parents, c.adjacent, c.general), (0, 0, 0));
        let sel =
            selector(":nth-child(odd of :nth-last-child(odd of :nth-child(4) ~ div span + span))");
        let (_, c) = measure(false, || sel.matches(nodes[m - 1], &dom));
        assert_eq!((c.parents, c.total, c.general), (1, m, 4));
        assert!(dom.append_child(divs[0], nodes[m - 2]));
        assert!(dom.append_child(divs[0], nodes[m - 1]));
        assert!(!sel.matches(nodes[m - 1], &dom));
    }
}

#[test]
fn chained_sibling_streams_and_parent_occurrences() {
    let (dom, nodes) = siblings(12, |i| i % 3 == 0);
    for axis in NAMES {
        for list in [
            ":nth-child(2) ~ span + span",
            ":nth-last-of-type(odd) + span ~ span",
            ":nth-child(3) ~ span ~ span",
            "div > span + span, section > span + span",
            "section > span + span, div > span + span",
            ":nth-child(odd of :nth-last-of-type(even) ~ .hit) + span",
            ":nth-child(odd of .hit, .absent + span) ~ span",
            ":not(:nth-last-child(2)) + span",
        ] {
            let (_, c) = compare(&dom, &nodes, &format!(":{axis}(odd of {list})"));
            assert_eq!(c.independent, 0, "{list}");
        }
    }
    let mut isolated = EcsDom::new();
    let single = elem(&mut isolated, "span");
    assert!(!selector(":nth-child(1 of * ~ span)").matches(single, &isolated));
    assert!(!selector(":nth-child(1 of * + span)").matches(single, &isolated));
}
#[test]
fn long_sibling_chain_on_normal_stack() {
    let (dom, nodes) = siblings(255, |i| i != 255);
    let css = format!(":nth-child(odd of .hit,{}span)", "span + ".repeat(254));
    assert!(selector(&css).matches(nodes[254], &dom));
    for kind in ["is", "where"] {
        let wrapped = format!(
            ":nth-child(odd of :{kind}(.hit,{}span))",
            "span + ".repeat(253)
        );
        assert!(selector(&wrapped).matches(nodes[254], &dom));
    }
}

#[test]
fn selector_is_preserves_shifted_population_work() {
    shifted_population_work("is");
}

#[test]
fn selector_where_preserves_shifted_population_work() {
    shifted_population_work("where");
}

fn shifted_population_work(kind: &str) {
    for m in [32, 64, 128, 256] {
        let t = m / 2 + 1;
        for gaps in [false, true] {
            let (dom, nodes) = siblings(m, |i| !gaps || !(t..=t + 1).contains(&i));
            let expensive = ":nth-child(even of :nth-child(4) ~ span)";
            for list in [format!(".hit,{expensive}"), format!("{expensive},.hit")] {
                for name in NAMES {
                    let direct = selector(&format!(":{name}(odd of {list})"));
                    let wrapped = selector(&format!(":{name}(odd of :{kind}({list}))"));
                    let baseline = measure(false, || ids(&dom, &nodes, &direct));
                    let candidate = measure(false, || ids(&dom, &nodes, &wrapped));
                    assert_eq!(candidate, baseline, "{m} {gaps} {name} {list}");
                    // Aggregate counts can hide work moving between subjects.
                    for &node in &nodes {
                        assert_eq!(
                            measure(false, || wrapped.matches(node, &dom)),
                            measure(false, || direct.matches(node, &dom)),
                            "{m} {gaps} {name} {list} {node:?}"
                        );
                    }
                    println!(
                        "{kind}_COUNTS {name} m={m} gaps={gaps} list={list} counts={:?} ids={:?}",
                        candidate.1, candidate.0
                    );
                }
            }
        }
    }
}

#[test]
fn selector_is_and_selector_where_rank_membership() {
    for function in [":is(", ":where("] {
        let (mut dom, nodes) = siblings(12, |i| i % 2 == 1);
        for (css, expected) in [
            (":nth-child(2 of :is(.hit,span))", vec![2]),
            (":nth-last-child(2 of :is(.hit,span))", vec![11]),
            (
                ":nth-child(n of :is(.hit,:nth-child(4)))",
                vec![1, 3, 4, 5, 7, 9, 11],
            ),
            (
                ":nth-child(odd of :is(:nth-child(even),.hit))",
                vec![1, 3, 5, 7, 9, 11],
            ),
            (
                ":nth-child(odd of :not(:is(:nth-child(even),.hit)))",
                vec![],
            ),
            (":nth-child(odd of :is(.hit) + :is(span))", vec![2, 6, 10]),
            (
                ":nth-child(odd of :is(div) > :is(span))",
                vec![1, 3, 5, 7, 9, 11],
            ),
            (
                ":nth-child(odd of :is(div) :is(span))",
                vec![1, 3, 5, 7, 9, 11],
            ),
            (
                ":nth-child(odd of :is(:nth-child(4)) ~ :is(span))",
                vec![5, 7, 9, 11],
            ),
        ] {
            let css = css.replace(":is(", function);
            assert_eq!(compare(&dom, &nodes, &css).0, expected, "{css}");
        }
        let parent = dom.get_parent(nodes[0]).unwrap();
        assert!(dom.remove_child(parent, nodes[0]));
        assert!(
            selector(&":is(:nth-child(1),.absent)".replace(":is(", function))
                .matches(nodes[0], &dom)
        );
        let guard = selector(
            &":nth-child(odd of :is(.absent,:nth-child(even of .absent)))"
                .replace(":is(", function),
        );
        let (hit, c) = measure(false, || guard.matches(nodes[10], &dom));
        assert!(!hit);
        assert_eq!(visits(c), 0);
    }
}
