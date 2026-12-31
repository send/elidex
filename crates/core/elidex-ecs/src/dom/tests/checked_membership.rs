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
    for width in [32, 64, 257] {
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
                let expected: Vec<_> = children
                    .iter()
                    .enumerate()
                    .map(|(index, child)| (admitted.get(index) == Some(child)).then_some(parent))
                    .collect();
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
                        let index = if round == 1 { width - 1 - index } else { index };
                        let child = children[index];
                        let mut current = dom.prepare_flat_tree_parent(child);
                        assert_eq!(current, expected[index]);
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
            w.get::<&mut TreeRelation>(a)
                .unwrap()
                .set_fixture_next_sibling(Some(x));
            let mut links = w.get::<&mut TreeRelation>(p).unwrap();
            links.set_fixture_last_child(Some(x));
            links.set_fixture_count(2);
            links.child_element_count = 2;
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
            rel.set_fixture_parent(Some(p));
            rel.set_fixture_prev_sibling(Some(a));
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
        w.get::<&mut TreeRelation>(child)
            .unwrap()
            .set_fixture_next_sibling(Some(host));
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
            0 => w
                .get::<&mut TreeRelation>(b)
                .unwrap()
                .set_fixture_parent(Some(d)),
            1 => w
                .get::<&mut TreeRelation>(b)
                .unwrap()
                .set_fixture_prev_sibling(Some(d)),
            2 => w
                .get::<&mut TreeRelation>(b)
                .unwrap()
                .set_fixture_next_sibling(Some(a)),
            3 => w
                .get::<&mut TreeRelation>(parent)
                .unwrap()
                .set_fixture_last_child(Some(a)),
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
        let mut links = world.get::<&mut TreeRelation>(owner).unwrap();
        links.set_fixture_last_child(Some(foreign));
        links.set_fixture_count(2);
        links.child_element_count = 2;
        drop(links);
        world
            .get::<&mut TreeRelation>(first)
            .unwrap()
            .set_fixture_next_sibling(Some(foreign));
    });
    prefix_oracle(&mut dom, owner, &[first, foreign]);
    prefix_oracle(&mut dom, foreign_parent, &[foreign]);
    let baseline = dom.checked_membership_work_fixture(foreign_parent)[0];
    for repaired in [true, false] {
        dom.edit_slot_topology_fixture(foreign, |world| {
            let mut rel = world.get::<&mut TreeRelation>(foreign).unwrap();
            rel.set_fixture_parent(Some(if repaired { owner } else { foreign_parent }));
            rel.set_fixture_prev_sibling(repaired.then_some(first));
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

struct MovePhases {
    source: Entity,
    destination: Entity,
    moving: Entity,
    child: Entity,
    documents: (Entity, Entity),
    phases: std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>,
}

impl MutationDispatcher for MovePhases {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        let (phase, attached) = match *event {
            MutationEvent::Remove { node, parent, .. } if node == self.moving => {
                if parent == self.source {
                    ("remove", false)
                } else {
                    assert_eq!(parent, self.destination);
                    ("destroy", false)
                }
            }
            MutationEvent::Adopt {
                node, documents, ..
            } if node == self.moving => {
                assert_eq!(documents, Some(self.documents));
                ("adopt", false)
            }
            MutationEvent::Insert { node, parent, .. } if node == self.moving => {
                assert_eq!(parent, self.destination);
                ("insert", true)
            }
            _ => return,
        };
        for parent in [self.source, self.destination, self.moving] {
            prefix_oracle(dom, parent, &[self.moving, self.child]);
        }
        assert!(
            !dom.checked_prefix(self.source)
                .unwrap()
                .membership(self.moving)
                .0
        );
        assert_eq!(
            dom.checked_prefix(self.destination)
                .unwrap()
                .membership(self.moving)
                .0,
            attached
        );
        assert_eq!(
            dom.prepare_flat_tree_parent(self.moving),
            attached.then_some(self.destination)
        );
        assert_eq!(dom.prepare_flat_tree_parent(self.child), Some(self.moving));
        self.phases.lock().unwrap().push(phase);
    }
}

#[test]
fn cross_document_callbacks_observe_detached_adopt_and_pre_orphan_destroy() {
    let mut dom = EcsDom::new();
    let docs = super::adopt_on_insert::docs(&mut dom);
    let source = append(&mut dom, docs.x);
    let moving = append(&mut dom, source);
    let child = append(&mut dom, moving);
    let destination = docs.d_parent;
    for parent in [source, destination, moving] {
        prefix_oracle(&mut dom, parent, &[moving, child]);
    }
    let phases = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    dom.set_mutation_dispatcher(Box::new(MovePhases {
        source,
        destination,
        moving,
        child,
        documents: (docs.x, docs.d),
        phases: phases.clone(),
    }));
    assert!(dom.append_child(destination, moving));
    assert!(dom.destroy_entity(moving));
    assert_eq!(dom.prepare_flat_tree_parent(child), None);
    assert_eq!(
        *phases.lock().unwrap(),
        ["remove", "adopt", "insert", "destroy"]
    );
}

struct BreakReplaceGap {
    parent: Entity,
    outgoing: Entity,
    incoming: Entity,
    follower: Entity,
}
impl MutationDispatcher for BreakReplaceGap {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        if !matches!(event, MutationEvent::Remove { node, .. } if *node == self.outgoing) {
            return;
        }
        let candidates = [self.outgoing, self.incoming, self.follower];
        prefix_oracle(dom, self.parent, &candidates);
        assert_eq!(dom.prepare_flat_tree_parent(self.outgoing), None);
        assert_eq!(dom.prepare_flat_tree_parent(self.incoming), None);
        assert_eq!(
            dom.prepare_flat_tree_parent(self.follower),
            Some(self.parent)
        );
        dom.set_slot_predecessor_fixture(self.follower, Some(self.outgoing));
        prefix_oracle(dom, self.parent, &candidates);
    }
}

#[test]
fn failed_replace_relink_preserves_post_detach_prefix_and_stop() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let outgoing = append(&mut dom, parent);
    let follower = append(&mut dom, parent);
    let incoming = elem(&mut dom, "span");
    let candidates = [outgoing, incoming, follower];
    prefix_oracle(&mut dom, parent, &candidates);
    dom.set_mutation_dispatcher(Box::new(BreakReplaceGap {
        parent,
        outgoing,
        incoming,
        follower,
    }));
    assert_eq!(
        dom.replace_child_phases(parent, incoming, outgoing),
        (true, false)
    );
    assert_eq!(dom.get_first_child(parent), Some(follower));
    assert_eq!(dom.get_parent(outgoing), None);
    assert_eq!(dom.get_parent(incoming), None);
    assert_eq!(
        dom.checked_physical_children(parent),
        (vec![], Err(StructuralStop::InconsistentLink(follower)))
    );
    prefix_oracle(&mut dom, parent, &candidates);
}
