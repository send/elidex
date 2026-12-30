use super::*;

// -----------------------------------------------------------------------
// IsConnected
// -----------------------------------------------------------------------

#[test]
fn is_connected_true() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);

    let r = IsConnected
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(true));
}

#[test]
fn is_connected_false() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());

    let r = IsConnected
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(false));
}

#[test]
fn is_connected_detached() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    dom.remove_child(doc, div);

    let r = IsConnected
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(false));
}

// -----------------------------------------------------------------------
// GetRootNode
// -----------------------------------------------------------------------

#[test]
fn get_root_node_connected() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    wrap(doc, &mut session);

    let r = GetRootNode
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::ObjectRef(ref_id) = r {
        let (root, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(ref_id))
            .unwrap();
        assert_eq!(root, doc);
    } else {
        panic!("expected ObjectRef");
    }
}

#[test]
fn get_root_node_detached() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(div, child);

    let r = GetRootNode
        .invoke(child, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::ObjectRef(ref_id) = r {
        let (root, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(ref_id))
            .unwrap();
        assert_eq!(root, div);
    } else {
        panic!("expected ObjectRef");
    }
}

// -----------------------------------------------------------------------
// GetRootNode — composed support (M5)
// -----------------------------------------------------------------------

#[test]
fn get_root_node_non_composed_default() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    wrap(div, &mut session);

    let result = GetRootNode
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn get_root_node_composed_true() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, host);
    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    let result = GetRootNode
        .invoke(inner, &[JsValue::Bool(true)], &mut session, &mut dom)
        .unwrap();
    // Composed root should cross shadow boundary and reach the document.
    if let JsValue::ObjectRef(ref_id) = result {
        let (root, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(ref_id))
            .unwrap();
        assert_eq!(root, doc);
    } else {
        panic!("expected ObjectRef");
    }
}

#[test]
fn get_root_node_non_composed_stops_at_shadow() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, host);
    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    let result = GetRootNode
        .invoke(inner, &[JsValue::Bool(false)], &mut session, &mut dom)
        .unwrap();
    // Non-composed root should stop at the shadow root.
    if let JsValue::ObjectRef(ref_id) = result {
        let (root, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(ref_id))
            .unwrap();
        assert_eq!(root, sr);
    } else {
        panic!("expected ObjectRef");
    }
}

// -----------------------------------------------------------------------
// OwnerDocument
// -----------------------------------------------------------------------

#[test]
fn owner_document_element() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let div = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(doc),
    );
    dom.append_child(doc, div);
    wrap(doc, &mut session);

    let r = OwnerDocument
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    if let JsValue::ObjectRef(ref_id) = r {
        let (owner, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(ref_id))
            .unwrap();
        assert_eq!(owner, doc);
    } else {
        panic!("expected ObjectRef");
    }
}

#[test]
fn owner_document_doc_null() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();

    let r = OwnerDocument
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Null);
}

// -----------------------------------------------------------------------
// OwnerDocument — disconnected nodes (H5)
// -----------------------------------------------------------------------

#[test]
fn owner_document_orphan() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    wrap(doc, &mut session);
    let div = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(doc),
    );
    // div is created in doc and never appended: its node document is doc.
    wrap(div, &mut session);

    let result = OwnerDocument
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    let JsValue::ObjectRef(ref_id) = result else {
        panic!("expected ObjectRef");
    };
    let (owner, _) = session
        .identity_map()
        .get(JsObjectRef::from_raw(ref_id))
        .unwrap();
    assert_eq!(owner, doc);
}

#[test]
fn owner_document_null_for_document() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    wrap(doc, &mut session);

    let result = OwnerDocument
        .invoke(doc, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

// -----------------------------------------------------------------------
// IsSameNode
// -----------------------------------------------------------------------

#[test]
fn is_same_node_true() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    wrap(div, &mut session);

    let r = IsSameNode
        .invoke(
            div,
            &[obj_ref_arg(div, &mut session)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(r, JsValue::Bool(true));
}

#[test]
fn is_same_node_false() {
    let (mut dom, mut session) = setup();
    let a = dom.create_element_ownerless_fixture("div", Attributes::default());
    let b = dom.create_element_ownerless_fixture("div", Attributes::default());
    wrap(a, &mut session);
    wrap(b, &mut session);

    let r = IsSameNode
        .invoke(a, &[obj_ref_arg(b, &mut session)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(false));
}

#[test]
fn is_same_node_null() {
    let (mut dom, mut session) = setup();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());

    let r = IsSameNode
        .invoke(div, &[JsValue::Null], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(false));
}

// -----------------------------------------------------------------------
// IsEqualNode
// -----------------------------------------------------------------------

#[test]
fn is_equal_node_true() {
    let (mut dom, mut session) = setup();
    let mut attrs = Attributes::default();
    attrs.set("id", "x");
    let a = dom.create_element_ownerless_fixture("div", attrs.clone());
    let t1 = dom.create_text_ownerless_fixture("hello");
    dom.append_child(a, t1);

    let b = dom.create_element_ownerless_fixture("div", attrs);
    let t2 = dom.create_text_ownerless_fixture("hello");
    dom.append_child(b, t2);

    wrap(a, &mut session);
    wrap(b, &mut session);

    let r = IsEqualNode
        .invoke(a, &[obj_ref_arg(b, &mut session)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(true));
}

#[test]
fn is_equal_node_false() {
    let (mut dom, mut session) = setup();
    let a = dom.create_element_ownerless_fixture("div", Attributes::default());
    let b = dom.create_element_ownerless_fixture("span", Attributes::default());
    wrap(a, &mut session);
    wrap(b, &mut session);

    let r = IsEqualNode
        .invoke(a, &[obj_ref_arg(b, &mut session)], &mut session, &mut dom)
        .unwrap();
    assert_eq!(r, JsValue::Bool(false));
}

// ---- C0b U15 (red-first, §6.5): the getter has no `document_root()`
// fallback — an element whose node document was destroyed reads null even
// with a bound document present (DOM §4.4 `ownerDocument`). ----
#[test]
fn u15_owner_document_of_element_whose_document_was_destroyed_is_null() {
    let (mut dom, mut session) = setup();
    let _bound = dom.create_document_root();
    let gone = dom.create_document_node();
    let div = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(gone),
    );
    assert!(dom.destroy_entity(gone));
    wrap(div, &mut session);
    let result = OwnerDocument
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::Null), "got {result:?}");
}

#[test]
fn u15_control_live_stamp_reads_its_document() {
    let (mut dom, mut session) = setup();
    let _bound = dom.create_document_root();
    let other = dom.create_document_node();
    let div = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(other),
    );
    wrap(div, &mut session);
    let result = OwnerDocument
        .invoke(div, &[], &mut session, &mut dom)
        .unwrap();
    let JsValue::ObjectRef(id) = result else {
        panic!("expected ObjectRef, got {result:?}");
    };
    let (owner, _) = session
        .identity_map()
        .get(JsObjectRef::from_raw(id))
        .unwrap();
    assert_eq!(owner, other);
}

#[test]
fn deep_tree_connection_and_root_handlers_agree() {
    let (mut dom, mut session) = setup();
    let doc = dom.create_document_root();
    let leaf = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut top = leaf;
    for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(parent, top));
        top = parent;
    }
    assert!(dom.append_child(doc, top));
    assert!(dom.is_connected(leaf));
    let connected = IsConnected
        .invoke(leaf, &[], &mut session, &mut dom)
        .unwrap();
    let roots = [false, true].map(|composed| {
        let JsValue::ObjectRef(id) = GetRootNode
            .invoke(leaf, &[JsValue::Bool(composed)], &mut session, &mut dom)
            .unwrap()
        else {
            panic!("expected a root")
        };
        session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap()
            .0
    });
    assert_eq!((connected, roots), (JsValue::Bool(true), [doc, doc]));
}
