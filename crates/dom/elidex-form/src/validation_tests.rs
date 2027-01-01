use super::static_validation_failures;
use crate::{create_form_control_state, form_owned_controls, validate_control, FormControlState};
use elidex_ecs::{Attributes, EcsDom, Entity, ShadowRootMode};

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

#[test]
fn the_failures_are_the_invalid_candidates_that_the_form_owns_in_tree_order() {
    let empty = ("required", "");
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let before = element(&mut dom, doc, "input", &[empty, ("form", "f")]);
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    let inside = element(&mut dom, form, "textarea", &[empty]);
    element(&mut dom, form, "input", &[empty, ("value", "x")]);
    element(&mut dom, form, "input", &[empty, ("disabled", "")]);
    let elsewhere = element(&mut dom, form, "input", &[empty, ("form", "g")]);
    let datalist = element(&mut dom, form, "datalist", &[]);
    element(&mut dom, datalist, "input", &[empty]);
    let after = element(&mut dom, doc, "select", &[empty, ("form", "f")]);
    let other = element(&mut dom, doc, "form", &[("id", "g")]);
    let none = element(&mut dom, doc, "form", &[]);
    assert_eq!(
        static_validation_failures(&dom, form),
        [before, inside, after]
    );
    assert_eq!(static_validation_failures(&dom, other), [elsewhere]);
    assert!(static_validation_failures(&dom, none).is_empty());
}

/// HTML §4.10.5.1.16: the group is of one name, one form owner and one tree. The list
/// of a form gives the same answer as each of its controls does.
#[test]
fn a_required_radio_button_needs_a_checked_member_of_its_group() {
    let (required, checked) = (("required", ""), ("checked", ""));
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let form = element(&mut dom, doc, "form", &[("id", "f")]);
    let other = element(&mut dom, doc, "form", &[]);
    let host = element(&mut dom, form, "div", &[]);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let mut radio = |parent, name, attrs: &[(&str, &str)]| {
        let attrs = [&[("type", "radio"), ("name", name)][..], attrs].concat();
        element(&mut dom, parent, "input", &attrs)
    };
    // Satisfied by a member outside of the form, by a disabled one, and by itself.
    radio(form, "outside", &[required]);
    radio(doc, "outside", &[checked, ("form", "f")]);
    radio(form, "disabled", &[required]);
    radio(form, "disabled", &[checked, ("disabled", "")]);
    radio(form, "itself", &[required, checked]);
    // The checked one has another owner, is in another tree, or has no name.
    let mut missing = vec![radio(form, "owner", &[required])];
    radio(other, "owner", &[checked]);
    missing.push(radio(form, "tree", &[required]));
    radio(shadow, "tree", &[checked]);
    missing.push(radio(form, "", &[required]));
    radio(form, "", &[checked]);
    // A check box with the name is no member.
    missing.push(radio(form, "box", &[required]));
    let attrs = [("type", "checkbox"), ("name", "box"), checked];
    element(&mut dom, form, "input", &attrs);

    assert_eq!(static_validation_failures(&dom, form), missing);
    for control in form_owned_controls(&dom, form) {
        let state = dom.world().get::<&FormControlState>(control).unwrap();
        assert_eq!(
            validate_control(&state, control, &dom).is_valid(),
            !missing.contains(&control)
        );
    }
}
