//! CSS-specific selector traversal helpers.
//!
//! Element-only child / sibling navigation lives on [`EcsDom`]
//! (`first_element_child`, `last_element_child`, `prev_element_sibling`,
//! `next_element_sibling`) — this module keeps only the CSS-specific
//! predicates that the generic DOM layer would not know about.

use super::AnPlusB;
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

pub(super) fn is_type_endpoint(
    dom: &EcsDom,
    entity: Entity,
    step: impl FnMut(&EcsDom, Entity) -> Option<Entity>,
) -> bool {
    matches_type_position(dom, entity, step, AnPlusB::FIRST)
}

/// Selectors 4 §13.4 compares elements by namespace and local name.
/// Walk physical siblings strictly before or after the subject. Keep the
/// stored spelling intact, including case and colons in foreign names.
pub(super) fn matches_type_position(
    dom: &EcsDom,
    entity: Entity,
    step: impl FnMut(&EcsDom, Entity) -> Option<Entity>,
    formula: AnPlusB,
) -> bool {
    if !dom.is_element(entity) {
        return false;
    }
    dom.with_tag_name(entity, |name| {
        let Some(name) = name else { return false };
        let namespace = dom.namespace_of(entity);
        matches_position(
            dom,
            entity,
            step,
            |sibling| dom.namespace_of(sibling) == namespace && dom.has_tag(sibling, name),
            formula,
        )
    })
}

// The subject is already a member. Stop at the first peer for endpoints.
pub(super) fn matches_position(
    dom: &EcsDom,
    entity: Entity,
    mut step: impl FnMut(&EcsDom, Entity) -> Option<Entity>,
    qualifies: impl Fn(Entity) -> bool,
    formula: AnPlusB,
) -> bool {
    if formula == AnPlusB::IDENTITY {
        return true;
    }
    #[cfg(test)]
    super::rank::stats::record(|s| {
        s.starts += 1;
        s.independent += 1;
    });
    let mut current = entity;
    let mut position = 1;
    while let Some(sibling) = step(dom, current) {
        #[cfg(test)]
        super::rank::stats::record(|s| s.independent += 1);
        if qualifies(sibling) {
            if formula == AnPlusB::FIRST {
                return false;
            }
            position += 1;
        }
        current = sibling;
    }
    formula.matches(position)
}
