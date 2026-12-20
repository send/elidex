use super::*;
use elidex_ecs::{Attributes, Namespace, NewNodeOwner};

#[test]
fn auto_button_type_and_kind_diverge_only_for_suppressed_auto() {
    let mut dom = EcsDom::new();
    let b = dom.create_element_ownerless_fixture("button", Attributes::default());
    let _ = dom.set_attribute(b, "command", "");
    for (raw, kind, keyword) in [
        ("SuBmiT", FormControlKind::SubmitButton, "submit"),
        ("ReSeT", FormControlKind::ResetButton, "reset"),
        ("BUTTON", FormControlKind::Button, "button"),
        ("", FormControlKind::SubmitButton, "button"),
        (" submit ", FormControlKind::SubmitButton, "button"),
        ("bogus", FormControlKind::SubmitButton, "button"),
    ] {
        let _ = dom.set_attribute(b, "type", raw);
        assert_eq!(
            FormControlKind::from_tag_and_type_attr("button", Some(raw)),
            Some(kind)
        );
        assert_eq!(button_type_keyword(&dom, b), keyword);
        assert_eq!(is_submit_button(&dom, b), keyword == "submit");
    }
    let invalid = DomString::from_units(vec![0xd800]);
    let _ = dom.set_attribute(b, "type", invalid.clone());
    assert_eq!(button_type_keyword(&dom, b), "button");
    let _ = dom.remove_attribute(b, "command");
    assert_eq!(button_type_keyword(&dom, b), "submit");
    assert_eq!(dom.get_attribute(b, "type"), Some(invalid));
}

#[test]
fn auto_button_status_rejects_unrelated_entities_even_with_submit_state() {
    let mut dom = EcsDom::new();
    for (tag, namespace) in [
        ("button", Namespace::Svg),
        ("input", Namespace::Svg),
        ("div", Namespace::Html),
    ] {
        let mut attrs = Attributes::default();
        attrs.set("type", "submit");
        let state = FormControlState::from_element("input", &attrs).unwrap();
        let entity =
            dom.create_element_ns(tag, namespace, attrs, NewNodeOwner::ownerless_fixture());
        dom.world_mut().insert_one(entity, state).unwrap();
        assert!(!is_submit_button(&dom, entity));
    }
}
