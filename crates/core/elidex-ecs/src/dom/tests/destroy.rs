use super::*;

#[test]
fn destroy_entity_removes_from_world() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent, child);
    dom.destroy_entity(child);

    assert!(dom.children(parent).is_empty());
    assert!(!dom.contains(child));
}

#[test]
fn destroy_detached_entity() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    dom.destroy_entity(e);
    assert!(dom.query_by_tag("div").is_empty());
}

#[test]
fn append_destroyed_parent_returns_false() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.destroy_entity(parent);
    assert!(!dom.append_child(parent, child));
}

#[test]
fn append_destroyed_child_returns_false() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.destroy_entity(child);
    assert!(!dom.append_child(parent, child));
}

#[test]
fn remove_destroyed_child_returns_false() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");

    dom.append_child(parent, child);
    dom.destroy_entity(child);
    assert!(!dom.remove_child(parent, child));
}

#[test]
fn destroy_entity_returns_false_for_already_destroyed() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert!(dom.destroy_entity(e));
    assert!(!dom.destroy_entity(e));
}

#[test]
fn destroy_entity_orphans_children() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "span");

    dom.append_child(parent, a);
    dom.append_child(parent, b);
    dom.append_child(parent, c);

    dom.destroy_entity(parent);

    assert_eq!(dom.get_parent(a), None);
    assert_eq!(dom.get_parent(b), None);
    assert_eq!(dom.get_parent(c), None);
    assert_eq!(dom.get_next_sibling(a), None);
    assert_eq!(dom.get_prev_sibling(b), None);
    assert_eq!(dom.get_next_sibling(b), None);
    assert_eq!(dom.get_prev_sibling(c), None);
}

#[test]
fn destroy_entity_clears_focus_on_orphaned_descendant_without_dispatcher() {
    // Codex R5: with no MutationDispatcher installed (plain EcsDom), destroy_entity
    // skips fire_after_remove — and thus its §2.1.4 silent focused-area reset — but
    // still *orphans* descendants. A focused descendant of the destroyed ancestor
    // must have its FOCUS bit cleared, else reattaching it resurrects stale focus.
    use crate::ElementState;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let container = elem(&mut dom, "div");
    let child = elem(&mut dom, "input");
    dom.append_child(doc, container);
    dom.append_child(container, child);
    assert!(dom.is_connected(child));
    let _ = dom
        .world_mut()
        .insert_one(child, ElementState(ElementState::FOCUS));

    // Destroy the connected ancestor (this EcsDom has no dispatcher).
    assert!(dom.destroy_entity(container));

    // The orphaned child survives but must NOT keep a stale FOCUS bit.
    assert!(
        dom.contains(child),
        "destroy_entity orphans (does not despawn) the descendant"
    );
    let still_focused = dom
        .world()
        .get::<&ElementState>(child)
        .is_ok_and(|s| s.contains(ElementState::FOCUS));
    assert!(
        !still_focused,
        "focus on an orphaned descendant is cleared even without a dispatcher"
    );
}

#[test]
fn destroy_entity_clears_focus_when_destroying_document_root() {
    // Codex R7 F3: destroying the *document root* — a parentless entity, so
    // fire_after_remove is skipped — must still clear a focused descendant's
    // FOCUS bit. The clear is deferred to after despawn: before despawn the
    // descendant is still "connected" through the live Document, so an in-place
    // clear would miss it and reattaching would resurrect stale focus.
    use crate::ElementState;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let body = elem(&mut dom, "body");
    let input = elem(&mut dom, "input");
    dom.append_child(doc, body);
    dom.append_child(body, input);
    assert!(dom.is_connected(input));
    let _ = dom
        .world_mut()
        .insert_one(input, ElementState(ElementState::FOCUS));

    // Destroy the document root (this EcsDom has no dispatcher).
    assert!(dom.destroy_entity(doc));

    assert!(
        dom.contains(input),
        "the descendant survives (orphaned), only the root is despawned"
    );
    let still_focused = dom
        .world()
        .get::<&ElementState>(input)
        .is_ok_and(|s| s.contains(ElementState::FOCUS));
    assert!(
        !still_focused,
        "destroying the document root clears a focused descendant's bit"
    );
}

// --- Destroy + Shadow DOM interaction ---

#[test]
fn destroy_shadow_host_orphans_shadow_root() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let shadow_child = elem(&mut dom, "span");
    dom.append_child(sr, shadow_child);

    dom.destroy_entity(host);

    // Host is gone.
    assert!(!dom.contains(host));
    // Shadow root is orphaned but still exists (despawn only destroys the entity itself).
    assert!(dom.contains(sr));
    // Shadow child is detached from shadow root (orphaned by destroy_entity).
    assert!(dom.get_parent(sr).is_none());
}

#[test]
fn destroy_shadow_root_does_not_crash() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let shadow_child = elem(&mut dom, "span");
    dom.append_child(sr, shadow_child);

    // Destroying the shadow root: ShadowHost is cleaned up on the host.
    dom.destroy_entity(sr);

    assert!(!dom.contains(sr));
    assert!(dom.contains(host));
    // ShadowHost component should be removed (bidirectional cleanup).
    assert!(dom.world().get::<&crate::ShadowHost>(host).is_err());
    assert_eq!(dom.get_shadow_root(host), None);
}

// --- despawn_subtree ---

#[test]
fn despawn_subtree_destroys_whole_light_tree() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "section");
    let b = elem(&mut dom, "span");
    let c = elem(&mut dom, "em");
    dom.append_child(root, a);
    dom.append_child(a, b);
    dom.append_child(root, c);

    assert!(dom.despawn_subtree(root));

    for e in [root, a, b, c] {
        assert!(!dom.contains(e), "every node in the subtree is destroyed");
    }
    assert!(
        !dom.despawn_subtree(root),
        "returns false for a missing root"
    );
}

#[test]
fn despawn_subtree_focus_reset_runs_once_and_preserves_outside_focus() {
    // Codex (S2 round): `despawn_subtree` takes the dispatcher out, so every
    // `destroy_entity` in the deepest-first loop took the no-dispatcher §2.1.4
    // reset branch — a full `ElementState` world scan PER node. That per-node
    // sweep is now suppressed during the walk and run once afterward (mirroring
    // `version_propagation_suppressed`). This guards the correctness the
    // once-after reset must preserve: focus on a node INSIDE the despawned
    // subtree is gone (the node is despawned with its `FOCUS` component), and
    // focus on a still-connected node OUTSIDE it is left intact (the single
    // post-walk clear only clears *disconnected* holders).
    use crate::ElementState;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let gone = elem(&mut dom, "section");
    let gone_child = elem(&mut dom, "input");
    let kept = elem(&mut dom, "button");
    dom.append_child(doc, gone);
    dom.append_child(gone, gone_child);
    dom.append_child(doc, kept);
    // Focus a node OUTSIDE the doomed subtree.
    let _ = dom
        .world_mut()
        .insert_one(kept, ElementState(ElementState::FOCUS));

    assert!(dom.despawn_subtree(gone));

    assert!(!dom.contains(gone_child), "the subtree is despawned");
    assert!(
        dom.world()
            .get::<&ElementState>(kept)
            .is_ok_and(|s| s.contains(ElementState::FOCUS)),
        "focus on a still-connected node outside the despawned subtree is preserved \
         (the once-after reset clears only disconnected holders)"
    );
}

#[test]
fn despawn_subtree_destroys_shadow_root_unlike_destroy_entity() {
    // Contrast with `destroy_shadow_host_orphans_shadow_root`: a single
    // `destroy_entity(host)` leaves the shadow root alive (orphaned), but
    // `despawn_subtree` must tear the shadow root (and its shadow-tree
    // contents) out too, leaving no live remnant.
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let shadow_child = elem(&mut dom, "span");
    dom.append_child(sr, shadow_child);

    assert!(dom.despawn_subtree(root));

    assert!(!dom.contains(root));
    assert!(!dom.contains(host));
    assert!(
        !dom.contains(sr),
        "the shadow root entity must be despawned, not leaked"
    );
    assert!(!dom.contains(shadow_child));
}

#[test]
fn despawn_subtree_destroys_template_content_fragment() {
    // HTML §4.12.3: a `<template>`'s content fragment is detached (held only by
    // the `TemplateContents` component, never a light child), so the despawn
    // walk must reach it out-of-band — like a shadow root — or it leaks.
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let template = elem(&mut dom, "template");
    dom.append_child(root, template);
    let fragment = dom.attach_template_contents(template, NewNodeOwner::NONE);
    let content_child = elem(&mut dom, "span");
    dom.append_child(fragment, content_child);

    assert!(dom.despawn_subtree(root));

    assert!(!dom.contains(root));
    assert!(!dom.contains(template));
    assert!(
        !dom.contains(fragment),
        "the detached content fragment must be despawned, not leaked"
    );
    assert!(
        !dom.contains(content_child),
        "the fragment's contents must be torn down too"
    );
}

#[test]
fn adopt_rehomes_template_content_fragment() {
    // DOM §4.5 *adopt* step 3.4 (the template's adopting steps, HTML §4.12.3):
    // adopting a subtree re-homes the detached content fragment (and its
    // contents) with the template, else its `ownerDocument` keeps the old
    // document.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_node();
    let root = elem(&mut dom, "div");
    let template = elem(&mut dom, "template");
    dom.append_child(root, template);
    let fragment = dom.attach_template_contents(template, NewNodeOwner::NONE);
    let content_child = elem(&mut dom, "span");
    dom.append_child(fragment, content_child);

    dom.adopt(root, doc);

    // The contents re-home to the template contents' owner document of the
    // new document, not to the document itself (HTML §4.12.3 *adopting steps*,
    // C1 INV-C).
    let inert = dom.appropriate_template_contents_owner_document(doc);
    assert_eq!(dom.node_document(fragment), Some(inert));
    assert_eq!(dom.node_document(content_child), Some(inert));
}

#[test]
fn begin_detached_fragment_root_is_child_of_document() {
    // Regression guard for the append once sitting inside `debug_assert!`.
    // That defect only shows with debug assertions off, so this test catches
    // it under `cargo test --release`, not in the dev profile CI runs.
    let mut dom = EcsDom::new();
    let context = elem(&mut dom, "div");
    let (mut window, document, root) = dom.begin_detached_fragment(context);
    let build = window.dom();
    assert_eq!(build.get_parent(root), Some(document));
    // The property the link exists for: the strict rollback reclaims root and
    // everything built under it.
    let child = elem(build, "p");
    assert!(build.append_child(root, child));
    build.despawn_subtree(document);
    window.close();
    assert!(!dom.contains(document));
    assert!(!dom.contains(root));
    assert!(!dom.contains(child));
}

#[test]
fn despawn_subtree_is_event_free_even_on_a_connected_shadow_host() {
    // `despawn_subtree` is a raw structural teardown, not a DOM removal: it
    // suppresses dispatch for the whole walk. So tearing a *connected* subtree
    // — even one with a shadow host whose shadow root is destroyed ahead of the
    // host — fires no `MutationEvent`, hence no mis-ordered Remove that could
    // miss the shadow tree's `disconnectedCallback`s. Removal-with-events is
    // the DOM remove algorithm's responsibility, not this primitive's.
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct Recorder {
        count: Arc<AtomicUsize>,
    }
    impl crate::dom::MutationDispatcher for Recorder {
        fn dispatch(&mut self, _event: &crate::dom::MutationEvent<'_>, _dom: &mut EcsDom) {
            self.count.fetch_add(1, Ordering::SeqCst);
        }
    }

    let mut dom = EcsDom::new();
    // A `Document` ancestor makes the subtree connected (`is_connected` true),
    // so without suppression each `destroy_entity` would fire a Remove.
    let doc = dom.create_document_node();
    let root = elem(&mut dom, "div");
    dom.append_child(doc, root);
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let shadow_child = elem(&mut dom, "span");
    dom.append_child(sr, shadow_child);

    let count = Arc::new(AtomicUsize::new(0));
    dom.set_mutation_dispatcher(Box::new(Recorder {
        count: count.clone(),
    }));

    assert!(dom.despawn_subtree(root));

    assert_eq!(
        count.load(Ordering::SeqCst),
        0,
        "raw structural teardown fires no mutation events"
    );
    assert!(
        matches!(dom.dispatcher, DispatcherSlot::Installed(_)),
        "the dispatcher is restored after the teardown, not dropped"
    );
}

#[test]
fn despawn_subtree_tears_down_past_the_traversal_depth_cap() {
    // The shadow-inclusive descendant walker caps at `MAX_ANCESTOR_DEPTH`; a
    // teardown that inherited that cap would leak everything below it, breaking
    // the strict parser's "dom is pristine on failure" contract for a
    // maliciously deep fragment. `despawn_subtree` must reach every node.
    use crate::dom::MAX_ANCESTOR_DEPTH;

    let mut dom = EcsDom::new();
    let baseline = dom.world().len();
    // Build bottom-up — wrap the current top in a fresh parent each step — so
    // every `append_child` walks up from a parentless node (O(1)); a top-down
    // chain would re-walk the whole ancestor list per append (O(n²)).
    let deepest = elem(&mut dom, "div");
    let mut root = deepest;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        let parent = elem(&mut dom, "div");
        dom.append_child(parent, root);
        root = parent;
    }
    assert!(
        dom.contains(deepest),
        "the over-cap leaf exists pre-teardown"
    );

    assert!(dom.despawn_subtree(root));

    assert!(
        !dom.contains(deepest),
        "the node below the traversal depth cap is torn down, not leaked"
    );
    assert_eq!(
        dom.world().len(),
        baseline,
        "no entity in the over-deep subtree survives"
    );
}

#[test]
fn despawn_subtree_tears_down_past_the_breadth_cap() {
    // `children` / `children_iter` cap the *sibling* walk at
    // `MAX_ANCESTOR_DEPTH`; a teardown inheriting that cap would leak children
    // past it. `despawn_subtree` (via `child_list_uncapped`) must reach every
    // sibling, however wide.
    use crate::dom::MAX_ANCESTOR_DEPTH;

    let mut dom = EcsDom::new();
    let baseline = dom.world().len();
    let root = elem(&mut dom, "div");
    let mut last = root;
    for _ in 0..(MAX_ANCESTOR_DEPTH + 5) {
        last = elem(&mut dom, "span");
        dom.append_child(root, last); // O(1): links at the `last_child` pointer
    }
    assert_eq!(
        dom.child_list_uncapped(root).len(),
        MAX_ANCESTOR_DEPTH + 5,
        "the uncapped enumerator returns every child"
    );
    assert_eq!(
        dom.children(root).len(),
        MAX_ANCESTOR_DEPTH,
        "the capped enumerator truncates (contrast)"
    );

    assert!(dom.despawn_subtree(root));

    assert!(
        !dom.contains(last),
        "the child past the breadth cap is torn down, not leaked"
    );
    assert_eq!(
        dom.world().len(),
        baseline,
        "no wide sibling survives teardown"
    );
}

#[test]
fn despawn_subtree_bumps_only_the_external_parent_version() {
    // Per-node version propagation (`rev_version` walks all ancestors) is
    // suppressed during teardown so a deep subtree is not O(n²); the one
    // surviving live-tree effect is a single version bump on the root's
    // *external* parent, so live collections rooted at/above it invalidate.
    let mut dom = EcsDom::new();
    let outer = elem(&mut dom, "div");
    let root = elem(&mut dom, "section");
    dom.append_child(outer, root);
    let child = elem(&mut dom, "span");
    dom.append_child(root, child);

    let before = dom.inclusive_descendants_version(outer);
    assert!(dom.despawn_subtree(root));

    assert!(
        !dom.contains(root) && !dom.contains(child),
        "the subtree is torn down"
    );
    assert!(
        dom.inclusive_descendants_version(outer) > before,
        "the external parent's version is bumped so live collections invalidate"
    );
    assert!(
        dom.children(outer).is_empty(),
        "root is removed from the external parent's child list"
    );
}

#[test]
fn destroy_slot_clears_assignment() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);

    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.assigned_nodes(slot, false), vec![light]);
    dom.destroy_entity(slot);
    assert!(!dom.contains(slot));
    // Light child is still alive — just no longer assigned.
    assert!(dom.contains(light));
}

#[test]
fn destroy_assigned_node_leaves_no_dangling() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light = elem(&mut dom, "span");
    dom.append_child(host, light);

    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.assigned_nodes(slot, false), vec![light]);
    dom.destroy_entity(light);
    assert!(!dom.contains(light));
    assert!(dom.assigned_nodes(slot, false).is_empty());
}

#[test]
fn destroy_shadow_root_cleans_up_host() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert!(dom.world().get::<&ShadowHost>(host).is_ok());
    dom.destroy_entity(sr);
    // ShadowHost component should be removed from host.
    assert!(dom.world().get::<&ShadowHost>(host).is_err());
}

#[test]
fn destroy_host_cleans_up_shadow_root() {
    use crate::components::ShadowRoot;

    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert!(dom.world().get::<&ShadowRoot>(sr).is_ok());
    dom.destroy_entity(host);
    // ShadowRoot component should be removed from shadow root entity.
    assert!(dom.world().get::<&ShadowRoot>(sr).is_err());
}

#[test]
fn composed_children_fallback_after_shadow_root_destroy() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let light_child = elem(&mut dom, "span");
    dom.append_child(host, light_child);
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    // Before destroy: composed_children returns shadow tree (empty here).
    assert!(dom.composed_children(host).is_empty());
    dom.destroy_entity(sr);
    // After destroy: ShadowHost cleaned up, falls through to normal children.
    assert_eq!(dom.composed_children(host), vec![light_child]);
}

#[test]
fn hard_shadow_teardown_clears_surviving_slot() {
    for destroy_host in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let slot = elem(&mut dom, "slot");
        let light = elem(&mut dom, "span");
        assert!(dom.append_child(root, slot));
        assert!(dom.append_child(host, light));
        assert_eq!(dom.assigned_nodes(slot, false), vec![light]);
        assert!(dom.destroy_entity(if destroy_host { host } else { root }));
        assert!(dom.contains(slot) && dom.contains(light));
        assert!(dom.assigned_nodes(slot, false).is_empty());
        assert!(dom.destroy_entity(light));
        assert!(!dom.contains(light));
        assert!(dom.assigned_nodes(slot, false).is_empty());
    }
}

#[test]
fn hard_shadow_teardown_preserves_manual_intent_on_reattachment() {
    for destroy_host in [false, true] {
        let mut dom = EcsDom::new();
        let host = elem(&mut dom, "div");
        let init = || ShadowInit {
            slot_assignment: SlotAssignmentMode::Manual,
            ..Default::default()
        };
        let root = dom.attach_shadow_with_init(host, init()).unwrap();
        let wrapper = elem(&mut dom, "div");
        let slot = elem(&mut dom, "slot");
        let light = elem(&mut dom, "span");
        assert!(dom.append_child(root, wrapper));
        assert!(dom.append_child(wrapper, slot));
        assert!(dom.append_child(host, light));
        dom.slot_assign(slot, vec![light]).unwrap();
        assert_eq!(dom.assigned_nodes(slot, false), vec![light]);
        let (destroyed, changes) =
            dom.with_slot_changes(|dom| dom.destroy_entity(if destroy_host { host } else { root }));
        assert!(destroyed);
        assert_eq!(changes, vec![slot]);
        assert!(dom.assigned_nodes(slot, false).is_empty());

        let replacement = elem(&mut dom, "div");
        let root = dom.attach_shadow_with_init(replacement, init()).unwrap();
        assert!(dom.append_child(replacement, light));
        assert!(dom.append_child(root, wrapper));
        assert_eq!(dom.assigned_nodes(slot, false), vec![light]);
    }
}

#[test]
fn cached_element_ends_are_empty_in_despawn_capture() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "a");
    let mut children: Vec<_> = (0..16)
        .map(|_| dom.create_text_ownerless_fixture(" "))
        .collect();
    children.push(a);
    children.extend((0..16).map(|_| dom.create_text_ownerless_fixture(" ")));
    assert!(dom.insert_children_before(parent, &children, None));
    assert_eq!(dom.first_element_child(parent), Some(a));
    assert_eq!(dom.last_element_child(parent), Some(a));
    dom.set_before_despawn(|_, root| {
        Some(Box::new(move |dom| {
            assert_eq!(dom.first_element_child(root), None);
            assert_eq!(dom.last_element_child(root), None);
        }))
    });
    assert!(dom.destroy_entity(parent));
}
