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
    let (_, r1, s1) = manual_host(&mut dom);
    let (h2, _, s2) = manual_host(&mut dom);
    let x = elem(&mut dom, "p");
    assert!(dom.append_child(h2, x));
    dom.slot_assign(s2, vec![x]).unwrap();
    assert!(dom.remove_child(h2, x));
    assert!(dom.append_child(h2, x));
    assert!(dom.assigned_nodes(s2, false).is_empty());
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
    dom.world.get::<&mut ShadowRoot>(r1).unwrap().host = h2;
    assert_eq!(
        dom.checked_composed_children(s1),
        (vec![], Err(StructuralStop::InvalidRedirect(r1)))
    );
    let writes = dom.slot_work_fixture()[2];
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(s1, vec![])),
        (Ok(vec![]), vec![])
    );
    assert_eq!(dom.slot_work_fixture()[2], writes);
    assert!(dom.assigned_nodes(s2, false).is_empty());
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
    dom.world.get::<&mut ShadowHost>(h1).unwrap().shadow_root = r2;
    assert!(!dom.set_summary_slots(h1, slots));
    dom.world.insert_one(h1, slots).unwrap();
    let child = elem(&mut dom, "summary");
    assert!(dom.append_child(h1, child));
    assert_eq!(dom.current_assigned_slot(x, false), Some(s2));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.destroy_entity(h1)),
        (true, vec![])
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
        dom.world.get::<&mut TreeRelation>(ancestor).unwrap().parent = Some(ancestor);
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![], Err(StructuralStop::Repeated(ancestor)))
        );
        assert_eq!(dom.flat_tree_parent(fallback), None);
        dom.world.get::<&mut TreeRelation>(ancestor).unwrap().parent = None;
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
            (Ok(vec![b]), vec![b])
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
                dom.world.get::<&mut TreeRelation>(slots[0]).unwrap().parent =
                    cyclic.then_some(slots[1]);
                let mut pass = ComposedTraversal::default();
                ANCESTRY_READS.with(|reads| reads.set(0));
                for (index, &slot) in slots.iter().enumerate() {
                    let children = pass.children(&dom, slot);
                    if cyclic {
                        assert!(children.is_empty());
                    } else {
                        assert_eq!(
                            children,
                            vec![slots.get(index + 1).copied().unwrap_or(fallback)]
                        );
                    }
                }
                assert_eq!(ANCESTRY_READS.with(std::cell::Cell::get), size);
            }
        }
    }
}
