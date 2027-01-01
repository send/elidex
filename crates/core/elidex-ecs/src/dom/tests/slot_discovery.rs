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
    for (replace, filled) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let first_slot = named(&mut dom, root, "");
        let x = filled.then(|| member(&mut dom, host, ""));
        dom.prepare_assigned_nodes(first_slot);
        if replace {
            let comment = dom.create_comment_ownerless_fixture("");
            assert!(dom.replace_child(host, comment, root));
        } else {
            assert!(dom.remove_child(host, root));
        }
        assert!(dom.assigned_nodes(first_slot, false).is_empty());
        assert!(dom.assigned_nodes_exclusive(first_slot, false).is_empty());
        if let Some(x) = x {
            assert_eq!(dom.historical_assigned_slot(x), Some(first_slot));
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
        let expected: Vec<_> = x.into_iter().chain([first_child]).collect();
        assert_eq!(dom.assigned_nodes(first_slot, false), expected);
        assert_eq!(dom.assigned_nodes_exclusive(first_slot, false), expected);
        assert_eq!(dom.historical_assigned_slot(first_child), None);
        assert_eq!(
            dom.with_slot_changes(|dom| dom.set_attribute(first_slot, "name", "other"))
                .1,
            [first_slot]
        );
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

// A non-slot fallback does not invalidate a prepared direct read.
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
            assert_eq!(dom.assigned_nodes(slot, false), [last]);
            dom.prepare_assigned_nodes(slot);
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
            assert_eq!(after[0] - before[0], 0);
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
    dom.prepare_slot_projections();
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

#[test]
fn marking_an_attached_light_child_retires_counts_and_snapshot() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let x = member(&mut dom, host, "");
    let y = member(&mut dom, host, "");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = named(&mut dom, root, "");
    dom.assert_light_counts(host, &[("", 2)]);
    assert_eq!(dom.assigned_nodes_exclusive(slot, false), [x, y]);
    dom.mark_pseudo_element(x, host, crate::PseudoElementMarker::Before);
    dom.assert_light_counts(host, &[("", 1)]);
    assert_eq!(dom.assigned_nodes(slot, false), [y]);
    assert_eq!(dom.assigned_nodes_exclusive(slot, false), [y]);
    assert!(dom.remove_child(host, y));
    dom.assert_light_counts(host, &[]);
    let comment = dom.create_comment_ownerless_fixture("");
    assert_eq!(
        dom.with_slot_changes(|d| d.append_child(slot, comment)),
        (true, vec![slot])
    );
}

#[test]
fn direct_reads_share_the_deep_path_and_one_light_walk() {
    for exclusive in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
        let mut parent = root;
        for _ in 0..64 {
            let next = elem(&mut dom, "div");
            assert!(dom.append_child(parent, next));
            parent = next;
            member(&mut dom, host, "other");
        }
        let empty: Vec<_> = (0..64).map(|_| named(&mut dom, parent, "empty")).collect();
        let slot = named(&mut dom, parent, "a");
        let x = member(&mut dom, host, "a");
        let before = crate::dom::slot::ANCESTRY_READS.with(std::cell::Cell::get);
        let edges = dom.slot_work_fixture()[0];
        let mut read = |target| {
            if exclusive {
                dom.assigned_nodes_exclusive(target, false)
            } else {
                dom.prepare_assigned_nodes(target);
                dom.assigned_nodes(target, false)
            }
        };
        for target in empty {
            assert!(read(target).is_empty());
        }
        for _ in 0..64 {
            assert_eq!(read(slot), [x]);
        }
        assert!(crate::dom::slot::ANCESTRY_READS.with(std::cell::Cell::get) - before <= 130);
        assert_eq!(dom.slot_work_fixture()[0] - edges, 66);
        dom.assert_light_counts(host, &[("other", 64), ("a", 1)]);
    }
}

#[test]
fn host_removal_keeps_named_reads_live_until_attachment_teardown() {
    use crate::dom::{MutationDispatcher, MutationEvent};
    struct Reenter {
        host: Entity,
        parent: Option<Entity>,
        a: Entity,
        b: Entity,
        x: Entity,
    }
    impl MutationDispatcher for Reenter {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            if matches!(event,MutationEvent::Remove{node,..} if *node==self.host) {
                assert_eq!(dom.assigned_nodes(self.a, false), [self.x]);
                assert!(dom.set_attribute_without_dispatch(self.x, "slot", "b"));
                dom.assert_light_counts(self.host, &[("b", 1)]);
                assert_eq!(dom.historical_assigned_slot(self.x), Some(self.b));
                assert!(dom.assigned_nodes(self.a, false).is_empty());
                assert_eq!(dom.assigned_nodes_exclusive(self.b, false), [self.x]);
                if let Some(parent) = self.parent {
                    // Dispatch forbids a nested append. Model a restored edge
                    // via the fixture and exercise the post-hook abort check.
                    dom.edit_slot_topology_fixture(self.host, |world| {
                        world
                            .get::<&mut TreeRelation>(self.host)
                            .unwrap()
                            .set_fixture_parent(Some(parent));
                        let mut rel = world.get::<&mut TreeRelation>(parent).unwrap();
                        rel.set_fixture_first_child(Some(self.host));
                        rel.set_fixture_last_child(Some(self.host));
                        rel.set_fixture_count(1);
                        rel.child_element_count = 1;
                    });
                }
            }
        }
    }
    for abort in [false, true] {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let host = elem(&mut dom, "div");
        assert!(dom.append_child(document, host));
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let a = named(&mut dom, root, "a");
        let b = named(&mut dom, root, "b");
        let x = member(&mut dom, host, "a");
        dom.prepare_assigned_nodes(a);
        dom.take_signal_slots();
        dom.set_before_despawn(|_, node| {
            Some(Box::new(move |dom| {
                assert!(dom.contains(node));
                assert!(!dom.has_named_state(node));
            }))
        });
        dom.set_mutation_dispatcher(Box::new(Reenter {
            host,
            parent: abort.then_some(document),
            a,
            b,
            x,
        }));
        assert_eq!(
            dom.with_slot_changes(|d| d.destroy_entity(host)),
            (!abort, vec![a, a, b])
        );
        assert_eq!(dom.take_signal_slots(), [a, b]);
        assert_eq!(
            dom.assigned_nodes(b, false),
            if abort { vec![x] } else { vec![] }
        );
    }
}

#[test]
fn prepared_positions_follow_light_and_shadow_changes() {
    for mutable_first in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let a = named(&mut dom, root, "a");
        let b = named(&mut dom, root, "a");
        let x = member(&mut dom, host, "a");
        let y = member(&mut dom, host, "b");
        let verify = |d: &mut EcsDom| {
            for slot in [b, a] {
                let name = d.get_attribute(slot, "name");
                let first = d
                    .children(root)
                    .into_iter()
                    .find(|&n| d.get_attribute(n, "name") == name);
                let expected: Vec<_> = d
                    .children(host)
                    .into_iter()
                    .filter(|&n| first == Some(slot) && d.get_attribute(n, "slot") == name)
                    .collect();
                if mutable_first {
                    assert_eq!(d.assigned_nodes_exclusive(slot, false), expected);
                }
                assert_eq!(d.assigned_nodes(slot, false), expected);
                assert_eq!(d.assigned_nodes_exclusive(slot, false), expected);
                assert_eq!(d.assigned_nodes(slot, false), expected);
            }
        };
        verify(&mut dom);
        let mut change = |edit: &dyn Fn(&mut EcsDom)| {
            let old = dom.snapshot_stamp(host).unwrap();
            edit(&mut dom);
            assert_ne!(dom.snapshot_stamp(host), Some(old));
            verify(&mut dom);
        };
        change(&|d| {
            assert!(d.set_attribute_without_dispatch(y, "slot", "a"));
        });
        change(&|d| {
            assert!(d.insert_before(host, y, x));
        });
        change(&|d| {
            assert!(d.remove_child(host, x));
        });
        change(&|d| {
            assert!(d.append_child(host, x));
        });
        change(&|d| {
            assert!(d.insert_before(root, b, a));
        });
        change(&|d| {
            d.set_attribute(b, "name", "b");
        });
        change(&|d| {
            d.set_attribute(x, "slot", "b");
        });
        change(&|d| {
            assert!(d.remove_child(root, b));
        });
        change(&|d| {
            assert!(d.append_child(root, b));
        });
        let stamp = dom.snapshot_stamp(host).unwrap();
        let fallback = elem(&mut dom, "i");
        assert!(dom.append_child(a, fallback));
        assert_eq!(dom.snapshot_stamp(host), Some(stamp));
        verify(&mut dom);
        dom.last_slot_snapshot = u64::MAX;
        dom.set_attribute(x, "slot", "a");
        verify(&mut dom);
        assert!(dom.snapshot_stamp(host).is_none());
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn outer_manual_registration_retires_the_nested_named_snapshot() {
    use crate::dom::{MutationDispatcher, MutationEvent};
    use std::sync::{Arc, Mutex};
    struct Attach(Arc<Mutex<Option<[Entity; 3]>>>, Entity);
    impl MutationDispatcher for Attach {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            let MutationEvent::InsertionFinished { parent, .. } = *event else {
                return;
            };
            if self.0.lock().unwrap().is_some() {
                return;
            }
            let inner = dom.attach_shadow(parent, ShadowRootMode::Open).unwrap();
            let a = named(dom, inner, "");
            let b = named(dom, inner, "b");
            assert_eq!(dom.assigned_nodes_exclusive(a, false), [self.1]);
            assert!(dom.assigned_nodes_exclusive(b, false).is_empty());
            assert!(dom.snapshot_stamp(parent).is_some());
            *self.0.lock().unwrap() = Some([inner, a, b]);
        }
    }
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let x = member(&mut dom, host, "");
    let result = Arc::new(Mutex::new(None));
    dom.set_mutation_dispatcher(Box::new(Attach(result.clone(), x)));
    let outer = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                mode: ShadowRootMode::Open,
                slot_assignment: SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let [inner, a, b] = result.lock().unwrap().unwrap();
    assert_eq!(dom.get_shadow_root(host), Some(outer));
    assert!(!dom.has_named_state(host));
    for slot in [a, b] {
        assert!(dom.assigned_nodes(slot, false).is_empty());
        assert!(dom.assigned_nodes_exclusive(slot, false).is_empty());
    }
    dom.assert_redirect_rejected(inner);
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    Remove,
    Insert,
    Rename,
    Enter,
    Leave,
    Retarget,
}

fn check_recovery(edit: Edit) {
    use Edit::{Enter, Insert, Leave, Remove, Rename, Retarget};
    for recover in [false, true] {
        for exclusive in [false, true] {
            let mut dom = EcsDom::new();
            let host = elem(&mut dom, "div");
            let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let a = named(&mut dom, root, "");
            let b = named(&mut dom, root, "");
            if matches!(edit, Enter) {
                assert!(dom.remove_child(root, a));
            }
            let x = elem(&mut dom, "span");
            let y = elem(&mut dom, "span");
            if !matches!(edit, Insert) {
                assert!(dom.append_child(host, x));
            }
            assert!(dom.append_child(host, y));
            dom.take_signal_slots();
            if recover {
                let doc = dom.create_document_root();
                let owner = dom.node_document_for_new_nodes(doc);
                let template =
                    dom.create_element_with_owner("template", Attributes::default(), owner);
                let owner = dom.node_document_for_new_nodes(template);
                let contents = dom.attach_template_contents(template, owner);
                assert!(!dom.destroy_entity(contents));
                assert!(!dom.has_signal_slots());
            }
            let ((), signals) = dom.with_slot_changes(|dom| match edit {
                Remove => assert!(dom.remove_child(host, x)),
                Insert => assert!(dom.insert_before(host, x, y)),
                Rename => {
                    dom.set_attribute(a, "name", "other");
                }
                Enter => assert!(dom.insert_before(root, a, b)),
                Leave => assert!(dom.remove_child(root, a)),
                Retarget => {
                    dom.set_attribute(x, "slot", "other");
                }
            });
            let (first, expected, changed) = match edit {
                Remove | Retarget => (a, vec![y], vec![a]),
                Insert => (a, vec![x, y], vec![a]),
                Rename => (b, vec![x, y], vec![a, b]),
                Enter => (a, vec![x, y], vec![a, b]),
                Leave => (b, vec![x, y], vec![b, a]),
            };
            assert_eq!(signals, changed, "{edit:?} recovery={recover}");
            assert_eq!(dom.take_signal_slots(), changed);
            for prepared in [false, true] {
                if prepared {
                    dom.prepare_slot_projections();
                }
                let order = [a, b];
                dom.assert_named_slots(
                    root,
                    if matches!(edit, Leave) {
                        &order[1..]
                    } else {
                        &order
                    },
                );
                for slot in order {
                    let nodes = if slot == first {
                        expected.as_slice()
                    } else {
                        &[]
                    };
                    if exclusive {
                        assert_eq!(dom.assigned_nodes_exclusive(slot, false), nodes);
                        assert_eq!(dom.assigned_nodes(slot, false), nodes);
                    } else {
                        assert_eq!(dom.assigned_nodes(slot, false), nodes);
                        assert_eq!(dom.assigned_nodes_exclusive(slot, false), nodes);
                    }
                    assert_eq!(dom.assigned_nodes_exclusive(slot, true), nodes);
                }
                for &child in &expected {
                    assert_eq!(dom.current_assigned_slot(child, true), Some(first));
                    assert_eq!(dom.historical_assigned_slot(child), Some(first));
                }
                if matches!(edit, Remove | Retarget) {
                    assert_eq!(dom.current_assigned_slot(x, true), None);
                    assert_eq!(dom.historical_assigned_slot(x), Some(a));
                }
                assert!(!dom.has_signal_slots());
                if matches!(edit, Retarget) {
                    dom.assert_light_counts(host, &[("", 1), ("other", 1)]);
                } else {
                    dom.assert_light_counts(host, &[("", expected.len())]);
                }
            }
        }
    }
}

#[test]
fn recovery_edit_remove() {
    check_recovery(Edit::Remove);
}
#[test]
fn recovery_edit_insert() {
    check_recovery(Edit::Insert);
}
#[test]
fn recovery_edit_rename() {
    check_recovery(Edit::Rename);
}
#[test]
fn recovery_edit_enter() {
    check_recovery(Edit::Enter);
}
#[test]
fn recovery_edit_leave() {
    check_recovery(Edit::Leave);
}
#[test]
fn recovery_edit_retarget() {
    check_recovery(Edit::Retarget);
}
