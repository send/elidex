//! Tests for `EcsDom::nodes_equal` + `compare_document_position` —
//! the WHATWG DOM §4.4 equality and position primitives that the
//! `elidex-dom-api` IsEqualNode / CompareDocumentPosition handlers
//! and the `elidex-js` VM-side natives delegate to.

use super::*;
use crate::dom::equality::{
    DOCUMENT_POSITION_CONTAINED_BY, DOCUMENT_POSITION_CONTAINS, DOCUMENT_POSITION_DISCONNECTED,
    DOCUMENT_POSITION_FOLLOWING, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC,
    DOCUMENT_POSITION_PRECEDING,
};

// ---------------------------------------------------------------------------
// nodes_equal
// ---------------------------------------------------------------------------

#[test]
fn nodes_equal_deep_tree_no_overflow() {
    // Pin the iterative-stack contract: a 5000-deep linked nesting
    // must not overflow the Rust call stack.  Recursion would crash
    // at ~2-3k on a default 8 MiB stack.
    let mut dom = EcsDom::new();
    let root_a = deep_tree_root(&mut dom, 5000);
    let root_b = deep_tree_root(&mut dom, 5000);
    assert!(dom.nodes_equal(root_a, root_b));
}

#[test]
fn nodes_equal_per_kind_branches() {
    let mut dom = EcsDom::new();
    // Element: same tag + same attrs (order-independent) -> equal
    let same_attrs_lhs = elem(&mut dom, "p");
    let same_attrs_rhs = elem(&mut dom, "p");
    assert!(dom.set_attribute(same_attrs_lhs, "id", "x").did_set);
    assert!(dom.set_attribute(same_attrs_lhs, "class", "y").did_set);
    assert!(dom.set_attribute(same_attrs_rhs, "class", "y").did_set);
    assert!(dom.set_attribute(same_attrs_rhs, "id", "x").did_set);
    assert!(dom.nodes_equal(same_attrs_lhs, same_attrs_rhs));

    // Element: differing attribute value -> not equal
    let differ_lhs = elem(&mut dom, "p");
    let differ_rhs = elem(&mut dom, "p");
    assert!(dom.set_attribute(differ_lhs, "id", "x").did_set);
    assert!(dom.set_attribute(differ_rhs, "id", "z").did_set);
    assert!(!dom.nodes_equal(differ_lhs, differ_rhs));

    // Element: differing tag -> not equal
    let p_node = elem(&mut dom, "p");
    let div_node = elem(&mut dom, "div");
    assert!(!dom.nodes_equal(p_node, div_node));

    // Text: same payload -> equal; different -> not equal
    let t1 = dom.create_text_ownerless_fixture("hello");
    let t2 = dom.create_text_ownerless_fixture("hello");
    let t3 = dom.create_text_ownerless_fixture("world");
    assert!(dom.nodes_equal(t1, t2));
    assert!(!dom.nodes_equal(t1, t3));

    // Comment: same payload -> equal; different -> not equal
    let c1 = dom.create_comment_ownerless_fixture("note");
    let c2 = dom.create_comment_ownerless_fixture("note");
    let c3 = dom.create_comment_ownerless_fixture("other");
    assert!(dom.nodes_equal(c1, c2));
    assert!(!dom.nodes_equal(c1, c3));

    // DocumentType: all 3 fields must match
    let dt1 = dom.create_document_type("html", "", "", NewNodeOwner::NONE);
    let dt2 = dom.create_document_type("html", "", "", NewNodeOwner::NONE);
    let dt3 = dom.create_document_type("html", "PUB", "", NewNodeOwner::NONE);
    assert!(dom.nodes_equal(dt1, dt2));
    assert!(!dom.nodes_equal(dt1, dt3));

    // DocumentFragment: payload-less, equal when children match
    let f1 = dom.create_document_fragment_ownerless_fixture();
    let f2 = dom.create_document_fragment_ownerless_fixture();
    assert!(dom.nodes_equal(f1, f2));
}

#[test]
fn nodes_equal_non_dom_entities_return_false() {
    // Pin Copilot R1 vLFr second leg: two bare entities without a
    // NodeKind component or DOM payload must NOT compare equal —
    // node_kind is None for both, and the per-kind
    // arms would otherwise no-op into a vacuous true.
    let mut dom = EcsDom::new();
    let bare_a = dom.world_mut().spawn(());
    let bare_b = dom.world_mut().spawn(());
    assert!(!dom.nodes_equal(bare_a, bare_b));
}

#[test]
fn nodes_equal_children_count_must_match() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    let span = elem(&mut dom, "span");
    let _ = dom.append_child(a, span);
    assert!(!dom.nodes_equal(a, b));
}

// ---------------------------------------------------------------------------
// compare_document_position
// ---------------------------------------------------------------------------

#[test]
fn compare_document_position_self_is_zero() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    assert_eq!(dom.compare_document_position(a, a), 0);
}

#[test]
fn compare_document_position_contains_and_contained_by() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "section");
    let child = elem(&mut dom, "p");
    let _ = dom.append_child(parent, child);
    // child.compareDocumentPosition(parent) -> CONTAINS|PRECEDING
    assert_eq!(
        dom.compare_document_position(child, parent),
        DOCUMENT_POSITION_CONTAINS | DOCUMENT_POSITION_PRECEDING
    );
    // parent.compareDocumentPosition(child) -> CONTAINED_BY|FOLLOWING
    assert_eq!(
        dom.compare_document_position(parent, child),
        DOCUMENT_POSITION_CONTAINED_BY | DOCUMENT_POSITION_FOLLOWING
    );
}

#[test]
fn compare_document_position_preceding_and_following_siblings() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "div");
    let a = elem(&mut dom, "span");
    let b = elem(&mut dom, "span");
    let _ = dom.append_child(parent, a);
    let _ = dom.append_child(parent, b);
    // a.compareDocumentPosition(b) -> FOLLOWING (b comes after a)
    assert_eq!(
        dom.compare_document_position(a, b),
        DOCUMENT_POSITION_FOLLOWING
    );
    // b.compareDocumentPosition(a) -> PRECEDING
    assert_eq!(
        dom.compare_document_position(b, a),
        DOCUMENT_POSITION_PRECEDING
    );
}

#[test]
fn compare_document_position_parent_child_xor_antisymmetric() {
    // Per WHATWG §4.4, parent.cmp(child) ^ child.cmp(parent) must
    // include both containment bits AND both directional bits — the
    // XOR equals (CONTAINS | CONTAINED_BY | PRECEDING | FOLLOWING)
    // = 0x1E.  Pins the invariant that swapping operands flips
    // CONTAINS↔CONTAINED_BY together with PRECEDING↔FOLLOWING.
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "section");
    let child = elem(&mut dom, "p");
    let _ = dom.append_child(parent, child);
    let pc = dom.compare_document_position(parent, child);
    let cp = dom.compare_document_position(child, parent);
    assert_eq!(
        pc ^ cp,
        DOCUMENT_POSITION_CONTAINS
            | DOCUMENT_POSITION_CONTAINED_BY
            | DOCUMENT_POSITION_PRECEDING
            | DOCUMENT_POSITION_FOLLOWING
    );
}

#[test]
fn compare_document_position_cousins_use_tree_order_cmp() {
    // Cousins = same-tree, neither ancestor of the other, different
    // depths.  Exercises the tree_order_cmp fallback (line ~196 in
    // equality.rs) which sibling tests don't reach.
    //
    //   root
    //   ├─ branch_a
    //   │   └─ leaf_a
    //   └─ branch_b
    //       └─ leaf_b
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "section");
    let branch_a = elem(&mut dom, "div");
    let leaf_a = elem(&mut dom, "p");
    let branch_b = elem(&mut dom, "div");
    let leaf_b = elem(&mut dom, "p");
    let _ = dom.append_child(root, branch_a);
    let _ = dom.append_child(branch_a, leaf_a);
    let _ = dom.append_child(root, branch_b);
    let _ = dom.append_child(branch_b, leaf_b);
    // leaf_a is in document order before leaf_b -> leaf_b FOLLOWS.
    assert_eq!(
        dom.compare_document_position(leaf_a, leaf_b),
        DOCUMENT_POSITION_FOLLOWING
    );
    assert_eq!(
        dom.compare_document_position(leaf_b, leaf_a),
        DOCUMENT_POSITION_PRECEDING
    );
}

#[test]
fn compare_document_position_disconnected_antisymmetric() {
    let mut dom = EcsDom::new();
    let a = elem(&mut dom, "div");
    let b = elem(&mut dom, "div");
    // No tree edges -> different roots -> DISCONNECTED|IMPL|...
    let ab = dom.compare_document_position(a, b);
    let ba = dom.compare_document_position(b, a);
    let mask = DOCUMENT_POSITION_DISCONNECTED | DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC;
    assert_eq!(ab & mask, mask);
    assert_eq!(ba & mask, mask);
    // Antisymmetric: PRECEDING ↔ FOLLOWING flip when operands swap
    assert_eq!(
        ab ^ ba,
        DOCUMENT_POSITION_PRECEDING | DOCUMENT_POSITION_FOLLOWING
    );
}

#[test]
fn compare_document_position_doctype_orphan_disconnected() {
    // DocumentType lives outside any tree by default — pin the
    // disconnected branch on a non-Element kind so the path covers
    // more than the Element-fixture case.
    let mut dom = EcsDom::new();
    let dt = dom.create_document_type("html", "", "", NewNodeOwner::NONE);
    let other = elem(&mut dom, "div");
    let cmp = dom.compare_document_position(dt, other);
    assert_eq!(
        cmp & DOCUMENT_POSITION_DISCONNECTED,
        DOCUMENT_POSITION_DISCONNECTED
    );
}
