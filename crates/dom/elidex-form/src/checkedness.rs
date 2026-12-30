//! Writes of the checkedness of an input (HTML §4.10.5).

use elidex_ecs::{EcsDom, ElementState, Entity};

use crate::{find_radio_group_scoped, FormControlKind, FormControlState};

/// Set the checkedness of `entity`. A radio button that is checked now unchecks
/// the other members of its group (HTML §4.10.5.1.16).
///
/// A no-op for an element that is no form control.
pub fn set_checkedness(dom: &mut EcsDom, entity: Entity, checked: bool) {
    if write(dom, entity, checked) {
        uncheck_other_members(dom, entity);
    }
}

/// If `entity` is a checked radio button, set the checkedness of the other
/// members of its group to false (HTML §4.10.5.1.16).
pub(crate) fn uncheck_other_members(dom: &mut EcsDom, entity: Entity) {
    let is_checked_radio = dom
        .world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|fcs| fcs.kind == FormControlKind::Radio && fcs.checked);
    if !is_checked_radio {
        return;
    }
    for member in find_radio_group_scoped(dom, entity) {
        if member != entity {
            write(dom, member, false);
        }
    }
}

/// Write the state of one control and the bit that `:checked` reads. Returns
/// `false` for an element that is no form control.
fn write(dom: &mut EcsDom, entity: Entity, checked: bool) -> bool {
    {
        let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) else {
            return false;
        };
        fcs.checked = checked;
    }
    if let Ok(mut state) = dom.world_mut().get::<&mut ElementState>(entity) {
        state.set(ElementState::CHECKED, checked);
    }
    true
}
