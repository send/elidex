//! The entries of the controls that a form owns (HTML §4.10.22.4).

use super::*;
use elidex_ecs::{Attributes, EcsDom};

fn make_form_with_input(dom: &mut EcsDom, name: &str, value: &str) -> (Entity, Entity) {
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("name", name);
    attrs.set("value", value);
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    (form, input)
}

#[test]
fn collect_form_data_basic() {
    let mut dom = EcsDom::new();
    let (form, _) = make_form_with_input(&mut dom, "q", "hello");
    let data = collect_form_data(&dom, form);
    // This text input has no dirname. HTML §4.10.22.4 step 5.11 would
    // require a second entry immediately after q for a nonempty dirname.
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].name, "q");
    assert_eq!(data[0].value, "hello");
}

#[test]
fn collect_form_data_file_does_not_submit_value_attribute() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "file");
    attrs.set("name", "f");
    attrs.set("value", "secret");
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    assert_eq!(fcs.kind, FormControlKind::File);
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);

    let data = collect_form_data(&dom, form);
    assert_eq!(
        data.len(),
        1,
        "file control still produces an (empty-file) entry"
    );
    assert_eq!(data[0].name, "f");
    assert_eq!(
        data[0].value, "",
        "file submission is the empty selected-files list, not the stale `value` attribute"
    );
}

#[test]
fn collect_form_data_skips_disabled() {
    // This direct child exercises only the disabled condition in HTML
    // §4.10.22.4 step 5.1.
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("name", "q");
    attrs.set("disabled", "");
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let data = collect_form_data(&dom, form);
    assert!(data.is_empty());
}

#[test]
fn collect_form_data_skips_unnamed() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let attrs = Attributes::default();
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let data = collect_form_data(&dom, form);
    assert!(data.is_empty());
}

#[test]
fn checkbox_only_submitted_when_checked() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("name", "agree");
    let cb = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(cb, fcs);
    let _ = dom.append_child(form, cb);

    // Unchecked — not submitted.
    assert!(collect_form_data(&dom, form).is_empty());

    // Check it.
    if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(cb) {
        fcs.checked = true;
    }
    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value, "on");
}

#[test]
fn checkbox_submits_value_content_attribute_not_stale_live_value() {
    // HTML §4.10.22.4 step 5.7: a checkbox submits the value of its
    // `value` content attribute, NOT the live value (step 5.10's "value of
    // the field element", used for text inputs). A dirty value-mode →
    // checkbox/default-on type change decouples the two — the live value
    // is frozen by the dirty flag while the default/on IDL setter updates
    // the content attribute — so submission must follow the content
    // attribute to stay consistent with the IDL `value` getter.
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("name", "c");
    attrs.set("value", "secret"); // the `value` content attribute
    let cb = dom.create_element_ownerless_fixture("input", attrs.clone());
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    fcs.checked = true;
    // Diverge the live value from the content attribute (the dirty-frozen
    // live value a default/on type change would leave behind).
    fcs.value = "abc".into();
    let _ = dom.world_mut().insert_one(cb, fcs);
    let _ = dom.append_child(form, cb);

    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(
        data[0].value, "secret",
        "checkbox submits the `value` content attribute, not the stale live value"
    );
}

#[test]
fn checkbox_present_empty_value_attribute_submits_empty_not_on() {
    // HTML §4.10.22.4 step 5.7: a present-but-empty `value=""` is a
    // *specified* attribute, so it submits "" — NOT the "on" fallback
    // (which applies only when the attribute is absent).
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("name", "c");
    attrs.set("value", ""); // explicitly present, empty
    let cb = dom.create_element_ownerless_fixture("input", attrs.clone());
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    fcs.checked = true;
    let _ = dom.world_mut().insert_one(cb, fcs);
    let _ = dom.append_child(form, cb);

    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(
        data[0].value, "",
        "a present-but-empty value attribute submits empty, not 'on'"
    );
}

#[test]
fn radio_submitted_when_checked() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "radio");
    attrs.set("name", "color");
    attrs.set("value", "red");
    let r = dom.create_element_ownerless_fixture("input", attrs.clone());
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    fcs.checked = true;
    let _ = dom.world_mut().insert_one(r, fcs);
    let _ = dom.append_child(form, r);
    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value, "red");
}

#[test]
fn buttons_not_submitted() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "submit");
    attrs.set("name", "btn");
    let btn = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(btn, fcs);
    let _ = dom.append_child(form, btn);
    let data = collect_form_data(&dom, form);
    assert!(data.is_empty());
}

#[test]
fn password_submitted() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "password");
    attrs.set("name", "pw");
    attrs.set("value", "secret");
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value, "secret");
}

#[test]
fn hidden_input_is_submittable() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "hidden");
    attrs.set("name", "csrf");
    attrs.set("value", "token123");
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let data = collect_form_data(&dom, form);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].name, "csrf");
    assert_eq!(data[0].value, "token123");
}

#[test]
fn a_select_has_an_entry_for_each_selected_enabled_option() {
    let on: &[&str] = &["selected"];
    let off: &[&str] = &["selected", "disabled"];
    for (attributes, options, expected) in [
        (&["multiple"][..], &[on, &[], on, off][..], &["0", "2"][..]),
        (&[], &[&[], on], &["1"]),
        (&[], &[&[], off], &[]),
        (&[], &[&["disabled"]], &[]),
        (&[], &[], &[]),
    ] {
        let mut dom = EcsDom::new();
        let mut element = |tag: &str, names: &[&str]| {
            let mut attrs = Attributes::default();
            for name in names {
                attrs.set(*name, "");
            }
            dom.create_element_ownerless_fixture(tag, attrs)
        };
        let form = element("form", &[]);
        let select = element("select", attributes);
        let nodes: Vec<_> = options
            .iter()
            .map(|names| element("option", names))
            .collect();
        assert!(dom.append_child(form, select));
        for (value, option) in nodes.into_iter().enumerate() {
            dom.set_attribute(option, "value", value.to_string());
            assert!(dom.append_child(select, option));
        }
        dom.set_attribute(select, "name", "s");
        assert!(crate::create_form_control_state(&mut dom, select));
        elidex_form_core::settle_created_selects(&mut dom, form);
        let values: Vec<_> = collect_form_data(&dom, form)
            .iter()
            .map(|entry| {
                let owned = |text: &elidex_plugin::DomString| text.to_scalar().into_owned();
                (owned(&entry.name), owned(&entry.value))
            })
            .collect();
        let expected: Vec<_> = expected
            .iter()
            .map(|value| ("s".to_owned(), (*value).to_owned()))
            .collect();
        assert_eq!(values, expected, "{attributes:?} {options:?}");
    }
}
