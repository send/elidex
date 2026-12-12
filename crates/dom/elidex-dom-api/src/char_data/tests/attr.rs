use super::*;
use elidex_ecs::{AttrData, Attributes};
use elidex_script_session::{ComponentKind, DomApiErrorKind, JsObjectRef};

#[test]
fn create_attribute() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = CreateAttribute
        .invoke(
            doc,
            &[JsValue::String("Data-X".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));

    if let JsValue::ObjectRef(id) = result {
        let (entity, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap();
        let ad = dom.world().get::<&AttrData>(entity).unwrap();
        assert_eq!(ad.local_name, "data-x");
    }
}

#[test]
fn get_attribute_node_exists() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("class", "active");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    let mut session = SessionCore::new();

    let result = GetAttributeNode
        .invoke(
            div,
            &[JsValue::String("class".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));

    if let JsValue::ObjectRef(id) = result {
        let (entity, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(id))
            .unwrap();
        let ad = dom.world().get::<&AttrData>(entity).unwrap();
        assert_eq!(ad.local_name, "class");
        assert_eq!(ad.value, "active");
        assert_eq!(ad.owner_element, Some(div));
    }
}

#[test]
fn get_attribute_node_missing() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();

    let result = GetAttributeNode
        .invoke(
            div,
            &[JsValue::String("nonexistent".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn get_attribute_node_identity_cache() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("id", "test");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    let mut session = SessionCore::new();

    // First call creates and caches the Attr entity.
    let r1 = GetAttributeNode
        .invoke(div, &[JsValue::String("id".into())], &mut session, &mut dom)
        .unwrap();

    // Second call should return the same ObjectRef (same entity).
    let r2 = GetAttributeNode
        .invoke(div, &[JsValue::String("id".into())], &mut session, &mut dom)
        .unwrap();

    assert_eq!(r1, r2, "repeated getAttributeNode must return same entity");
}

#[test]
fn set_attribute_node() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let attr = dom.create_attribute("data-x", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "42".into();
    }
    let mut session = SessionCore::new();
    let attr_ref = session.get_or_create_wrapper(attr, ComponentKind::Element);

    SetAttributeNode
        .invoke(
            div,
            &[JsValue::ObjectRef(attr_ref.to_raw())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let attrs = dom.world().get::<&Attributes>(div).unwrap();
    assert_eq!(attrs.get("data-x"), Some(&"42".into()));

    let ad = dom.world().get::<&AttrData>(attr).unwrap();
    assert_eq!(ad.owner_element, Some(div));
}

#[test]
fn set_attribute_node_in_use_error() {
    let mut dom = EcsDom::new();
    let div1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    let div2 = dom.create_element_ownerless_fixture("div", Attributes::default());
    let attr = dom.create_attribute("data-x", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "42".into();
        ad.owner_element = Some(div1);
    }
    let mut session = SessionCore::new();
    let attr_ref = session.get_or_create_wrapper(attr, ComponentKind::Element);

    let result = SetAttributeNode.invoke(
        div2,
        &[JsValue::ObjectRef(attr_ref.to_raw())],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().kind,
        DomApiErrorKind::InUseAttributeError
    );
}

#[test]
fn remove_attribute_node() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("data-x", "42");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    let attr = dom.create_attribute("data-x", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "42".into();
        ad.owner_element = Some(div);
    }
    let mut session = SessionCore::new();
    let attr_ref = session.get_or_create_wrapper(attr, ComponentKind::Element);

    RemoveAttributeNode
        .invoke(
            div,
            &[JsValue::ObjectRef(attr_ref.to_raw())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let el_attrs = dom.world().get::<&Attributes>(div).unwrap();
    assert!(!el_attrs.contains("data-x"));

    let ad = dom.world().get::<&AttrData>(attr).unwrap();
    assert_eq!(ad.owner_element, None);
}

/// Codex #335 R5 F15 (attribute-node removal): removing a `style` Attr node
/// must route through the `EcsDom::remove_attribute` chokepoint so a
/// lazily-hydrated `InlineStyle` cache is invalidated. Mirrors the
/// `removeAttribute` handler fix for the Attr-node path.
#[test]
fn remove_attribute_node_style_invalidates_inline_style_cache() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("style", "color: red");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    // Simulate a prior `el.style.*` read that hydrated the cache.
    let mut style = elidex_ecs::InlineStyle::default();
    style.set("color", "red");
    dom.world_mut().insert_one(div, style).unwrap();

    let attr = dom.create_attribute("style", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "color: red".into();
        ad.owner_element = Some(div);
    }
    let mut session = SessionCore::new();
    let attr_ref = session.get_or_create_wrapper(attr, ComponentKind::Element);

    RemoveAttributeNode
        .invoke(
            div,
            &[JsValue::ObjectRef(attr_ref.to_raw())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    assert!(dom
        .world()
        .get::<&Attributes>(div)
        .map_or(true, |a| !a.contains("style")));
    assert!(
        dom.world().get::<&elidex_ecs::InlineStyle>(div).is_err(),
        "stale InlineStyle cache survived removeAttributeNode(style)"
    );
}

#[test]
fn attr_name() {
    let mut dom = EcsDom::new();
    let attr = dom.create_attribute("class", elidex_ecs::NewNodeOwner::ownerless_fixture());
    let mut session = SessionCore::new();
    let result = GetAttrName
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("class".into()));
}

#[test]
fn attr_value_get_set() {
    let mut dom = EcsDom::new();
    let attr = dom.create_attribute("class", elidex_ecs::NewNodeOwner::ownerless_fixture());
    let mut session = SessionCore::new();

    let result = GetAttrValue
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String(String::new().into()));

    SetAttrValue
        .invoke(
            attr,
            &[JsValue::String("active".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let result = GetAttrValue
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::String("active".into()));
}

#[test]
fn attr_value_syncs_to_owner() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("class", "old");
    let div = dom.create_element_ownerless_fixture("div", attrs);
    let attr = dom.create_attribute("class", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "old".into();
        ad.owner_element = Some(div);
    }
    let mut session = SessionCore::new();

    SetAttrValue
        .invoke(
            attr,
            &[JsValue::String("new".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let el_attrs = dom.world().get::<&Attributes>(div).unwrap();
    assert_eq!(el_attrs.get("class"), Some(&"new".into()));
}

#[test]
fn attr_owner_element() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let attr = dom.create_attribute("id", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.owner_element = Some(div);
    }
    let mut session = SessionCore::new();

    let result = GetOwnerElement
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert!(matches!(result, JsValue::ObjectRef(_)));
}

#[test]
fn attr_owner_element_null() {
    let mut dom = EcsDom::new();
    let attr = dom.create_attribute("id", elidex_ecs::NewNodeOwner::ownerless_fixture());
    let mut session = SessionCore::new();
    let result = GetOwnerElement
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

#[test]
fn attr_specified() {
    let mut dom = EcsDom::new();
    let attr = dom.create_attribute("id", elidex_ecs::NewNodeOwner::ownerless_fixture());
    let mut session = SessionCore::new();
    let result = GetAttrSpecified
        .invoke(attr, &[], &mut session, &mut dom)
        .unwrap();
    assert_eq!(result, JsValue::Bool(true));
}

#[test]
fn create_attribute_validates_name() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut session = SessionCore::new();
    let result = CreateAttribute.invoke(
        doc,
        &[JsValue::String("invalid name".into())],
        &mut session,
        &mut dom,
    );
    assert!(result.is_err());
}

#[test]
fn remove_attribute_node_wrong_owner() {
    let mut dom = EcsDom::new();
    let elem1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    let elem2 = dom.create_element_ownerless_fixture("span", Attributes::default());
    {
        let mut a1 = dom.world_mut().get::<&mut Attributes>(elem1).unwrap();
        a1.set("foo", "bar");
    }
    let mut session = SessionCore::new();
    session.get_or_create_wrapper(elem1, ComponentKind::Element);
    session.get_or_create_wrapper(elem2, ComponentKind::Element);

    let attr_result = GetAttributeNode
        .invoke(
            elem1,
            &[JsValue::String("foo".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();

    let result = RemoveAttributeNode.invoke(elem2, &[attr_result], &mut session, &mut dom);
    assert!(result.is_err());
}

#[test]
fn set_attribute_node_returns_null() {
    let mut dom = EcsDom::new();
    let elem = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();
    session.get_or_create_wrapper(elem, ComponentKind::Element);

    let attr = dom.create_attribute("foo", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "bar".into();
    }
    let attr_ref = session
        .get_or_create_wrapper(attr, ComponentKind::Element)
        .to_raw();

    let result = SetAttributeNode
        .invoke(
            elem,
            &[JsValue::ObjectRef(attr_ref)],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(result, JsValue::Null);
}

/// Codex #335 R6 F20: when the receiver is not a live Element,
/// `EcsDom::set_attribute` returns `false`; `setAttributeNode` must
/// surface that as an error and NOT mark the Attr as owned by a dead
/// receiver (mirrors `SetAttribute`'s `NotFoundError`).
#[test]
fn set_attribute_node_on_non_element_errors_without_owning() {
    let mut dom = EcsDom::new();
    // A Document node is a non-Element receiver: `set_attribute` short-
    // circuits to `false` for it.
    let doc = dom.create_document_root();
    let attr = dom.create_attribute("id", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "x".into();
    }
    let mut session = SessionCore::new();
    let attr_ref = session
        .get_or_create_wrapper(attr, ComponentKind::Element)
        .to_raw();

    let result =
        SetAttributeNode.invoke(doc, &[JsValue::ObjectRef(attr_ref)], &mut session, &mut dom);
    assert!(result.is_err());
    // Ownership must be untouched — no phantom success.
    let ad = dom.world().get::<&AttrData>(attr).unwrap();
    assert_eq!(ad.owner_element, None);
}

/// Codex #335 R9 F30: `removeAttributeNode` on a stale/non-Element receiver
/// (the Attr still recording it as owner) must error BEFORE detaching the
/// Attr from its owner — `remove_attribute` returns `()` and silently
/// no-ops, so the up-front receiver-liveness guard surfaces the error and
/// the recorded owner is left intact.
#[test]
fn remove_attribute_node_on_non_element_errors_without_detaching() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let attr = dom.create_attribute("id", elidex_ecs::NewNodeOwner::ownerless_fixture());
    {
        let mut ad = dom.world_mut().get::<&mut AttrData>(attr).unwrap();
        ad.value = "x".into();
        ad.owner_element = Some(doc);
    }
    let mut session = SessionCore::new();
    let attr_ref = session
        .get_or_create_wrapper(attr, ComponentKind::Element)
        .to_raw();

    let result =
        RemoveAttributeNode.invoke(doc, &[JsValue::ObjectRef(attr_ref)], &mut session, &mut dom);
    assert!(result.is_err());
    // The Attr must NOT have been detached from its recorded owner.
    let ad = dom.world().get::<&AttrData>(attr).unwrap();
    assert_eq!(ad.owner_element, Some(doc));
}

// ---- C0b U16 (red-first, §6.5): the Attr entity carries a node document —
// `CreateAttribute` creates it in `this` (DOM §4.5 `createAttribute`),
// `GetAttributeNode` in the element's, and an insertion re-homes the cached
// entity (DOM §4.5 *adopt* step 3.3.1). Base formulation (§6.5):
// `get_associated_document` stood for `node_document`. ----

fn attr_entity(result: &JsValue, session: &SessionCore) -> elidex_ecs::Entity {
    let JsValue::ObjectRef(id) = result else {
        panic!("expected ObjectRef, got {result:?}");
    };
    session
        .identity_map()
        .get(JsObjectRef::from_raw(*id))
        .unwrap()
        .0
}

#[test]
fn u16_attr_entity_node_document_follows_creation_and_adoption() {
    let mut dom = EcsDom::new();
    let d = dom.create_document_root();
    let x = dom.create_document_node();
    let mut session = SessionCore::new();
    let created = CreateAttribute
        .invoke(x, &[JsValue::String("a".into())], &mut session, &mut dom)
        .unwrap();
    let created = attr_entity(&created, &session);
    let mut attrs = Attributes::default();
    attrs.set("class", "c");
    let el = dom.create_element_with_owner("div", attrs, dom.node_document_for_new_nodes(x));
    let node = GetAttributeNode
        .invoke(
            el,
            &[JsValue::String("class".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    let cached = attr_entity(&node, &session);
    let in_x = (dom.node_document(created), dom.node_document(cached));
    assert!(dom.append_child(d, el));
    assert_eq!(
        [in_x.0, in_x.1, dom.node_document(cached)],
        [Some(x), Some(x), Some(d)],
        "CreateAttribute on X; GetAttributeNode on an element of X; the element appended under D"
    );
}

#[test]
fn attribute_node_preserves_units_on_replace_and_detach() {
    let mut dom = EcsDom::new();
    let elem = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();
    let attr = dom.create_attribute("x", elidex_ecs::NewNodeOwner::ownerless_fixture());
    let args = [JsValue::ObjectRef(
        session
            .get_or_create_wrapper(attr, ComponentKind::Element)
            .to_raw(),
    )];
    dom.set_attribute(
        elem,
        "x",
        elidex_plugin::DomString::from_units(vec![0xd800]),
    );
    SetAttrValue
        .invoke(
            attr,
            &[JsValue::String("\u{fffd}".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(
        SetAttributeNode
            .invoke(elem, &args, &mut session, &mut dom)
            .unwrap(),
        JsValue::Null
    );
    assert_eq!(dom.get_attribute(elem, "x"), Some("\u{fffd}".into()));
    let value = elidex_plugin::DomString::from_units(vec![
        0xd800, 38, 34, 160, 0xdc00, 0xd83d, 0xde00, 0xfffd, 0,
    ]);
    SetAttrValue
        .invoke(
            attr,
            &[JsValue::String(value.clone())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert_eq!(dom.get_attribute(elem, "x"), Some(value.clone()));
    assert_eq!(
        GetAttrValue
            .invoke(attr, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::String(value.clone())
    );
    RemoveAttributeNode
        .invoke(elem, &args, &mut session, &mut dom)
        .unwrap();
    assert_eq!(dom.get_attribute(elem, "x"), None);
    assert_eq!(
        GetAttrValue
            .invoke(attr, &[], &mut session, &mut dom)
            .unwrap(),
        JsValue::String(value)
    );
}

#[test]
fn attribute_key_detached_edit_and_reattachment() {
    use elidex_plugin::DomString;
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut session = SessionCore::new();
    let upper = DomString::from_units(vec![0x41, 0xd800]);
    let high = DomString::from_units(vec![0x61, 0xd800]);
    let replacement = "a\u{fffd}";
    dom.set_attribute(el, replacement, "sibling");
    let attr = CreateAttribute
        .invoke(doc, &[JsValue::String(upper)], &mut session, &mut dom)
        .unwrap();
    let JsValue::ObjectRef(id) = attr else {
        panic!()
    };
    let (node, _) = session
        .identity_map()
        .get(JsObjectRef::from_raw(id))
        .unwrap();
    assert_eq!(dom.world().get::<&AttrData>(node).unwrap().local_name, high);
    let args = [attr];
    SetAttributeNode
        .invoke(el, &args, &mut session, &mut dom)
        .unwrap();
    assert!(dom.has_attribute(el, &high));
    RemoveAttributeNode
        .invoke(el, &args, &mut session, &mut dom)
        .unwrap();
    assert_eq!(
        dom.world().get::<&AttrData>(node).unwrap().owner_element,
        None
    );
    SetAttrValue
        .invoke(
            node,
            &[JsValue::String("edited".into())],
            &mut session,
            &mut dom,
        )
        .unwrap();
    assert!(!dom.has_attribute(el, &high));
    SetAttributeNode
        .invoke(el, &args, &mut session, &mut dom)
        .unwrap();
    assert_eq!(dom.get_attribute(el, &high), Some("edited".into()));
    assert_eq!(dom.get_attribute(el, replacement), Some("sibling".into()));
}
