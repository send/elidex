use super::*;

#[test]
fn attach_shadow_success() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open);
    assert!(sr.is_ok());
    let sr = sr.unwrap();
    assert!(dom.contains(sr));
    assert_eq!(dom.get_shadow_root(host), Some(sr));
}

#[test]
fn attach_shadow_all_valid_tags() {
    for tag in VALID_SHADOW_HOST_TAGS {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, tag);
        let sr = dom.attach_shadow(host, ShadowRootMode::Open);
        assert!(sr.is_ok(), "attach_shadow should succeed for <{tag}>");
    }
}

#[test]
fn attach_shadow_invalid_tag() {
    let mut dom = EcsDom::new();
    let input = elem(&mut dom, "input");
    assert!(dom.attach_shadow(input, ShadowRootMode::Open).is_err());

    let img = elem(&mut dom, "img");
    assert!(dom.attach_shadow(img, ShadowRootMode::Open).is_err());

    let a = elem(&mut dom, "a");
    assert!(dom.attach_shadow(a, ShadowRootMode::Open).is_err());
}

#[test]
fn attach_shadow_custom_element() {
    let mut dom = EcsDom::new();
    let ce = elem(&mut dom, "my-component");
    assert!(
        dom.attach_shadow(ce, ShadowRootMode::Open).is_ok(),
        "custom elements should be valid shadow hosts"
    );

    let ce2 = elem(&mut dom, "x-widget");
    assert!(
        dom.attach_shadow(ce2, ShadowRootMode::Open).is_ok(),
        "custom elements with any hyphen should be valid"
    );
}

#[test]
fn attach_shadow_reserved_custom_element_names_rejected() {
    let mut dom = EcsDom::new();
    // Reserved names per HTML §4.13.3 `valid custom element name` — contain hyphen but are NOT valid custom elements.
    for name in [
        "annotation-xml",
        "color-profile",
        "font-face",
        "font-face-format",
        "font-face-name",
        "font-face-src",
        "font-face-uri",
        "missing-glyph",
    ] {
        let el = elem(&mut dom, name);
        assert!(
            dom.attach_shadow(el, ShadowRootMode::Open).is_err(),
            "reserved name '{name}' should be rejected as shadow host"
        );
    }
}

#[test]
fn attach_shadow_invalid_custom_element_format() {
    let mut dom = EcsDom::new();
    // Must start with lowercase ASCII letter.
    let upper = elem(&mut dom, "My-Component");
    assert!(
        dom.attach_shadow(upper, ShadowRootMode::Open).is_err(),
        "uppercase start should be rejected"
    );

    let digit = elem(&mut dom, "1-component");
    assert!(
        dom.attach_shadow(digit, ShadowRootMode::Open).is_err(),
        "digit start should be rejected"
    );
}

#[test]
fn attach_shadow_double_attach_fails() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    assert!(dom.attach_shadow(host, ShadowRootMode::Open).is_ok());
    assert!(dom.attach_shadow(host, ShadowRootMode::Open).is_err());
}

#[test]
fn shadow_root_not_in_children() {
    // M1: ShadowRoot entities are not exposed via children().
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let children = dom.children(host);
    assert!(
        !children.contains(&sr),
        "shadow root should not appear in children()"
    );
    assert!(
        children.contains(&light),
        "light DOM children should still appear"
    );
    // But we can still access via get_shadow_root.
    assert_eq!(dom.get_shadow_root(host), Some(sr));
}

#[test]
fn shadow_root_not_in_children_iter() {
    // M1: ShadowRoot entities are not exposed via children_iter().
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let children: Vec<Entity> = dom.children_iter(host).collect();
    assert!(!children.contains(&sr));
    assert!(children.contains(&light));
}

#[test]
fn get_shadow_root_none() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    assert_eq!(dom.get_shadow_root(host), None);
}

#[test]
fn composed_children_shadow_host() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);

    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let shadow_child = elem(&mut dom, "p");
    dom.append_child(sr, shadow_child);

    // composed_children of host should return shadow tree content.
    let composed = dom.composed_children(host);
    assert!(composed.contains(&shadow_child));
    // Light DOM children should NOT appear (they're distributed via slots).
    assert!(!composed.contains(&light));
}

#[test]
fn composed_children_slot_assigned() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);

    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    let composed = dom.composed_children(slot);
    assert_eq!(composed, vec![light]);
}

#[test]
fn composed_children_slot_fallback() {
    let mut dom = EcsDom::new();
    let slot = elem(&mut dom, "slot");
    let fallback = dom.create_text_ownerless_fixture("fallback");
    dom.append_child(slot, fallback);

    let composed = dom.composed_children(slot);
    assert_eq!(composed, vec![fallback]);
}

#[test]
fn composed_children_normal_element() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");
    dom.append_child(parent, child);

    // No shadow root, no slot — should return normal children.
    let composed = dom.composed_children(parent);
    assert_eq!(composed, vec![child]);
}

#[test]
fn shadow_root_closed_mode() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    assert_eq!(dom.get_shadow_root(host), Some(sr));
    // The shadow root entity exists, but JS access would check mode.
    let mode = dom.world().get::<&ShadowRoot>(sr).unwrap().mode;
    assert_eq!(mode, ShadowRootMode::Closed);
}

// --- find_tree_root tests ---

#[test]
fn find_tree_root_shadow_root_returns_self() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    // ShadowRoot itself should be returned as its own tree root.
    assert_eq!(dom.find_tree_root(sr), sr);
}

#[test]
fn find_tree_root_shadow_child_returns_shadow_root() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(doc, host);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let child = elem(&mut dom, "span");
    dom.append_child(sr, child);
    // Child in shadow tree should find shadow root as tree root.
    assert_eq!(dom.find_tree_root(child), sr);
}

#[test]
fn find_tree_root_normal_returns_document_root() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(doc, div);
    let span = elem(&mut dom, "span");
    dom.append_child(div, span);
    // Normal DOM node should find document root.
    assert_eq!(dom.find_tree_root(span), doc);
}

// --- Stale entity tests ---

#[test]
fn get_shadow_root_returns_none_after_destroy() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.get_shadow_root(host), Some(sr));
    dom.destroy_entity(sr);
    // After destroying shadow root, get_shadow_root should return None.
    assert_eq!(dom.get_shadow_root(host), None);
}

// --- Custom element name validation ---

#[test]
fn custom_element_uppercase_rejected() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "MyElement");
    assert!(
        dom.attach_shadow(el, ShadowRootMode::Open).is_err(),
        "uppercase custom element names should be rejected"
    );
}

#[test]
fn custom_element_non_ascii_allowed() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "my-élément");
    assert!(
        dom.attach_shadow(el, ShadowRootMode::Open).is_ok(),
        "non-ASCII characters in custom element names should be allowed"
    );
}

#[test]
fn custom_element_invalid_char_rejected() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "my-element!");
    assert!(
        dom.attach_shadow(el, ShadowRootMode::Open).is_err(),
        "invalid PCENChar (!) should be rejected"
    );
}

// --- D-15 PR-A: attach_shadow_with_init / slot_assign / assigned_nodes ----

#[test]
fn attach_shadow_with_init_plumbs_all_fields() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                mode: ShadowRootMode::Closed,
                delegates_focus: true,
                slot_assignment: SlotAssignmentMode::Manual,
                clonable: true,
                serializable: true,
                null_registry: true,
            },
        )
        .unwrap();
    let stored = dom.world().get::<&ShadowRoot>(sr).unwrap();
    assert_eq!(stored.mode, ShadowRootMode::Closed);
    assert!(stored.delegates_focus);
    assert!(stored.null_registry);
    assert_eq!(stored.slot_assignment, SlotAssignmentMode::Manual);
    assert!(stored.clonable);
    assert!(stored.serializable);
}

#[test]
fn attach_shadow_error_variants() {
    let mut dom = EcsDom::new();
    // InvalidEntity — DANGLING entity has no TagType
    assert_eq!(
        dom.attach_shadow(Entity::DANGLING, ShadowRootMode::Open),
        Err(ShadowAttachError::InvalidEntity)
    );
    // InvalidTag — <input> is not in the allowlist + not a custom element
    let input = elem(&mut dom, "input");
    assert_eq!(
        dom.attach_shadow(input, ShadowRootMode::Open),
        Err(ShadowAttachError::InvalidTag)
    );
    // AlreadyAttached — second attach on the same host
    let host = elem(&mut dom, "div");
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(
        dom.attach_shadow(host, ShadowRootMode::Open),
        Err(ShadowAttachError::AlreadyAttached)
    );
}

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
fn slot_assign_named_mode_preserves_named_distribution() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    assert!(dom.append_child(sr, slot));
    let a = elem(&mut dom, "span");
    assert!(dom.append_child(host, a));
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![a])),
        (Ok(()), vec![])
    );
}

#[test]
fn slot_assign_validation_errors() {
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

    // NotASlot — pass an Element that isn't a <slot>
    let not_slot = elem(&mut dom, "div");
    assert!(dom.append_child(sr, not_slot));
    let span = elem(&mut dom, "span");
    assert!(dom.append_child(host, span));
    assert_eq!(
        dom.slot_assign(not_slot, vec![span]),
        Err(SlotAssignError::NotASlot)
    );

    // Ineligible nodes may acquire manual intent before insertion.
    let stray = elem(&mut dom, "span");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![stray])),
        (Ok(()), vec![])
    );

    // A detached slot also accepts manual intent.
    let orphan_slot = elem(&mut dom, "slot");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.slot_assign(orphan_slot, vec![])),
        (Ok(()), vec![])
    );
}

#[test]
fn assigned_nodes_empty_when_no_assignment_component() {
    let mut dom = EcsDom::new();
    let slot = elem(&mut dom, "slot");
    assert_eq!(dom.assigned_nodes(slot, false), Vec::<Entity>::new());
}

/// WHATWG HTML §2.1.4 removing steps step 2 — the focus reset on removal is
/// SHADOW-INCLUSIVE (via `is_connected`), so focus held inside a removed host's
/// shadow tree is cleared even though the light-tree event snapshot never
/// enters the shadow tree. (Regression guard: code-review found the original
/// light-tree-snapshot clear missed this.)
#[test]
fn removing_shadow_host_clears_focus_in_shadow_tree() {
    use crate::ElementState;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let host = elem(&mut dom, "div");
    let _ = dom.append_child(doc, host);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let inner = elem(&mut dom, "span");
    let _ = dom.append_child(sr, inner);
    assert!(
        dom.is_connected(inner),
        "shadow descendant is connected via host"
    );
    let _ = dom
        .world_mut()
        .insert_one(inner, ElementState(ElementState::FOCUS));

    assert!(dom.remove_child(doc, host));
    let still_focused = dom
        .world()
        .get::<&ElementState>(inner)
        .is_ok_and(|s| s.contains(ElementState::FOCUS));
    assert!(
        !still_focused,
        "focus inside a removed shadow host's tree is reset"
    );
}

/// The light-tree `MutationEvent::Remove` is suppressed when `parent` is a
/// shadow root, but the focus reset must still run (it precedes the
/// suppression). Removing a focused light child of a shadow root clears focus.
#[test]
fn removing_light_child_of_shadow_root_clears_focus() {
    use crate::ElementState;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let host = elem(&mut dom, "div");
    let _ = dom.append_child(doc, host);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let child = elem(&mut dom, "span");
    let _ = dom.append_child(sr, child);
    assert!(dom.is_connected(child));
    let _ = dom
        .world_mut()
        .insert_one(child, ElementState(ElementState::FOCUS));

    assert!(dom.remove_child(sr, child));
    let still_focused = dom
        .world()
        .get::<&ElementState>(child)
        .is_ok_and(|s| s.contains(ElementState::FOCUS));
    assert!(
        !still_focused,
        "removal from a shadow root resets the focused area"
    );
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

fn summary_host(dom: &mut EcsDom, doc: Entity) -> (Entity, Entity, Entity) {
    let host = elem(dom, "div");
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
    let primary = elem(dom, "slot");
    let secondary = elem(dom, "slot");
    assert!(dom.insert_children_before(root, &[primary, secondary], None));
    assert!(dom.set_summary_slots(host, crate::SummarySlots { primary, secondary }));
    (host, primary, secondary)
}

#[test]
fn changing_summary_slot_roles_advances_the_host_version_once() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let (host, first, rest) = summary_host(&mut dom, doc);
    let summary = elem(&mut dom, "summary");
    let content = elem(&mut dom, "div");
    assert!(dom.insert_children_before(host, &[summary, content], None));
    let swapped = crate::SummarySlots {
        primary: rest,
        secondary: first,
    };
    let before = dom.inclusive_descendants_version(doc);
    let authored = dom.authored_revision();
    let (ok, changes) = dom.with_slot_changes(|dom| dom.set_summary_slots(host, swapped));
    assert!(dom.authored_revision() > authored);
    assert!(ok);
    assert_eq!(changes, vec![first, rest]);
    assert_eq!(dom.assigned_nodes(first, false), vec![content]);
    assert_eq!(dom.assigned_nodes(rest, false), vec![summary]);
    let after = dom.inclusive_descendants_version(doc);
    assert_eq!(after, before + 1);
    assert_eq!(dom.inclusive_descendants_version(host), after);

    let (ok, changes) = dom.with_slot_changes(|dom| dom.set_summary_slots(host, swapped));
    assert!(ok);
    assert!(changes.is_empty());
    assert_eq!(dom.inclusive_descendants_version(doc), after);
}

#[test]
fn summary_assignment_at_old_and_new_move_points() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let (h1, p1, s1) = summary_host(&mut dom, doc);
    let (h2, p2, s2) = summary_host(&mut dom, doc);
    let a = elem(&mut dom, "summary");
    let b = elem(&mut dom, "summary");
    let c = elem(&mut dom, "summary");
    assert!(dom.insert_children_before(h1, &[a, b], None));
    assert!(dom.append_child(h2, c));
    let mut phases = Vec::new();
    let (ok, changes) = dom.with_slot_changes(|dom| {
        dom.move_for_slot_steps(a, h2, Some(c), |dom| {
            for slot in [p1, s1, p2, s2] {
                assert_eq!(
                    dom.assigned_nodes(slot, false),
                    dom.checked_composed_children(slot).0
                );
            }
            phases.push((
                [p1, s1, p2, s2].map(|slot| dom.assigned_nodes(slot, false)),
                dom.current_assigned_slot(a, false),
            ));
        })
    });
    assert!(ok);
    assert_eq!(
        phases,
        vec![
            ([vec![b], vec![], vec![c], vec![]], None),
            ([vec![b], vec![], vec![a], vec![c]], Some(p2))
        ]
    );
    // Unlink removes a from p1 before the UA rule assigns b there.
    assert_eq!(changes, vec![p1, p1, s1, p2, s2]);
    let mut reordered = Vec::new();
    let (ok, _) = dom.with_slot_changes(|dom| {
        dom.move_for_slot_steps(a, h2, None, |dom| {
            reordered.push((dom.assigned_nodes(p2, false), dom.assigned_nodes(s2, false)));
        })
    });
    assert!(ok);
    assert_eq!(reordered, vec![(vec![c], vec![]), (vec![c], vec![a])]);
    let (ok, changes) = dom.with_slot_changes(|dom| {
        dom.move_for_slot_steps(a, h1, Some(c), |_| panic!("invalid move"))
    });
    assert!(!ok);
    assert!(changes.is_empty());
}

#[test]
fn changing_light_slot_publishes_old_slot_first() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let a = elem(&mut dom, "slot");
    let b = elem(&mut dom, "slot");
    dom.set_attribute(b, "name", "b");
    assert!(dom.insert_children_before(root, &[a, b], None));
    let x = elem(&mut dom, "span");
    dom.set_attribute(x, "slot", "b");
    assert!(dom.append_child(host, x));
    let (_, trace) = dom.with_slot_changes(|dom| dom.remove_attribute(x, "slot"));
    assert_eq!(trace, vec![b, a]);
    assert_eq!(dom.assigned_nodes(a, false), vec![x]);
    let (_, trace) =
        dom.with_slot_changes(|dom| dom.set_attribute_without_dispatch(x, "slot", "b"));
    assert_eq!(trace, vec![a, b]);
    let (_, trace) = dom.with_slot_changes(|dom| dom.set_attribute(x, "slot", "b"));
    assert!(trace.is_empty());
    let (_, trace) = dom.with_slot_changes(|dom| dom.set_attribute(a, "name", "b"));
    assert_eq!(trace, vec![a, b]);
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
                world.get::<&mut TreeRelation>(bad).unwrap().prev_sibling = None;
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
                world.get::<&mut TreeRelation>(bad).unwrap().prev_sibling = previous;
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
fn named_publication_accounts_for_each_physical_edge_and_first_name() {
    for (names, wrappers) in [(16, 16), (32, 32), (16, 32)] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
        let mut first = None;
        for n in 0..names {
            let name = n.to_string();
            let slot = elem(&mut dom, "slot");
            dom.set_attribute(slot, "name", name.as_str());
            assert!(dom.append_child(root, slot));
            let member = elem(&mut dom, "div");
            dom.set_attribute(member, "slot", name.as_str());
            assert!(dom.append_child(host, member));
            first.get_or_insert((slot, member));
        }
        let (slot, member) = first.unwrap();
        let duplicate = elem(&mut dom, "slot");
        dom.set_attribute(duplicate, "name", "0");
        assert!(dom.append_child(root, duplicate));
        let nested = elem(&mut dom, "div");
        assert!(dom.append_child(root, nested));
        let nested_root = dom.attach_shadow(nested, ShadowRootMode::Open).unwrap();
        let hidden = elem(&mut dom, "slot");
        assert!(dom.append_child(nested_root, hidden));
        for _ in 0..wrappers {
            let child = elem(&mut dom, "span");
            assert!(dom.append_child(root, child));
        }
        // Slot-free inserts leave preparation pending. Exercise a warm
        // assignment explicitly before dropping the projection for the cold case.
        dom.prepare_slot_projections();
        for cold in [false, true] {
            if cold {
                dom.retire_root_projection(root);
            }
            let before = dom.slot_work_fixture();
            assert_eq!(
                dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![])),
                (Ok(()), vec![])
            );
            let after = dom.slot_work_fixture();
            let [edges, lookups, writes] = std::array::from_fn(|i| after[i] - before[i]);
            assert_eq!(lookups, if cold { names * 2 + 1 } else { 0 });
            assert_eq!(writes, names + 1);
            if cold {
                assert!(edges >= 2 * names + wrappers);
            }
            assert!(edges <= 3 * (names * 2 + wrappers + 4));
        }
        assert_eq!(dom.current_assigned_slot(member, true), None);
        assert_eq!(dom.current_assigned_slot(member, false), Some(slot));
        assert!(dom.assigned_nodes(duplicate, false).is_empty());
    }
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

#[test]
fn removing_shadow_child_publishes_tree_only_for_inclusive_slot_descendants() {
    for moving in [false, true] {
        for contains_slot in [false, true] {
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
            let removed = elem(&mut dom, "span");
            if contains_slot {
                let nested = elem(&mut dom, "slot");
                assert!(dom.append_child(removed, nested));
            }
            assert!(dom.insert_children_before(root, &[slot, removed], None));
            let x = elem(&mut dom, "p");
            dom.slot_assign(slot, vec![x]).unwrap();
            assert!(dom.append_child(host, x));
            assert!(dom.assigned_nodes(slot, false).is_empty());
            assert_eq!(dom.current_assigned_slot(x, false), Some(slot));
            assert_eq!(dom.historical_assigned_slot(x), None);
            let expected: Vec<_> = contains_slot.then_some(x).into_iter().collect();
            let check_unlink = |dom: &EcsDom| {
                assert_eq!(dom.assigned_nodes(slot, false), expected);
                assert_eq!(
                    dom.historical_assigned_slot(x),
                    contains_slot.then_some(slot)
                );
            };
            if moving {
                let (ok, changes) = dom.with_slot_changes(|dom| {
                    dom.move_for_slot_steps(removed, root, Some(slot), |dom| {
                        if dom.get_parent(removed).is_none() {
                            check_unlink(dom);
                        }
                    })
                });
                assert!(ok);
                assert_eq!(changes, vec![slot]);
                assert_eq!(dom.assigned_nodes(slot, false), vec![x]);
            } else {
                let (ok, changes) = dom.with_slot_changes(|dom| dom.remove_child(root, removed));
                assert!(ok);
                check_unlink(&dom);
                assert_eq!(
                    changes,
                    contains_slot
                        .then_some(slot)
                        .into_iter()
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}

#[test]
fn repeated_light_edge_keeps_verified_members_and_preserves_incomplete_publication() {
    for mode in [SlotAssignmentMode::Named, SlotAssignmentMode::Manual] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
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
        let [x, y, z] = std::array::from_fn(|_| elem(&mut dom, "p"));
        assert!(dom.insert_children_before(host, &[x, y, z], None));
        dom.slot_assign(slot, vec![x, y, z]).unwrap();
        assert_eq!(dom.assigned_nodes(slot, false), vec![x, y, z]);
        dom.edit_slot_topology_fixture(y, |world| {
            world.get::<&mut TreeRelation>(y).unwrap().next_sibling = Some(x);
        });
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![x, y], Err(StructuralStop::Repeated(x))),
            "{mode:?}"
        );
        for member in [x, y] {
            assert_eq!(dom.current_assigned_slot(member, false), Some(slot));
        }
        assert_eq!(dom.current_assigned_slot(z, false), None);
        let writes = dom.slot_work_fixture()[2];
        assert_eq!(
            dom.with_slot_changes(|dom| dom.slot_assign(slot, vec![x, y, z])),
            (Ok(()), vec![])
        );
        assert_eq!(dom.slot_work_fixture()[2], writes);
        assert_eq!(dom.assigned_nodes(slot, false), vec![x, y, z]);
        for member in [x, y, z] {
            assert_eq!(dom.historical_assigned_slot(member), Some(slot));
        }
    }
}

#[test]
fn native_summary_projection_prepend_remove_and_fallback() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let (host, primary, secondary) = summary_host(&mut dom, doc);
    let fallback = elem(&mut dom, "span");
    assert!(dom.append_child(primary, fallback));
    let x = elem(&mut dom, "summary");
    let y = elem(&mut dom, "summary");
    let text = dom.create_text_ownerless_fixture("text");
    assert!(dom.insert_children_before(host, &[x, text], None));
    let check = |d: &EcsDom, p: &[Entity], s: &[Entity]| {
        for (slot, nodes) in [(primary, p), (secondary, s)] {
            assert_eq!(d.assigned_nodes(slot, false), nodes);
            let children = if slot == primary && nodes.is_empty() {
                std::slice::from_ref(&fallback)
            } else {
                nodes
            };
            assert_eq!(
                d.checked_composed_children(slot),
                (children.to_vec(), Ok(()))
            );
            for &child in children {
                assert_eq!(d.flat_tree_parent(child), Some(slot));
            }
        }
    };
    check(&dom, &[x], &[text]);
    assert!(dom.insert_children_before(host, &[y], Some(x)));
    check(&dom, &[y], &[x, text]);
    assert!(dom.remove_child(host, y));
    check(&dom, &[x], &[text]);
    assert!(dom.remove_child(host, x));
    check(&dom, &[], &[text]);
}

#[test]
fn attaching_a_shadow_root_advances_authored_revision() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let before = dom.authored_revision();
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert!(dom.authored_revision() > before);
}

#[test]
fn contents_position_reached_parents_match_checked_edges_without_sibling_scans() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let root = dom.attach_shadow(host, ShadowRootMode::Closed).unwrap();
    let direct = dom.create_text_ownerless_fixture("shadow");
    let slot = elem(&mut dom, "slot");
    let fallback = dom.create_text_ownerless_fixture("fallback");
    let assigned = dom.create_text_ownerless_fixture("assigned");
    assert!(dom.append_child(root, direct));
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(slot, fallback));
    for (attach, expected) in [(false, fallback), (true, assigned)] {
        if attach {
            assert!(dom.append_child(host, assigned));
        }
        dom.prepare_slot_projections();
        assert_eq!(dom.composed_children(slot), [expected]);
        for owner in [host, slot] {
            for child in dom.composed_children(owner) {
                let parent = dom.parent_of_reached_child(child);
                assert_eq!(parent, Some(owner));
                assert_eq!(parent, dom.flat_tree_parent(child));
            }
        }
    }
}
