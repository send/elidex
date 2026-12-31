//! The entries of a select (HTML §4.10.22.4 step 5.6).

use elidex_ecs::{Attributes, EcsDom, Entity};

use crate::{collect_form_data, create_form_control_state};

fn element(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut attributes = Attributes::default();
    for (name, value) in attrs {
        attributes.set(*name, *value);
    }
    let entity = dom.create_element_ownerless_fixture(tag, attributes);
    assert!(dom.append_child(parent, entity));
    entity
}

/// A form with a select that has an option in an `optgroup` and one after it.
fn form(select: &[(&str, &str)], options: [&[(&str, &str)]; 2]) -> (EcsDom, Entity, [Entity; 2]) {
    let mut dom = EcsDom::new();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    let mut attrs = vec![("name", "s")];
    attrs.extend(select);
    let select = element(&mut dom, form, "select", &attrs);
    let group = element(&mut dom, select, "optgroup", &[]);
    let grouped = element(&mut dom, group, "option", options[0]);
    let _ = element(&mut dom, select, "option", options[1]);
    assert!(create_form_control_state(&mut dom, select));
    elidex_form_core::settle_created_selects(&mut dom, form);
    (dom, form, [group, grouped])
}

fn sent(dom: &EcsDom, form: Entity) -> Vec<String> {
    collect_form_data(dom, form)
        .iter()
        .map(|entry| format!("{}={}", entry.name.to_scalar(), entry.value.to_scalar()))
        .collect()
}

const A: (&str, &str) = ("value", "a");
const B: (&str, &str) = ("value", "b");
const SELECTED: (&str, &str) = ("selected", "");
const DISABLED: (&str, &str) = ("disabled", "");

#[test]
fn the_selected_option_has_an_entry_also_with_an_empty_value() {
    let (dom, root, _) = form(&[], [&[A], &[B, SELECTED]]);
    assert_eq!(sent(&dom, root), ["s=b"]);
    let (dom, root, _) = form(&[], [&[A], &[("value", ""), SELECTED]]);
    assert_eq!(sent(&dom, root), ["s="]);
}

#[test]
fn a_selected_option_that_is_disabled_has_no_entry() {
    let (dom, root, _) = form(&[], [&[A, SELECTED, DISABLED], &[B]]);
    assert_eq!(sent(&dom, root), [""; 0]);
}

#[test]
fn a_select_without_a_selected_option_has_no_entry() {
    let (dom, root, _) = form(&[("size", "2")], [&[A], &[B]]);
    assert_eq!(sent(&dom, root), [""; 0]);
}

/// Disabledness is that of the time of the submission.
#[test]
fn an_option_or_its_group_that_is_disabled_later_has_no_entry() {
    for multiple in [&[][..], &[("multiple", "")][..]] {
        for which in [0, 1] {
            let (mut dom, root, nodes) = form(multiple, [&[A, SELECTED], &[B]]);
            assert_eq!(sent(&dom, root), ["s=a"]);
            assert!(dom.set_attribute(nodes[which], "disabled", "").did_set);
            assert_eq!(sent(&dom, root), [""; 0], "{multiple:?} {which}");
            dom.remove_attribute(nodes[which], "disabled");
            assert_eq!(sent(&dom, root), ["s=a"]);
        }
    }
}

/// Without `multiple` the last option with the `selected` attribute is selected.
#[test]
fn the_last_of_two_selected_options_has_the_entry() {
    let same = ("value", "x");
    let (dom, root, _) = form(&[], [&[same, SELECTED, DISABLED], &[same, SELECTED]]);
    assert_eq!(sent(&dom, root), ["s=x"]);
    let (dom, root, _) = form(&[], [&[A, SELECTED], &[B, SELECTED]]);
    assert_eq!(sent(&dom, root), ["s=b"]);
}

#[test]
fn a_size_of_zero_selects_no_option_by_default() {
    let (dom, root, _) = form(&[("size", "0")], [&[A], &[B]]);
    assert_eq!(sent(&dom, root), [""; 0]);
}
