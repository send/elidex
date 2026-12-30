//! Writes of the checkedness of an input (HTML §4.10.5).

use elidex_ecs::{EcsDom, ElementState, Entity};

use crate::{checked_radio_group_members, FormControlKind, FormControlState};

/// Set the checkedness of `entity` as a script or the user does: from now on the
/// `checked` attribute does not change it (HTML §4.10.5 dirty checkedness flag).
///
/// A radio button that is checked now unchecks the other members of its group
/// (HTML §4.10.5.1.16). A no-op for an element that is no form control.
pub fn set_dirty_checkedness(dom: &mut EcsDom, entity: Entity, checked: bool) {
    set_checkedness(dom, entity, checked, true);
}

/// Before the listeners of a click of the user on `entity`: the click changes the
/// checkedness, so the flag is set also if a listener cancels it (HTML §4.10.5
/// dirty checkedness flag, legacy-pre-activation behavior).
pub fn click_dirties_checkedness(dom: &mut EcsDom, entity: Entity) {
    let checked = dom
        .world()
        .get::<&FormControlState>(entity)
        .ok()
        .filter(|fcs| match fcs.kind {
            _ if fcs.disabled => false,
            FormControlKind::Checkbox => true,
            FormControlKind::Radio => !fcs.checked,
            _ => false,
        })
        .map(|fcs| fcs.checked);
    if let Some(checked) = checked {
        write_checkedness(dom, entity, checked, Some(true));
    }
}

/// The `checked` attribute of `entity` was added, set or removed (HTML §4.10.5
/// attribute change steps 2): without a dirty checkedness, its addition checks the
/// input and its removal unchecks it.
pub(crate) fn checked_attribute_changed(dom: &mut EcsDom, entity: Entity, present: bool) {
    let follows = {
        let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) else {
            return;
        };
        let was_present = std::mem::replace(&mut fcs.default_checked, present);
        was_present != present && !fcs.dirty_checkedness
    };
    if follows {
        set_checkedness(dom, entity, present, false);
    }
}

/// The checkedness part of the reset algorithm (HTML §4.10.5): the default one,
/// and the flag is cleared.
pub(crate) fn reset_checkedness(dom: &mut EcsDom, entity: Entity) {
    let default = dom
        .world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|fcs| fcs.default_checked);
    set_checkedness(dom, entity, default, false);
}

/// If `entity` is a checked radio button, set the checkedness of the other
/// members of its group to false (HTML §4.10.5.1.16). Their flags stay.
pub(crate) fn uncheck_other_members(dom: &mut EcsDom, entity: Entity) {
    for member in checked_radio_group_members(dom, entity) {
        write_checkedness(dom, member, false, None);
    }
}

fn set_checkedness(dom: &mut EcsDom, entity: Entity, checked: bool, dirty: bool) {
    write_checkedness(dom, entity, checked, Some(dirty));
    uncheck_other_members(dom, entity);
}

/// Write the checkedness of one control, its dirty flag if given, and the bit
/// that `:checked` reads. Every other write goes through this one; alone it is for
/// a control that joins no group, which a clone is.
pub(crate) fn write_checkedness(
    dom: &mut EcsDom,
    entity: Entity,
    checked: bool,
    dirty: Option<bool>,
) {
    {
        let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) else {
            return;
        };
        fcs.checked = checked;
        fcs.dirty_checkedness = dirty.unwrap_or(fcs.dirty_checkedness);
    }
    write_checked_bit(dom, entity, checked);
}

/// Write the bit that `:checked` reads, which follows the checkedness.
pub(crate) fn write_checked_bit(dom: &mut EcsDom, entity: Entity, checked: bool) {
    if let Ok(mut state) = dom.world_mut().get::<&mut ElementState>(entity) {
        state.set(ElementState::CHECKED, checked);
    }
}
