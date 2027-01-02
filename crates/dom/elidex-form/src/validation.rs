//! Constraint validation of a form (HTML §4.10.21.2). The constraints of one control
//! are in `elidex-form-core`.

use std::collections::HashSet;

use elidex_ecs::{EcsDom, Entity};
use elidex_form_core::validate_group_member;
use elidex_plugin::DomString;

use crate::{
    form_owned_controls, is_constraint_validation_candidate, FormControlKind, FormControlState,
};

/// The *invalid controls* of `form` (HTML §4.10.21.2 *statically validate the
/// constraints* steps 1–3): the candidates for constraint validation that it owns and
/// that do not satisfy their constraints, in tree order. The result of the validation
/// is negative if there is one.
///
/// The caller fires `invalid` at each of them (step 6). The list is complete before
/// the first event, so a listener does not change it.
#[must_use]
pub fn static_validation_failures(dom: &EcsDom, form: Entity) -> Vec<Entity> {
    let mut controls = form_owned_controls(dom, form);
    let checked = checked_groups(dom, &controls);
    controls.retain(|&control| {
        dom.world()
            .get::<&FormControlState>(control)
            .is_ok_and(|state| {
                is_constraint_validation_candidate(&state, control, dom)
                    && !validate_group_member(&state, control, dom, || {
                        checked.contains(&state.name)
                    })
                    .is_valid()
            })
    });
    controls
}

/// The names of the radio button groups with a checked member (HTML §4.10.5.1.16).
/// `controls` are all the controls of one form owner in one tree, so there the name
/// alone tells the group. A radio button without a name is in no group with others.
fn checked_groups(dom: &EcsDom, controls: &[Entity]) -> HashSet<DomString> {
    controls
        .iter()
        .filter_map(|&control| dom.world().get::<&FormControlState>(control).ok())
        .filter(|state| {
            state.kind == FormControlKind::Radio && state.checked && !state.name.is_empty()
        })
        .map(|state| state.name.clone())
        .collect()
}

#[cfg(test)]
#[path = "validation_tests.rs"]
mod tests;
