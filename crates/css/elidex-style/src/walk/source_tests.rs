use super::*;
use elidex_ecs::Attributes;

#[test]
fn shadow_css_joins_units_before_projection() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let style = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(root, style));
    for unit in [0xd83d, 0xde00, 0xd800] {
        let text =
            dom.create_text_ownerless_fixture(elidex_plugin::DomString::from_units(vec![unit]));
        assert!(dom.append_child(style, text));
    }
    assert_eq!(collect_shadow_styles(&dom, root, &mut 0), "😀�");
}

#[test]
fn shadow_css_preserves_source_order_across_nested_containers() {
    let mut dom = EcsDom::new();
    let mut nested = dom.create_element_ownerless_fixture("div", Attributes::default());
    let first = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(nested, first));
    let text = dom.create_text_ownerless_fixture("a{}");
    assert!(dom.append_child(first, text));
    for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(parent, nested));
        nested = parent;
    }
    let last = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(nested, last));
    let text = dom.create_text_ownerless_fixture("b{}");
    assert!(dom.append_child(last, text));
    let mut bytes = 0;
    assert_eq!(collect_shadow_styles(&dom, nested, &mut bytes), "a{}b{}");
    assert_eq!(bytes, 6);
}
