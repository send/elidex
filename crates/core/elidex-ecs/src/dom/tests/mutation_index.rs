//! DOM §1.1: an index counts preceding light siblings.
use super::mutation_hook::{install_mock, MockEvent};
use super::*;
use crate::dom::tree::{SiblingIndex, SIBLING_VISITS};

fn visits(run: impl FnOnce()) -> usize {
    SIBLING_VISITS.set(0);
    run();
    SIBLING_VISITS.get()
}

#[test]
fn short_tails_and_heads_after_a_shadow_root_do_not_exceed_walk_cost() {
    for shadow in [false, true] {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        if shadow {
            dom.attach_shadow(parent, ShadowRootMode::Open).unwrap();
        }
        let events = install_mock(&mut dom);
        let mut children = Vec::new();
        for width in 1..=9 {
            let node = elem(&mut dom, "i");
            let append = visits(|| assert!(dom.append_child(parent, node)));
            // Original walk: parent, subject, then each physical predecessor.
            let budget = width + 1 + usize::from(shadow);
            assert!(append <= budget, "{width} {shadow} {append}");
            children.push(node);
        }
        for width in (1..=9).rev() {
            let node = children.remove(if shadow { 0 } else { width - 1 });
            let remove = visits(|| assert!(dom.remove_child(parent, node)));
            let budget = if shadow { 3 } else { width + 1 };
            assert!(remove <= budget, "{width} {shadow} {remove}");
            assert_eq!(
                events.lock().unwrap().last(),
                Some(&MockEvent::Remove {
                    node,
                    parent,
                    index: if shadow { 0 } else { width - 1 },
                })
            );
        }
    }
}

#[test]
fn endpoint_work_and_events() {
    for n in [1000, 2000, 4000, 10_002] {
        for reverse in [true, false] {
            let mut dom = EcsDom::new();
            let parent = elem(&mut dom, "div");
            let children: Vec<_> = (0..n).map(|_| elem(&mut dom, "i")).collect();
            let events = install_mock(&mut dom);
            let append = visits(|| {
                for &node in &children {
                    assert!(dom.append_child(parent, node));
                }
            });
            let remove = visits(|| {
                for i in 0..n {
                    let node = children[if reverse { n - 1 - i } else { i }];
                    assert!(dom.remove_child(parent, node));
                }
            });
            let log = events.lock().unwrap();
            assert_eq!(log.len(), 2 * n);
            for (i, &node) in children.iter().enumerate() {
                assert_eq!(
                    log[i],
                    MockEvent::Insert {
                        node,
                        parent,
                        index: i
                    }
                );
                assert_eq!(
                    log[n + if reverse { n - 1 - i } else { i }],
                    MockEvent::Remove {
                        node,
                        parent,
                        index: if reverse { i } else { 0 }
                    }
                );
            }
            eprintln!("width={n} reverse={reverse} append={append} remove={remove}");
            if !reverse {
                assert!(remove <= n, "a physical head has no predecessors");
            }
            assert!(
                append <= 32 * n && remove <= 32 * n,
                "width={n} reverse={reverse} append={append} remove={remove}"
            );
        }
    }
}

#[test]
fn fixed_reference_is_still_an_interior_insertion() {
    // Interior moves still walk the chain. Keep this control small in CI.
    for n in [128, 256] {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let last = elem(&mut dom, "b");
        let children: Vec<_> = (0..n).map(|_| elem(&mut dom, "i")).collect();
        let append = visits(|| {
            for &node in &children {
                assert!(dom.append_child(parent, node));
            }
        });
        assert!(append <= 32 * n);
        assert!(dom.append_child(parent, last));
        let _events = install_mock(&mut dom);
        let middle = visits(|| {
            for &node in &children {
                assert!(dom.insert_before(parent, node, last));
            }
        });
        assert!(middle > 0);
        assert_eq!(dom.index_in_parent(last), Some(n));
        assert!(dom
            .children_iter(parent)
            .eq(children.iter().copied().chain([last])));
    }
}

#[test]
fn an_interior_cycle_disables_tail_indices_until_the_whole_list_is_repaired() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..128).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(parent, &nodes, None));
    let events = install_mock(&mut dom);
    dom.set_slot_predecessor_fixture(nodes[1], Some(nodes[1]));
    assert_eq!(dom.index_in_parent(nodes[127]), None);
    dom.prepare_slot_projections();
    assert_eq!(dom.index_in_parent(nodes[127]), None);
    assert!(dom.remove_child(parent, nodes[127]));
    assert!(events.lock().unwrap().is_empty());
    dom.set_slot_predecessor_fixture(nodes[1], Some(nodes[0]));
    assert!(visits(|| assert_eq!(dom.index_in_parent(nodes[126]), Some(126))) >= 127);
    dom.prepare_slot_projections();
    assert!(visits(|| assert_eq!(dom.index_in_parent(nodes[126]), Some(126))) < 32);
}

#[test]
fn recovery_rejects_wrong_counts_and_unreachable_children() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let [a, b] = ["a", "b"].map(|tag| elem(&mut dom, tag));
    assert!(dom.insert_children_before(p, &[a, b], None));
    for count in [1, 3] {
        dom.edit_slot_topology_fixture(p, |w| {
            w.get::<&mut TreeRelation>(p)
                .unwrap()
                .set_fixture_count(count);
        });
        dom.prepare_slot_projections();
        assert!(dom.sibling_index == SiblingIndex::WalkOnly);
        assert_eq!(dom.index_in_parent(b), Some(1));
    }
    dom.edit_slot_topology_fixture(p, |w| {
        let mut rel = w.get::<&mut TreeRelation>(p).unwrap();
        rel.set_fixture_last_child(Some(a));
        rel.set_fixture_count(1);
        rel.child_element_count = 1;
        drop(rel);
        w.get::<&mut TreeRelation>(a)
            .unwrap()
            .set_fixture_next_sibling(None);
    });
    dom.prepare_slot_projections();
    assert!(dom.sibling_index == SiblingIndex::WalkOnly);
}

#[test]
fn a_missing_host_link_makes_the_root_a_predecessor() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let light = elem(&mut dom, "span");
    assert!(dom.append_child(host, light));
    assert_eq!(dom.index_in_parent(light), Some(0));
    assert_eq!(dom.index_in_parent(root), Some(0));
    dom.topology_fixture()
        .remove_one::<ShadowHost>(host)
        .unwrap();
    assert_eq!(dom.index_in_parent(light), Some(1));
    dom.prepare_slot_projections();
    assert_eq!(dom.index_in_parent(light), Some(1));
}

#[test]
fn interrupted_shadow_attachment_keeps_the_physical_root_in_the_index() {
    struct Interrupt(bool);
    impl MutationDispatcher for Interrupt {
        fn dispatch(&mut self, event: &MutationEvent<'_>, _: &mut EcsDom) {
            if matches!(event, MutationEvent::InsertionFinished { .. }) && self.0 {
                self.0 = false;
                panic!("interrupted attachment");
            }
        }
    }
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let [a, b, c, z] = ["a", "b", "span", "i"].map(|tag| elem(&mut dom, tag));
    assert!(dom.append_child(host, a));
    dom.set_mutation_dispatcher(Box::new(Interrupt(true)));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dom.attach_shadow(host, ShadowRootMode::Open)
    }));
    assert!(result.is_err());
    for node in [b, c, z] {
        assert!(dom.append_child(host, node));
    }
    dom.prepare_slot_projections();
    assert_eq!(dom.index_in_parent(z), Some(4));
}

#[test]
fn rejected_template_destruction_can_recover_without_a_shadow_tree() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let owner = dom.node_document_for_new_nodes(doc);
    let template = dom.create_element_with_owner("template", Attributes::default(), owner);
    let owner = dom.node_document_for_new_nodes(template);
    let contents = dom.attach_template_contents(template, owner);
    assert!(!dom.destroy_entity(contents));
    assert!(dom.sibling_index == SiblingIndex::WalkOnly);
    dom.prepare_slot_projections();
    assert!(dom.sibling_index == SiblingIndex::Endpoints);
}

#[test]
fn teardown_does_not_restore_trust_by_closing_the_window() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..128).map(|_| elem(&mut dom, "span")).collect();
    assert!(dom.insert_children_before(p, &nodes, None));
    {
        let mut window = crate::dom::tree::TeardownWindow::open(&mut dom);
        let tree = window.dom();
        assert!(visits(|| assert_eq!(tree.index_in_parent(nodes[127]), Some(127))) >= 128);
        tree.set_slot_predecessor_fixture(nodes[1], Some(nodes[1]));
    }
    assert_eq!(dom.index_in_parent(nodes[127]), None);
}

#[test]
fn alternating_text_keeps_interior_removals_distinct_from_a_reverse_batch() {
    for batch in [false, true] {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let mut targets = Vec::new();
        for _ in 0..256 {
            let space = dom.create_text_ownerless_fixture(" ");
            let node = elem(&mut dom, "i");
            assert!(dom.insert_children_before(parent, &[space, node], None));
            targets.push(node);
        }
        let events = install_mock(&mut dom);
        let work = visits(|| {
            if batch {
                dom.remove_children_reversed(&targets, |_, _| {});
            } else {
                for &node in targets.iter().rev() {
                    assert!(dom.remove_child(parent, node));
                }
            }
        });
        if batch {
            assert!(work <= 32 * targets.len());
        }
        let log = events.lock().unwrap();
        assert_eq!(log.len(), targets.len());
        for (i, &node) in targets.iter().enumerate() {
            assert_eq!(
                log[targets.len() - 1 - i],
                MockEvent::Remove {
                    node,
                    parent,
                    index: 2 * i + 1
                }
            );
        }
    }
}

#[test]
fn fresh_insertions_before_an_interior_reference() {
    for n in [128, 256] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let reference = elem(&mut dom, "b");
        let last = elem(&mut dom, "i");
        assert!(dom.append_child(doc, parent));
        assert!(dom.insert_children_before(parent, &[reference, last], None));
        let owner = dom.node_document_for_new_nodes(doc);
        let nodes: Vec<_> = (0..n)
            .map(|_| dom.create_element_with_owner("span", Attributes::default(), owner))
            .collect();
        let events = install_mock(&mut dom);
        let versions = |tree: &EcsDom| [parent, doc].map(|e| tree.inclusive_descendants_version(e));
        let mut changes = Vec::new();
        let work = visits(|| {
            for &node in &nodes {
                let [p, d] = versions(&dom);
                assert!(dom.insert_before(parent, node, reference));
                let [p1, d1] = versions(&dom);
                changes.push((p1 - p, d1 - d));
            }
        });
        assert!(work > 32 * n);
        assert!(dom
            .children_iter(parent)
            .eq(nodes.iter().copied().chain([reference, last])));
        let log = events.lock().unwrap();
        assert_eq!(log.len(), n);
        for (index, &node) in nodes.iter().enumerate() {
            assert_eq!(
                log[index],
                MockEvent::Insert {
                    node,
                    parent,
                    index
                }
            );
        }
        eprintln!("interior n={n} reads={work} versions={changes:?}");
        drop(log);
        events.lock().unwrap().clear();
        let start = versions(&dom);
        let shadow = visits(|| {
            let root = dom.attach_shadow(parent, ShadowRootMode::Open).unwrap();
            assert!(dom.destroy_entity(root));
        });
        let end = versions(&dom);
        assert!(events.lock().unwrap().is_empty());
        eprintln!("shadow n={n} reads={shadow} start={start:?} end={end:?}");
    }
}
