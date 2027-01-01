use super::tree::{READ_LIMIT, RELATION_READS};
use super::*;
use crate::LightTreeStep::{Enter, Leave};

fn child(dom: &mut EcsDom, parent: Entity, tag: &'static str) -> Entity {
    let node = elem(dom, tag);
    assert!(dom.append_child(parent, node));
    node
}

#[test]
fn light_tree_steps_match_every_prefix() {
    for kind in 0..4 {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = match kind {
            0 => dom.create_document_root(),
            1 => dom.create_document_fragment_ownerless_fixture(),
            2 => child(&mut dom, host, "div"),
            _ => dom.attach_shadow(host, ShadowRootMode::Open).unwrap(),
        };
        child(&mut dom, host, "p");
        assert_eq!(
            dom.light_tree_steps(root).collect::<Vec<_>>(),
            [Enter(root), Leave(root)]
        );
        let a = child(&mut dom, root, "html");
        let b = child(&mut dom, a, "div");
        let shadow = dom.attach_shadow(b, ShadowRootMode::Closed).unwrap();
        let hidden = child(&mut dom, shadow, "div");
        let nested = dom.attach_shadow(hidden, ShadowRootMode::Open).unwrap();
        child(&mut dom, nested, "span");
        let c = child(&mut dom, b, "span");
        let d = child(&mut dom, a, "p");
        assert_eq!(
            dom.light_tree_steps(root).collect::<Vec<_>>(),
            [
                Enter(root),
                Enter(a),
                Enter(b),
                Enter(c),
                Leave(c),
                Leave(b),
                Enter(d),
                Leave(d),
                Leave(a),
                Leave(root)
            ]
        );
        assert_eq!(
            dom.light_tree_steps(shadow).collect::<Vec<_>>(),
            [Enter(shadow), Enter(hidden), Leave(hidden), Leave(shadow)]
        );
        let expected = [a, b, c, d];
        for stop in 1..=expected.len() {
            let mut seen = Vec::new();
            dom.traverse_descendants(root, |node| {
                seen.push(node);
                seen.len() < stop
            });
            assert_eq!(seen, expected[..stop]);
        }
        if kind == 2 {
            let _ = dom.set_attribute(root, "id", "root");
            assert_eq!(dom.find_by_id(root, "root"), None);
        }
        for (node, id) in [(hidden, "hidden"), (a, "a"), (c, "c"), (d, "d")] {
            let _ = dom.set_attribute(node, "id", id);
            assert_eq!(
                id_lookup::checked_first(&dom, root, id),
                (node != hidden).then_some(node)
            );
        }
    }
}

#[test]
fn light_tree_steps_are_uncapped_in_depth() {
    let mut dom = EcsDom::new();
    let root = deep_tree_root(&mut dom, 10_002);
    assert_eq!(dom.light_tree_steps(root).count(), 20_006);
}

#[test]
fn first_match_does_not_read_later_siblings() {
    for width in [1000, 2000, 10_002] {
        for depth in 1..=3 {
            for duplicate in [false, true] {
                let mut dom = EcsDom::new();
                let root = elem(&mut dom, "div");
                let mut parent = root;
                for _ in 1..depth {
                    parent = child(&mut dom, parent, "div");
                }
                let first = child(&mut dom, parent, "input");
                let _ = dom.set_attribute(first, "id", "x");
                for _ in 0..width {
                    child(&mut dom, parent, "span");
                }
                let last = child(&mut dom, parent, "input");
                if duplicate {
                    let _ = dom.set_attribute(last, "id", "x");
                }
                let label = child(&mut dom, parent, "label");
                let _ = dom.set_attribute(label, "for", "x");
                let mut visits = 0;
                for _ in 0..width {
                    let before = RELATION_READS.get();
                    assert_eq!(dom.find_by_id(root, "x"), Some(first));
                    assert_eq!(RELATION_READS.get() - before, depth);
                    let start = RELATION_READS.get();
                    let mut stopped = None;
                    dom.traverse_descendants(root, |node| {
                        visits += 1;
                        if node == first {
                            stopped = Some(RELATION_READS.get());
                            return false;
                        }
                        true
                    });
                    assert_eq!(stopped, Some(start + depth));
                    assert_eq!(stopped, Some(RELATION_READS.get()));
                }
                assert_eq!(visits, width * depth);
            }
        }
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html = child(&mut dom, doc, "html");
        let head = child(&mut dom, html, "head");
        let base = child(&mut dom, head, "base");
        let _ = dom.set_attribute(base, "href", "/");
        for _ in 0..width {
            child(&mut dom, html, "div");
        }
        let before = RELATION_READS.get();
        assert_eq!(dom.first_base_with_href(doc), Some(base));
        assert!(RELATION_READS.get() - before <= 8);
    }
}

#[test]
fn cycles_stop_even_inside_a_hidden_sibling_run() {
    struct Restore(usize);
    impl Drop for Restore {
        fn drop(&mut self) {
            READ_LIMIT.set(self.0);
        }
    }
    for kind in 0..4 {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let node = if kind == 3 {
            dom.attach_shadow(host, ShadowRootMode::Open).unwrap()
        } else {
            child(&mut dom, host, "span")
        };
        for broken in [true, false] {
            dom.edit_slot_topology_fixture(node, |world| {
                let mut rel = world.get::<&mut TreeRelation>(node).unwrap();
                match kind {
                    0 => rel.set_fixture_parent(Some(if broken { node } else { host })),
                    1 => rel.set_fixture_first_child(broken.then_some(node)),
                    _ => rel.set_fixture_next_sibling(broken.then_some(node)),
                }
            });
            let _guard = Restore(
                READ_LIMIT.replace(RELATION_READS.get() + 8 * dom.world().len() as usize + 8),
            );
            assert_eq!(dom.find_by_id(host, "absent"), None);
            if !broken {
                assert_eq!(id_lookup::checked_first(&dom, host, "absent"), None);
            }
        }
    }
}

#[test]
fn a_mismatched_parent_cannot_redirect_the_walk_to_another_tree() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let branch = child(&mut dom, root, "div");
    let other = elem(&mut dom, "div");
    let redirect = child(&mut dom, other, "div");
    let outside = child(&mut dom, other, "base");
    let _ = dom.set_attribute(outside, "id", "x");
    let _ = dom.set_attribute(outside, "href", "/outside");
    let inside = child(&mut dom, root, "base");
    let _ = dom.set_attribute(inside, "id", "x");
    let _ = dom.set_attribute(inside, "href", "/inside");

    for (parent, expected) in [(redirect, None), (root, Some(inside))] {
        dom.edit_slot_topology_fixture(branch, |world| {
            world
                .get::<&mut TreeRelation>(branch)
                .unwrap()
                .set_fixture_parent(Some(parent));
        });
        let mut seen = Vec::new();
        dom.traverse_descendants(root, |node| {
            seen.push(node);
            true
        });
        assert!(!seen.contains(&outside));
        assert_eq!(dom.find_by_id(root, "x"), expected);
        assert_eq!(dom.first_base_with_href(root), expected);
    }
}
