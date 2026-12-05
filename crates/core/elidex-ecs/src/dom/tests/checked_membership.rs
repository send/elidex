use super::*;
use crate::dom::tree::STRUCTURAL_EDGE_STEPS;

fn append(dom: &mut EcsDom, parent: Entity) -> Entity {
    let child = elem(dom, "span");
    assert!(dom.append_child(parent, child));
    child
}

fn prefix_oracle(dom: &mut EcsDom, parent: Entity, candidates: &[Entity]) {
    let (children, stop) = dom.checked_physical_children(parent);
    dom.prepare_checked_prefix(parent);
    let prefix = dom.checked_prefix(parent).unwrap();
    for &child in candidates {
        assert_eq!(prefix.membership(child), (children.contains(&child), stop));
    }
}

#[test]
fn inverse_builds_one_checked_prefix_per_ordinary_parent() {
    for width in [32, 64] {
        for depth in [4, 8] {
            for broken in [false, true] {
                let mut dom = EcsDom::new();
                let mut parents = vec![elem(&mut dom, "main")];
                for _ in 0..depth {
                    let next = append(&mut dom, *parents.last().unwrap());
                    parents.push(next);
                }
                let parent = *parents.last().unwrap();
                let children: Vec<_> = (0..width).map(|_| append(&mut dom, parent)).collect();
                if broken {
                    dom.set_slot_predecessor_fixture(children[width - 1], None);
                }
                let admitted = dom.checked_physical_children(parent).0;
                let list_width: usize = parents.iter().map(|&p| dom.children_iter(p).count()).sum();
                assert_eq!(list_width, width + depth);
                for round in 0..3 {
                    if round == 1 {
                        assert!(dom.set_attribute(parent, "style", "color:red").did_set);
                    }
                    let counts = dom.checked_membership_work_fixture(parent);
                    let builds: Vec<_> = parents
                        .iter()
                        .map(|&p| dom.checked_membership_work_fixture(p)[0])
                        .collect();
                    STRUCTURAL_EDGE_STEPS.with(|steps| steps.set(0));
                    for index in 0..width {
                        let child = children[if round == 1 { width - 1 - index } else { index }];
                        let mut current = dom.prepare_flat_tree_parent(child);
                        assert_eq!(current, admitted.contains(&child).then_some(parent));
                        for &ancestor in parents[..depth].iter().rev() {
                            let Some(node) = current else { break };
                            current = dom.prepare_flat_tree_parent(node);
                            assert_eq!(current, Some(ancestor));
                        }
                    }
                    let physical = STRUCTURAL_EDGE_STEPS.with(std::cell::Cell::get);
                    let [_, copies, probes] = dom.checked_membership_work_fixture(parent);
                    assert_eq!(physical, if round == 0 { list_width } else { 0 });
                    let touches = physical + copies - counts[1];
                    let limit = if round == 0 { 3 * list_width } else { 0 };
                    assert!(touches <= limit, "width {width}, depth {depth}, round {round}: {touches} ID touches exceed {limit}");
                    assert_eq!(probes - counts[2], width + depth * admitted.len());
                    for (&p, baseline) in parents.iter().zip(builds) {
                        assert_eq!(
                            dom.checked_membership_work_fixture(p)[0] - baseline,
                            usize::from(round == 0)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn relation_appearance_removal_and_clone_change_a_foreign_stop() {
    for clone in [false, true] {
        let setup = || {
            let mut dom = EcsDom::new();
            let p = elem(&mut dom, "div");
            let a = append(&mut dom, p);
            (dom, p, a)
        };
        let (mut dom, p, a) = setup();
        let (mut twin, _, _) = setup();
        let x = elem(&mut twin, "span");
        dom.edit_slot_topology_fixture(a, |w| {
            w.get::<&mut TreeRelation>(a).unwrap().next_sibling = Some(x);
            w.get::<&mut TreeRelation>(p).unwrap().last_child = Some(x);
        });
        let check = |dom: &mut EcsDom, stop| {
            assert_eq!(dom.checked_physical_children(p), (vec![a], Err(stop)));
            prefix_oracle(dom, p, &[a, x]);
        };
        check(&mut dom, StructuralStop::MissingRelation(x));
        let actual = if clone {
            dom.clone_node_shallow(a, NewNodeOwner::ownerless_fixture())
                .unwrap()
        } else {
            elem(&mut dom, "span")
        };
        assert_eq!(actual, x);
        check(&mut dom, StructuralStop::InconsistentLink(x));
        dom.edit_slot_topology_fixture(x, |w| {
            w.remove_one::<TreeRelation>(x).unwrap();
        });
        check(&mut dom, StructuralStop::MissingRelation(x));
        dom.edit_slot_topology_fixture(x, |w| {
            w.insert_one(x, TreeRelation::default()).unwrap();
        });
        check(&mut dom, StructuralStop::InconsistentLink(x));
        dom.edit_slot_topology_fixture(x, |w| {
            let mut rel = w.get::<&mut TreeRelation>(x).unwrap();
            rel.parent = Some(p);
            rel.prev_sibling = Some(a);
        });
        assert_eq!(dom.prepare_flat_tree_parent(x), Some(p));
        assert_eq!(dom.checked_physical_children(p), (vec![a, x], Ok(())));
    }
}

struct PhaseOracle {
    parents: Vec<Entity>,
    candidates: Vec<Entity>,
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
impl MutationDispatcher for PhaseOracle {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        if matches!(
            event,
            MutationEvent::Insert { .. } | MutationEvent::Remove { .. }
        ) {
            for &p in &self.parents {
                if dom.contains(p) {
                    prefix_oracle(dom, p, &self.candidates);
                }
            }
            self.calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

#[test]
fn mutation_phases_and_teardown_recheck_full_entity_ids() {
    let mut dom = EcsDom::new();
    let destination = elem(&mut dom, "div");
    let source = elem(&mut dom, "div");
    let fragment = dom.create_document_fragment_ownerless_fixture();
    let outgoing = append(&mut dom, destination);
    let moved = append(&mut dom, destination);
    let replacement = append(&mut dom, source);
    let fragment_child = append(&mut dom, fragment);
    let orphan = append(&mut dom, outgoing);
    let candidates = [outgoing, moved, replacement, fragment_child, orphan];
    let parents = [destination, source, fragment, outgoing];
    let check = |dom: &mut EcsDom| {
        for parent in parents {
            if dom.contains(parent) {
                prefix_oracle(dom, parent, &candidates);
            }
        }
    };
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    dom.set_mutation_dispatcher(Box::new(PhaseOracle {
        parents: parents.to_vec(),
        candidates: candidates.to_vec(),
        calls: calls.clone(),
    }));
    check(&mut dom);
    assert!(dom.insert_before(destination, moved, outgoing));
    check(&mut dom);
    assert!(dom.remove_child(destination, moved));
    check(&mut dom);
    assert!(dom.append_child(source, moved));
    check(&mut dom);
    assert!(dom.replace_child(destination, replacement, outgoing));
    check(&mut dom);
    assert!(!dom.append_child(orphan, outgoing));
    check(&mut dom);
    assert_eq!(
        dom.insert_fragment_children(destination, fragment, None),
        Some(vec![fragment_child])
    );
    check(&mut dom);
    assert!(dom.destroy_entity(outgoing));
    check(&mut dom);
    assert_eq!(dom.prepare_flat_tree_parent(orphan), None);
    let reused = elem(&mut dom, "i");
    assert_eq!(reused.id(), outgoing.id());
    assert_ne!(reused, outgoing);
    assert!(dom.append_child(destination, reused));
    prefix_oracle(&mut dom, destination, &[outgoing, reused]);
    assert!(dom.despawn_subtree(destination));
    check(&mut dom);
    assert!(calls.load(std::sync::atomic::Ordering::Relaxed) > 0);
}

#[test]
fn wrap_discards_evidence_before_reusing_a_stamp() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = append(&mut dom, parent);
    dom.link_revision = 0;
    assert_eq!(dom.prepare_flat_tree_parent(child), Some(parent));
    dom.link_revision = u64::MAX;
    dom.set_slot_predecessor_fixture(child, Some(child));
    assert_eq!(dom.link_revision, 0);
    assert!(dom.checked_prefix(parent).is_none());
    assert_eq!(dom.prepare_flat_tree_parent(child), None);
}

#[test]
fn failed_shadow_attachment_retires_rollback_generation() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let child = append(&mut dom, host);
    dom.edit_slot_topology_fixture(child, |w| {
        w.get::<&mut TreeRelation>(child).unwrap().next_sibling = Some(host);
    });
    prefix_oracle(&mut dom, host, &[child]);
    let revision = dom.link_revision;
    assert_eq!(
        dom.attach_shadow(host, ShadowRootMode::Open),
        Err(ShadowAttachError::InvalidEntity)
    );
    // The temporary root acquired a relation and was then destroyed without a link.
    assert_eq!(dom.link_revision, revision + 2);
    assert!(dom.checked_prefix(host).is_none());
    prefix_oracle(&mut dom, host, &[child]);
}

#[test]
fn locally_reciprocal_suffix_cannot_bypass_an_earlier_stop() {
    for fault in 0..5 {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let [a, b, c, d] = std::array::from_fn(|_| append(&mut dom, parent));
        let candidates = [a, b, c, d];
        prefix_oracle(&mut dom, parent, &candidates);
        dom.edit_slot_topology_fixture(b, |w| match fault {
            0 => w.get::<&mut TreeRelation>(b).unwrap().parent = Some(d),
            1 => w.get::<&mut TreeRelation>(b).unwrap().prev_sibling = Some(d),
            2 => w.get::<&mut TreeRelation>(b).unwrap().next_sibling = Some(a),
            3 => w.get::<&mut TreeRelation>(parent).unwrap().last_child = Some(a),
            _ => {
                w.remove_one::<TreeRelation>(b).unwrap();
            }
        });
        prefix_oracle(&mut dom, parent, &candidates);
        for node in candidates {
            assert_eq!(
                dom.prepare_flat_tree_parent(node),
                dom.checked_physical_children(parent)
                    .0
                    .contains(&node)
                    .then_some(parent)
            );
        }
    }
}

#[test]
fn suppression_during_subtree_removal_retires_pre_unlink_membership() {
    let mut dom = EcsDom::new();
    let grandparent = elem(&mut dom, "div");
    let parent = append(&mut dom, grandparent);
    let child = append(&mut dom, parent);
    prefix_oracle(&mut dom, parent, &[child]);
    prefix_oracle(&mut dom, grandparent, &[parent]);
    let observed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = observed.clone();
    dom.observe_next_unlink_fixture(move |dom, removed| {
        assert!(dom.version_propagation_suppressed);
        assert_eq!(removed, child);
        assert!(dom.checked_prefix(parent).is_none());
        assert_eq!(dom.flat_tree_parent(child), None);
        assert!(dom.checked_physical_children(parent).0.is_empty());
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    assert!(dom.despawn_subtree(parent));
    assert!(observed.load(std::sync::atomic::Ordering::Relaxed));
    prefix_oracle(&mut dom, grandparent, &[parent, child]);
}

#[test]
fn foreign_link_edits_invalidate_positive_and_negative_answers_lazily() {
    let mut dom = EcsDom::new();
    let owner = elem(&mut dom, "div");
    let foreign_parent = elem(&mut dom, "div");
    let first = append(&mut dom, owner);
    let foreign = append(&mut dom, foreign_parent);
    dom.edit_slot_topology_fixture(owner, |world| {
        world.get::<&mut TreeRelation>(owner).unwrap().last_child = Some(foreign);
        world.get::<&mut TreeRelation>(first).unwrap().next_sibling = Some(foreign);
    });
    prefix_oracle(&mut dom, owner, &[first, foreign]);
    prefix_oracle(&mut dom, foreign_parent, &[foreign]);
    let baseline = dom.checked_membership_work_fixture(foreign_parent)[0];
    for repaired in [true, false] {
        dom.edit_slot_topology_fixture(foreign, |world| {
            let mut rel = world.get::<&mut TreeRelation>(foreign).unwrap();
            rel.parent = Some(if repaired { owner } else { foreign_parent });
            rel.prev_sibling = repaired.then_some(first);
        });
        assert!(dom.checked_prefix(owner).is_none());
        prefix_oracle(&mut dom, owner, &[first, foreign]);
        let prefix = dom.checked_prefix(owner).unwrap();
        assert_eq!(prefix.membership(foreign).0, repaired);
        assert_eq!(
            dom.checked_membership_work_fixture(foreign_parent)[0],
            baseline
        );
    }
    assert_eq!(dom.flat_tree_parent(foreign), Some(foreign_parent));
    assert!(dom.checked_prefix(foreign_parent).is_none());
    assert_eq!(dom.prepare_flat_tree_parent(foreign), Some(foreign_parent));
    assert_eq!(
        dom.checked_membership_work_fixture(foreign_parent)[0],
        baseline + 1
    );
}
