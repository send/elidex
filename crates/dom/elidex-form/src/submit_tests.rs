//! Tests for `submit.rs` — form-submission entry construction (§4.10.22.4)
//! and submitter value resolution (§4.10.5.1.18). Split out to keep `submit.rs`
//! under the 1000-line review threshold (sibling-module pattern, cf. `lib_tests.rs`).

use super::*;
use crate::resolve_form_owner;
use elidex_ecs::{Attributes, EcsDom};

/// Unwrap a [`FormSubmission::Navigate`] (the common case in these tests),
/// returning `(action, method, enctype, data)`.
fn navigate(sub: Option<FormSubmission>) -> (String, String, String, Vec<FormDataEntry>) {
    match sub.expect("expected a submission") {
        FormSubmission::Navigate {
            action,
            method,
            enctype,
            data,
        } => (action, method, enctype, data),
        FormSubmission::Dialog { .. } => panic!("expected Navigate, got Dialog"),
    }
}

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
fn a_parent_form_is_the_owner() {
    let mut dom = EcsDom::new();
    let (form, input) = make_form_with_input(&mut dom, "q", "test");
    assert_eq!(resolve_form_owner(&dom, input), Some(form));
}

#[test]
fn a_form_above_the_parent_is_the_owner() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = dom.create_element_ownerless_fixture("input", {
        let mut a = Attributes::default();
        a.set("name", "q");
        a
    });
    let fcs = FormControlState::from_element("input", &{
        let mut a = Attributes::default();
        a.set("name", "q");
        a
    })
    .unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(div, input);
    let _ = dom.append_child(form, div);
    assert_eq!(resolve_form_owner(&dom, input), Some(form));
}

#[test]
fn no_form_ancestor() {
    let mut dom = EcsDom::new();
    let input = dom.create_element_ownerless_fixture("input", Attributes::default());
    assert_eq!(resolve_form_owner(&dom, input), None);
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

/// §4.10.22.4 step 5.8: a file control submits its selected files, NOT the live
/// value / `value` content attribute (inert in filename mode).  Guards the
/// stale-backing leak Codex flagged — `<input type=file value=secret>` seeds
/// `fcs.value` at creation, but submission must emit the empty-file entry
/// (step 5.8.1, no selected files modeled), not `secret`.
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
fn clear_file_value_empties_live_backing() {
    // `file.value = ""` (the filename-mode empty setter → `clear_file_value`)
    // empties the live value backing.  Form submission is now independently
    // decoupled from this backing (§4.10.22.4 step 5.8 — see
    // `collect_form_data_file_does_not_submit_value_attribute`), so this
    // asserts `clear_file_value`'s remaining job directly on the state.
    let mut attrs = Attributes::default();
    attrs.set("type", "file");
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    fcs.value = "x".into(); // stale file backing
    fcs.clear_file_value();
    assert_eq!(fcs.value(), "", "clear_file_value empties the live backing");
}

#[test]
fn submit_button_submitter_submits_value_attribute_not_label() {
    // HTML §4.10.5.1.18: a submit button submits its OPTIONAL VALUE (the
    // `value` content attribute), while the implementation-defined "Submit"
    // string is only the display LABEL substituted for an absent
    // value attribute.  The label must not leak into the submitted value.
    let build = |value_attr: Option<&str>| -> String {
        let mut dom = EcsDom::new();
        let form = dom.create_element_ownerless_fixture("form", Attributes::default());
        let mut attrs = Attributes::default();
        attrs.set("type", "submit");
        attrs.set("name", "btn");
        if let Some(v) = value_attr {
            attrs.set("value", v);
        }
        let btn = dom.create_element_ownerless_fixture("input", attrs.clone());
        let fcs = FormControlState::from_element("input", &attrs).unwrap();
        let _ = dom.world_mut().insert_one(btn, fcs);
        let _ = dom.append_child(form, btn);
        let (_, _, _, data) = navigate(build_form_submission(&dom, form, Some(btn)));
        data.into_iter()
            .find(|e| e.name == "btn")
            .map(|e| e.value.to_scalar().into_owned())
            .expect("submitter entry present")
    };
    // Explicit empty value attribute → submit empty (NOT the "Submit"
    // display label).  This is the regression the IDL `value` setter path
    // would otherwise reintroduce via the content-attribute write.
    assert_eq!(build(Some("")), "");
    // Absent value attribute → submit empty (label is still "Submit").
    assert_eq!(build(None), "");
    // Non-empty value attribute → submit it verbatim.
    assert_eq!(build(Some("Go")), "Go");
}

#[test]
fn reset_output_replaces_default_mode_children_with_descendant_text() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let attrs = Attributes::default();
    let output = dom.create_element_ownerless_fixture("output", attrs.clone());
    let state = FormControlState::from_element("output", &attrs).unwrap();
    dom.world_mut().insert_one(output, state).unwrap();
    let first = dom.create_text_ownerless_fixture("a");
    let bold = dom.create_element_ownerless_fixture("b", Attributes::default());
    let nested = dom.create_text_ownerless_fixture("c");
    assert!(dom.append_child(form, output));
    assert!(dom.append_child(output, first));
    assert!(dom.append_child(output, bold));
    assert!(dom.append_child(bold, nested));

    assert_eq!(reset_form(&mut dom, form).len(), 1);
    let children = dom.children(output);
    assert_eq!(children.len(), 1);
    assert_eq!(dom.node_kind(children[0]), Some(elidex_ecs::NodeKind::Text));
    assert_eq!(dom.child_text_content(output), "ac");
    assert_eq!(dom.get_parent(first), None);
    assert_eq!(dom.get_parent(bold), None);
    assert_eq!(dom.get_parent(nested), Some(bold));
}

#[test]
fn reset_output_clears_the_saved_default_after_restoring_it() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let attrs = Attributes::default();
    let output = dom.create_element_ownerless_fixture("output", attrs.clone());
    let state = FormControlState::from_element("output", &attrs).unwrap();
    dom.world_mut()
        .insert(
            output,
            (
                state,
                OutputDefaultValue("saved".into()),
                OutputValueOverride(Some("shown".into())),
            ),
        )
        .unwrap();
    assert!(dom.append_child(form, output));
    let shown = dom.create_text_ownerless_fixture("shown");
    assert!(dom.append_child(output, shown));

    assert_eq!(reset_form(&mut dom, form).len(), 1);
    assert_eq!(dom.child_text_content(output), "saved");
    assert!(dom.world().get::<&OutputDefaultValue>(output).is_err());
    assert!(dom.world().get::<&OutputValueOverride>(output).is_err());

    let saved = dom.get_first_child(output).unwrap();
    assert!(dom.remove_child(output, saved));
    let empty = dom.create_element_ownerless_fixture("b", Attributes::default());
    assert!(dom.append_child(output, empty));
    assert_eq!(reset_form(&mut dom, form).len(), 1);
    assert_eq!(dom.get_first_child(output), None);
    assert!(reset_form(&mut dom, form).is_empty());
}

#[test]
fn reset_form_restores_defaults() {
    let mut dom = EcsDom::new();
    let (form, input) = make_form_with_input(&mut dom, "q", "original");
    // Exercise the state update directly, after the event step in HTML
    // §4.10.23. This fixture covers the value and dirty value flag (§4.10.5).
    if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(input) {
        fcs.value = "modified".into();
        fcs.dirty_value = true;
    }
    assert!(reset_form(&mut dom, form).is_empty());
    let fcs = dom.world().get::<&FormControlState>(input).unwrap();
    assert_eq!(fcs.value, "original");
    assert!(!fcs.dirty_value);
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
fn reset_restores_default_checked() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("name", "x");
    attrs.set("checked", "");
    let cb = dom.create_element_ownerless_fixture("input", attrs.clone());
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    // Simulate unchecked state while the checked attribute remains present.
    fcs.checked = false;
    let _ = dom.world_mut().insert_one(cb, fcs);
    let _ = dom.append_child(form, cb);
    assert!(reset_form(&mut dom, form).is_empty());
    // HTML §4.10.5 restores checkedness from the attribute. This assertion
    // cannot detect a change to the separate indeterminate flag.
    assert!(dom.world().get::<&FormControlState>(cb).unwrap().checked);
}

#[test]
fn reset_clears_checked() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("name", "x");
    let cb = dom.create_element_ownerless_fixture("input", attrs.clone());
    let mut fcs = FormControlState::from_element("input", &attrs).unwrap();
    fcs.checked = true;
    let _ = dom.world_mut().insert_one(cb, fcs);
    let _ = dom.append_child(form, cb);
    assert!(reset_form(&mut dom, form).is_empty());
    assert!(!dom.world().get::<&FormControlState>(cb).unwrap().checked);
}

#[test]
fn encode_form_urlencoded_basic() {
    let data = vec![
        FormDataEntry {
            name: "q".into(),
            value: "hello world".into(),
        },
        FormDataEntry {
            name: "lang".into(),
            value: "en".into(),
        },
    ];
    assert_eq!(encode_form_urlencoded(&data), "q=hello+world&lang=en");
}

#[test]
fn encode_form_urlencoded_special_chars() {
    let data = vec![FormDataEntry {
        name: "key".into(),
        value: "a=b&c".into(),
    }];
    assert_eq!(encode_form_urlencoded(&data), "key=a%3Db%26c");
}

#[test]
fn encode_form_urlencoded_empty() {
    let data: Vec<FormDataEntry> = vec![];
    assert_eq!(encode_form_urlencoded(&data), "");
}

#[test]
fn read_form_attrs_defaults() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let attrs = read_form_attrs(&dom, form);
    assert!(attrs.action.is_empty());
    assert_eq!(attrs.method, "get");
    assert_eq!(attrs.enctype, "application/x-www-form-urlencoded");
}

#[test]
fn read_form_attrs_custom() {
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("action", "/submit");
    attrs.set("method", "POST");
    let form = dom.create_element_ownerless_fixture("form", attrs);
    let fa = read_form_attrs(&dom, form);
    assert_eq!(fa.action, "/submit");
    assert_eq!(fa.method, "post");
}

#[test]
fn build_form_submission_collects_data() {
    let mut dom = EcsDom::new();
    let mut form_attrs = Attributes::default();
    form_attrs.set("action", "/search");
    form_attrs.set("method", "GET");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let mut input_attrs = Attributes::default();
    input_attrs.set("name", "q");
    input_attrs.set("value", "test");
    let input = dom.create_element_ownerless_fixture("input", input_attrs.clone());
    let fcs = FormControlState::from_element("input", &input_attrs).unwrap();
    let _ = dom.world_mut().insert_one(input, fcs);
    let _ = dom.append_child(form, input);
    let (action, method, _, data) = navigate(build_form_submission(&dom, form, None));
    assert_eq!(action, "/search");
    assert_eq!(method, "get");
    assert_eq!(data.len(), 1);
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

#[test]
fn submitter_entry_included() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("name", "action");
    btn_attrs.set("value", "save");
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    let _ = dom.world_mut().insert_one(btn, fcs);
    let _ = dom.append_child(form, btn);
    let (_, _, _, data) = navigate(build_form_submission(&dom, form, Some(btn)));
    // This named submitter is enabled and has no datalist ancestor.
    // It passes the exclusions in HTML §4.10.22.4 step 5.1.
    assert!(data.iter().any(|e| e.name == "action" && e.value == "save"));
}

// ---------------------------------------------------------------
// method=dialog — WHATWG HTML §4.10.22.3 step 11 + §attr-fs-method
// ---------------------------------------------------------------

/// Unwrap a [`FormSubmission::Dialog`], returning `(subject, result)`.
fn dialog(sub: Option<FormSubmission>) -> (Entity, Option<elidex_plugin::DomString>) {
    match sub.expect("expected a submission") {
        FormSubmission::Dialog { subject, result } => (subject, result),
        FormSubmission::Navigate { .. } => panic!("expected Dialog, got Navigate"),
    }
}

/// Build `<dialog><form method=M>` with a submit button (optional `value`),
/// returning `(dialog, form, button)`.
fn dialog_form(
    dom: &mut EcsDom,
    form_method: &str,
    btn_formmethod: Option<&str>,
    btn_value: Option<&str>,
) -> (Entity, Entity, Entity) {
    let dlg = dom.create_element_ownerless_fixture("dialog", Attributes::default());
    let mut form_attrs = Attributes::default();
    form_attrs.set("method", form_method);
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let _ = dom.append_child(dlg, form);
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("name", "go");
    if let Some(fm) = btn_formmethod {
        btn_attrs.set("formmethod", fm);
    }
    if let Some(v) = btn_value {
        btn_attrs.set("value", v);
    }
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    let _ = dom.world_mut().insert_one(btn, fcs);
    let _ = dom.append_child(form, btn);
    (dlg, form, btn)
}

#[test]
fn dialog_method_returns_dialog_with_submitter_value() {
    let mut dom = EcsDom::new();
    let (dlg, form, btn) = dialog_form(&mut dom, "dialog", None, Some("ok"));
    let (subject, result) = dialog(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(subject, dlg);
    assert_eq!(result.as_ref().and_then(|v| v.as_scalar()), Some("ok"));
}

#[test]
fn formmethod_dialog_overrides_form_post() {
    let mut dom = EcsDom::new();
    // form method=post, but the submit button's formmethod=dialog wins.
    let (dlg, form, btn) = dialog_form(&mut dom, "post", Some("dialog"), Some("v"));
    let (subject, result) = dialog(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(subject, dlg);
    assert_eq!(result.as_ref().and_then(|v| v.as_scalar()), Some("v"));
}

#[test]
fn dialog_method_with_no_ancestor_dialog_returns_none() {
    let mut dom = EcsDom::new();
    // <form method=dialog> NOT inside any <dialog>.
    let mut form_attrs = Attributes::default();
    form_attrs.set("method", "dialog");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let btn = make_submit_button(&mut dom, form);
    assert!(
        build_form_submission(&dom, form, Some(btn)).is_none(),
        "§4.10.22.3 step 11.1: no ancestor dialog → silent return"
    );
}

#[test]
fn dialog_result_none_when_submitter_has_no_value_attr() {
    let mut dom = EcsDom::new();
    let (_, form, btn) = dialog_form(&mut dom, "dialog", None, None);
    let (_, result) = dialog(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(result, None, "no value attr → returnValue unchanged");
}

#[test]
fn dialog_result_empty_string_when_value_empty() {
    let mut dom = EcsDom::new();
    let (_, form, btn) = dialog_form(&mut dom, "dialog", None, Some(""));
    let (_, result) = dialog(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(
        result.as_ref().and_then(|v| v.as_scalar()),
        Some(""),
        "value=\"\" → set returnValue to \"\""
    );
}

#[test]
fn dialog_result_none_when_no_submitter() {
    let mut dom = EcsDom::new();
    let (dlg, form, _) = dialog_form(&mut dom, "dialog", None, Some("ok"));
    let (subject, result) = dialog(build_form_submission(&dom, form, None));
    assert_eq!(subject, dlg);
    assert_eq!(result, None, "no submitter → result is null");
}

#[test]
fn invalid_form_method_defaults_to_get() {
    let mut dom = EcsDom::new();
    let mut form_attrs = Attributes::default();
    form_attrs.set("method", "frobnicate");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let (_, method, _, _) = navigate(build_form_submission(&dom, form, None));
    assert_eq!(method, "get", "§attr-fs-method: invalid method → GET");
}

#[test]
fn formaction_override_on_submit_button() {
    let mut dom = EcsDom::new();
    let mut form_attrs = Attributes::default();
    form_attrs.set("action", "/form");
    form_attrs.set("method", "post");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("formaction", "/override");
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    let _ = dom.world_mut().insert_one(btn, fcs);
    let _ = dom.append_child(form, btn);
    let (action, ..) = navigate(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(action, "/override");

    // §attr-fs-action asks whether the attribute is there, not what it holds.
    let _ = dom.set_attribute(btn, "formaction", "");
    let (action, ..) = navigate(build_form_submission(&dom, form, Some(btn)));
    assert_eq!(action, "");
}

#[test]
fn percent_encode_asterisk() {
    let data = vec![FormDataEntry {
        name: "q".into(),
        value: "a*b".into(),
    }];
    // URL §5.2 step 3.3 uses the form percent-encode set, which excludes '*' (§1.3).
    assert_eq!(encode_form_urlencoded(&data), "q=a*b");
}

// ---------------------------------------------------------------
// is_submit_button / is_form_owner — WHATWG HTML §4.10.3, requestSubmit step 1
// ---------------------------------------------------------------

fn make_submit_button(dom: &mut EcsDom, parent: Entity) -> Entity {
    let mut attrs = Attributes::default();
    attrs.set("type", "submit");
    let btn = dom.create_element_ownerless_fixture("input", attrs.clone());
    let fcs = FormControlState::from_element("input", &attrs).unwrap();
    let _ = dom.world_mut().insert_one(btn, fcs);
    let _ = dom.append_child(parent, btn);
    btn
}

#[test]
fn is_submit_button_input_type_submit() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let btn = make_submit_button(&mut dom, form);
    assert!(is_submit_button(&dom, btn));
}

#[test]
fn is_submit_button_input_type_text_false() {
    let mut dom = EcsDom::new();
    let (_, input) = make_form_with_input(&mut dom, "q", "test");
    assert!(!is_submit_button(&dom, input));
}

#[test]
fn is_submit_button_no_form_control_state_false() {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(!is_submit_button(&dom, div));
}

#[test]
fn is_form_owner_tree_descendant() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let btn = make_submit_button(&mut dom, form);
    assert!(is_form_owner(&dom, btn, form));
}

#[test]
fn is_form_owner_wrong_form_false() {
    let mut dom = EcsDom::new();
    let form_a = dom.create_element_ownerless_fixture("form", Attributes::default());
    let form_b = dom.create_element_ownerless_fixture("form", Attributes::default());
    let btn = make_submit_button(&mut dom, form_a);
    assert!(!is_form_owner(&dom, btn, form_b));
}

#[test]
fn is_form_owner_cross_tree_via_form_attr() {
    // <form id=login> ... </form>  <button type=submit form="login">
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut form_attrs = Attributes::default();
    form_attrs.set("id", "login");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    assert!(dom.append_child(doc, form));
    // Submit button OUTSIDE the form, with form="login" attribute.
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("form", "login");
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let mut fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    fcs.form_owner = Some("login".into());
    let _ = dom.world_mut().insert_one(btn, fcs);
    assert!(dom.append_child(doc, btn));
    assert!(is_form_owner(&dom, btn, form));
}

#[test]
fn is_form_owner_cross_tree_form_has_no_id_false() {
    // Edge case: form attribute path (b) unreachable when form has no id.
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("form", "login");
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let mut fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    fcs.form_owner = Some("login".into());
    let _ = dom.world_mut().insert_one(btn, fcs);
    // btn detached AND form has no id → no ownership.
    assert!(!is_form_owner(&dom, btn, form));
}

#[test]
fn is_form_owner_cross_tree_empty_id_false() {
    // Edge case: empty id is treated as no id per spec.
    let mut dom = EcsDom::new();
    let mut form_attrs = Attributes::default();
    form_attrs.set("id", "");
    let form = dom.create_element_ownerless_fixture("form", form_attrs);
    let mut btn_attrs = Attributes::default();
    btn_attrs.set("type", "submit");
    btn_attrs.set("form", "");
    let btn = dom.create_element_ownerless_fixture("input", btn_attrs.clone());
    let mut fcs = FormControlState::from_element("input", &btn_attrs).unwrap();
    fcs.form_owner = Some("".into());
    let _ = dom.world_mut().insert_one(btn, fcs);
    assert!(!is_form_owner(&dom, btn, form));
}

/// HTML §4.10.18.3 *reset the form owner* step 3: the `form` attribute names the
/// first element with that ID in the control's own tree, and only for a connected
/// control. Forms with the same ID in other trees are not candidates.
#[test]
fn form_attribute_names_the_first_element_with_the_id_in_the_same_tree() {
    let mut dom = EcsDom::new();
    let element = |dom: &mut EcsDom, tag: &str, attr: (&str, &str)| {
        let mut attrs = Attributes::default();
        attrs.set(attr.0, attr.1);
        let element = dom.create_element_ownerless_fixture(tag, attrs.clone());
        if let Some(state) = FormControlState::from_element(tag, &attrs) {
            dom.world_mut().insert_one(element, state).unwrap();
        }
        element
    };
    let detached = element(&mut dom, "form", ("id", "f"));
    let doc = dom.create_document_root();
    let around = element(&mut dom, "form", ("id", "around"));
    let button = element(&mut dom, "button", ("form", "f"));
    assert!(dom.append_child(around, button));

    // Not connected: the attribute has no effect.
    assert_eq!(resolve_form_owner(&dom, button), Some(around));

    // Connected: the attribute wins over the ancestor, and `detached` is in
    // another tree.
    assert!(dom.append_child(doc, around));
    assert_eq!(resolve_form_owner(&dom, button), None);

    let form = element(&mut dom, "form", ("id", "f"));
    assert!(dom.append_child(doc, form));
    assert_eq!(resolve_form_owner(&dom, button), Some(form));

    // An earlier element with the ID that is not a form leaves no owner.
    let div = element(&mut dom, "div", ("id", "f"));
    assert!(dom.insert_before(doc, div, around));
    assert_eq!(resolve_form_owner(&dom, button), None);
    assert_ne!(detached, form);
}

fn append_auto_button(dom: &mut EcsDom, form: Entity, mut attrs: Attributes) -> Entity {
    attrs.set("name", "b");
    attrs.set("value", "v");
    let state = FormControlState::from_element("button", &attrs).unwrap();
    let button = dom.create_element_ownerless_fixture("button", attrs);
    dom.world_mut().insert_one(button, state).unwrap();
    assert!(dom.append_child(form, button));
    button
}

// HTML §4.10.22.3 steps 10–12 recheck status. Step 7 retains submitter identity.
#[test]
fn auto_button_overrides_follow_status_but_entry_follows_identity() {
    for attr in ["command", "commandfor"] {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("action", "/base");
        let form = dom.create_element_ownerless_fixture("form", attrs);
        let mut overrides = Attributes::default();
        overrides.set("formaction", "/override");
        overrides.set("formmethod", "post");
        let button = append_auto_button(&mut dom, form, overrides);
        let check = |dom: &EcsDom, path: &str, verb: &str| {
            let (action, method, _, data) =
                navigate(build_form_submission(dom, form, Some(button)));
            assert_eq!(encode_form_urlencoded(&data), "b=v");
            assert_eq!(action, path);
            assert_eq!(method, verb);
        };
        check(&dom, "/override", "post");
        let _ = dom.set_attribute(button, attr, "");
        check(&dom, "/base", "get");
        let _ = dom.set_attribute(button, "type", "SuBmIt");
        check(&dom, "/override", "post");
    }
}

#[test]
fn auto_button_dialog_result_rechecks_submit_status() {
    let mut dom = EcsDom::new();
    let dlg = dom.create_element_ownerless_fixture("dialog", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("method", "dialog");
    let form = dom.create_element_ownerless_fixture("form", attrs);
    assert!(dom.append_child(dlg, form));
    let button = append_auto_button(&mut dom, form, Attributes::default());
    let result = |dom: &EcsDom| dialog(build_form_submission(dom, form, Some(button))).1;
    assert_eq!(result(&dom).as_ref().and_then(|v| v.as_scalar()), Some("v"));
    let _ = dom.set_attribute(button, "commandfor", "x");
    assert_eq!(result(&dom), None);
    let _ = dom.set_attribute(button, "type", "submit");
    assert_eq!(result(&dom).as_ref().and_then(|v| v.as_scalar()), Some("v"));
    let _ = dom.remove_attribute(button, "value");
    assert_eq!(result(&dom), None);
}

#[test]
fn auto_button_status_before_reconciliation_tracks_parent_and_commands() {
    let mut dom = EcsDom::new();
    let button = dom.create_element_ownerless_fixture("button", Attributes::default());
    let select = dom.create_element_ownerless_fixture("select", Attributes::default());
    let svg_select = dom.create_element_ns(
        "select",
        elidex_ecs::Namespace::Svg,
        Attributes::default(),
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    let _ = dom.set_attribute(button, "disabled", "");
    assert!(is_submit_button(&dom, button));
    assert!(dom.append_child(select, button));
    assert!(!is_submit_button(&dom, button));
    assert!(dom.append_child(svg_select, button));
    assert!(is_submit_button(&dom, button));
    let _ = dom.set_attribute(button, "commandfor", "");
    let _ = dom.set_attribute(button, "command", "");
    assert!(!is_submit_button(&dom, button));
    let _ = dom.remove_attribute(button, "command");
    assert!(!is_submit_button(&dom, button));
    let _ = dom.remove_attribute(button, "commandfor");
    assert!(is_submit_button(&dom, button));
}

#[test]
fn auto_button_commands_do_not_reclassify_input() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let input = make_submit_button(&mut dom, form);
    let _ = dom.set_attribute(input, "commandfor", "");
    let _ = dom.set_attribute(input, "command", "");
    assert!(is_submit_button(&dom, input));
}

#[test]
fn a_foreign_dialog_is_not_the_ancestor_dialog() {
    let mut dom = EcsDom::new();
    let [outer, inner, form] = ["dialog", "dialog", "form"]
        .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
    assert!(dom.append_child(outer, inner) && dom.append_child(inner, form));
    assert_eq!(find_dialog_ancestor(&dom, form), Some(inner));
    let world = dom.world_mut();
    world.insert_one(inner, elidex_ecs::Namespace::Svg).unwrap();
    assert_eq!(find_dialog_ancestor(&dom, form), Some(outer));
}
