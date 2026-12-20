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
