//! The entry of the submitter (HTML §4.10.22.4 step 5.1).

use elidex_ecs::{Attributes, EcsDom, Entity};

use crate::{build_form_submission, create_form_control_state, FormSubmission};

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

/// The names of the entries that a submission by a button in `container` sends.
fn sent(container: (&str, &[(&str, &str)]), button: &[(&str, &str)]) -> Vec<String> {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let form = element(&mut dom, root, "form", &[]);
    let container = element(&mut dom, form, container.0, container.1);
    let mut attrs = vec![("name", "s"), ("value", "1")];
    attrs.extend(button);
    let button = element(&mut dom, container, "button", &attrs);
    let Some(FormSubmission::Navigate { data, .. }) =
        build_form_submission(&dom, form, Some(button))
    else {
        panic!("a submission");
    };
    data.iter()
        .map(|entry| entry.name.to_scalar().into_owned())
        .collect()
}

#[test]
fn an_enabled_submitter_has_an_entry() {
    assert_eq!(sent(("p", &[]), &[]), ["s"]);
    assert_eq!(sent(("fieldset", &[]), &[]), ["s"]);
}

#[test]
fn a_disabled_submitter_has_none() {
    assert!(sent(("p", &[]), &[("disabled", "")]).is_empty());
    assert!(sent(("fieldset", &[("disabled", "")]), &[]).is_empty());
}

#[test]
fn a_submitter_in_a_datalist_has_none() {
    assert!(sent(("datalist", &[]), &[]).is_empty());
}
