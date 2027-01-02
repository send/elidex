//! DOM §1.1: an index counts preceding light siblings.
use super::mutation_hook::{install_mock, MockEvent};
use super::*;
use crate::dom::tree::{position::LOOKUPS, SiblingIndex, SIBLING_VISITS};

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
    dom.topology_fixture(|world| world.remove_one::<ShadowHost>(host).unwrap());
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
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, host));
    let [a, b, c, z] = ["a", "b", "span", "i"].map(|tag| elem(&mut dom, tag));
    assert!(dom.append_child(host, a));
    dom.set_mutation_dispatcher(Box::new(Interrupt(true)));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        dom.attach_shadow(host, ShadowRootMode::Open)
    }));
    assert!(result.is_err());
    let shadow = dom.get_last_child(host).unwrap();
    assert!(dom.is_shadow_root(shadow));
    assert_eq!(dom.get_shadow_root(host), None);
    for root in [doc, shadow] {
        assert_eq!(dom.find_by_id(root, "x"), None);
    }
    let leaf = elem(&mut dom, "span");
    dom.set_attribute(leaf, "id", "x");
    assert!(dom.append_child(shadow, leaf));
    for id in ["x", "y"] {
        if id == "y" {
            dom.set_attribute(leaf, "id", id);
        }
        assert_eq!(dom.find_by_id(doc, id), None);
        assert_eq!(dom.find_by_id(shadow, id), Some(leaf));
    }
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
    for n in [128, 256, 1000, 2000, 4000, 10_002] {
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
        LOOKUPS.set([0, 0]);
        let work = visits(|| {
            for &node in &nodes {
                let [p, d] = versions(&dom);
                assert!(dom.insert_before(parent, node, reference));
                let [p1, d1] = versions(&dom);
                changes.push((p1 - p, d1 - d));
            }
        });
        let [hits, misses] = LOOKUPS.get();
        assert!(work + hits + misses <= 32 * n);
        assert_eq!(changes, vec![(1, 1); n]);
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
        eprintln!("interior n={n} reads={work} hits={hits} misses={misses}");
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

#[test]
fn a_long_walk_remembers_only_the_next_light_child() {
    for i in [15, 16, 17] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let nodes: Vec<_> = (0..20).map(|_| elem(&mut dom, "b")).collect();
        assert!(dom.insert_children_before(host, &nodes, None));
        LOOKUPS.set([0, 0]);
        assert_eq!(dom.index_in_parent(nodes[i]), Some(i));
        assert_eq!(LOOKUPS.get(), [0, 0]);
        assert!(!dom.has_bookmark(host));
        assert!(dom.remove_child(host, nodes[i]));
        assert_eq!(dom.has_bookmark(host), i >= 16);
        assert_eq!(dom.saved_child(host), (i >= 16).then_some(nodes[i + 1]));
        assert_eq!(dom.index_in_parent(nodes[i + 1]), Some(i));
        if i < 16 {
            continue;
        }
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        assert!(dom.has_bookmark(host));
        assert_eq!(dom.saved_child(host), None);
        assert!(dom.remove_child(host, nodes[1]));
        assert_eq!(dom.saved_child(host), Some(nodes[2]));
        assert!(dom.destroy_entity(root));
        assert!(dom.has_bookmark(host));
        assert_eq!(dom.saved_child(host), None);
        assert!(dom.remove_child(host, nodes[2]));
        assert_eq!(dom.saved_child(host), Some(nodes[3]));
        dom.set_slot_predecessor_fixture(nodes[3], Some(nodes[3]));
        assert_eq!(dom.index_in_parent(nodes[3]), None);
        dom.set_slot_predecessor_fixture(nodes[3], Some(nodes[0]));
        dom.prepare_slot_projections();
        assert!(dom.has_bookmark(host));
        assert_eq!(dom.saved_child(host), None);
        assert_eq!(dom.index_in_parent(nodes[3]), Some(1));
    }
}

#[test]
fn forward_interior_removals_bound_position_work() {
    for n in [1000, 2000, 4000, 10_002] {
        for spaces in [false, true] {
            let mut dom = EcsDom::new();
            let parent = elem(&mut dom, "div");
            let children: Vec<_> = (0..n)
                .map(|i| {
                    if spaces && i % 2 == 0 {
                        dom.create_text_ownerless_fixture(" ")
                    } else {
                        elem(&mut dom, "i")
                    }
                })
                .collect();
            assert!(dom.insert_children_before(parent, &children, None));
            let events = install_mock(&mut dom);
            LOOKUPS.set([0, 0]);
            let reads = visits(|| {
                for j in 0..n / 2 {
                    let i = if spaces { 2 * j + 1 } else { n / 2 + j };
                    assert!(dom.remove_child(parent, children[i]));
                }
            });
            let [hits, misses] = LOOKUPS.get();
            eprintln!("forward {n} spaces={spaces} reads={reads} hits={hits} misses={misses}");
            assert!(reads + hits + misses <= 32 * n);
            let log = events.lock().unwrap();
            assert_eq!(log.len(), n / 2);
            for (j, event) in log.iter().enumerate() {
                let i = if spaces { 2 * j + 1 } else { n / 2 + j };
                assert_eq!(
                    *event,
                    MockEvent::Remove {
                        node: children[i],
                        parent,
                        index: i - j
                    }
                );
            }
        }
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn reentry_during_shadow_registration_cannot_leave_a_position() {
    struct Reenter([Entity; 3]);
    impl MutationDispatcher for Reenter {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            if let MutationEvent::InsertionFinished { parent, .. } = *event {
                assert!(dom.insert_children_before(parent, &self.0, None));
                assert!(dom.remove_child(parent, self.0[0]));
                assert!(!dom.has_bookmark(parent));
            }
        }
    }
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..16).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(host, &nodes, None));
    let extra = ["i", "b", "span"].map(|tag| elem(&mut dom, tag));
    dom.set_mutation_dispatcher(Box::new(Reenter(extra)));
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.index_in_parent(extra[1]), Some(16));
    assert_eq!(dom.index_in_parent(extra[2]), Some(17));
}

#[test]
fn a_same_parent_move_and_entity_reuse_cannot_restore_an_old_position() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..24).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(p, &nodes, None));
    assert!(dom.remove_child(p, nodes[16]));
    assert_eq!(dom.saved_child(p), Some(nodes[17]));
    let mut phases = Vec::new();
    assert!(
        dom.move_for_slot_steps(nodes[0], p, Some(nodes[20]), |tree| {
            assert_eq!(tree.saved_child(p), None);
            phases.push((
                tree.index_in_parent(nodes[0]),
                tree.index_in_parent(nodes[17]),
            ));
        })
    );
    assert_eq!(phases, [(None, Some(15)), (Some(18), Some(15))]);
    assert!(dom.remove_child(p, nodes[15]));
    assert_eq!(dom.saved_child(p), Some(nodes[17]));
    assert!(dom.destroy_entity(nodes[17]));
    let recycled = elem(&mut dom, "i");
    assert_eq!(recycled.id(), nodes[17].id());
    assert_ne!(recycled, nodes[17]);
    assert!(dom.insert_before(p, recycled, nodes[1]));
    assert_eq!(dom.index_in_parent(recycled), Some(0));
    assert_eq!(dom.index_in_parent(nodes[17]), None);
    for (index, node) in dom.children_iter(p).enumerate() {
        assert_eq!(dom.index_in_parent(node), Some(index));
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn nested_shadow_registration_preserves_the_physical_predecessor_count() {
    struct AttachOnce(bool);
    impl MutationDispatcher for AttachOnce {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            if let MutationEvent::InsertionFinished { parent, .. } = *event {
                if !self.0 {
                    self.0 = true;
                    dom.attach_shadow(parent, ShadowRootMode::Open).unwrap();
                }
            }
        }
    }
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..20).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(host, &nodes, None));
    assert!(dom.remove_child(host, nodes[16]));
    dom.set_mutation_dispatcher(Box::new(AttachOnce(false)));
    let outer = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.get_shadow_root(host), Some(outer));
    let reference = elem(&mut dom, "b");
    let child = elem(&mut dom, "i");
    assert!(dom.append_child(host, reference));
    let events = install_mock(&mut dom);
    assert!(dom.insert_before(host, child, reference));
    // The host names only the outer root. The other still counts in the walk.
    assert_eq!(dom.index_in_parent(child), Some(20));
    dom.prepare_slot_projections();
    assert_eq!(dom.index_in_parent(child), Some(20));
    assert_eq!(
        *events.lock().unwrap(),
        [MockEvent::Insert {
            node: child,
            parent: host,
            index: 20
        }]
    );
}

#[test]
fn registration_alone_and_orphaning_clear_the_stored_position() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let nodes: Vec<_> = (0..24).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(host, &nodes, None));
    assert!(dom.remove_child(host, nodes[16]));
    assert_eq!(dom.saved_child(host), Some(nodes[17]));
    assert!(dom.set_shadow_link(host, Some(root)));
    assert_eq!(dom.saved_child(host), None);
    assert!(dom.destroy_entity(root));
    assert!(dom.remove_child(host, nodes[17]));
    assert_eq!(dom.saved_child(host), Some(nodes[18]));
    dom.orphan_for_position_test(host);
    assert_eq!(dom.saved_child(host), None);
    assert_eq!(dom.get_parent(nodes[18]), None);
}

#[test]
fn a_stale_generation_cannot_supply_a_middle_index() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..24).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(parent, &nodes, None));
    assert!(dom.remove_child(parent, nodes[16]));
    let old = nodes[17];
    assert_eq!(dom.saved_child(parent), Some(old));
    assert!(dom.destroy_entity(old));
    let new = elem(&mut dom, "b");
    assert_eq!(old.id(), new.id());
    assert_ne!(old, new);
    assert!(dom.insert_before(parent, new, nodes[10]));
    dom.inject_stale_position(parent, old);
    assert_eq!(dom.saved_child(parent), Some(old));
    assert_eq!(dom.index_in_parent(new), Some(10));
    assert_eq!(dom.index_in_parent(nodes[10]), Some(11));
}

#[test]
fn insertions_on_both_sides_of_a_saved_position_match_enumeration() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let nodes: Vec<_> = (0..24).map(|_| elem(&mut dom, "i")).collect();
    assert!(dom.insert_children_before(host, &nodes, None));
    assert!(dom.remove_child(host, nodes[16]));
    let mut saved = nodes[17];
    let events = install_mock(&mut dom);
    for reference in [nodes[5], nodes[21], nodes[3], nodes[22]] {
        assert_eq!(dom.saved_child(host), Some(saved));
        let child = elem(&mut dom, "b");
        assert!(dom.insert_before(host, child, reference));
        for (index, node) in dom.children_iter(host).enumerate() {
            assert_eq!(dom.index_in_parent(node), Some(index));
            if node == child {
                assert_eq!(
                    events.lock().unwrap().last(),
                    Some(&MockEvent::Insert {
                        node,
                        parent: host,
                        index
                    })
                );
            }
        }
        saved = child;
    }
}
