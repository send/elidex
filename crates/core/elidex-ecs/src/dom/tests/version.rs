use super::*;

#[test]
fn version_initial_zero() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert_eq!(dom.inclusive_descendants_version(e), 0);
}

#[test]
fn version_propagates_through_a_deep_detached_tree() {
    let mut dom = EcsDom::new();
    let leaf = elem(&mut dom, "div");
    let mut root = leaf;
    for _ in 0..10_002 {
        let parent = elem(&mut dom, "div");
        assert!(dom.append_child(parent, root));
        root = parent;
    }
    assert!(dom.is_ancestor_or_self(root, leaf));
    assert!(!dom.append_child(leaf, root));
    let before = dom.inclusive_descendants_version(root);
    dom.rev_version(leaf);
    assert!(dom.inclusive_descendants_version(root) > before);
    assert_eq!(
        dom.inclusive_descendants_version(root),
        dom.inclusive_descendants_version(leaf)
    );
    let below = elem(&mut dom, "div");
    assert!(dom.append_child(leaf, below));
    assert_eq!(dom.get_parent(below), Some(leaf));
}

#[test]
fn version_propagates_to_ancestors() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = elem(&mut dom, "html");
    dom.append_child(doc, html);
    let body = elem(&mut dom, "body");
    dom.append_child(html, body);

    // All got bumped during append_child
    let v_doc = dom.inclusive_descendants_version(doc);
    let v_html = dom.inclusive_descendants_version(html);
    let v_body = dom.inclusive_descendants_version(body);
    assert!(v_doc > 0);
    assert!(v_html > 0);

    // Now add a child to body — body, html, doc should all bump
    let div = elem(&mut dom, "div");
    dom.append_child(body, div);
    assert!(dom.inclusive_descendants_version(body) > v_body);
    assert!(dom.inclusive_descendants_version(html) > v_html);
    assert!(dom.inclusive_descendants_version(doc) > v_doc);
}

#[test]
fn version_propagates_to_doc_root() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = elem(&mut dom, "html");
    dom.append_child(doc, html);

    let v = dom.inclusive_descendants_version(doc);
    let child = elem(&mut dom, "p");
    dom.append_child(html, child);
    assert!(dom.inclusive_descendants_version(doc) > v);
}

#[test]
fn version_sibling_not_affected() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "p");
    dom.append_child(parent, a);
    dom.append_child(parent, b);

    let v_a = dom.inclusive_descendants_version(a);
    let v_b = dom.inclusive_descendants_version(b);

    // Add child to a — b should NOT be affected
    let c = elem(&mut dom, "em");
    dom.append_child(a, c);
    assert!(dom.inclusive_descendants_version(a) > v_a);
    assert_eq!(dom.inclusive_descendants_version(b), v_b);
}

#[test]
fn version_failed_mutation_no_rev() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");
    dom.append_child(parent, child);
    let v = dom.inclusive_descendants_version(parent);

    // Attempt to create a cycle — should fail, version should NOT bump
    let ok = dom.append_child(child, parent);
    assert!(!ok);
    assert_eq!(dom.inclusive_descendants_version(parent), v);
}

#[test]
fn version_tree_mutation_auto() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let v0 = dom.inclusive_descendants_version(parent);

    let child = elem(&mut dom, "span");
    dom.append_child(parent, child);
    let v1 = dom.inclusive_descendants_version(parent);
    assert!(v1 > v0);

    dom.remove_child(parent, child);
    let v2 = dom.inclusive_descendants_version(parent);
    assert!(v2 > v1);
}

#[test]
fn version_detached_node() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    // Detached node: rev_version still bumps its own version
    dom.rev_version(e);
    assert_eq!(dom.inclusive_descendants_version(e), 1);
}

#[test]
fn version_find_tree_root_connected() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = elem(&mut dom, "html");
    dom.append_child(doc, html);
    let body = elem(&mut dom, "body");
    dom.append_child(html, body);
    assert_eq!(dom.find_tree_root(body), doc);
}

#[test]
fn version_find_tree_root_detached() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert_eq!(dom.find_tree_root(e), e);
}

#[test]
fn tree_order_cmp_siblings() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "p");
    dom.append_child(parent, a);
    dom.append_child(parent, b);
    assert_eq!(dom.tree_order_cmp(a, b), std::cmp::Ordering::Less);
    assert_eq!(dom.tree_order_cmp(b, a), std::cmp::Ordering::Greater);
}

#[test]
fn tree_order_cmp_reaches_distant_siblings_in_both_directions() {
    use std::cmp::Ordering;
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let first = elem(&mut dom, "a");
    let last = elem(&mut dom, "b");
    let mut children = vec![first];
    children.extend((0..100_001).map(|_| dom.create_text_ownerless_fixture(" ")));
    children.push(last);
    assert!(dom.insert_children_before(parent, &children, None));
    assert_eq!(dom.tree_order_cmp(first, last), Ordering::Less);
    assert_eq!(dom.tree_order_cmp(last, first), Ordering::Greater);
}

#[test]
fn tree_order_cmp_ancestor_descendant() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let child = elem(&mut dom, "span");
    dom.append_child(parent, child);
    assert_eq!(dom.tree_order_cmp(parent, child), std::cmp::Ordering::Less);
    assert_eq!(
        dom.tree_order_cmp(child, parent),
        std::cmp::Ordering::Greater
    );
}

#[test]
fn tree_order_cmp_cousins() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "p");
    dom.append_child(root, a);
    dom.append_child(root, b);
    let a_child = elem(&mut dom, "em");
    let b_child = elem(&mut dom, "strong");
    dom.append_child(a, a_child);
    dom.append_child(b, b_child);
    assert_eq!(
        dom.tree_order_cmp(a_child, b_child),
        std::cmp::Ordering::Less
    );
}

#[test]
fn version_propagates_through_shadow_boundary() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(doc, host);
    let sr = dom
        .attach_shadow(host, crate::ShadowRootMode::Open)
        .unwrap();
    let shadow_child = elem(&mut dom, "p");
    dom.append_child(sr, shadow_child);

    let v_host = dom.inclusive_descendants_version(host);
    let v_doc = dom.inclusive_descendants_version(doc);

    // Mutate inside shadow tree — version should propagate through
    // ShadowRoot → host → doc.
    let grandchild = elem(&mut dom, "span");
    dom.append_child(shadow_child, grandchild);

    assert!(dom.inclusive_descendants_version(host) > v_host);
    assert!(dom.inclusive_descendants_version(doc) > v_doc);
}

#[test]
fn is_element_true() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert!(dom.is_element(e));
}

#[test]
fn is_element_false_text() {
    let mut dom = EcsDom::new();
    let t = dom.create_text_ownerless_fixture("hello");
    assert!(!dom.is_element(t));
}

#[test]
fn is_element_false_document() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    assert!(!dom.is_element(doc));
}

#[test]
fn version_bumped_by_set_attribute() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let body = elem(&mut dom, "body");
    dom.append_child(doc, body);
    let div = elem(&mut dom, "div");
    dom.append_child(body, div);

    let v_doc = dom.inclusive_descendants_version(doc);
    let v_body = dom.inclusive_descendants_version(body);
    let v_div = dom.inclusive_descendants_version(div);

    // First set on a fresh entity (no `Attributes` component yet) —
    // exercises the `insert_one(Attributes)` branch.
    assert!(dom.set_attribute(div, "class", "foo").did_set);
    assert!(dom.inclusive_descendants_version(div) > v_div);
    assert!(dom.inclusive_descendants_version(body) > v_body);
    assert!(dom.inclusive_descendants_version(doc) > v_doc);

    // Second set on the same entity — exercises the `&mut Attributes`
    // branch.  Must bump again so that downstream caches keyed against
    // an attribute-mutation-sensitive root never wedge to a stale value.
    let v_div2 = dom.inclusive_descendants_version(div);
    assert!(dom.set_attribute(div, "class", "bar").did_set);
    assert!(dom.inclusive_descendants_version(div) > v_div2);
}

#[test]
fn set_attribute_destroyed_entity_no_version_bump() {
    // `set_attribute` returns `false` and does NOT call `rev_version`
    // for destroyed entities — the doc-root version must therefore
    // remain unchanged across the failed call (matching the
    // "destroyed entities short-circuit" contract that
    // `remove_attribute` mirrors).
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    dom.append_child(doc, e);
    let v_doc = dom.inclusive_descendants_version(doc);

    dom.destroy_entity(e);
    let v_doc_after_destroy = dom.inclusive_descendants_version(doc);

    // remove_child during destroy_entity bumps doc; capture the
    // post-destroy baseline.
    assert!(!dom.set_attribute(e, "id", "x").did_set);
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc_after_destroy,
        "set_attribute on a destroyed entity must not bump version"
    );
    let _ = v_doc; // initial baseline retained for reference only
}

#[test]
fn remove_attribute_destroyed_entity_no_version_bump() {
    // Mirror of the set_attribute test: `remove_attribute` must
    // short-circuit before touching `rev_version` so unrelated
    // ancestors don't see a phantom mutation.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let e = elem(&mut dom, "div");
    dom.append_child(doc, e);

    dom.destroy_entity(e);
    let v_doc_after_destroy = dom.inclusive_descendants_version(doc);

    dom.remove_attribute(e, "id");
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc_after_destroy,
        "remove_attribute on a destroyed entity must not bump version"
    );
}

#[test]
fn set_attribute_non_element_no_version_bump_or_event() {
    // `set_attribute` (and `remove_attribute`) are Element-only at
    // the chokepoint: a non-Element entity (Document / Text /
    // Comment / ShadowRoot) never owns `Attributes`, and silently
    // accepting the call would cascade `rev_version` /
    // `MutationEvent::AttributeChange` to consumers that cannot
    // semantically own that mutation.
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let v_doc = dom.inclusive_descendants_version(doc);

    assert!(!dom.set_attribute(doc, "id", "x").did_set);
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc,
        "set_attribute on a non-Element (Document) must not bump version"
    );

    let text = dom.create_text_ownerless_fixture("t");
    dom.append_child(doc, text);
    let v_text = dom.inclusive_descendants_version(text);
    let v_doc_after_append = dom.inclusive_descendants_version(doc);

    assert!(!dom.set_attribute(text, "name", "y").did_set);
    assert_eq!(
        dom.inclusive_descendants_version(text),
        v_text,
        "set_attribute on a non-Element (Text) must not bump version"
    );
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc_after_append,
        "set_attribute on a non-Element (Text) must not propagate to ancestor"
    );
}

#[test]
fn remove_attribute_non_element_no_version_bump_or_event() {
    // Mirror of `set_attribute_non_element_no_version_bump_or_event`:
    // `remove_attribute` symmetric Element-only guard.  Without this
    // a stray remove on a non-Element would still bump version and
    // dispatch `MutationEvent::AttributeChange` to downstream
    // consumers (e.g. `BaseUrlMaintainer`).
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let v_doc = dom.inclusive_descendants_version(doc);

    dom.remove_attribute(doc, "id");
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc,
        "remove_attribute on a non-Element (Document) must not bump version"
    );

    let text = dom.create_text_ownerless_fixture("t");
    dom.append_child(doc, text);
    let v_text = dom.inclusive_descendants_version(text);
    let v_doc_after_append = dom.inclusive_descendants_version(doc);

    dom.remove_attribute(text, "name");
    assert_eq!(
        dom.inclusive_descendants_version(text),
        v_text,
        "remove_attribute on a non-Element (Text) must not bump version"
    );
    assert_eq!(
        dom.inclusive_descendants_version(doc),
        v_doc_after_append,
        "remove_attribute on a non-Element (Text) must not propagate to ancestor"
    );
}

#[test]
fn version_bumped_by_remove_attribute_even_when_absent() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let body = elem(&mut dom, "body");
    dom.append_child(doc, body);

    let v_doc = dom.inclusive_descendants_version(doc);

    // No `Attributes` component yet — `remove_attribute` is a logical
    // no-op on the attribute storage but must still bump version so
    // attribute-filtered caches converge to "no match" deterministically
    // (e.g. a `getElementsByName` cache populated before the no-op
    // removal must re-walk after it, since the cache invariant is
    // version-keyed, not attribute-mutation-keyed).
    let v_body = dom.inclusive_descendants_version(body);
    dom.remove_attribute(body, "name");
    assert!(dom.inclusive_descendants_version(body) > v_body);
    assert!(dom.inclusive_descendants_version(doc) > v_doc);

    // After a real attribute is set + removed, version must bump on
    // the remove leg too.
    assert!(dom.set_attribute(body, "id", "x").did_set);
    let v_body2 = dom.inclusive_descendants_version(body);
    dom.remove_attribute(body, "id");
    assert!(dom.inclusive_descendants_version(body) > v_body2);
}

/// The two world-wide counters share no edit: a generated node moves only
/// `generated_revision`, an authored one only `authored_revision`.
#[test]
fn an_edit_of_a_generated_node_advances_only_the_generated_revision() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let parent = elem(&mut dom, "div");
    assert!(dom.append_child(doc, parent));
    let generated = dom.create_text_ownerless_fixture("a");
    dom.world_mut()
        .insert_one(generated, crate::PseudoElementMarker::Before)
        .unwrap();
    let counters = |dom: &EcsDom| (dom.authored_revision(), dom.generated_revision());

    let (authored, edits) = counters(&dom);
    assert!(dom.append_child(parent, generated));
    let inserted = counters(&dom);
    assert_eq!(inserted.0, authored);
    assert!(inserted.1 > edits);
    assert!(dom.remove_child(parent, generated));
    let removed = counters(&dom);
    assert_eq!(removed.0, authored);
    assert!(removed.1 > inserted.1);

    let child = elem(&mut dom, "span");
    assert!(dom.append_child(parent, child));
    assert!(dom.authored_revision() > authored);
    assert_eq!(dom.generated_revision(), removed.1);
}
