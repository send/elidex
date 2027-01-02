use super::*;
use crate::dom::{MutationDispatcher, MutationEvent};

#[test]
fn publication_survivors_distinguish_reused_member_and_slot_generations() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let first = elem(&mut dom, "slot");
    let second = elem(&mut dom, "slot");
    let member = elem(&mut dom, "span");
    let history = elem(&mut dom, "i");
    for slot in [first, second] {
        assert!(dom.append_child(root, slot));
    }
    for node in [member, history] {
        assert!(dom.append_child(host, node));
    }
    assert!(dom.remove_child(host, history));
    assert_eq!(dom.current_assigned_slot(history, false), None);
    assert_eq!(dom.historical_assigned_slot(history), Some(first));
    assert!(dom.despawn_subtree(first));
    assert_eq!(dom.historical_assigned_slot(history), None);
    let replacement = elem(&mut dom, "div");
    assert_eq!(replacement.id(), first.id());
    assert_ne!(replacement, first);
    assert_eq!(dom.historical_assigned_slot(history), None);
    assert_eq!(dom.assigned_nodes(second, false), [member]);
    assert_eq!(dom.current_assigned_slot(member, false), Some(second));
    assert!(dom.despawn_subtree(member));
    let replacement = elem(&mut dom, "b");
    assert_eq!(replacement.id(), member.id());
    assert_ne!(replacement, member);
    for flatten in [false, true] {
        assert!(dom.assigned_nodes(second, flatten).is_empty());
    }
    assert_eq!(dom.current_assigned_slot(replacement, false), None);
    assert_eq!(dom.historical_assigned_slot(replacement), None);
}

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
fn bulk_teardown_reuses_unchanged_historical_slot_owners() {
    for count in [16, 32] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "section");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let container = elem(&mut dom, "div");
        let mut slots = Vec::new();
        for i in 0..count {
            let name = i.to_string();
            let slot = elem(&mut dom, "slot");
            let member = elem(&mut dom, "b");
            dom.set_attribute(slot, "name", name.as_str());
            dom.set_attribute(member, "slot", name.as_str());
            assert!(dom.append_child(root, slot));
            assert!(dom.append_child(host, member));
            assert!(dom.append_child(container, member));
            assert_eq!(dom.historical_assigned_slot(member), Some(slot));
            slots.push(slot);
        }
        dom.prepare_slot_projections();
        let builds = dom.slot_projection_work_fixture()[0];
        let readers = dom.slot_reader_work_fixture();
        let (removed, signals) = dom.with_slot_changes(|dom| dom.despawn_subtree(container));
        assert!(removed && signals.is_empty());
        for slot in slots {
            assert_eq!(dom.checked_composed_children(slot), (vec![], Ok(())));
            assert!(dom.assigned_nodes(slot, false).is_empty());
        }
        assert_eq!(dom.slot_projection_work_fixture()[0], builds);
        assert_eq!(dom.slot_reader_work_fixture(), readers);
    }
}

#[test]
fn bulk_removal_updates_slot_discovery_in_the_enclosing_shadow_tree() {
    for warm in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "section");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let wrapper = elem(&mut dom, "div");
        let first = elem(&mut dom, "slot");
        let next = elem(&mut dom, "slot");
        let member = elem(&mut dom, "span");
        assert!(dom.append_child(root, wrapper));
        assert!(dom.append_child(wrapper, first));
        assert!(dom.append_child(root, next));
        assert!(dom.append_child(host, member));
        dom.assert_named_slots(root, &[first, next]);
        if warm {
            dom.prepare_slot_projections();
        } else {
            dom.retire_root_projection(root);
        }
        assert_eq!(dom.current_assigned_slot(member, false), Some(first));
        assert_eq!(
            dom.with_slot_changes(|dom| dom.despawn_subtree(wrapper)),
            (true, vec![next, first])
        );
        dom.assert_named_slots(root, &[next]);
        assert_eq!(dom.historical_assigned_slot(member), Some(next));
        assert_eq!(dom.assigned_nodes(next, false), [member]);
        assert_eq!(dom.current_assigned_slot(member, false), Some(next));
    }
}

#[test]
fn bulk_teardown_rejects_a_slot_reached_through_a_foreign_child_edge() {
    check_foreign_slot_unlink(ForeignSlotRemoval::Bulk);
}

#[test]
fn bulk_teardown_rejects_a_slot_reached_twice_through_a_foreign_child_edge() {
    check_foreign_slot_unlink(ForeignSlotRemoval::BulkWithSharedChild);
}

#[test]
fn single_node_teardown_rejects_a_slot_reached_through_a_foreign_child_edge() {
    check_foreign_slot_unlink(ForeignSlotRemoval::Single);
}

#[derive(Clone, Copy)]
enum ForeignSlotRemoval {
    Bulk,
    BulkWithSharedChild,
    Single,
}

fn check_foreign_slot_unlink(removal: ForeignSlotRemoval) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let host = elem(&mut dom, "section");
    assert!(dom.append_child(document, host));
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let wrapper = elem(&mut dom, "div");
    let first = elem(&mut dom, "slot");
    let second = elem(&mut dom, "slot");
    let member = elem(&mut dom, "span");
    let container = elem(&mut dom, "div");
    assert!(dom.append_child(root, wrapper));
    assert!(dom.append_child(wrapper, first));
    assert!(dom.append_child(root, second));
    assert!(dom.append_child(host, member));
    let point_at_slot = |dom: &mut EcsDom, node| {
        dom.edit_slot_topology_fixture(node, |world| {
            let mut links = world.get::<&mut TreeRelation>(node).unwrap();
            links.set_fixture_first_child(Some(first));
            links.set_fixture_last_child(Some(first));
            links.set_fixture_count(1);
            links.child_element_count = 1;
        });
    };
    if matches!(removal, ForeignSlotRemoval::BulkWithSharedChild) {
        // The second alias is reclaimed before the slot reached via the first.
        for _ in 0..2 {
            let alias = elem(&mut dom, "div");
            assert!(dom.append_child(container, alias));
            point_at_slot(&mut dom, alias);
        }
    } else {
        point_at_slot(&mut dom, container);
    }
    dom.prepare_slot_projections();
    assert_eq!(dom.current_assigned_slot(member, false), Some(first));
    let versions = [wrapper, host, document].map(|node| dom.inclusive_descendants_version(node));

    let removed = match removal {
        ForeignSlotRemoval::Bulk | ForeignSlotRemoval::BulkWithSharedChild => {
            dom.despawn_subtree(container)
        }
        ForeignSlotRemoval::Single => dom.destroy_entity(container),
    };
    assert!(!removed);
    assert!(dom.contains(container));
    assert_eq!(dom.get_parent(first), Some(wrapper));
    assert_eq!(dom.assigned_nodes(second, false), vec![]);
    assert_eq!(dom.checked_composed_children(second), (vec![], Ok(())));
    assert_eq!(dom.current_assigned_slot(member, false), Some(first));
    for (node, before) in [wrapper, host, document].into_iter().zip(versions) {
        assert!(dom.inclusive_descendants_version(node) > before);
    }
}

#[test]
fn teardown_does_not_splice_an_unrelated_hosts_light_children() {
    for (bulk, foreign_next) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "section");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let light = [elem(&mut dom, "i"), elem(&mut dom, "b")];
        assert!(dom.append_child(root, slot));
        for node in light {
            assert!(dom.append_child(host, node));
        }

        let wrapper = elem(&mut dom, "div");
        let first = elem(&mut dom, "slot");
        let alias = elem(&mut dom, "div");
        assert!(dom.append_child(wrapper, first));
        dom.edit_slot_topology_fixture(alias, |w| {
            let mut links = w.get::<&mut TreeRelation>(alias).unwrap();
            links.set_fixture_first_child(Some(first));
            links.set_fixture_last_child(Some(first));
            links.set_fixture_count(1);
            links.child_element_count = 1;
        });
        dom.edit_slot_topology_fixture(first, |w| {
            let mut links = w.get::<&mut TreeRelation>(first).unwrap();
            if foreign_next {
                links.set_fixture_next_sibling(Some(light[1]));
            } else {
                links.set_fixture_prev_sibling(Some(light[0]));
            }
        });
        dom.prepare_slot_projections();
        assert_eq!(
            dom.checked_composed_children(slot),
            (light.to_vec(), Ok(()))
        );
        let wrapper_before = dom.children(wrapper);
        assert!(!if bulk {
            // Even the requested root can have an unverified sibling outside the snapshot.
            dom.despawn_subtree(first)
        } else {
            dom.destroy_entity(alias)
        });
        assert_eq!(dom.children(host), light);
        assert_eq!(
            dom.read_rel(light[1], TreeRelation::prev_sibling),
            Some(light[0])
        );
        assert_eq!(
            dom.checked_composed_children(slot),
            (light.to_vec(), Ok(()))
        );
        assert_eq!(dom.children(wrapper), wrapper_before);
        assert_eq!(dom.read_rel(wrapper, TreeRelation::last_child), Some(first));
    }
}

#[test]
fn teardown_advances_a_surviving_projection_subscribers_document() {
    for bulk in [false, true] {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let host = elem(&mut dom, "section");
        assert!(dom.append_child(document, host));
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
        let foreign = elem(&mut dom, "div");
        let candidate = elem(&mut dom, "b");
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(foreign, candidate));
        dom.slot_assign(slot, vec![candidate]).unwrap();
        // The candidate survives. Its parent's removal dirties the subscribed
        // projection without changing manual intent or touching the host tree.
        dom.edit_slot_topology_fixture(foreign, |world| {
            let mut links = world.get::<&mut TreeRelation>(foreign).unwrap();
            links.set_fixture_first_child(None);
            links.set_fixture_last_child(None);
            links.set_fixture_count(0);
            links.child_element_count = 0;
        });
        dom.prepare_slot_projections();
        let before = dom.inclusive_descendants_version(document);
        let host_before = dom.inclusive_descendants_version(host);
        assert!(if bulk {
            dom.despawn_subtree(foreign)
        } else {
            dom.destroy_entity(foreign)
        });
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::MissingRelation(foreign)))
        );
        assert!(dom.inclusive_descendants_version(document) > before);
        assert!(dom.inclusive_descendants_version(host) > host_before);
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

struct ObserveParentRemoval {
    endpoints: [(Entity, Entity); 2],
    versions: std::sync::Arc<std::sync::Mutex<Vec<(Entity, u64)>>>,
    parent: Entity,
    slots: [(Entity, Entity); 2],
}
impl MutationDispatcher for ObserveParentRemoval {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        if matches!(event, MutationEvent::Remove { node, .. } if *node == self.parent) {
            let before = dom.slot_reader_work_fixture()[0];
            dom.prepare_slot_projections();
            assert_eq!(dom.slot_reader_work_fixture()[0], before + 2);
            for (host, document) in self.endpoints {
                for endpoint in [host, document] {
                    self.versions
                        .lock()
                        .unwrap()
                        .push((endpoint, dom.inclusive_descendants_version(endpoint)));
                }
            }
            for (slot, stopped_at) in self.slots {
                assert_eq!(
                    dom.checked_composed_children(slot),
                    (vec![], Err(StructuralStop::InconsistentLink(stopped_at)))
                );
            }
        }
    }
}

fn observe_parent_teardown(hidden: bool) {
    use std::sync::{Arc, Mutex};
    let mut dom = EcsDom::new();
    let outer = elem(&mut dom, "section");
    let parent = elem(&mut dom, "div");
    assert!(dom.append_child(outer, parent));
    let owners = [0, 1].map(|_| {
        let candidate = elem(&mut dom, "span");
        assert!(dom.append_child(parent, candidate));
        let host = elem(&mut dom, "section");
        let document = dom.create_document_node();
        assert!(dom.append_child(document, host));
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
        (slot, candidate, local, host, document)
    });
    let first = owners[0].1;
    dom.edit_slot_topology_fixture(parent, |w| {
        if hidden {
            let mut rel = w.get::<&mut TreeRelation>(parent).unwrap();
            rel.set_fixture_first_child(None);
            rel.set_fixture_last_child(None);
            rel.set_fixture_count(0);
            rel.child_element_count = 0;
        } else {
            w.get::<&mut TreeRelation>(first)
                .unwrap()
                .set_fixture_prev_sibling(Some(first));
        }
    });
    dom.prepare_slot_projections();
    let versions = Arc::new(Mutex::new(Vec::new()));
    dom.set_mutation_dispatcher(Box::new(ObserveParentRemoval {
        parent,
        endpoints: owners.map(|(_, _, _, host, document)| (host, document)),
        versions: versions.clone(),
        slots: owners
            .map(|(slot, candidate, _, _, _)| (slot, if hidden { candidate } else { first })),
    }));
    if !hidden {
        assert!(!dom.destroy_entity(parent));
        assert_eq!(dom.get_parent(parent), Some(outer));
        for (slot, candidate, _, _, _) in owners {
            assert_eq!(dom.get_parent(candidate), Some(parent));
            assert_eq!(
                dom.checked_composed_children(slot),
                (vec![], Err(StructuralStop::InconsistentLink(first)))
            );
        }
        return;
    }
    assert!(dom.destroy_entity(parent));
    let sampled = versions.lock().unwrap();
    assert_eq!(sampled.len(), 4);
    for &(endpoint, before_death) in sampled.iter() {
        assert!(dom.inclusive_descendants_version(endpoint) > before_death);
    }
    for reused in [false, true] {
        if reused {
            let replacement = elem(&mut dom, "div");
            assert_eq!(replacement.id(), parent.id());
            assert_ne!(replacement, parent);
        }
        for prepared in [false, true] {
            if prepared {
                dom.prepare_slot_projections();
            }
            for (slot, _, local, _, _) in owners {
                let expected = if hidden {
                    (vec![], Err(StructuralStop::MissingRelation(parent)))
                } else {
                    (vec![local], Ok(()))
                };
                assert_eq!(dom.checked_composed_children(slot), expected);
                assert_eq!(
                    dom.current_assigned_slot(local, false),
                    (!hidden).then_some(slot)
                );
            }
        }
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

#[test]
fn shadow_root_version_tracks_physical_unlink_and_typed_retirement() {
    for warm in [false, true] {
        for replace in [false, true] {
            let mut dom = EcsDom::new();
            let document = dom.create_document_root();
            let host = elem(&mut dom, "section");
            assert!(dom.append_child(document, host));
            let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let child = elem(&mut dom, "b");
            assert!(dom.append_child(root, child));
            if warm {
                dom.prepare_slot_projections();
            } else {
                dom.retire_root_projection(root);
            }
            let attached = dom.inclusive_descendants_version(root);
            assert_eq!(dom.flat_tree_parent(child), Some(host));
            if replace {
                let replacement = elem(&mut dom, "div");
                assert!(dom.replace_child(host, replacement, root));
            } else {
                assert!(dom.remove_child(host, root));
            }
            let detached = dom.inclusive_descendants_version(root);
            assert!(detached > attached, "physical unlink must stamp the root");
            assert_eq!(dom.flat_tree_parent(child), None);
            assert!(dom.destroy_entity(host));
            assert!(dom.inclusive_descendants_version(root) > detached);
            assert_eq!(dom.flat_tree_parent(child), Some(root));
        }
    }
}

#[test]
fn recovery_stamps_remote_subscriber_until_full_exclusive_preparation() {
    for partial in [false, true] {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let host = elem(&mut dom, "section");
        assert!(dom.append_child(doc, host));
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
        let foreign = elem(&mut dom, "div");
        let candidate = elem(&mut dom, "span");
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(foreign, candidate));
        dom.slot_assign(slot, vec![candidate]).unwrap();
        dom.edit_slot_topology_fixture(foreign, |world| {
            let mut rel = world.get::<&mut TreeRelation>(foreign).unwrap();
            rel.set_fixture_first_child(None);
            rel.set_fixture_last_child(None);
            rel.set_fixture_count(0);
            rel.child_element_count = 0;
        });
        let peer = elem(&mut dom, "section");
        let peer_root = dom.attach_shadow(peer, ShadowRootMode::Open).unwrap();
        let peer_slot = elem(&mut dom, "slot");
        assert!(dom.append_child(peer_root, peer_slot));

        let other = elem(&mut dom, "article");
        let bad = elem(&mut dom, "b");
        assert!(dom.append_child(other, bad));
        dom.set_slot_predecessor_fixture(bad, Some(bad));
        dom.prepare_slot_projections();
        let sweeps = dom.projection_recovery_sweeps_fixture();
        let before_rejection = dom.inclusive_descendants_version(doc);
        assert!(!dom.remove_child(other, bad));
        assert_eq!(dom.projection_recovery_sweeps_fixture(), sweeps + 1);
        let rejected = dom.inclusive_descendants_version(doc);
        assert!(rejected > before_rejection);
        assert_eq!(dom.get_parent(bad), Some(other));
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::InconsistentLink(candidate)))
        );
        if partial {
            let _ = dom.scoped_slot_members(peer_root, peer_slot);
        }
        assert!(dom.destroy_entity(foreign));
        assert!(dom.inclusive_descendants_version(doc) > rejected);
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::MissingRelation(foreign)))
        );
        dom.prepare_slot_projections();
        let settled = dom.inclusive_descendants_version(doc);
        let builds = dom.slot_reader_work_fixture();
        let sibling = elem(&mut dom, "b");
        let p = elem(&mut dom, "div");
        assert!(dom.append_child(p, sibling));
        assert!(dom.remove_child(p, sibling));
        assert_eq!(dom.inclusive_descendants_version(doc), settled);
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::MissingRelation(foreign)))
        );
        assert_eq!(dom.slot_reader_work_fixture(), builds);
    }
}

#[test]
fn reciprocal_sibling_cycle_rejects_the_prospective_self_gap() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let a = elem(&mut dom, "b");
    let b = elem(&mut dom, "i");
    assert!(dom.append_child(p, a));
    assert!(dom.append_child(p, b));
    dom.edit_slot_topology_fixture(a, |w| {
        w.get::<&mut TreeRelation>(a)
            .unwrap()
            .set_fixture_prev_sibling(Some(b));
        w.get::<&mut TreeRelation>(b)
            .unwrap()
            .set_fixture_next_sibling(Some(a));
    });
    let before = dom.inclusive_descendants_version(p);
    assert!(!dom.remove_child(p, a));
    assert!(dom.inclusive_descendants_version(p) > before);
    assert_eq!(dom.get_first_child(p), Some(a));
    assert_eq!(dom.get_last_child(p), Some(b));
    assert_eq!(dom.get_next_sibling(b), Some(a));
    assert_eq!(dom.get_prev_sibling(a), Some(b));
}

#[test]
fn fragment_finish_rejects_a_foreign_child_before_reclamation() {
    let mut dom = EcsDom::new();
    let p = elem(&mut dom, "div");
    let x = elem(&mut dom, "i");
    assert!(dom.append_child(p, x));
    let (mut window, document, root) = dom.begin_detached_fragment(p);
    let build = window.dom();
    build.edit_slot_topology_fixture(root, |world| {
        let mut rel = world.get::<&mut TreeRelation>(root).unwrap();
        rel.set_fixture_first_child(Some(x));
        rel.set_fixture_last_child(Some(x));
        rel.set_fixture_count(1);
        rel.child_element_count = 1;
    });
    assert!(build.finish_detached_fragment(root, document).is_none());
    window.close();
    assert_eq!(dom.get_parent(root), Some(document));
    assert_eq!(dom.children(p), [x]);
    assert_eq!(dom.get_parent(x), Some(p));
}

#[test]
fn detached_clones_and_moved_first_slot_acquire_only_destination_members() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    let ar = dom.attach_shadow(a, ShadowRootMode::Open).unwrap();
    let br = dom.attach_shadow(b, ShadowRootMode::Open).unwrap();
    let first = elem(&mut dom, "slot");
    let peer = elem(&mut dom, "slot");
    let x = elem(&mut dom, "i");
    assert!(dom.append_child(ar, first));
    assert!(dom.append_child(ar, peer));
    assert!(dom.append_child(a, x));
    let owner = dom.node_document_for_new_nodes(x);
    let y = dom.clone_node_shallow(x, owner).unwrap();
    let copy = dom.clone_node_shallow(first, owner).unwrap();
    assert_ne!(x, y);
    assert_eq!(dom.historical_assigned_slot(y), None);
    assert_eq!(dom.current_assigned_slot(y, false), None);
    assert_eq!(dom.flat_tree_parent(y), None);
    for flatten in [false, true] {
        assert!(dom.assigned_nodes(copy, flatten).is_empty());
    }
    assert_eq!(dom.assigned_nodes(first, false), [x]);
    assert!(dom.append_child(ar, first));
    assert_eq!(dom.assigned_nodes(peer, false), [x]);
    assert!(dom.assigned_nodes(first, false).is_empty());
    assert!(dom.append_child(br, peer));
    assert!(dom.append_child(b, y));
    for flatten in [false, true] {
        assert_eq!(dom.assigned_nodes(first, flatten), [x]);
        assert_eq!(dom.assigned_nodes(peer, flatten), [y]);
    }
    assert_eq!(dom.current_assigned_slot(x, false), Some(first));
    assert_eq!(dom.current_assigned_slot(y, false), Some(peer));
}

#[test]
fn slot_names_and_ids_distinguish_isolated_units_from_replacement() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let replacement = elem(&mut dom, "slot");
    let isolated = elem(&mut dom, "slot");
    let member = elem(&mut dom, "b");
    let high = elidex_plugin::DomString::from_units(vec![0xd800]);
    for (slot, name) in [(replacement, "\u{fffd}".into()), (isolated, high.clone())] {
        dom.set_attribute(slot, "name", name.clone());
        dom.set_attribute(slot, "id", name);
        assert!(dom.append_child(root, slot));
    }
    assert_eq!(dom.find_by_id(root, "\u{fffd}"), Some(replacement));
    assert_eq!(dom.find_by_id(root, high.clone()), Some(isolated));
    dom.set_attribute(member, "slot", "\u{fffd}");
    assert!(dom.append_child(host, member));
    assert_eq!(dom.current_assigned_slot(member, false), Some(replacement));
    let write = dom.set_attribute(member, "slot", high.clone());
    assert_eq!(write.old_value, Some("\u{fffd}".into()));
    assert_eq!(dom.current_assigned_slot(member, false), Some(isolated));
    assert_eq!(dom.remove_attribute(member, "slot"), Some(high));
    assert_eq!(dom.current_assigned_slot(member, false), None);
}

/// A `slot.assign()` while a recovery is pending takes the world-wide sweep instead of
/// its host's version, so the sweep itself must advance `authored_revision`.
#[test]
fn assignment_during_a_pending_recovery_advances_the_authored_revision() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let other = elem(&mut dom, "article");
    let bad = elem(&mut dom, "b");
    assert!(dom.append_child(other, bad));

    let host = elem(&mut dom, "section");
    assert!(dom.append_child(doc, host));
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
    let candidate = elem(&mut dom, "span");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(host, candidate));

    dom.set_slot_predecessor_fixture(bad, Some(bad));
    let sweeps = dom.projection_recovery_sweeps_fixture();
    assert!(!dom.remove_child(other, bad));
    assert_eq!(dom.projection_recovery_sweeps_fixture(), sweeps + 1);

    let authored = dom.authored_revision();
    dom.slot_assign(slot, vec![candidate]).unwrap();
    // A second sweep shows that the recovery was still pending.
    assert_eq!(dom.projection_recovery_sweeps_fixture(), sweeps + 2);
    assert!(dom.authored_revision() > authored);
}

#[test]
fn slot_free_insert_publishes_pending_manual_member_once() {
    // DOM §4.2.3 insert step 7.6. The move step 24 counterpart is covered by
    // removing_shadow_child_publishes_tree_only_for_inclusive_slot_descendants.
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
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let member = elem(&mut dom, "span");
    dom.slot_assign(slot, vec![member]).unwrap();
    assert!(dom.append_child(host, member));
    assert!(dom.assigned_nodes(slot, false).is_empty());
    let child = elem(&mut dom, "i");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(root, child)),
        (true, vec![slot])
    );
    assert_eq!(dom.assigned_nodes(slot, false), [member]);
    assert_eq!(dom.historical_assigned_slot(member), Some(slot));
}

#[test]
fn named_insert_discovers_nested_slot_and_signals_fallback() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let member = elem(&mut dom, "span");
    assert!(dom.append_child(host, member));
    let wrapper = elem(&mut dom, "section");
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(wrapper, slot));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(root, wrapper)),
        (true, vec![slot])
    );
    assert_eq!(dom.assigned_nodes(slot, false), [member]);
    assert!(dom.remove_child(host, member));
    let text = dom.create_text_ownerless_fixture("fallback");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(slot, text)),
        (true, vec![slot])
    );
}

#[test]
fn flat_parent_prepares_pending_assignment_and_fallback_once() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let member = elem(&mut dom, "span");
    assert!(dom.append_child(host, member));
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let fallback = elem(&mut dom, "i");
    assert!(dom.append_child(slot, fallback));
    let before = dom.slot_reader_work_fixture();
    assert_eq!(dom.prepare_flat_tree_parent(member), Some(slot));
    assert_eq!(dom.prepare_flat_tree_parent(fallback), None);
    assert_eq!(dom.slot_reader_work_fixture(), [before[0] + 1, before[1]]);

    assert!(dom.remove_child(host, member));
    let extra = elem(&mut dom, "b");
    assert!(dom.append_child(root, extra));
    let before = dom.slot_reader_work_fixture();
    assert_eq!(dom.prepare_flat_tree_parent(fallback), Some(slot));
    assert_eq!(dom.prepare_flat_tree_parent(fallback), Some(slot));
    assert_eq!(dom.slot_reader_work_fixture(), [before[0] + 1, before[1]]);
}
