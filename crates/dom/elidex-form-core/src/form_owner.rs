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

/// The *listed elements* (HTML §4.10.2) whose form owner is `form`, in tree order.
/// Form-associated custom elements are missing (`#11-element-internals`).
///
/// It answers from the tree as it is at the call: a listed element of the tree of
/// `form` is in the result exactly if [`resolve_form_owner`] gives `form` for it. An
/// element needs no `FormControlState` to be listed.
#[must_use]
pub fn form_owned_controls(dom: &EcsDom, form: Entity) -> Vec<Entity> {
    // The elements of one tree are all connected or all not. Only a connected one
    // is associated by its `form` attribute.
    let connected = dom.is_connected(form);
    let id = dom.get_attribute(form, "id").filter(|id| !id.is_empty());
    // Without an ID to name, or outside of a document, a form owns only descendants.
    let root = if connected && id.is_some() {
        dom.find_tree_root(form)
    } else {
        form
    };
    // The answer for this ID is the same for each control of the tree.
    let mut form_has_id_first = None;
    let mut owns = |control| {
        let named = if connected {
            dom.get_attribute(control, "form")
        } else {
            None
        };
        match named {
            None => find_form_ancestor(dom, control) == Some(form),
            Some(named) if Some(&named) == id.as_ref() => *form_has_id_first
                .get_or_insert_with(|| find_form_by_id(dom, form, named) == Some(form)),
            Some(_) => false,
        }
    };
    let mut controls = Vec::new();
    dom.traverse_descendants(root, |node| {
        if is_listed(dom, node) && owns(node) {
            controls.push(node);
        }
        true
    });
    controls
}

/// Whether `entity` is a *listed element* (HTML §4.10.2).
fn is_listed(dom: &EcsDom, entity: Entity) -> bool {
    let names = [
        "button", "fieldset", "input", "object", "output", "select", "textarea",
    ];
    dom.html_name_among(entity, &names).is_some()
}

/// Whether `entity` is a *resettable element* (HTML §4.10.2), which an `input` is in
/// each of its states.
#[must_use]
pub fn is_resettable(dom: &EcsDom, entity: Entity) -> bool {
    dom.html_name_among(entity, &["input", "output", "select", "textarea"])
        .is_some()
}

/// The `form` getter of a legend (HTML §4.10.16): the form owner of its parent,
/// if that is a `<fieldset>`.
#[must_use]
pub fn legend_form_owner(dom: &EcsDom, legend: Entity) -> Option<Entity> {
    dom.get_parent(legend)
        .filter(|&parent| dom.matches_element_name(parent, ElementNameQuery::Html("fieldset")))
        .and_then(|fieldset| resolve_form_owner(dom, fieldset))
}

/// The first element in tree order with ID `id` in the tree of `node`, if it is a
/// `<form>`. The empty string is never an ID.
fn find_form_by_id(dom: &EcsDom, node: Entity, id: DomString) -> Option<Entity> {
    if id.is_empty() {
        return None;
    }
    dom.find_by_id(dom.find_tree_root(node), id)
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
#[path = "form_owner_listing_tests.rs"]
mod listing_tests;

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
