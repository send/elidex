//! The state of a control that a pseudo-class asks for (HTML §4.16.3), read
//! from its [`FormControlState`].

use elidex_ecs::{EcsDom, Entity};

use crate::{FormControlKind, FormControlState};

/// Whether `entity` is a check box or a radio button whose checkedness is true
/// (HTML §4.16.3 `:checked`).
#[must_use]
pub fn is_checked(dom: &EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|fcs| {
            fcs.checked && matches!(fcs.kind, FormControlKind::Checkbox | FormControlKind::Radio)
        })
}

/// Whether `entity` is a check box without a `switch` attribute whose
/// indeterminateness is true (HTML §4.16.3 `:indeterminate`).
///
/// A radio button whose group has no checked one is missing
/// (`#11-css-radio-indeterminate-pseudo-class`).
#[must_use]
pub fn is_indeterminate(dom: &EcsDom, entity: Entity) -> bool {
    let set = dom
        .world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|fcs| fcs.indeterminate && fcs.kind == FormControlKind::Checkbox);
    set && !dom.has_attribute(entity, "switch")
}
