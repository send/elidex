//! CSS-specific selector traversal helpers.
//!
//! Element-only child / sibling navigation lives on [`EcsDom`]
//! (`first_element_child`, `last_element_child`, `prev_element_sibling`,
//! `next_element_sibling`) — this module keeps only the CSS-specific
//! predicates that the generic DOM layer would not know about.

use elidex_ecs::{EcsDom, Entity, TagType};

/// Return the previous sibling that is an element (has `TagType`).
///
/// Mirrors [`EcsDom::prev_element_sibling`]; kept as a module-local
/// helper so CSS-specific shadow-host fallback semantics (planned when
/// `:host` selectors need it) can evolve without disturbing the generic
/// DOM navigation surface.
pub(super) fn prev_element_sibling(dom: &EcsDom, entity: Entity) -> Option<Entity> {
    dom.prev_element_sibling(entity)
}

/// Check if the entity is the root element (`<html>`).
///
/// The root element is the `<html>` tag whose parent is the document root
/// (an entity without a `TagType` component).
pub(super) fn is_root_element(entity: Entity, dom: &EcsDom) -> bool {
    dom.world()
        .get::<&TagType>(entity)
        .is_ok_and(|t| t.0 == "html")
        && dom
            .get_parent(entity)
            .is_some_and(|p| dom.world().get::<&TagType>(p).is_err())
}

/// Selectors 4 §13.4 compares elements by namespace and local name.
/// Walk physical siblings strictly before or after the subject. Keep the
/// stored spelling intact, including case and colons in foreign names.
pub(super) fn is_type_endpoint(
    dom: &EcsDom,
    entity: Entity,
    mut step: impl FnMut(&EcsDom, Entity) -> Option<Entity>,
) -> bool {
    if !dom.is_element(entity) {
        return false;
    }
    dom.with_tag_name(entity, |name| {
        let Some(name) = name else { return false };
        let namespace = dom.namespace_of(entity);
        let mut current = entity;
        while let Some(sibling) = step(dom, current) {
            if dom.namespace_of(sibling) == namespace && dom.has_tag(sibling, name) {
                return false;
            }
            current = sibling;
        }
        true
    })
}
