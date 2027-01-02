//! Manual slot assignment and publication.
use super::*;

#[test]
fn slot_assign_manual_mode_success() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                mode: ShadowRootMode::Open,
                slot_assignment: SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(sr, slot));

    // Two light-DOM children of the host.
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    assert!(dom.append_child(host, a));
    assert!(dom.append_child(host, b));

    let authored = dom.authored_revision();
    dom.slot_assign(slot, vec![b, a]).unwrap();
    assert!(dom.authored_revision() > authored);
    assert_eq!(dom.assigned_nodes(slot, false), vec![b, a]);
}

#[test]
fn manual_reinsert_separates_live_membership_from_publication() {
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
    let slot = elem(&mut dom, "slot");
    let x = elem(&mut dom, "span");
    let y = elem(&mut dom, "span");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(host, x));
    assert!(dom.append_child(host, y));
    dom.slot_assign(slot, vec![x, y]).unwrap();
    assert!(dom.remove_child(host, x));
    assert_eq!(dom.composed_children(slot), vec![y]);
    assert_eq!(dom.assigned_nodes(slot, false), vec![y]);
    assert!(dom.append_child(host, x));
    assert_eq!(dom.assigned_nodes(slot, false), vec![y]);
    assert_eq!(dom.assigned_nodes(slot, true), vec![x, y]);
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![x, y])),
        (Ok(()), vec![slot])
    );
    assert_eq!(dom.assigned_nodes(slot, false), vec![x, y]);
    assert_eq!(dom.historical_assigned_slot(x), Some(slot));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![x, y])),
        (Ok(()), vec![])
    );
}

#[test]
fn incomplete_manual_bucket_preserves_stored_history_and_independent_publication() {
    for break_first in [false, true] {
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
        let s = elem(&mut dom, "slot");
        let other = elem(&mut dom, "slot");
        assert!(dom.insert_children_before(root, &[s, other], None));
        let z = elem(&mut dom, "p");
        let x = elem(&mut dom, "p");
        let y = elem(&mut dom, "p");
        assert!(dom.insert_children_before(host, &[z, x, y], None));
        dom.slot_assign(s, vec![x, y]).unwrap();
        let bad = if break_first { x } else { y };
        let previous = dom.get_prev_sibling(bad);
        let fallback = elem(&mut dom, "em");
        assert!(dom.append_child(s, fallback));
        dom.prepare_slot_projections();
        let ((), signals) = dom.with_slot_changes(|dom| {
            dom.edit_slot_topology_fixture(bad, |world| {
                world
                    .get::<&mut TreeRelation>(bad)
                    .unwrap()
                    .set_fixture_prev_sibling(None);
            });
        });
        assert!(signals.is_empty());
        let (prefix, stop) = dom.checked_composed_children(s);
        assert_eq!(prefix, if break_first { vec![] } else { vec![x] });
        assert_eq!(stop, Err(StructuralStop::InconsistentLink(bad)));
        assert_eq!(dom.assigned_nodes(s, false), vec![x, y]);
        for member in [x, y] {
            assert_eq!(dom.historical_assigned_slot(member), Some(s));
        }
        assert_eq!(dom.current_assigned_slot(y, false), None);
        assert_eq!(
            dom.current_assigned_slot(x, false),
            (!break_first).then_some(s)
        );
        assert_eq!(
            dom.with_slot_changes(|dom| dom.slot_assign(other, vec![z])),
            (Ok(()), vec![other])
        );
        let ((), signals) = dom.with_slot_changes(|dom| {
            dom.edit_slot_topology_fixture(bad, |world| {
                world
                    .get::<&mut TreeRelation>(bad)
                    .unwrap()
                    .set_fixture_prev_sibling(previous);
            });
        });
        assert!(signals.is_empty());
        assert_eq!(dom.checked_composed_children(s), (vec![x, y], Ok(())));
        assert_eq!(dom.assigned_nodes(s, false), vec![x, y]);
        for member in [x, y] {
            assert_eq!(dom.current_assigned_slot(member, false), Some(s));
        }
        assert_eq!(
            dom.with_slot_changes(|dom| dom.slot_assign(other, vec![z])),
            (Ok(()), vec![])
        );
        assert_eq!(
            dom.with_slot_changes(|dom| dom.remove_child(host, y)),
            (true, vec![s])
        );
    }
}

#[test]
fn manual_transfer_across_roots_moves_intent_before_prior_publication() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut hosts = Vec::new();
    for _ in 0..2 {
        let h = elem(&mut dom, "div");
        assert!(dom.append_child(doc, h));
        let root = dom
            .attach_shadow_with_init(
                h,
                ShadowInit {
                    slot_assignment: SlotAssignmentMode::Manual,
                    ..Default::default()
                },
            )
            .unwrap();
        let s = elem(&mut dom, "slot");
        assert!(dom.append_child(root, s));
        hosts.push((h, s));
    }
    let [(h1, s1), (h2, s2)] = hosts[..] else {
        unreachable!()
    };
    let x = elem(&mut dom, "span");
    assert!(dom.append_child(h1, x));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(s1, vec![x])),
        (Ok(()), vec![s1])
    );
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(s2, vec![x])),
        (Ok(()), vec![])
    );
    assert_eq!(dom.assigned_nodes(s1, false), vec![x]);
    assert_eq!(dom.current_assigned_slot(x, false), None);
    assert_eq!(dom.historical_assigned_slot(x), Some(s1));
    assert!(dom.append_child(h2, x));
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
    assert!(dom.assigned_nodes(s1, false).is_empty());
    assert!(dom.assigned_nodes(s2, false).is_empty());
}

#[test]
fn slot_attribute_publishes_newly_eligible_manual_member() {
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
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(root, slot));
    let child = elem(&mut dom, "span");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![child])),
        (Ok(()), vec![])
    );
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(host, child)),
        (true, vec![])
    );
    assert_eq!(dom.current_assigned_slot(child, false), Some(slot));
    assert_eq!(dom.historical_assigned_slot(child), None);
    assert!(dom.assigned_nodes(slot, false).is_empty());
    let (_, changed) = dom.with_slot_changes(|dom| dom.set_attribute(child, "slot", "x"));
    assert_eq!(dom.assigned_nodes(slot, false), vec![child]);
    assert_eq!(changed, vec![slot]);
    assert_eq!(dom.historical_assigned_slot(child), Some(slot));
}
