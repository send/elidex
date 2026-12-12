use super::*;

#[test]
fn create_element_has_node_kind() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert_eq!(dom.node_kind(e), Some(NodeKind::Element));
}

#[test]
fn create_text_has_node_kind() {
    let mut dom = EcsDom::new();
    let t = dom.create_text_ownerless_fixture("hello");
    assert_eq!(dom.node_kind(t), Some(NodeKind::Text));
}

#[test]
fn create_document_has_node_kind() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    assert_eq!(dom.node_kind(doc), Some(NodeKind::Document));
}

#[test]
fn create_shadow_root_has_node_kind() {
    let mut dom = EcsDom::new();
    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.node_kind(sr), Some(NodeKind::DocumentFragment));
}

#[test]
fn create_document_fragment_has_node_kind() {
    let mut dom = EcsDom::new();
    let frag = dom.create_document_fragment_ownerless_fixture();
    assert_eq!(dom.node_kind(frag), Some(NodeKind::DocumentFragment));
}

#[test]
fn is_document_fragment_excludes_shadow_root() {
    // Codex PR387 R3 G1: a ShadowRoot is spawned with NodeKind::DocumentFragment
    // but is NOT an expandable fragment — `is_document_fragment` must return false
    // for it so the shared apply layer never expands/empties a shadow root.
    let mut dom = EcsDom::new();
    let frag = dom.create_document_fragment_ownerless_fixture();
    assert!(
        dom.is_document_fragment(frag),
        "a real fragment is expandable"
    );

    let host = elem(&mut dom, "div");
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    assert_eq!(dom.node_kind(sr), Some(NodeKind::DocumentFragment));
    assert!(
        !dom.is_document_fragment(sr),
        "a shadow root must NOT be treated as an expandable fragment"
    );
}

#[test]
fn create_comment_has_node_kind() {
    let mut dom = EcsDom::new();
    let c = dom.create_comment_ownerless_fixture("test comment");
    assert_eq!(dom.node_kind(c), Some(NodeKind::Comment));
    let data = dom.world().get::<&CommentData>(c).unwrap();
    assert_eq!(data.0, "test comment");
}

#[test]
fn create_document_type_has_node_kind() {
    let mut dom = EcsDom::new();
    let dt = dom.create_document_type("html", "", "", NewNodeOwner::NONE);
    assert_eq!(dom.node_kind(dt), Some(NodeKind::DocumentType));
    let data = dom.world().get::<&DocTypeData>(dt).unwrap();
    assert_eq!(data.name, "html");
}

#[test]
fn create_attribute_has_node_kind() {
    let mut dom = EcsDom::new();
    let a = dom.create_attribute("class", NewNodeOwner::NONE);
    assert_eq!(dom.node_kind(a), Some(NodeKind::Attribute));
    let data = dom.world().get::<&AttrData>(a).unwrap();
    assert_eq!(data.local_name, "class");
    assert!(data.owner_element.is_none());
}

#[test]
fn node_type_round_trip() {
    for kind in [
        NodeKind::Element,
        NodeKind::Attribute,
        NodeKind::Text,
        NodeKind::CdataSection,
        NodeKind::ProcessingInstruction,
        NodeKind::Comment,
        NodeKind::Document,
        NodeKind::DocumentType,
        NodeKind::DocumentFragment,
    ] {
        let nt = kind.node_type();
        let back = NodeKind::from_node_type(nt).unwrap();
        assert_eq!(kind, back, "round-trip failed for {kind:?} (nodeType={nt})");
    }
}

#[test]
fn from_node_type_invalid() {
    assert!(NodeKind::from_node_type(0).is_none());
    assert!(NodeKind::from_node_type(5).is_none());
    assert!(NodeKind::from_node_type(6).is_none());
    assert!(NodeKind::from_node_type(12).is_none());
    assert!(NodeKind::from_node_type(99).is_none());
}

#[test]
fn create_window_root_has_node_kind() {
    let mut dom = EcsDom::new();
    let w = dom.create_window_root();
    assert_eq!(dom.node_kind(w), Some(NodeKind::Window));
    // Window is not a Node per WHATWG — it carries no `TreeRelation`.
    assert!(dom.world().get::<&TreeRelation>(w).is_err());
    // And does not have a `nodeType`.
    assert_eq!(NodeKind::Window.node_type(), 0);
    assert!(NodeKind::from_node_type(0).is_none());
}

#[test]
fn worker_scope_entity_unambiguous_only() {
    // Worker-VM DOM: exactly one Worker entity → resolved.
    let mut dom = EcsDom::new();
    assert_eq!(
        dom.worker_scope_entity(),
        None,
        "empty DOM has no worker scope"
    );
    let scope = dom.create_worker_global_scope_root();
    assert_eq!(dom.worker_scope_entity(), Some(scope));

    // Main-VM-like DOM: many Worker entities → fails safe to None rather than
    // resolving to an arbitrary one (no silent misrouting).
    let mut main = EcsDom::new();
    main.create_worker_global_scope_root();
    main.create_worker_global_scope_root();
    assert_eq!(
        main.worker_scope_entity(),
        None,
        "multiple Worker entities must not resolve to an arbitrary one"
    );
}

#[test]
fn attributes_insertion_order() {
    let mut attrs = Attributes::default();
    attrs.set("c", "3");
    attrs.set("a", "1");
    attrs.set("b", "2");
    let keys = attrs.keys();
    assert_eq!(keys, vec!["c", "a", "b"]);
}

#[test]
fn attributes_keys_order() {
    let mut attrs = Attributes::default();
    attrs.set("z", "1");
    attrs.set("m", "2");
    attrs.set("a", "3");
    let pairs: Vec<_> = attrs.iter().collect();
    assert_eq!(pairs[0], (&"z".into(), &"1".into()));
    assert_eq!(pairs[1], (&"m".into(), &"2".into()));
    assert_eq!(pairs[2], (&"a".into(), &"3".into()));
}

#[test]
fn attributes_len() {
    let mut attrs = Attributes::default();
    assert_eq!(attrs.len(), 0);
    attrs.set("a", "1");
    assert_eq!(attrs.len(), 1);
    attrs.set("b", "2");
    assert_eq!(attrs.len(), 2);
}

#[test]
fn attributes_is_empty() {
    let attrs = Attributes::default();
    assert!(attrs.is_empty());
    let mut attrs2 = Attributes::default();
    attrs2.set("a", "1");
    assert!(!attrs2.is_empty());
}

#[test]
fn attributes_overwrite_preserves_order() {
    let mut attrs = Attributes::default();
    attrs.set("a", "1");
    attrs.set("b", "2");
    attrs.set("c", "3");
    // Overwrite "b" — should keep its position
    attrs.set("b", "updated");
    let keys = attrs.keys();
    assert_eq!(keys, vec!["a", "b", "c"]);
    assert_eq!(attrs.get("b"), Some(&"updated".into()));
}

#[test]
fn is_document_type_reads_node_kind_only() {
    let mut dom = EcsDom::new();
    let dt = dom.create_document_type("html", "", "", NewNodeOwner::NONE);
    assert!(dom.is_document_type(dt));
    let el = elem(&mut dom, "div");
    assert!(!dom.is_document_type(el));
    let t = dom.create_text_ownerless_fixture("x");
    assert!(!dom.is_document_type(t));
    // Kind-less entity carrying doctype payload is not a DocumentType.
    let kindless = dom.world_mut().spawn((DocTypeData {
        name: "html".to_string(),
        public_id: String::new(),
        system_id: String::new(),
    },));
    assert!(!dom.is_document_type(kindless));
}
