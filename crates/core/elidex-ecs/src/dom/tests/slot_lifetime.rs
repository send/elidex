use super::*;
use crate::dom::{MutationDispatcher, MutationEvent};

#[test]
fn bulk_unlink_publishes_the_surviving_named_bucket() {
    for warm in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "section");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let member = elem(&mut dom, "b");
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(host, member));
        if warm {
            dom.prepare_slot_projections();
        } else {
            dom.retire_root_projection(root);
        }
        let (removed, signals) = dom.with_slot_changes(|d| d.despawn_subtree(member));
        assert!(removed);
        assert!(dom.assigned_nodes(slot, false).is_empty());
        assert_eq!(signals, vec![slot]);
        assert!(dom.assigned_nodes(slot, true).is_empty());
    }
}

#[test]
fn detached_foreign_candidate_is_reconsidered_after_the_removal_callback() {
    observe_parent_teardown(false);
}

#[test]
fn dead_foreign_parent_does_not_receive_a_reverse_subscription() {
    observe_parent_teardown(true);
}

fn observe_parent_teardown(hidden: bool) {
    struct Observe {
        parent: Entity,
        slot: Entity,
        candidate: Entity,
    }
    impl MutationDispatcher for Observe {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            if matches!(event, MutationEvent::Remove { node, .. } if *node == self.parent) {
                dom.prepare_slot_projections();
                assert_eq!(
                    dom.checked_composed_children(self.slot),
                    (
                        vec![],
                        Err(StructuralStop::InconsistentLink(self.candidate))
                    )
                );
            }
        }
    }
    let mut dom = EcsDom::new();
    let outer = elem(&mut dom, "section");
    let parent = elem(&mut dom, "div");
    assert!(dom.append_child(outer, parent));
    let candidate = elem(&mut dom, "span");
    assert!(dom.append_child(parent, candidate));
    let host = elem(&mut dom, "section");
    let root = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                slot_assignment: SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = elem(&mut dom, "slot");
    let local = elem(&mut dom, "p");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(host, local));
    dom.slot_assign(slot, vec![candidate, local]).unwrap();
    dom.edit_slot_topology_fixture(parent, |w| {
        if hidden {
            let mut rel = w.get::<&mut TreeRelation>(parent).unwrap();
            rel.first_child = None;
            rel.last_child = None;
        } else {
            w.get::<&mut TreeRelation>(candidate).unwrap().prev_sibling = Some(candidate);
        }
    });
    dom.set_mutation_dispatcher(Box::new(Observe {
        parent,
        slot,
        candidate,
    }));
    assert!(dom.destroy_entity(parent));
    let expected = if hidden {
        (vec![], Err(StructuralStop::MissingRelation(parent)))
    } else {
        (vec![local], Ok(()))
    };
    if hidden {
        dom.rev_version(host);
    }
    for reused in [false, true] {
        if reused {
            let replacement = elem(&mut dom, "div");
            assert_eq!(replacement.id(), parent.id());
            assert_ne!(replacement, parent);
            dom.rev_version(host);
        }
        assert_eq!(dom.checked_composed_children(slot), expected);
        dom.prepare_slot_projections();
        assert_eq!(dom.checked_composed_children(slot), expected);
        assert_eq!(
            dom.current_assigned_slot(local, false),
            (!hidden).then_some(slot)
        );
    }
}

#[test]
fn rename_reuses_the_first_writer_projection() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slots = ["a", "b"].map(|name| {
        let slot = elem(&mut dom, "slot");
        dom.set_attribute(slot, "name", name);
        assert!(dom.append_child(root, slot));
        slot
    });
    let x = elem(&mut dom, "i");
    dom.set_attribute(x, "slot", "a");
    assert!(dom.append_child(host, x));
    let before = dom.slot_projection_work_fixture()[0];
    let [installed, shared] = dom.slot_reader_work_fixture();
    let (_, signals) = dom.with_slot_changes(|d| d.set_attribute(x, "slot", "b"));
    assert_eq!(signals, slots);
    assert_eq!(dom.assigned_nodes_exclusive(slots[1], true), vec![x]);
    assert_eq!(dom.slot_projection_work_fixture()[0], before + 1);
    assert_eq!(dom.slot_reader_work_fixture(), [installed + 1, shared]);
}

#[test]
fn preparing_independent_dirty_roots_only_inspects_the_changed_attachment() {
    for n in [16, 32] {
        let mut dom = EcsDom::new();
        let hosts: Vec<_> = (0..n)
            .map(|_| {
                let host = elem(&mut dom, "section");
                dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
                host
            })
            .collect();
        dom.prepare_slot_projections();
        let before = dom.slot_root_inspections_fixture();
        for host in hosts {
            dom.rev_version(host);
            dom.prepare_slot_projections();
        }
        assert_eq!(dom.slot_root_inspections_fixture() - before, n);
    }
}

#[test]
fn transferring_many_slots_validates_each_attachment_once() {
    for n in [16, 32] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom
            .attach_shadow_with_init(
                host,
                ShadowInit {
                    slot_assignment: SlotAssignmentMode::Manual,
                    ..Default::default()
                },
            )
            .unwrap();
        let target = elem(&mut dom, "slot");
        assert!(dom.append_child(root, target));
        let mut members = Vec::new();
        for _ in 0..n {
            let slot = elem(&mut dom, "slot");
            let x = elem(&mut dom, "b");
            assert!(dom.append_child(root, slot));
            assert!(dom.append_child(host, x));
            dom.slot_assign(slot, vec![x]).unwrap();
            members.push(x);
        }
        dom.prepare_slot_projections();
        let edges = dom.slot_work_fixture()[0];
        dom.slot_assign(target, members.clone()).unwrap();
        assert_eq!(dom.assigned_nodes(target, false), members);
        let visits = dom.slot_work_fixture()[0] - edges;
        assert!(visits <= 10 * n, "{n} slots used {visits} physical edges");
    }
}
