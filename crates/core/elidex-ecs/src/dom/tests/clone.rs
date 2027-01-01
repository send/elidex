//! Tests for DOM node cloning and attribute copying.

use super::*;

#[test]
fn shallow_clone_has_an_independent_attribute_list() {
    let mut dom = EcsDom::new();
    let src = elem(&mut dom, "div");
    assert!(dom.set_attribute(src, "id", "hero").did_set);
    assert!(dom.set_attribute(src, "class", "big").did_set);
    let dst = dom
        .clone_node_shallow(src, dom.node_document_for_new_nodes(src))
        .unwrap();
    assert!(dom.set_attribute(src, "id", "changed").did_set);
    assert_eq!(dom.get_attribute(dst, "id"), Some("hero".into()));
    assert_eq!(dom.get_attribute(dst, "class"), Some("big".into()));
}

#[test]
fn shallow_clone_copies_text_payload() {
    let mut dom = EcsDom::new();
    let src = dom.create_text_ownerless_fixture("hello");
    let origin = elem(&mut dom, "div");
    dom.world_mut()
        .insert_one(src, crate::BackgroundOwner::before(origin))
        .unwrap();
    let dst = dom
        .clone_node_shallow(src, dom.node_document_for_new_nodes(src))
        .unwrap();
    assert_ne!(dst, src);
    assert!(dom.world().get::<&crate::BackgroundOwner>(dst).is_err());
    assert_eq!(dom.node_kind(dst), Some(NodeKind::Text));
    assert_eq!(dom.world().get::<&TextContent>(dst).unwrap().0, "hello");
    assert!(dom.world().get::<&CommentData>(dst).is_err());
}

#[test]
fn shallow_clone_copies_comment_payload() {
    let mut dom = EcsDom::new();
    let src = dom.create_comment_ownerless_fixture("note");
    let dst = dom
        .clone_node_shallow(src, dom.node_document_for_new_nodes(src))
        .unwrap();
    assert_ne!(dst, src);
    assert_eq!(dom.node_kind(dst), Some(NodeKind::Comment));
    assert_eq!(dom.world().get::<&CommentData>(dst).unwrap().0, "note");
    assert!(dom.world().get::<&TextContent>(dst).is_err());
}

#[test]
fn clone_subtree_shallow_root_has_no_parent() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "section");
    let src = elem(&mut dom, "div");
    assert!(dom.append_child(parent, src));
    let clone = dom
        .clone_subtree(src, &mut Vec::new(), dom.node_document_for_new_nodes(src))
        .expect("clone_subtree");
    assert!(dom.get_parent(clone).is_none());
    assert!(dom.get_next_sibling(clone).is_none());
    assert!(dom.get_prev_sibling(clone).is_none());
}

#[test]
fn clone_subtree_deep_copies_children_order() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "ul");
    let a = elem(&mut dom, "li");
    let b = elem(&mut dom, "li");
    let c = elem(&mut dom, "li");
    assert!(dom.set_attribute(a, "data", "1").did_set);
    assert!(dom.set_attribute(b, "data", "2").did_set);
    assert!(dom.set_attribute(c, "data", "3").did_set);
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));
    assert!(dom.append_child(root, c));

    let clone = dom
        .clone_subtree(root, &mut Vec::new(), dom.node_document_for_new_nodes(root))
        .expect("clone_subtree");
    let kids = dom.children(clone);
    assert_eq!(kids.len(), 3);
    let values: Vec<_> = kids
        .iter()
        .map(|&e| dom.get_attribute(e, "data").expect("cloned attr"))
        .collect();
    assert_eq!(values, vec!["1", "2", "3"]);
    // Clone children are distinct entities from originals.
    assert!(!kids.iter().any(|&e| e == a || e == b || e == c));
}

#[test]
fn clone_subtree_on_destroyed_src_returns_none() {
    // The returned handle must never alias the original.  Prior to
    // the Option return type, a destroyed `src` echoed back as the
    // "clone", which let JS callers observe a node that was already
    // despawned.
    let mut dom = EcsDom::new();
    let src = elem(&mut dom, "div");
    dom.destroy_entity(src);
    assert_eq!(
        dom.clone_subtree(src, &mut Vec::new(), dom.node_document_for_new_nodes(src)),
        None
    );
}

#[test]
fn clone_subtree_skips_shadow_root() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let _shadow = dom
        .attach_shadow(host, ShadowRootMode::Open)
        .expect("attach_shadow");
    // Light-tree child that must be cloned.
    let light = elem(&mut dom, "span");
    assert!(dom.append_child(host, light));

    let clone = dom
        .clone_subtree(host, &mut Vec::new(), dom.node_document_for_new_nodes(host))
        .expect("clone_subtree");
    // The clone has no shadow root component itself.
    assert!(dom.get_shadow_root(clone).is_none());
    // Light child was cloned.
    let kids = dom.children(clone);
    assert_eq!(kids.len(), 1);
    assert!(dom.matches_element_name(kids[0], crate::ElementNameQuery::Html("span")));
}

// -----------------------------------------------------------------------
// Clone-policy copy-set (see the tree_clone module-level table):
// intrinsic copy (Namespace) + derived copy (InlineStyle / IframeData)
// + deliberate non-copy (ElementState) + src↔dst pairs exposure.
// -----------------------------------------------------------------------

#[test]
fn clone_shallow_copies_namespace_inline_style_iframe_data() {
    use crate::components::{ElementState, IframeData, InlineStyle};
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("style", "color: red");
    let src = dom.create_element_ns("my-foo", Namespace::Svg, attrs, NewNodeOwner::NONE);
    let mut style = InlineStyle::default();
    style.set("color", "red");
    dom.world_mut().insert_one(src, style).unwrap();
    dom.world_mut()
        .insert_one(src, IframeData::default())
        .unwrap();
    dom.world_mut()
        .insert_one(src, ElementState::default())
        .unwrap();

    let clone = dom
        .clone_node_shallow(src, dom.node_document_for_new_nodes(src))
        .expect("clone_node_shallow");
    // Intrinsic copy: foreign namespace survives the clone ("clone a
    // single node" step 2.4 passes the source namespace).
    assert_eq!(dom.namespace_of(clone), Namespace::Svg);
    // Derived copy (src-parity): InlineStyle and IframeData ride along
    // with the copied Attributes.
    assert_eq!(
        dom.world()
            .get::<&InlineStyle>(clone)
            .expect("InlineStyle copied")
            .get("color"),
        Some("red")
    );
    assert!(dom.world().get::<&IframeData>(clone).is_ok());
    // Deliberate non-copy: interaction state never crosses a clone.
    assert!(
        dom.world().get::<&ElementState>(clone).is_err(),
        "ElementState must not be copied (clone-policy non-copy row)"
    );
}

#[test]
fn clone_subtree_pairs_cover_every_node_root_first() {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let child_a = elem(&mut dom, "span");
    let child_b = elem(&mut dom, "p");
    let grandchild = dom.create_text_ownerless_fixture("hi");
    assert!(dom.append_child(root, child_a));
    assert!(dom.append_child(root, child_b));
    assert!(dom.append_child(child_b, grandchild));

    let mut pairs = Vec::new();
    let clone = dom
        .clone_subtree(root, &mut pairs, dom.node_document_for_new_nodes(root))
        .expect("clone_subtree");
    // Completeness: one pair per cloned node, root first.
    assert_eq!(pairs.len(), 4);
    assert_eq!(pairs[0], (root, clone));
    // Mapping fidelity: every pair's two sides agree on TagType (or
    // both lack one, for the Text node).
    for (s, d) in &pairs {
        let src_tag = dom.classify_known_element(*s, |ns, name| (ns, name.to_owned()));
        let dst_tag = dom.classify_known_element(*d, |ns, name| (ns, name.to_owned()));
        assert_eq!(src_tag, dst_tag);
        assert_ne!(s, d, "pair must map source to a fresh entity");
    }
}

#[test]
fn clone_node_shallow_and_subtree_return_none_for_kindless_source() {
    // A source without a `NodeKind` is not a DOM node: no clone is made and
    // `pairs` is left untouched (no kind is inferred from `TagType`).
    let mut dom = EcsDom::new();
    let src = dom
        .world_mut()
        .spawn((crate::malformed_tag_fixture("div"), TreeRelation::default()));
    assert_eq!(dom.node_kind(src), None);
    let sentinel = elem(&mut dom, "p");
    let mut pairs = vec![(sentinel, sentinel)];
    let owner = dom.node_document_for_new_nodes(src);
    assert_eq!(dom.clone_subtree(src, &mut pairs, owner), None);
    assert_eq!(pairs, vec![(sentinel, sentinel)]);
    let owner = dom.node_document_for_new_nodes(src);
    assert_eq!(dom.clone_node_shallow(src, owner), None);
}

#[test]
fn clone_takes_over_only_that_a_script_has_started() {
    use crate::ScriptState;
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    for (state, expected) in [
        (ScriptState::started(), Some(ScriptState::started())),
        (ScriptState::parsed_in(document), None),
    ] {
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        let script = dom.create_element_ownerless_fixture("script", Attributes::default());
        assert!(dom.append_child(parent, script));
        dom.world_mut().insert_one(script, state).unwrap();
        let owner = dom.node_document_for_new_nodes(parent);
        let clone = dom.clone_subtree(parent, &mut Vec::new(), owner).unwrap();
        let script = dom.children(clone)[0];
        let state = dom.world().get::<&ScriptState>(script).ok();
        assert_eq!(state.as_deref(), expected.as_ref());
    }
}
