use super::*;

fn named(dom: &mut EcsDom, parent: Entity, name: &str) -> Entity {
    let slot = elem(dom, "slot");
    dom.set_attribute(slot, "name", name);
    assert!(dom.append_child(parent, slot));
    slot
}

fn member(dom: &mut EcsDom, host: Entity, name: &str) -> Entity {
    let node = elem(dom, "span");
    dom.set_attribute(node, "slot", name);
    assert!(dom.append_child(host, node));
    node
}

#[test]
fn publication_uses_tree_order_across_multiple_first_name_changes() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    dom.assert_named_slots(root, &[]);
    let first_child = member(&mut dom, host, "a");
    let second_child = member(&mut dom, host, "b");
    let first_slot = named(&mut dom, root, "a");
    dom.assert_named_slots(root, &[first_slot]);
    let second_slot = named(&mut dom, root, "b");
    dom.assert_named_slots(root, &[first_slot, second_slot]);
    let wrapper = elem(&mut dom, "div");
    let leading_b = named(&mut dom, wrapper, "b");
    let leading_a = named(&mut dom, wrapper, "a");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.insert_before(root, wrapper, first_slot)),
        (true, vec![leading_b, leading_a, first_slot, second_slot])
    );
    dom.assert_named_slots(root, &[leading_b, leading_a, first_slot, second_slot]);
    assert_eq!(dom.historical_assigned_slot(first_child), Some(leading_a));
    assert_eq!(dom.historical_assigned_slot(second_child), Some(leading_b));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.remove_child(root, wrapper)),
        (true, vec![first_slot, second_slot, leading_b, leading_a])
    );
    dom.assert_named_slots(root, &[first_slot, second_slot]);
    assert_eq!(dom.historical_assigned_slot(first_child), Some(first_slot));
    assert_eq!(
        dom.historical_assigned_slot(second_child),
        Some(second_slot)
    );
    assert_eq!(
        dom.with_slot_changes(|dom| dom.insert_before(root, leading_a, second_slot)),
        (true, vec![])
    );
    dom.assert_named_slots(root, &[first_slot, leading_a, second_slot]);
    let (_, changes) =
        dom.with_slot_changes(|dom| dom.set_attribute_without_dispatch(first_slot, "name", "b"));
    assert_eq!(changes, [first_slot, leading_a, second_slot]);
    dom.assert_named_slots(root, &[first_slot, leading_a, second_slot]);
    assert_eq!(
        dom.current_assigned_slot(first_child, true),
        Some(leading_a)
    );
    assert_eq!(
        dom.prepare_assigned_slot(second_child, true),
        Some(first_slot)
    );
    dom.remove_attribute(first_slot, "name");
    dom.assert_named_slots(root, &[first_slot, leading_a, second_slot]);
    assert_eq!(
        dom.prepare_assigned_slot(second_child, true),
        Some(second_slot)
    );
}

#[test]
fn historical_slot_changes_the_order_of_removal_signals() {
    for history in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let first_slot = named(&mut dom, root, "");
        let second_slot = named(&mut dom, root, "");
        let first_child = elem(&mut dom, "div");
        if history {
            assert!(dom.append_child(host, first_child));
            assert!(dom.remove_child(host, first_child));
        }
        assert!(dom.append_child(first_child, first_slot));
        assert!(dom.insert_before(root, first_child, second_slot));
        let second_child = member(&mut dom, host, "");
        dom.assert_named_slots(root, &[first_slot, second_slot]);
        assert_eq!(dom.assigned_nodes(first_slot, false), [second_child]);
        let order = if history {
            vec![first_slot, second_slot]
        } else {
            vec![second_slot, first_slot]
        };
        assert_eq!(
            dom.with_slot_changes(|dom| dom.remove_child(root, first_child)),
            (true, order)
        );
        dom.assert_named_slots(root, &[second_slot]);
        assert_eq!(
            dom.historical_assigned_slot(second_child),
            Some(second_slot)
        );
    }
}

#[test]
fn raw_name_edit_replaces_first_match_before_the_next_insertion() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let first_slot = named(&mut dom, root, "a");
    dom.edit_slot_topology_fixture(first_slot, |world| {
        world
            .get::<&mut Attributes>(first_slot)
            .unwrap()
            .set("name", "b");
    });
    dom.assert_named_slots(root, &[first_slot]);
    let first_child = member(&mut dom, host, "a");
    let second_child = member(&mut dom, host, "b");
    assert_eq!(dom.assigned_nodes(first_slot, false), [second_child]);
    for (node, expected) in [(first_child, None), (second_child, Some(first_slot))] {
        assert_eq!(dom.current_assigned_slot(node, true), expected);
        assert_eq!(dom.historical_assigned_slot(node), expected);
    }
}

#[test]
fn reattaching_a_shadow_root_restores_lookup_without_republishing() {
    for replace in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let first_slot = named(&mut dom, root, "");
        if replace {
            let comment = dom.create_comment_ownerless_fixture("");
            assert!(dom.replace_child(host, comment, root));
        } else {
            assert!(dom.remove_child(host, root));
        }
        let first_child = elem(&mut dom, "p");
        assert_eq!(
            dom.with_slot_changes(|dom| dom.append_child(host, first_child)),
            (true, vec![])
        );
        assert_eq!(dom.historical_assigned_slot(first_child), None);
        assert_eq!(dom.current_assigned_slot(first_child, true), None);
        assert!(dom.append_child(host, root));
        dom.assert_named_slots(root, &[first_slot]);
        assert_eq!(
            dom.current_assigned_slot(first_child, true),
            Some(first_slot)
        );
        assert!(dom.assigned_nodes(first_slot, false).is_empty());
        assert!(dom
            .with_slot_changes(|dom| dom.set_attribute(first_slot, "name", "other"))
            .1
            .is_empty());
    }
}

#[test]
fn nested_host_light_slots_belong_to_the_outer_tree() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let inner = elem(&mut dom, "section");
    assert!(dom.append_child(root, inner));
    let nested = dom.attach_shadow(inner, ShadowRootMode::Open).unwrap();
    let first_slot = named(&mut dom, nested, "");
    let second_slot = named(&mut dom, inner, "");
    dom.assert_named_slots(nested, &[first_slot]);
    dom.assert_named_slots(root, &[second_slot]);
    let first_child = member(&mut dom, host, "");
    dom.retire_root_projection(root);
    dom.retire_root_projection(nested);
    let before = dom.slot_work_fixture();
    assert_eq!(dom.prepare_assigned_slot(first_child, true), None);
    assert_eq!(
        dom.prepare_assigned_slot(first_child, false),
        Some(second_slot)
    );
    assert_eq!(
        dom.current_assigned_slot(second_slot, true),
        Some(first_slot)
    );
    assert_eq!(dom.slot_work_fixture(), before);
}

#[test]
fn unmatched_named_child_still_publishes_its_historical_manual_slot() {
    for remove in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom
            .attach_shadow_with_init(
                host,
                ShadowInit {
                    slot_assignment: SlotAssignmentMode::Manual,
                    ..ShadowInit::default()
                },
            )
            .unwrap();
        let slot = named(&mut dom, root, "");
        let old = elem(&mut dom, "span");
        let pending = elem(&mut dom, "span");
        assert!(dom.append_child(host, old));
        dom.slot_assign(slot, vec![old]).unwrap();
        assert!(dom.remove_child(host, old));
        dom.slot_assign(slot, vec![pending]).unwrap();
        assert!(dom.append_child(host, pending));
        let other = elem(&mut dom, "div");
        let other_root = dom.attach_shadow(other, ShadowRootMode::Open).unwrap();
        assert!(dom.append_child(other, old));
        assert!(dom.assigned_nodes(slot, false).is_empty());
        assert_eq!(dom.historical_assigned_slot(old), Some(slot));
        let ((), trace) = dom.with_slot_changes(|dom| {
            if remove {
                assert!(dom.remove_child(other, old));
            } else {
                dom.set_attribute(old, "slot", "absent");
            }
        });
        assert_eq!(trace, [slot]);
        assert_eq!(dom.assigned_nodes(slot, false), [pending]);
        dom.assert_named_slots(other_root, &[]);
    }
}

// Main baseline: stored lists need no light walk on reads. Inserting a
// fallback still verifies the host attachment once, including the light list.
#[test]
fn fallback_edits_and_small_reads_do_not_rediscover_the_shadow_tree() {
    for (exclusive, warm) in [(false, false), (false, true), (true, false), (true, true)] {
        for edit in [false, true] {
            let mut dom = EcsDom::new();
            let host = elem(&mut dom, "div");
            let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let slot = named(&mut dom, root, "match");
            let empty: Vec<_> = (0..32)
                .map(|i| named(&mut dom, root, &i.to_string()))
                .collect();
            for _ in 0..32 {
                member(&mut dom, host, "other");
            }
            let last = member(&mut dom, host, "match");
            dom.retire_root_projection(root);
            if warm {
                dom.prepare_slot_projections();
            }
            let before = dom.slot_work_fixture();
            for target in empty {
                if edit {
                    let fallback = elem(&mut dom, "i");
                    assert!(dom.append_child(slot, fallback));
                }
                let work = dom.slot_work_fixture();
                for (query, expected) in [(slot, vec![last]), (target, vec![])] {
                    let nodes = if exclusive {
                        dom.assigned_nodes_exclusive(query, false)
                    } else {
                        dom.assigned_nodes(query, false)
                    };
                    assert_eq!(nodes, expected);
                }
                assert_eq!(dom.slot_work_fixture(), work);
            }
            let after = dom.slot_work_fixture();
            assert_eq!(after[1], before[1]);
            assert_eq!(
                after[0] - before[0],
                if edit { 32 * (1 + 32 + 1) } else { 0 }
            );
        }
    }
}

#[test]
fn unscoped_edit_retires_the_previous_projection_before_reading() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = named(&mut dom, root, "a");
    let child = member(&mut dom, host, "a");
    dom.prepare_slot_projections();
    assert_eq!(dom.current_assigned_slot(child, true), Some(slot));
    dom.topology_fixture(|world| {
        world.get::<&mut Attributes>(slot).unwrap().set("name", "b");
    });
    dom.assert_named_slots(root, &[slot]);
    assert_eq!(dom.current_assigned_slot(child, true), None);
    assert_eq!(dom.historical_assigned_slot(child), Some(slot));
}

#[test]
fn prepared_inverse_skips_hashing_long_names() {
    use crate::dom::slot::DIRECT_LOOKUPS;
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let name = "n".repeat(65536);
    let slot = named(&mut dom, root, &name);
    let child = member(&mut dom, host, &name);
    let lookups = || DIRECT_LOOKUPS.with(std::cell::Cell::get);
    let start = lookups();
    for _ in 0..32 {
        assert_eq!(dom.current_assigned_slot(child, true), Some(slot));
        assert_eq!(dom.prepare_assigned_slot(child, true), Some(slot));
    }
    assert_eq!(lookups(), start);
    dom.retire_root_projection(root);
    let before = dom.slot_reader_work_fixture();
    assert_eq!(dom.current_assigned_slot(child, true), Some(slot));
    assert_eq!(lookups(), start + 1);
    assert_eq!(dom.prepare_assigned_slot(child, true), Some(slot));
    assert_eq!(lookups(), start + 2);
    assert_eq!(dom.slot_reader_work_fixture(), before);
}

#[test]
fn marked_wrapper_still_contributes_its_slot_descendants() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let wrapper = elem(&mut dom, "div");
    let slot = named(&mut dom, wrapper, "");
    dom.mark_pseudo_element(wrapper, host, crate::PseudoElementMarker::Before);
    assert!(dom.append_child(root, wrapper));
    dom.assert_named_slots(root, &[slot]);
    let child = member(&mut dom, host, "");
    assert_eq!(dom.current_assigned_slot(child, true), Some(slot));
    assert_eq!(dom.assigned_nodes(slot, false), [child]);
    assert!(dom.remove_child(root, wrapper));
    dom.assert_named_slots(root, &[]);
    assert_eq!(dom.current_assigned_slot(child, true), None);
}

#[test]
fn nested_fallback_signals_parent_before_matching_slot_in_both_phases() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let parent = named(&mut dom, root, "a");
    let child = member(&mut dom, host, "b");
    let slot = elem(&mut dom, "slot");
    dom.set_attribute(slot, "name", "b");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(parent, slot)),
        (true, vec![parent, slot])
    );
    assert_eq!(dom.assigned_nodes(slot, false), [child]);
    assert_eq!(
        dom.with_slot_changes(|dom| dom.remove_child(parent, slot)),
        (true, vec![parent, slot])
    );
}

#[test]
fn named_slot_takes_manual_intent_without_changing_distribution() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                slot_assignment: SlotAssignmentMode::Manual,
                ..ShadowInit::default()
            },
        )
        .unwrap();
    let manual = named(&mut dom, root, "");
    let child = member(&mut dom, host, "");
    dom.slot_assign(manual, vec![child]).unwrap();
    assert_eq!(dom.assigned_nodes(manual, false), [child]);
    let other = elem(&mut dom, "div");
    let other_root = dom.attach_shadow(other, ShadowRootMode::Open).unwrap();
    let automatic = named(&mut dom, other_root, "");
    let current = member(&mut dom, other, "");
    dom.slot_assign(automatic, vec![child]).unwrap();
    assert_eq!(dom.assigned_nodes(automatic, false), [current]);
    let sibling = elem(&mut dom, "span");
    assert!(dom.append_child(root, sibling));
    assert!(dom.assigned_nodes(manual, false).is_empty());
    assert_eq!(dom.current_assigned_slot(child, false), None);
}
