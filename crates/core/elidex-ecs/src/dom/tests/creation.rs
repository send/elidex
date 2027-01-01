use super::*;

#[test]
fn create_element() {
    let mut dom = EcsDom::new();
    let div = elem(&mut dom, "div");
    let tags = dom.query_by_tag("div");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0], div);
}

#[test]
fn create_text_node() {
    let mut dom = EcsDom::new();
    let text = dom.create_text_ownerless_fixture("Hello, world!");
    let content = dom.world().get::<&TextContent>(text).unwrap();
    assert_eq!(content.0, "Hello, world!");
}

#[test]
fn query_by_tag_multiple() {
    let mut dom = EcsDom::new();
    let _div1 = elem(&mut dom, "div");
    let _span = elem(&mut dom, "span");
    let _div2 = elem(&mut dom, "div");

    assert_eq!(dom.query_by_tag("div").len(), 2);
    assert_eq!(dom.query_by_tag("span").len(), 1);
    assert!(dom.query_by_tag("p").is_empty());
}

#[test]
fn text_node_as_child() {
    let mut dom = EcsDom::new();
    let parent = elem(&mut dom, "p");
    let text = dom.create_text_ownerless_fixture("Hello");

    dom.append_child(parent, text);

    assert_eq!(dom.children(parent), vec![text]);
    let content = dom.world().get::<&TextContent>(text).unwrap();
    assert_eq!(content.0, "Hello");
}

#[test]
fn contains_method() {
    let mut dom = EcsDom::new();
    let e = elem(&mut dom, "div");
    assert!(dom.contains(e));
    dom.destroy_entity(e);
    assert!(!dom.contains(e));
}

#[test]
fn attributes_accessors() {
    let mut attrs = Attributes::default();
    assert!(!attrs.contains("class"));
    assert_eq!(attrs.get("class"), None);

    attrs.set("class", "foo");
    assert!(attrs.contains("class"));
    assert_eq!(attrs.get("class").cloned(), Some("foo".into()));

    let old = attrs.set("class", "bar");
    assert_eq!(old, Some("foo".into()));
    assert_eq!(attrs.get("class").cloned(), Some("bar".into()));

    let removed = attrs.remove("class");
    assert_eq!(removed, Some("bar".into()));
    assert!(!attrs.contains("class"));
}

#[test]
fn ecs_dom_set_get_attribute_roundtrip() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    assert_eq!(dom.get_attribute(el, "id"), None);
    assert!(dom.set_attribute(el, "id", "main").did_set);
    assert_eq!(dom.get_attribute(el, "id"), Some("main".into()));
    // Second set overwrites in place.
    assert!(dom.set_attribute(el, "id", "hero").did_set);
    assert_eq!(dom.get_attribute(el, "id"), Some("hero".into()));
}

#[test]
fn ecs_dom_remove_attribute() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    assert!(dom.set_attribute(el, "class", "big").did_set);
    dom.remove_attribute(el, "class");
    assert_eq!(dom.get_attribute(el, "class"), None);
    // Removing a missing attribute is a silent no-op.
    dom.remove_attribute(el, "class");
    dom.remove_attribute(el, "not-set");
}

#[test]
fn ecs_dom_set_attribute_on_destroyed_entity_returns_false() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    dom.destroy_entity(el);
    assert!(!dom.set_attribute(el, "id", "lost").did_set);
}

#[test]
fn ecs_dom_with_attribute_present_missing_and_no_component() {
    fn copy_value(value: Option<&elidex_plugin::DomString>) -> Option<elidex_plugin::DomString> {
        value.cloned()
    }
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    let text = dom.create_text_ownerless_fixture("hello");
    // Element with no attributes yet → None for any key.
    assert_eq!(dom.with_attribute(el, "id", copy_value), None);
    // After set, with_attribute borrows the same value get_attribute clones.
    assert!(dom.set_attribute(el, "id", "main").did_set);
    let viewed = dom.with_attribute(el, "id", copy_value);
    assert_eq!(viewed, Some("main".into()));
    assert_eq!(viewed, dom.get_attribute(el, "id"));
    // Missing key on a component-bearing element → None.
    assert_eq!(dom.with_attribute(el, "absent", copy_value), None);
    // Entity without an Attributes component → None (text node).
    assert_eq!(dom.with_attribute(text, "id", copy_value), None);
}

#[test]
fn ecs_dom_has_attribute_matches_get_attribute_is_some() {
    let mut dom = EcsDom::new();
    let el = elem(&mut dom, "div");
    let text = dom.create_text_ownerless_fixture("hi");
    assert!(!dom.has_attribute(el, "id"));
    assert!(!dom.has_attribute(text, "id"));
    assert!(dom.set_attribute(el, "id", "main").did_set);
    assert!(dom.has_attribute(el, "id"));
    assert_eq!(
        dom.has_attribute(el, "id"),
        dom.get_attribute(el, "id").is_some()
    );
    assert!(!dom.has_attribute(el, "absent"));
}

#[test]
fn element_name_projects_exact_spelling_and_document_case() {
    let mut dom = EcsDom::new();
    let html = elem(&mut dom, "div");
    let svg = dom.create_element_ns(
        "linearGradient",
        crate::Namespace::Svg,
        Attributes::default(),
        crate::NewNodeOwner::ownerless_fixture(),
    );
    let text = dom.create_text_ownerless_fixture("hi");
    assert_eq!(
        dom.classify_known_element(html, |ns, tag| (ns, tag.to_owned())),
        Some((crate::Namespace::Html, "div".into()))
    );
    assert_eq!(
        dom.element_node_name(html)
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("DIV")
    );
    assert_eq!(
        dom.element_node_name(svg)
            .as_ref()
            .and_then(elidex_plugin::DomString::as_scalar),
        Some("linearGradient")
    );
    assert_eq!(dom.element_node_name(text), None);
}

#[test]
fn document_root_none_initially() {
    let dom = EcsDom::new();
    assert!(dom.document_root().is_none());
}

#[test]
fn document_root_set_by_create() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    assert_eq!(dom.document_root(), Some(root));
}

#[test]
fn a_new_document_root_replaces_the_earlier_one() {
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    assert!(dom.is_document_root(first));
    let second = dom.create_document_root();
    assert_eq!(dom.document_root(), Some(second));
    assert!(dom.is_document_root(second) && !dom.is_document_root(first));
}

#[test]
fn a_destroyed_document_is_not_the_root() {
    let mut dom = EcsDom::new();
    let first = dom.create_document_root();
    assert!(dom.destroy_entity(first));
    assert_eq!(dom.document_root(), None);
    let second = dom.create_document_root();
    assert_eq!(dom.document_root(), Some(second));
}

#[test]
fn a_copy_of_the_document_is_not_the_root() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    assert!(dom.append_child(root, html));
    let owner = dom.node_document_for_new_nodes(root);
    let deep = dom.clone_subtree(root, &mut Vec::new(), owner).unwrap();
    let shallow = dom.clone_node_shallow(root, owner).unwrap();
    assert!(!dom.is_document_root(deep) && !dom.is_document_root(shallow));
    assert_eq!(dom.document_root(), Some(root));
}
