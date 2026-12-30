//! The form owner of a control (HTML §4.10.18.3).

use elidex_ecs::{EcsDom, Entity, TagType, MAX_ANCESTOR_DEPTH};
use elidex_plugin::DomString;

use crate::FormControlState;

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
        .get::<&FormControlState>(entity)
        .ok()
        .and_then(|fcs| fcs.form_owner.clone());

    match form_attr {
        Some(form_id) if dom.is_connected(entity) => find_form_by_id(dom, entity, form_id),
        _ => find_form_ancestor(dom, entity),
    }
}

/// The first element in tree order with ID `id` in `control`'s tree, if it is a
/// `<form>`. The empty string is never an ID.
fn find_form_by_id(dom: &EcsDom, control: Entity, id: DomString) -> Option<Entity> {
    if id.is_empty() {
        return None;
    }
    dom.find_by_id(dom.find_tree_root(control), id)
        .filter(|&first| dom.is_html_namespace(first) && dom.has_tag(first, "form"))
}

/// Find the nearest `<form>` ancestor of an entity.
#[must_use]
pub fn find_form_ancestor(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let e = current?;
        let is_form = dom.world().get::<&TagType>(e).is_ok_and(|t| t.0 == "form");
        if is_form {
            return Some(e);
        }
        current = dom.get_parent(e);
    }
    None
}
