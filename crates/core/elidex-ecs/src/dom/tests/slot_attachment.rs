use super::*;
use crate::dom::slot::{SummarySlots, MANUAL_SOURCE_VISITS};

fn manual_host(dom: &mut EcsDom) -> (Entity, Entity, Entity) {
    let host = elem(dom, "section");
    let root = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                slot_assignment: SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = elem(dom, "slot");
    assert!(dom.append_child(root, slot));
    (host, root, slot)
}

#[test]
fn wrong_root_backlink_cannot_read_or_publish_another_root() {
    let mut dom = EcsDom::new();
    let (h1, r1, s1) = manual_host(&mut dom);
    let (h2, _, s2) = manual_host(&mut dom);
    let x = elem(&mut dom, "p");
    assert!(dom.append_child(h2, x));
    dom.slot_assign(s2, vec![x]).unwrap();
    assert!(dom.remove_child(h2, x));
    assert!(dom.append_child(h2, x));
    assert!(dom.assigned_nodes(s2, false).is_empty());
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
    dom.edit_slot_topology_fixture(r1, |world| {
        world.get::<&mut ShadowRoot>(r1).unwrap().host = h2;
    });
    assert_eq!(
        dom.checked_composed_children(s1),
        (vec![], Err(StructuralStop::InvalidRedirect(r1)))
    );
    dom.prepare_slot_projections();
    let builds = dom.slot_projection_work_fixture()[0];
    let readers = dom.slot_reader_work_fixture();
    for _ in 0..2 {
        assert!(dom.assigned_nodes_exclusive(s1, true).is_empty());
        assert_eq!(
            dom.checked_composed_children(s1).1,
            Err(StructuralStop::InvalidRedirect(r1))
        );
    }
    assert_eq!(dom.slot_reader_work_fixture(), readers);
    assert_eq!(dom.slot_projection_work_fixture()[0], builds);
    let writes = dom.slot_work_fixture()[2];
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(s1, vec![])),
        (Ok(()), vec![])
    );
    assert_eq!(dom.slot_work_fixture()[2], writes);
    assert!(dom.assigned_nodes(s2, false).is_empty());
    dom.edit_slot_topology_fixture(r1, |w| {
        w.get::<&mut ShadowRoot>(r1).unwrap().host = h1;
    });
    assert_eq!(dom.checked_composed_children(s1), (vec![], Ok(())));
}

#[test]
fn wrong_host_redirect_cannot_overwrite_summary_or_clear_foreign_slots() {
    let mut dom = EcsDom::new();
    let (h1, _, _) = manual_host(&mut dom);
    let (h2, r2, s2) = manual_host(&mut dom);
    let secondary = elem(&mut dom, "slot");
    assert!(dom.append_child(r2, secondary));
    let x = elem(&mut dom, "p");
    assert!(dom.append_child(h2, x));
    dom.slot_assign(s2, vec![x]).unwrap();
    let slots = SummarySlots {
        primary: s2,
        secondary,
    };
    dom.edit_slot_topology_fixture(h1, |world| {
        world
            .get::<&mut ShadowHost>(h1)
            .unwrap()
            .set_fixture_shadow_root(r2);
    });
    assert!(!dom.set_summary_slots(h1, slots));
    dom.world.insert_one(h1, slots).unwrap();
    let child = elem(&mut dom, "summary");
    assert!(dom.append_child(h1, child));
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.destroy_entity(h1)),
        (false, vec![])
    );
    assert_eq!(dom.assigned_nodes(s2, false), vec![x]);
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
}

#[test]
fn slot_ancestry_errors_suppress_fallback_independently_of_other_roots() {
    let mut dom = EcsDom::new();
    let slot = elem(&mut dom, "slot");
    let ancestor = elem(&mut dom, "div");
    assert!(dom.append_child(ancestor, slot));
    let fallback = elem(&mut dom, "p");
    assert!(dom.append_child(slot, fallback));
    for other_root in [false, true] {
        if other_root {
            manual_host(&mut dom);
        }
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![fallback], Ok(()))
        );
        assert_eq!(dom.flat_tree_parent(fallback), Some(slot));
        dom.edit_slot_topology_fixture(ancestor, |world| {
            world
                .get::<&mut TreeRelation>(ancestor)
                .unwrap()
                .set_fixture_parent(Some(ancestor));
        });
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::Repeated(ancestor)))
        );
        assert_eq!(dom.flat_tree_parent(fallback), None);
        dom.edit_slot_topology_fixture(ancestor, |world| {
            world
                .get::<&mut TreeRelation>(ancestor)
                .unwrap()
                .set_fixture_parent(None);
        });
    }
}

#[test]
fn manual_transfer_compacts_each_source_once_in_survivor_order() {
    for count in [10_000, 20_000] {
        let mut dom = EcsDom::new();
        let (ha, _, a) = manual_host(&mut dom);
        let (hb, _, b) = manual_host(&mut dom);
        let [first, last] = std::array::from_fn(|_| elem(&mut dom, "b"));
        assert!(dom.insert_children_before(ha, &[last, first], None));
        let transfer: Vec<_> = (0..count).map(|_| elem(&mut dom, "span")).collect();
        let (x, y) = (transfer[0], transfer[count - 1]);
        assert!(dom.insert_children_before(hb, &[y, x], None));
        let former_member = transfer[1];
        assert!(dom.append_child(ha, former_member));
        let source: Vec<_> = [first]
            .into_iter()
            .chain(transfer.iter().copied())
            .chain([last])
            .collect();
        dom.slot_assign(a, source).unwrap();
        MANUAL_SOURCE_VISITS.with(|c| c.set(0));
        let args = transfer.into_iter().chain([x, y]).collect();
        assert_eq!(
            dom.with_slot_changes(|dom| dom.slot_assign(b, args)),
            (Ok(()), vec![b])
        );
        assert_eq!(MANUAL_SOURCE_VISITS.with(std::cell::Cell::get), count + 2);
        assert_eq!(
            dom.checked_composed_children(a),
            (vec![first, last], Ok(()))
        );
        assert_eq!(
            dom.assigned_nodes(a, false),
            vec![first, former_member, last]
        );
        assert_eq!(dom.assigned_nodes(b, false), vec![x, y]);
    }
}

#[test]
fn destroying_unlinked_shadow_endpoint_retires_its_surviving_redirect() {
    for destroy_root in [true, false] {
        let mut dom = EcsDom::new();
        let (host, root, _) = manual_host(&mut dom);
        let light = elem(&mut dom, "p");
        assert!(dom.append_child(host, light));
        assert!(dom.remove_child(host, root));
        if destroy_root {
            assert!(dom.destroy_entity(root));
            assert_eq!(dom.checked_composed_children(host), (vec![light], Ok(())));
            assert!(dom.attach_shadow(host, ShadowRootMode::Open).is_ok());
        } else {
            assert!(dom.destroy_entity(host));
            assert!(!dom.is_shadow_root(root));
        }
    }
}

#[test]
fn traversal_reads_each_slot_ancestor_once_on_complete_and_failed_paths() {
    use crate::dom::slot::ANCESTRY_READS;
    for size in [128, 256, 512] {
        let mut dom = EcsDom::new();
        let slots: Vec<_> = (0..size).map(|_| elem(&mut dom, "slot")).collect();
        let fallback = elem(&mut dom, "b");
        assert!(dom.append_child(slots[size - 1], fallback));
        for pair in slots.windows(2).rev() {
            assert!(dom.append_child(pair[0], pair[1]));
        }
        for unrelated in [false, true] {
            if unrelated {
                manual_host(&mut dom);
            }
            for cyclic in [false, true] {
                dom.edit_slot_topology_fixture(slots[0], |world| {
                    world
                        .get::<&mut TreeRelation>(slots[0])
                        .unwrap()
                        .set_fixture_parent(cyclic.then_some(slots[1]));
                });
                dom.prepare_slot_projections();
                ANCESTRY_READS.with(|reads| reads.set(0));
                for (index, &slot) in slots.iter().enumerate() {
                    let (children, completion) = dom.checked_composed_children(slot);
                    if cyclic {
                        assert!(children.is_empty());
                        assert_eq!(
                            completion,
                            Err(StructuralStop::Repeated(if index == 0 {
                                slots[0]
                            } else {
                                slots[1]
                            }))
                        );
                    } else {
                        assert_eq!(
                            children,
                            vec![slots.get(index + 1).copied().unwrap_or(fallback)]
                        );
                    }
                }
                assert_eq!(ANCESTRY_READS.with(std::cell::Cell::get), 0);
            }
        }
    }
}

#[test]
fn summary_slots_require_downward_membership_before_mutating_intent() {
    let mut dom = EcsDom::new();
    let (h1, r1, primary) = manual_host(&mut dom);
    let secondary = elem(&mut dom, "slot");
    assert!(dom.append_child(r1, secondary));
    let slots = SummarySlots { primary, secondary };
    assert!(dom.set_summary_slots(h1, slots));
    let (h2, r2, _) = manual_host(&mut dom);
    assert!(dom.append_child(r2, primary));
    let x = elem(&mut dom, "p");
    assert!(dom.append_child(h2, x));
    dom.slot_assign(primary, vec![x]).unwrap();
    dom.edit_slot_topology_fixture(primary, |world| {
        world
            .get::<&mut TreeRelation>(primary)
            .unwrap()
            .set_fixture_parent(Some(r1));
    });
    assert!(!dom.set_summary_slots(h1, slots));
    let summary = elem(&mut dom, "summary");
    assert!(dom.append_child(h1, summary));
    dom.edit_slot_topology_fixture(primary, |world| {
        world
            .get::<&mut TreeRelation>(primary)
            .unwrap()
            .set_fixture_parent(Some(r2));
    });
    assert_eq!(dom.current_assigned_slot(x, false), Some(primary));
    assert_eq!(dom.assigned_nodes(primary, false), vec![x]);
}

#[test]
fn named_move_and_fallback_move_signal_at_each_phase() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let a = elem(&mut dom, "slot");
    let b = elem(&mut dom, "slot");
    dom.set_attribute(b, "name", "unused");
    assert!(dom.insert_children_before(root, &[a, b], None));
    let x = elem(&mut dom, "p");
    let sibling = elem(&mut dom, "b");
    dom.set_attribute(sibling, "slot", "other");
    assert!(dom.insert_children_before(host, &[x, sibling], None));
    let mut phases = Vec::new();
    assert_eq!(
        dom.with_slot_changes(|dom| dom.move_for_slot_steps(x, host, None, |dom| {
            phases.push((
                dom.assigned_nodes(a, false),
                dom.slot_change_trace.clone().unwrap(),
            ));
        })),
        (true, vec![a, a])
    );
    assert_eq!(phases, vec![(vec![], vec![a]), (vec![x], vec![a, a])]);
    assert!(dom.remove_child(host, x));
    let text = dom.create_text_ownerless_fixture("fallback");
    assert!(dom.append_child(a, text));
    let mut fallback = Vec::new();
    assert_eq!(
        dom.with_slot_changes(|dom| dom.move_for_slot_steps(text, b, None, |dom| {
            fallback.push((dom.get_parent(text), dom.slot_change_trace.clone().unwrap()));
            assert!([a, b]
                .iter()
                .all(|&s| dom.assigned_nodes(s, false).is_empty()));
        })),
        (true, vec![a, b])
    );
    assert_eq!(fallback, vec![(None, vec![a]), (Some(b), vec![a, b])]);
}

#[test]
fn adopted_cdata_is_a_direct_member_in_both_assignment_modes() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let source = dom.create_document_node();
    let cdata = dom.create_text_with_owner("value", dom.node_document_for_new_nodes(source));
    dom.world.insert_one(cdata, NodeKind::CdataSection).unwrap();
    for mode in [SlotAssignmentMode::Named, SlotAssignmentMode::Manual] {
        let host = elem(&mut dom, "div");
        assert!(dom.append_child(doc, host));
        let root = dom
            .attach_shadow_with_init(
                host,
                ShadowInit {
                    slot_assignment: mode,
                    ..Default::default()
                },
            )
            .unwrap();
        let slot = elem(&mut dom, "slot");
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(host, cdata));
        if mode == SlotAssignmentMode::Manual {
            dom.slot_assign(slot, vec![cdata]).unwrap();
        }
        assert_eq!(dom.node_document(cdata), Some(doc));
        assert_eq!(dom.assigned_nodes(slot, false), vec![cdata]);
        assert_eq!(dom.current_assigned_slot(cdata, false), Some(slot));
    }
}

#[test]
fn manual_transfer_invalidates_both_hosts_without_a_physical_move() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let (old_host, _, old_slot) = manual_host(&mut dom);
    let (new_host, _, new_slot) = manual_host(&mut dom);
    assert!(dom.append_child(document, old_host));
    assert!(dom.append_child(document, new_host));
    let child = elem(&mut dom, "span");
    assert!(dom.append_child(old_host, child));
    dom.slot_assign(old_slot, vec![child]).unwrap();
    assert_eq!(dom.current_assigned_slot(child, false), Some(old_slot));

    let owners = [old_host, new_host, document];
    let before = owners.map(|owner| dom.inclusive_descendants_version(owner));
    dom.slot_assign(new_slot, vec![child]).unwrap();
    assert_eq!(dom.get_parent(child), Some(old_host));
    assert_eq!(dom.current_assigned_slot(child, false), None);
    assert!(dom.assigned_nodes(old_slot, true).is_empty());
    assert!(dom.assigned_nodes(new_slot, true).is_empty());
    for (owner, version) in owners.into_iter().zip(before) {
        assert_ne!(
            dom.inclusive_descendants_version(owner),
            version,
            "{owner:?}"
        );
    }

    let stable = owners.map(|owner| dom.inclusive_descendants_version(owner));
    dom.slot_assign(new_slot, vec![child, child]).unwrap();
    assert_eq!(
        owners.map(|owner| dom.inclusive_descendants_version(owner)),
        stable
    );
}

#[test]
fn assignment_is_current_at_each_observable_link_phase() {
    use crate::dom::{MutationDispatcher, MutationEvent};
    use std::sync::{Arc, Mutex};

    type ObservedPhase = (u64, Vec<Entity>);

    struct PhaseObserver {
        host: Entity,
        slot: Entity,
        observed: Arc<Mutex<Vec<ObservedPhase>>>,
    }

    impl MutationDispatcher for PhaseObserver {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            let (node, inserted) = match *event {
                MutationEvent::Insert { parent, node, .. } if parent == self.host => (node, true),
                MutationEvent::Remove { parent, node, .. } if parent == self.host => (node, false),
                _ => return,
            };
            let live = dom.assigned_nodes(self.slot, true);
            assert_eq!(live, dom.assigned_nodes(self.slot, false));
            assert_eq!(live.contains(&node), inserted);
            assert_eq!(
                dom.current_assigned_slot(node, false),
                inserted.then_some(self.slot)
            );
            self.observed
                .lock()
                .unwrap()
                .push((dom.inclusive_descendants_version(self.host), live));
        }
    }

    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let a = elem(&mut dom, "i");
    let b = elem(&mut dom, "b");
    let c = elem(&mut dom, "em");
    assert!(dom.insert_children_before(host, &[a, b], None));
    let observed = Arc::new(Mutex::new(Vec::new()));
    let before = dom.inclusive_descendants_version(host);
    dom.set_mutation_dispatcher(Box::new(PhaseObserver {
        host,
        slot,
        observed: observed.clone(),
    }));
    assert!(dom.append_child(host, a));
    assert!(dom.replace_child(host, c, b));
    assert!(dom.destroy_entity(a));

    let phases = observed.lock().unwrap();
    let expected = [vec![b], vec![b, a], vec![a], vec![c, a], vec![c]];
    assert_eq!(phases.len(), expected.len());
    let mut last = before;
    for ((version, live), expected) in phases.iter().zip(expected) {
        assert!(*version > last);
        assert_eq!(*live, expected);
        last = *version;
    }
}

#[test]
fn dirty_shared_slot_read_does_not_install_or_replace_stored_assignment() {
    let mut dom = EcsDom::new();
    let (host, _, slot) = manual_host(&mut dom);
    let x = elem(&mut dom, "span");
    assert!(dom.append_child(host, x));
    dom.slot_assign(slot, vec![x]).unwrap();
    assert_eq!(dom.assigned_nodes_exclusive(slot, true), [x]);
    let [installs, shared] = dom.slot_reader_work_fixture();

    assert!(dom.set_attribute(x, "class", "hot").did_set);
    assert_eq!(dom.assigned_nodes(slot, true), [x]);
    assert_eq!(dom.slot_reader_work_fixture(), [installs, shared]);

    assert!(dom.remove_child(host, x));
    assert!(dom.append_child(host, x));
    let [installs, shared] = dom.slot_reader_work_fixture();
    assert!(dom.assigned_nodes(slot, false).is_empty());
    assert_eq!(dom.current_assigned_slot(x, false), Some(slot));
    assert_eq!(dom.assigned_nodes(slot, true), [x]);
    assert_eq!(dom.slot_reader_work_fixture(), [installs, shared + 2]);
    assert_eq!(dom.assigned_nodes_exclusive(slot, true), [x]);
    assert_eq!(dom.assigned_nodes(slot, true), [x]);
    assert_eq!(dom.slot_reader_work_fixture(), [installs + 1, shared + 2]);
    assert!(dom.assigned_nodes(slot, false).is_empty());
}

#[test]
fn hidden_slot_tracks_its_wrapper_across_an_attachment() {
    let mut dom = EcsDom::new();
    let (_, root, _) = manual_host(&mut dom);
    let wrapper = elem(&mut dom, "div");
    let hidden = elem(&mut dom, "slot");
    let fallback = elem(&mut dom, "i");
    assert!(dom.append_child(wrapper, hidden));
    assert!(dom.append_child(hidden, fallback));
    dom.edit_slot_topology_fixture(wrapper, |world| {
        let mut relation = world.get::<&mut TreeRelation>(wrapper).unwrap();
        relation.set_fixture_first_child(None);
        relation.set_fixture_last_child(None);
        relation.set_fixture_count(0);
        relation.child_element_count = 0;
    });
    dom.prepare_slot_projections();
    assert_eq!(
        dom.checked_composed_children(hidden),
        (vec![fallback], Ok(()))
    );
    assert!(dom.append_child(root, wrapper));
    dom.prepare_slot_projections();
    assert_eq!(
        dom.checked_composed_children(hidden),
        (vec![], Err(StructuralStop::InconsistentLink(hidden)))
    );
    assert!(dom.remove_child(root, wrapper));
    dom.prepare_slot_projections();
    assert_eq!(
        dom.checked_composed_children(hidden),
        (vec![fallback], Ok(()))
    );
}

#[test]
fn broken_foreign_parent_invalidates_every_subscribing_attachment() {
    let mut dom = EcsDom::new();
    let foreign = elem(&mut dom, "div");
    let first = elem(&mut dom, "i");
    assert!(dom.append_child(foreign, first));
    let owners: Vec<_> = (0..2)
        .map(|_| {
            let (host, _, slot) = manual_host(&mut dom);
            let candidate = elem(&mut dom, "span");
            let local = elem(&mut dom, "b");
            let fallback = elem(&mut dom, "em");
            assert!(dom.append_child(foreign, candidate));
            assert!(dom.append_child(host, local));
            assert!(dom.append_child(slot, fallback));
            dom.slot_assign(slot, vec![candidate, local]).unwrap();
            (host, slot, candidate, local)
        })
        .collect();
    dom.prepare_slot_projections();
    let broken = owners[0].2;
    for damaged in [true, false] {
        dom.edit_slot_topology_fixture(broken, |world| {
            world
                .get::<&mut TreeRelation>(broken)
                .unwrap()
                .set_fixture_prev_sibling((!damaged).then_some(first));
        });
        let writes = dom.slot_work_fixture()[2];
        for prepared in [false, true] {
            if prepared {
                dom.prepare_slot_projections();
            }
            let reader_work = dom.slot_reader_work_fixture();
            for &(_, slot, _, local) in &owners {
                let expected = if damaged {
                    (vec![], Err(StructuralStop::InconsistentLink(broken)))
                } else {
                    (vec![local], Ok(()))
                };
                assert_eq!(dom.checked_composed_children(slot), expected);
                assert_eq!(dom.flat_tree_parent(local), (!damaged).then_some(slot));
                assert_eq!(
                    dom.current_assigned_slot(local, false),
                    (!damaged).then_some(slot)
                );
            }
            if prepared {
                assert_eq!(dom.slot_reader_work_fixture(), reader_work);
            }
            assert_eq!(dom.slot_work_fixture()[2], writes);
        }
    }
    for &(host, slot, candidate, local) in &owners {
        assert!(dom.append_child(host, candidate));
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![candidate, local], Ok(()))
        );
        dom.destroy_entity(candidate);
        assert_eq!(dom.checked_composed_children(slot), (vec![local], Ok(())));
    }
}

#[test]
fn shared_flatten_reuses_dirty_attachment_across_forwarding_siblings() {
    for width in [16, 32] {
        let mut dom = EcsDom::new();
        let (a, a_root, other_slot) = manual_host(&mut dom);
        let b = elem(&mut dom, "section");
        assert!(dom.append_child(a_root, b));
        let b_root = dom.attach_shadow(b, ShadowRootMode::Open).unwrap();
        let outer = elem(&mut dom, "slot");
        assert!(dom.append_child(b_root, outer));
        let mut leaves = Vec::new();
        for _ in 0..width {
            let inner = elem(&mut dom, "slot");
            let leaf = elem(&mut dom, "i");
            assert!(dom.append_child(b, inner));
            assert!(dom.append_child(inner, leaf));
            leaves.push(leaf);
        }
        let x = elem(&mut dom, "span");
        assert!(dom.append_child(a, x));
        dom.slot_assign(other_slot, vec![x]).unwrap();
        dom.prepare_slot_projections();
        assert!(dom.remove_child(a, x));
        assert!(dom.append_child(a, x));

        assert!(dom.assigned_nodes(other_slot, false).is_empty());
        assert_eq!(dom.current_assigned_slot(x, false), Some(other_slot));
        assert_eq!(EcsDom::last_projection_build_root(), Some(a_root));
        let [installs, shared] = dom.slot_reader_work_fixture();
        let [builds, copies, members] = dom.slot_projection_work_fixture();
        let start = dom.slot_work_fixture();
        assert_eq!(dom.assigned_nodes(outer, true), leaves);
        assert_eq!(dom.slot_reader_work_fixture(), [installs, shared + 1]);
        assert_eq!(EcsDom::last_projection_build_root(), Some(a_root));
        assert_eq!(
            dom.slot_projection_work_fixture(),
            [builds + 1, copies + width + 1, members + width]
        );
        let cold_edges = dom.slot_work_fixture()[0] - start[0];
        assert_eq!(dom.assigned_nodes_exclusive(outer, true), leaves);
        assert_eq!(dom.slot_reader_work_fixture(), [installs + 1, shared + 1]);
        assert_eq!(EcsDom::last_projection_build_root(), Some(a_root));
        let warm = dom.slot_work_fixture();
        assert_eq!(dom.assigned_nodes_exclusive(outer, true), leaves);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds + 2);
        let end = dom.slot_work_fixture();
        let warm_edges = end[0] - warm[0];
        assert_eq!(warm_edges, width, "one fallback child per sibling");
        let root_scan = cold_edges - warm_edges;
        assert!((width..=6 * width + 12).contains(&root_scan), "{root_scan}");
        assert_eq!(start[2], end[2], "no stored-list writes");
    }
}

#[test]
fn forwarded_origins_follow_moves_renames_and_generation_reuse() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let nested = elem(&mut dom, "div");
    assert!(dom.append_child(root, nested));
    let near = elem(&mut dom, "slot");
    assert!(dom.append_child(nested, near));
    let nested_root = dom.attach_shadow(nested, ShadowRootMode::Open).unwrap();
    let far = elem(&mut dom, "slot");
    assert!(dom.append_child(nested_root, far));
    let t = dom.create_text_ownerless_fixture("first");
    let f = elem(&mut dom, "li");
    assert!(dom.insert_children_before(near, &[t, f], None));
    let x = elem(&mut dom, "li");
    let check = |dom: &EcsDom, expected: &[Entity], fallback| {
        let mut actual = vec![];
        dom.visit_flattened_slot(far, |leaf, path| {
            assert_eq!(
                path,
                [
                    crate::SlotOrigin {
                        slot: far,
                        root: nested_root,
                        fallback: false
                    },
                    crate::SlotOrigin {
                        slot: near,
                        root,
                        fallback
                    },
                ]
            );
            assert_eq!(dom.flat_tree_parent(leaf), Some(near));
            actual.push(leaf);
        })
        .unwrap();
        assert_eq!(actual, expected);
    };
    check(&dom, &[t, f], true);
    assert!(dom.append_child(host, x));
    check(&dom, &[x], false);
    assert_eq!(dom.flat_tree_parent(t), None);
    assert_eq!(dom.current_assigned_slot(x, true), None);
    assert!(dom.set_attribute(near, "name", "a").did_set);
    check(&dom, &[t, f], true);
    assert!(dom.set_attribute(x, "slot", "a").did_set);
    check(&dom, &[x], false);
    let copy = dom
        .clone_node_shallow(x, dom.node_document_for_new_nodes(x))
        .unwrap();
    assert!(dom.insert_before(host, copy, x));
    check(&dom, &[copy, x], false);
    assert!(dom.destroy_entity(x));
    let replacement = elem(&mut dom, "li");
    assert_ne!(replacement, x);
    assert!(dom.set_attribute(replacement, "slot", "a").did_set);
    assert!(dom.append_child(host, replacement));
    check(&dom, &[copy, replacement], false);
    assert!(dom.append_child(near, copy));
    assert!(dom.remove_child(host, replacement));
    check(&dom, &[t, f, copy], true);
    assert!(dom.remove_child(nested, near));
    assert!(dom.assigned_nodes(far, true).is_empty());
    assert!(dom.append_child(nested, near));
    check(&dom, &[t, f, copy], true);
}

#[test]
fn flattened_queries_preserve_direct_and_fallback_prefixes_before_the_stop() {
    for fallback in [false, true] {
        for broken in 0..3 {
            let mut dom = EcsDom::new();
            let host = elem(&mut dom, "section");
            let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let slot = elem(&mut dom, "slot");
            assert!(dom.append_child(root, slot));
            let spare = elem(&mut dom, "em");
            if !fallback {
                assert!(dom.append_child(slot, spare));
            }
            let parent = if fallback { slot } else { host };
            let nodes = [0, 1, 2].map(|_| {
                let x = elem(&mut dom, "i");
                assert!(dom.append_child(parent, x));
                x
            });
            dom.set_slot_predecessor_fixture(nodes[broken], Some(nodes[broken]));
            let mut prefix = vec![];
            let stop = dom.visit_flattened_slot(slot, |node, origins| {
                assert_eq!(origins.len(), 1);
                assert_eq!(origins[0].fallback, fallback);
                prefix.push(node);
            });
            assert_eq!(prefix, nodes[..broken]);
            assert_eq!(stop, Err(StructuralStop::InconsistentLink(nodes[broken])));
            assert_eq!(dom.assigned_nodes_exclusive(slot, true), prefix);
        }
    }
}

#[test]
fn cold_fallback_id_reads_share_ancestry_and_borrow_the_active_path() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            for (depth, width) in [(16, 1), (32, 1), (32, 32), (64, 32)] {
                let mut dom = EcsDom::new();
                let host = elem(&mut dom, "section");
                let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
                let top = elem(&mut dom, "slot");
                let mut inner = top;
                for _ in 1..depth {
                    let child = elem(&mut dom, "slot");
                    assert!(dom.append_child(inner, child));
                    inner = child;
                }
                let leaves: Vec<_> = (0..width)
                    .map(|_| {
                        let leaf = elem(&mut dom, "li");
                        assert!(dom.append_child(inner, leaf));
                        leaf
                    })
                    .collect();
                assert!(dom.append_child(root, top));
                let reads = || crate::dom::slot::ANCESTRY_READS.with(std::cell::Cell::get);
                let before = reads();
                let installs = dom.slot_reader_work_fixture()[0];
                assert_eq!(dom.assigned_nodes(top, true), leaves);
                let cost = reads() - before;
                assert!(
                    cost <= 2 * depth + 2,
                    "{depth} slots took {cost} ancestry reads"
                );
                assert_eq!(dom.slot_reader_work_fixture()[0], installs);
                assert_eq!(dom.assigned_nodes_exclusive(top, true), leaves);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn manual_foreign_candidates_share_the_complete_or_stopped_physical_prefix() {
    let mut dom = EcsDom::new();
    let (host, root, slot) = manual_host(&mut dom);
    let foreign = elem(&mut dom, "p");
    let [first, second, local] = std::array::from_fn(|_| elem(&mut dom, "i"));
    assert!(dom.append_child(foreign, first));
    assert!(dom.append_child(foreign, second));
    assert!(dom.append_child(host, local));
    dom.slot_assign(slot, vec![first, local, second]).unwrap();
    for broken in [false, true] {
        if broken {
            dom.set_slot_predecessor_fixture(second, None);
        }
        let (members, stop) = dom.checked_physical_children(foreign);
        assert!(members.contains(&first));
        assert_eq!(members.contains(&second), !broken);
        for warm in [false, true] {
            dom.retire_root_projection_fixture(root);
            if warm {
                assert_eq!(dom.prepare_flat_tree_parent(first), Some(foreign));
            }
            let before = dom.checked_membership_work_fixture(foreign)[0];
            assert_eq!(dom.checked_composed_children(slot), (vec![local], stop));
            assert_eq!(
                dom.checked_membership_work_fixture(foreign)[0] - before,
                usize::from(!warm)
            );
        }
    }
}

#[test]
fn prepared_inverse_yields_to_assignment_fallback_and_shadow_redirection() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "section");
    let light = elem(&mut dom, "b");
    assert!(dom.append_child(host, light));
    assert_eq!(dom.prepare_flat_tree_parent(light), Some(host));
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
    let fallback = elem(&mut dom, "i");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(slot, fallback));
    let check = |dom: &mut EcsDom, assigned: bool| {
        for _ in 0..2 {
            assert_eq!(
                dom.prepare_flat_tree_parent(light),
                assigned.then_some(slot)
            );
            assert_eq!(
                dom.prepare_flat_tree_parent(fallback),
                (!assigned).then_some(slot)
            );
            assert_eq!(dom.prepare_flat_tree_parent(slot), Some(host));
            assert_eq!(dom.prepare_flat_tree_parent(root), None);
        }
    };
    check(&mut dom, false);
    dom.slot_assign(slot, vec![light]).unwrap();
    check(&mut dom, true);
    dom.slot_assign(slot, vec![]).unwrap();
    check(&mut dom, false);
    dom.mark_pseudo_element(light, host, crate::PseudoElementMarker::Before);
    assert_eq!(dom.prepare_flat_tree_parent(light), None);
    dom.set_shadow_redirect_fixture(host, host);
    assert_eq!(dom.prepare_flat_tree_parent(slot), None);
    dom.set_shadow_redirect_fixture(host, root);
    assert_eq!(dom.prepare_flat_tree_parent(slot), Some(host));
    assert!(dom.destroy_entity(root));
    assert_eq!(dom.prepare_flat_tree_parent(slot), None);
    assert_eq!(dom.prepare_flat_tree_parent(light), Some(host));
}

#[test]
fn signal_slots_share_first_signal_order_across_documents_in_one_world() {
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    let second = dom.create_document_node();
    let (a, _, sa) = manual_host(&mut dom);
    let (b, _, sb) = manual_host(&mut dom);
    assert!(dom.append_child(first, a));
    assert!(dom.append_child(second, b));
    let x = elem(&mut dom, "i");
    let y = elem(&mut dom, "b");
    assert!(dom.append_child(a, x));
    assert!(dom.append_child(b, y));
    assert!(!dom.has_signal_slots());
    for _ in 0..128 {
        dom.slot_assign(sb, vec![y]).unwrap();
        dom.slot_assign(sa, vec![x]).unwrap();
        dom.slot_assign(sa, vec![]).unwrap();
        dom.slot_assign(sb, vec![]).unwrap();
    }
    assert_eq!(dom.take_signal_slots(), vec![sb, sa]);
    assert!(!dom.has_signal_slots());
    dom.slot_assign(sa, vec![x]).unwrap();
    dom.slot_assign(sb, vec![y]).unwrap();
    assert_eq!(dom.take_signal_slots(), vec![sa, sb]);
}
