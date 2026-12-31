//! The form owner of a control (HTML §4.10.18.3).

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};
use elidex_plugin::DomString;

/// Resolve the form owner of a form control.
///
/// HTML §4.10.18.3 *reset the form owner* steps 3–4: a connected control with a
/// `form` attribute is owned by the first element in its tree with that ID, if
/// that element is a form, and has no owner otherwise. Any other control is owned
/// by its nearest ancestor form.
///
/// The owner is recomputed at each call (`#11-form-owner-ecs-component`).
#[must_use]
pub fn resolve_form_owner(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let form_attr = dom
        .world()
        .get::<&Attributes>(entity)
        .ok()
        .and_then(|attrs| attrs.get("form").cloned());

    match form_attr {
        Some(form_id) if dom.is_connected(entity) => find_form_by_id(dom, entity, form_id),
        _ => find_form_ancestor(dom, entity),
    }
}

/// The `form` getter of a legend (HTML §4.10.16): the form owner of its parent,
/// if that is a `<fieldset>`.
#[must_use]
pub fn legend_form_owner(dom: &EcsDom, legend: Entity) -> Option<Entity> {
    dom.get_parent(legend)
        .filter(|&parent| dom.matches_element_name(parent, ElementNameQuery::Html("fieldset")))
        .and_then(|fieldset| resolve_form_owner(dom, fieldset))
}

/// The first element in tree order with ID `id` in `control`'s tree, if it is a
/// `<form>`. The empty string is never an ID.
fn find_form_by_id(dom: &EcsDom, control: Entity, id: DomString) -> Option<Entity> {
    if id.is_empty() {
        return None;
    }
    dom.find_by_id(dom.find_tree_root(control), id)
        .filter(|&first| dom.matches_element_name(first, ElementNameQuery::Html("form")))
}

/// Find the nearest HTML `<form>` ancestor of an entity. A valid chain of parents
/// has each entity at most once, so the size of the world ends a corrupt one.
fn find_form_ancestor(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    std::iter::successors(Some(entity), |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
        .find(|&node| dom.matches_element_name(node, ElementNameQuery::Html("form")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_attribute_names_the_owner_of_each_control() {
        for tag in [
            "input", "button", "textarea", "select", "output", "fieldset",
        ] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let mut element = |parent, tag: &str, name: &str, value: &str| {
                let mut attrs = Attributes::default();
                attrs.set(name, value);
                let element = dom.create_element_ownerless_fixture(tag, attrs);
                assert!(dom.append_child(parent, element));
                element
            };
            let outer = element(doc, "form", "id", "outer");
            let inner = element(outer, "form", "id", "inner");
            let control = element(inner, tag, "form", "outer");
            let plain = element(inner, tag, "name", "outer");
            assert_eq!(resolve_form_owner(&dom, control), Some(outer), "{tag}");
            assert_eq!(resolve_form_owner(&dom, plain), Some(inner), "{tag}");
        }
    }

    #[test]
    fn a_form_far_above_is_found() {
        let mut dom = EcsDom::new();
        let form = dom.create_element_ownerless_fixture("form", Attributes::default());
        let mut parent = form;
        for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
            let child = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, child));
            parent = child;
        }
        assert_eq!(find_form_ancestor(&dom, parent), Some(form));
    }
}
