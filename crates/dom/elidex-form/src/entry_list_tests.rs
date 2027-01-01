//! The entries of the controls that a form owns (HTML §4.10.22.4).

use super::*;
use crate::test_support::{entry_list, sent, submission};
use crate::{create_form_control_state, encode_form_urlencoded, FormSubmission};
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
fn entry_list_basic() {
    let mut dom = EcsDom::new();
    let (form, _) = make_form_with_input(&mut dom, "q", "hello");
    let data = entry_list(&dom, form, None);
    // This text input has no dirname. HTML §4.10.22.4 step 5.11 would
    // require a second entry immediately after q for a nonempty dirname.
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].name, "q");
    assert_eq!(data[0].value.to_scalar(), "hello");
}

#[test]
fn entry_list_file_does_not_submit_value_attribute() {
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

    // One entry, with the file of step 5.8.1 and not the `value` attribute.
    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].name, "f");
    assert_eq!(
        data[0].value,
        EntryValue::File {
            name: String::new(),
            mime_type: "application/octet-stream".to_string(),
            bytes: [].into(),
        }
    );
    // The urlencoded serializer writes the name of the file.
    assert_eq!(encode_form_urlencoded(&data), "f=");
}

#[test]
fn entry_list_skips_disabled() {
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
    let data = entry_list(&dom, form, None);
    assert!(data.is_empty());
}

#[test]
fn entry_list_skips_unnamed() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let attrs = Attributes::default();
    let input = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let data = entry_list(&dom, form, None);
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
    assert!(entry_list(&dom, form, None).is_empty());

    // Check it.
    if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(cb) {
        fcs.checked = true;
    }
    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value.to_scalar(), "on");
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

    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(
        data[0].value.to_scalar(),
        "secret",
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

    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(
        data[0].value.to_scalar(),
        "",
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
    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value.to_scalar(), "red");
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
    let data = entry_list(&dom, form, None);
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
    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].value.to_scalar(), "secret");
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
    let data = entry_list(&dom, form, None);
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].name, "csrf");
    assert_eq!(data[0].value.to_scalar(), "token123");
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
        (&["multiple"], &[&[], &[]], &[]),
        (&["multiple"], &[], &[]),
        (&[], &[&[], &[]], &["0"]),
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
        let values: Vec<_> = entry_list(&dom, form, None)
            .iter()
            .map(|entry| {
                let owned = |text: &elidex_plugin::DomString| text.to_scalar().into_owned();
                (owned(&entry.name), entry.value.to_scalar().into_owned())
            })
            .collect();
        let expected: Vec<_> = expected
            .iter()
            .map(|value| ("s".to_owned(), (*value).to_owned()))
            .collect();
        assert_eq!(values, expected, "{attributes:?} {options:?}");
    }
}

/// A `tag` element in `parent`, with the state that an element of a document has.
fn element(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut attributes = Attributes::default();
    for (name, value) in attrs {
        attributes.set(*name, *value);
    }
    let entity = dom.create_element_ownerless_fixture(tag, attributes);
    assert!(dom.append_child(parent, entity));
    let _ = create_form_control_state(dom, entity);
    entity
}

/// A document with an empty form.
fn page() -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    (dom, doc, form)
}

/// HTML §4.10.22.4 step 5.9 is for a hidden field with that name only; the name of
/// the entry is that of the field.
#[test]
fn a_hidden_charset_field_names_the_encoding() {
    for (kind, name, expected) in [
        ("hidden", "_charset_", "UTF-8"),
        ("hidden", "_ChArSeT_", "UTF-8"),
        ("hidden", "a", "x"),
        ("text", "_charset_", "x"),
    ] {
        let (mut dom, _, form) = page();
        element(
            &mut dom,
            form,
            "input",
            &[("type", kind), ("name", name), ("value", "x")],
        );
        assert_eq!(
            sent(&dom, form, None),
            [format!("{name}={expected}")],
            "{kind} {name}"
        );
    }
}

#[test]
fn a_hidden_charset_field_gets_the_name_of_the_given_encoding() {
    let (mut dom, _, form) = page();
    element(
        &mut dom,
        form,
        "input",
        &[("type", "hidden"), ("name", "_ChArSeT_"), ("value", "x")],
    );
    let encoding = DocumentEncoding::from_label("windows-1252").unwrap();
    let entries = collect_entry_list(&dom, form, None, encoding);
    assert_eq!(entries[0].value.to_scalar(), "windows-1252");
}

/// Step 5.1 leaves out each button but the submitter, which has its entry at its
/// place in the tree.
#[test]
fn the_submitter_is_the_only_button_with_an_entry() {
    let (mut dom, _, form) = page();
    element(&mut dom, form, "input", &[("name", "a"), ("value", "1")]);
    let first = element(&mut dom, form, "button", &[("name", "s"), ("value", "go")]);
    element(&mut dom, form, "button", &[("name", "t"), ("value", "no")]);
    element(&mut dom, form, "input", &[("type", "reset"), ("name", "r")]);
    element(
        &mut dom,
        form,
        "input",
        &[("type", "button"), ("name", "u")],
    );
    element(&mut dom, form, "input", &[("name", "b"), ("value", "2")]);
    assert_eq!(sent(&dom, form, Some(first)), ["a=1", "s=go", "b=2"]);
    assert_eq!(sent(&dom, form, None), ["a=1", "b=2"]);
}

/// Step 5.10 sends the value of the element, which is not the label of a button.
#[test]
fn the_value_of_a_submitter_is_not_its_label() {
    for tag in ["button", "input"] {
        let (mut dom, _, form) = page();
        let button = element(&mut dom, form, tag, &[("type", "submit"), ("name", "s")]);
        assert_eq!(sent(&dom, form, Some(button)), ["s="], "{tag}");
        assert!(dom.set_attribute(button, "value", "v").did_set);
        if tag == "button" {
            assert_eq!(sent(&dom, form, Some(button)), ["s=v"]);
        }
    }
}

#[test]
fn a_disabled_submitter_has_no_entry_in_a_navigation() {
    for (disabled, expected) in [(true, &["a"][..]), (false, &["a", "s"])] {
        let (mut dom, _, form) = page();
        element(&mut dom, form, "input", &[("name", "a"), ("value", "1")]);
        let attrs = [("name", "s"), ("value", "go"), ("disabled", "")];
        let button = element(
            &mut dom,
            form,
            "button",
            &attrs[..if disabled { 3 } else { 2 }],
        );
        let Some(FormSubmission::Navigate { data, .. }) = submission(&dom, form, Some(button))
        else {
            panic!("a navigation");
        };
        let names: Vec<_> = data.iter().map(|e| e.name.to_scalar()).collect();
        assert_eq!(names, expected, "{disabled}");
    }
}

/// A `datalist` anywhere above a field leaves it out, also the submitter and also a
/// field outside of the form. A `list` attribute is no ancestor.
#[test]
fn a_field_in_a_datalist_has_no_entry() {
    let (mut dom, doc, form) = page();
    let list = element(&mut dom, form, "datalist", &[("id", "dl")]);
    element(&mut dom, list, "input", &[("name", "a"), ("value", "1")]);
    let div = element(&mut dom, list, "div", &[]);
    element(&mut dom, div, "input", &[("name", "b"), ("value", "1")]);
    let outside = element(&mut dom, doc, "datalist", &[]);
    element(
        &mut dom,
        outside,
        "input",
        &[("form", "f"), ("name", "c"), ("value", "1")],
    );
    let button = element(&mut dom, list, "button", &[("name", "d")]);
    element(
        &mut dom,
        form,
        "input",
        &[("name", "e"), ("value", "1"), ("list", "dl")],
    );
    assert_eq!(sent(&dom, form, Some(button)), ["e=1"]);
}
