//! The controls that a submission and a reset go through (HTML §4.10.22.4 step 3,
//! §4.10.23 step 2).

use elidex_ecs::{Attributes, EcsDom, Entity};

use super::{check_submitter, resettable_controls, SubmitterError};
use crate::test_support::sent;
use crate::{create_form_control_state, form_owned_controls, reset_form, FormControlState};

fn element(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let entity = bare_element(dom, parent, tag, attrs);
    let _ = create_form_control_state(dom, entity);
    entity
}

/// An element without a `FormControlState`.
fn bare_element(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut attributes = Attributes::default();
    for (name, value) in attrs {
        attributes.set(*name, *value);
    }
    let entity = dom.create_element_ownerless_fixture(tag, attributes);
    assert!(dom.append_child(parent, entity));
    entity
}

#[test]
fn the_entries_are_in_tree_order_also_of_controls_outside_of_the_form() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let control = |name, value| [("form", "f"), ("name", name), ("value", value)];
    element(&mut dom, doc, "input", &control("a", "1"));
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    element(&mut dom, form, "input", &control("b", "2"));
    element(&mut dom, doc, "input", &control("c", "3"));
    assert_eq!(sent(&dom, form, None), ["a=1", "b=2", "c=3"]);
}

#[test]
fn a_control_far_below_the_form_has_an_entry() {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut parent = form;
    for _ in 0..2_000 {
        parent = bare_element(&mut dom, parent, "div", &[]);
    }
    element(&mut dom, parent, "input", &[("name", "a"), ("value", "1")]);
    assert_eq!(sent(&dom, form, None), ["a=1"]);
}

/// HTML §4.10.3 `requestSubmit` step 1: the kind of the element is asked before its
/// form owner, and disabledness is not asked.
#[test]
fn a_submitter_that_a_script_names_is_a_submit_button_of_the_form() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    let submit = ("type", "submit");
    for (parent, tag, attrs, expected) in [
        (form, "button", vec![], Ok(())),
        (form, "input", vec![submit], Ok(())),
        (form, "button", vec![("disabled", "")], Ok(())),
        (doc, "button", vec![("form", "f")], Ok(())),
        (doc, "button", vec![], Err(SubmitterError::NotOwnedByForm)),
        (
            form,
            "button",
            vec![("type", "reset")],
            Err(SubmitterError::NotSubmitButton),
        ),
        (form, "input", vec![], Err(SubmitterError::NotSubmitButton)),
        (doc, "input", vec![], Err(SubmitterError::NotSubmitButton)),
    ] {
        let submitter = element(&mut dom, parent, tag, &attrs);
        assert_eq!(
            check_submitter(&dom, form, submitter),
            expected,
            "{tag} {attrs:?}"
        );
    }
}

/// An `input` is resettable in each of its states, a `button` in none.
#[test]
fn a_reset_goes_through_the_resettable_elements() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    let mut expected = Vec::new();
    for kind in ["text", "submit", "reset", "button", "checkbox"] {
        expected.push(element(&mut dom, form, "input", &[("type", kind)]));
        element(&mut dom, form, "button", &[("type", kind)]);
    }
    for tag in ["output", "select", "textarea"] {
        expected.push(element(&mut dom, form, tag, &[]));
    }
    for tag in ["fieldset", "object", "meter", "progress"] {
        element(&mut dom, form, tag, &[]);
    }
    expected.push(element(&mut dom, doc, "input", &[("form", "f")]));
    assert_eq!(resettable_controls(&dom, form), expected);
}

/// Each reset gives a button its default checkedness, in tree order, and a checked one
/// unchecks the others of its group (HTML §4.10.5.1.16): the last default stays.
#[test]
fn the_last_default_of_a_radio_button_group_is_checked_after_a_reset() {
    let (checked, owner) = (("checked", ""), ("form", "f"));
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    let mut radio = |parent, name, attrs: &[(&str, &str)]| {
        let attrs = [&[("type", "radio"), ("name", name)][..], attrs].concat();
        element(&mut dom, parent, "input", &attrs)
    };
    let first = radio(form, "a", &[checked]);
    let picked = radio(form, "a", &[]);
    let other_group = radio(form, "b", &[checked]);
    let last = radio(doc, "a", &[checked, owner]);
    let without_default = radio(doc, "a", &[owner]);
    let not_owned = radio(doc, "a", &[checked]);
    let radios = [first, picked, other_group, last, without_default, not_owned];
    elidex_form_core::set_dirty_checkedness(&mut dom, picked, true);
    elidex_form_core::set_dirty_checkedness(&mut dom, other_group, false);

    let _ = reset_form(&mut dom, form);
    let is_checked = |radio: &Entity| {
        dom.world()
            .get::<&FormControlState>(*radio)
            .unwrap()
            .checked
    };
    let now_checked: Vec<Entity> = radios.into_iter().filter(is_checked).collect();
    assert_eq!(now_checked, [other_group, last, not_owned]);
}

/// Elements in template contents have no `FormControlState`.
#[test]
fn a_form_in_template_contents_has_its_controls() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let template = bare_element(&mut dom, doc, "template", &[]);
    let owner = dom.node_document_for_new_nodes(doc);
    let contents = dom.attach_template_contents(template, owner);
    let form = bare_element(&mut dom, contents, "form", &[]);
    let input = bare_element(&mut dom, form, "input", &[("name", "a")]);
    let output = bare_element(&mut dom, form, "output", &[]);
    let inner = bare_element(&mut dom, output, "b", &[]);
    let text = dom.create_text_ownerless_fixture("old");
    assert!(dom.append_child(inner, text));
    assert!(dom.world().get::<&FormControlState>(input).is_err());

    assert_eq!(form_owned_controls(&dom, form), [input, output]);
    assert_eq!(resettable_controls(&dom, form), [input, output]);
    assert_eq!(reset_form(&mut dom, form).len(), 1);
    assert_eq!(dom.child_text_content(output), "old");
}
