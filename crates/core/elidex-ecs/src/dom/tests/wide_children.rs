//! DOM §1.1 Trees: child order includes the entire sibling list.
use super::mutation_hook_specialised::DescendantSnapshotHook;
use super::*;

const WIDE: usize = 10_002; // Past the former sibling cap of 10,000.

fn populate(dom: &mut EcsDom, parent: Entity, width: usize) -> Vec<Entity> {
    let children: Vec<_> = (0..width)
        .map(|i| {
            if i == 0 {
                let mut attrs = Attributes::default();
                attrs.set("id", "first");
                dom.create_element_ownerless_fixture("i", attrs)
            } else {
                dom.create_text_ownerless_fixture("x")
            }
        })
        .collect();
    assert!(dom.insert_children_before(parent, &children, None));
    children
}

#[test]
fn c1_c4_c5_c9_order_and_search() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let nodes = populate(&mut dom, p, WIDE);
    let mut visited = Vec::new();
    dom.traverse_descendants(p, |n| {
        visited.push(n);
        true
    });
    let mut inclusive = Vec::new();
    dom.for_each_shadow_inclusive_descendant(p, &mut |n| inclusive.push(n));
    assert_eq!(
        (
            dom.children(p) == nodes,
            dom.children_iter(p).eq(nodes.iter().copied()),
            dom.children_iter_rev(p).eq(nodes.iter().rev().copied()),
            visited == nodes,
            dom.find_by_id(p, "first") == Some(nodes[0]),
            inclusive[1..] == nodes,
            dom.composed_children(p) == nodes
        ),
        (true, true, true, true, true, true, true)
    );
}

fn shadow_lists(
    dom: &mut EcsDom,
    host: Entity,
    width: usize,
) -> (Entity, Vec<Entity>, Vec<Entity>) {
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    // Build both lists before enabling slot assignment. Recomputing a
    // projection for every insertion would make this fixture quadratic.
    let root = dom.topology_fixture(|world| world.remove_one::<ShadowRoot>(sr).unwrap());
    let shadow = populate(dom, sr, width);
    let light = populate(dom, host, width - 2);
    dom.topology_fixture(|world| world.insert_one(sr, root).unwrap());
    (sr, light, shadow)
}

#[test]
fn shadow_fixture_matches_append() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let (sr, light, shadow) = shadow_lists(&mut dom, a, 5);
    let b = elem(&mut dom, "div");
    let root = dom.attach_shadow(b, ShadowRootMode::Open).unwrap();
    for (parent, actual, expected) in [(a, b, light), (sr, root, shadow)] {
        let mut appended = Vec::new();
        for i in 0..expected.len() {
            let child = if i == 0 {
                elem(&mut dom, "i")
            } else {
                dom.create_text_ownerless_fixture("x")
            };
            assert!(dom.append_child(actual, child));
            appended.push(child);
        }
        assert_eq!(
            dom.exposed_child_count(parent),
            dom.exposed_child_count(actual)
        );
        assert_eq!(
            dom.child_element_count(parent),
            dom.child_element_count(actual)
        );
        for (p, children) in [(parent, expected), (actual, appended)] {
            assert_eq!(dom.children(p), children);
            let mut chain: Vec<_> = dom.get_shadow_root(p).into_iter().collect();
            chain.extend(children);
            assert_eq!(dom.get_first_child(p), chain.first().copied());
            assert_eq!(dom.get_last_child(p), chain.last().copied());
            for (i, &child) in chain.iter().enumerate() {
                assert_eq!(dom.get_parent(child), Some(p));
                assert_eq!(
                    dom.get_prev_sibling(child),
                    i.checked_sub(1).map(|j| chain[j])
                );
                assert_eq!(dom.get_next_sibling(child), chain.get(i + 1).copied());
            }
        }
    }
}

#[test]
fn c2_shadow_first_and_last() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    let other = populate(&mut dom, b, WIDE - 2);
    let (sr, light, shadow) = shadow_lists(&mut dom, a, WIDE);
    assert_eq!(
        super::id_lookup::checked_first(&dom, sr, "first"),
        Some(shadow[0])
    );
    assert_eq!(
        super::id_lookup::checked_first(&dom, a, "first"),
        Some(light[0])
    );
    let last = dom.attach_shadow(b, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.get_first_child(a), Some(sr));
    assert_eq!(dom.get_last_child(b), Some(last));
    let mut seen = Vec::new();
    dom.for_each_shadow_inclusive_descendant(a, &mut |n| seen.push(n));
    assert_eq!(
        (
            dom.children(a) == light,
            dom.children_iter_rev(b).eq(other.into_iter().rev()),
            seen.ends_with(&shadow)
        ),
        (true, true, true)
    );
}

#[test]
fn c3_corrupt_sibling_cycles_stop_within_world_size() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let c = populate(&mut dom, p, 3);
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(c[2])
            .unwrap()
            .set_fixture_next_sibling(Some(c[0]));
    });
    dom.topology_fixture(|world| {
        world
            .get::<&mut TreeRelation>(c[0])
            .unwrap()
            .set_fixture_prev_sibling(Some(c[2]));
    });
    let n = dom.world.len() as usize;
    // Bound the test even if a mutant drops the termination check.
    let forward = dom.children_iter(p).take(n + 1).count();
    let reverse = dom.children_iter_rev(p).take(n + 1).count();
    assert!((3..=n).contains(&forward) && (3..=n).contains(&reverse));
}

#[test]
fn c6_removal_snapshot() {
    let mut dom = EcsDom::new();
    let g = elem(&mut dom, "div");
    let p = elem(&mut dom, "p");
    assert!(dom.append_child(g, p));
    let nodes = populate(&mut dom, p, WIDE);
    let hook = DescendantSnapshotHook::default();
    let log = hook.snapshot.clone();
    dom.set_mutation_dispatcher(Box::new(hook));
    assert!(dom.remove_child(g, p));
    let guard = log.lock().unwrap();
    let descendants = &guard[0].1;
    assert_eq!(descendants.len(), WIDE + 1);
    assert!(descendants.contains(&nodes[WIDE - 1]));
}

#[test]
fn c7_c8_clone_and_equality() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    populate(&mut dom, a, WIDE);
    let other = populate(&mut dom, b, WIDE);
    assert!(dom.nodes_equal(a, b));
    dom.set_text_data(other[WIDE - 1], "z").unwrap();
    let copy = dom
        .clone_subtree(a, &mut vec![], dom.node_document_for_new_nodes(a))
        .unwrap();
    assert_eq!(
        (dom.children(copy).len(), dom.nodes_equal(a, b)),
        (WIDE, false)
    );
}

#[test]
fn c10_html_after_comments() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = elem(&mut dom, "html");
    let comments: Vec<_> = (0..WIDE - 2)
        .map(|_| dom.create_comment_ownerless_fixture(""))
        .collect();
    assert!(dom.insert_children_before(doc, &comments, None));
    assert!(dom.append_child(doc, html));
    assert_eq!(dom.first_child_with_tag(doc, "html"), Some(html));
}

#[test]
fn authored_neighbors_along_a_wide_list() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes = populate(&mut dom, parent, WIDE);
    assert_eq!(
        dom.authored_child_after(parent, None),
        nodes.first().copied()
    );
    assert_eq!(
        dom.authored_child_before(parent, None),
        nodes.last().copied()
    );
    for (i, &node) in nodes.iter().enumerate() {
        assert_eq!(
            dom.authored_child_after(parent, Some(node)),
            nodes.get(i + 1).copied()
        );
        assert_eq!(
            dom.authored_child_before(parent, Some(node)),
            nodes[..i].last().copied()
        );
    }
}
