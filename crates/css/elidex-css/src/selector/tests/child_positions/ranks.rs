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
    c.root + c.total + c.replay + c.independent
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
        for css in [
            ":nth-child(odd of :nth-last-child(odd of :nth-last-of-type(odd)))",
            ":nth-last-child(odd of :nth-child(even of :nth-of-type(odd)))",
            ":nth-child(odd of :first-of-type)",
            ":nth-child(odd of :last-of-type)",
            ":nth-child(odd of :only-of-type)",
        ] {
            let sel = selector(css);
            let (actual, c) = measure(false, || ids(&dom, &nodes, &sel));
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
            assert_eq!(
                (c.identity, c.filtered, c.root, c.replay, c.total),
                (1, outer, 0, 0, 0)
            );
            assert_eq!(
                (c.starts - usize::from(outer != 0), c.independent - outer),
                (252, 32634)
            );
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

fn shifted_cost(j: usize) -> (usize, usize) {
    let lo = if j <= 4 { 1 } else { 4 };
    (j - lo, (lo..j).sum())
}

#[test]
fn shifted_alternative_counts() {
    // Keep the full high-cost matrix in the release verification.
    for m in [32, 64, 128, 256] {
        let t = m / 2 + 1;
        for gaps in [false, true] {
            let (dom, nodes) = siblings(m, |i| !gaps || !(t..=t + 1).contains(&i));
            for expensive_first in [false, true] {
                if cfg!(debug_assertions) && m > 32 && (gaps || expensive_first) {
                    continue;
                }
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
                let (mut starts, mut visits, mut second) = (0, 0, 0);
                for i in 1..=m {
                    let h = if expensive_first {
                        i
                    } else if gaps && i >= t {
                        i.min(t + 1)
                    } else {
                        0
                    };
                    for j in 1..=h {
                        let (calls, cost) = shifted_cost(j);
                        starts += calls;
                        visits += cost;
                        second += usize::from(if expensive_first {
                            j <= 4 || j % 2 == 1
                        } else {
                            j >= t
                        });
                    }
                }
                assert_eq!(
                    (c.starts, c.independent, c.second),
                    (starts, visits, second),
                    "{m} {list}"
                );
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
            ":nth-child(odd of :nth-of-type(odd)):last-of-type,:nth-last-of-type(even)",
        ] {
            let css = format!(":nth-last-child(odd of {list})");
            let (_, c) = compare(&dom, &nodes, &css);
            assert_eq!(c.independent, 0);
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
    for expected in [leaves[1], leaves[0]] {
        for leaf in leaves {
            let (hit, c) = measure(false, || sel.matches_slot_leaf(leaf, &dom, host, slot));
            assert_eq!(hit, leaf == expected);
            assert!(c.root > 0);
        }
        assert!(dom.insert_before(host, leaves[1], leaves[0]));
    }
}
#[test]
fn shifted_walk_costs() {
    for m in [32usize, 64, 128, 256] {
        if cfg!(debug_assertions) && m > 32 {
            continue;
        }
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
            let mut outer = 0;
            let mut starts = 0;
            let mut inner = 0;
            for i in 1..=m {
                let range = match axis {
                    "adjacent" if i >= 3 && i % 2 == 1 => 1..=i,
                    "general" if i >= 5 => i..=m,
                    "nested" if i >= 5 && i % 4 == 1 => 1..=i,
                    _ => i..=i,
                };
                for j in range {
                    outer += 1;
                    if axis == "general" {
                        let (calls, cost) = shifted_cost(j);
                        starts += calls;
                        inner += cost;
                    } else if j > 1 {
                        starts += 1;
                        inner += j - 1;
                    }
                }
            }
            assert_eq!(c.filtered, outer);
            let accepted = match axis {
                "adjacent" => m / 2 - 1,
                "general" => m - 4,
                _ => m / 4 - 1,
            };
            if axis == "nested" {
                assert_eq!((c.starts, c.root), (accepted, inner));
            } else {
                assert_eq!(
                    (c.starts, c.independent - outer + m - accepted),
                    (starts + accepted, inner)
                );
            }
        }
    }
}
