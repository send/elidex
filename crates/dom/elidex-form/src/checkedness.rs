//! Writes of the checkedness and the indeterminateness of an input (HTML
//! §4.10.5). Each one that changes a value moves the selector state version of
//! the document ([`EcsDom::selector_state_changed`]).

use elidex_ecs::{EcsDom, Entity};

use crate::{checked_radio_group_members, FormControlKind, FormControlState};

/// Set the checkedness of `entity` as a script or the user does: from now on the
/// `checked` attribute does not change it (HTML §4.10.5 dirty checkedness flag).
///
/// A radio button that is checked now unchecks the other members of its group
/// (HTML §4.10.5.1.16). A no-op for an element that is no form control.
pub fn set_dirty_checkedness(dom: &mut EcsDom, entity: Entity, checked: bool) {
    set_checkedness(dom, entity, checked, true);
}

/// Set the indeterminateness of `entity` (HTML §4.10.5). A no-op for an element
/// that is no form control.
pub fn set_indeterminateness(dom: &mut EcsDom, entity: Entity, indeterminate: bool) {
    let changed = dom
        .world_mut()
        .get::<&mut FormControlState>(entity)
        .is_ok_and(|mut fcs| {
            std::mem::replace(&mut fcs.indeterminate, indeterminate) != indeterminate
        });
    if changed {
        dom.selector_state_changed(entity);
    }
}

/// The values that [`toggle_checkbox`] replaced.
#[must_use = "a canceled click puts them back"]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplacedCheckState {
    checked: bool,
    indeterminate: bool,
}

/// The user switches an enabled check box: its checkedness is inverted and its
/// indeterminateness is set to false (HTML §4.10.5 legacy-pre-activation behavior
/// step 1). `None` if `entity` is no such check box.
pub fn toggle_checkbox(dom: &mut EcsDom, entity: Entity) -> Option<ReplacedCheckState> {
    let replaced = {
        let mut fcs = dom.world_mut().get::<&mut FormControlState>(entity).ok()?;
        if fcs.kind != FormControlKind::Checkbox || fcs.disabled {
            return None;
        }
        fcs.dirty_checkedness = true;
        let checked = fcs.checked;
        fcs.checked = !checked;
        ReplacedCheckState {
            checked,
            indeterminate: std::mem::take(&mut fcs.indeterminate),
        }
    };
    dom.selector_state_changed(entity);
    Some(replaced)
}

/// Undo [`toggle_checkbox`] after a listener canceled the click (HTML §4.10.5
/// legacy-canceled-activation behavior). A check box gets both values back. A listener
/// can have made it a radio button, which is unchecked then, or an input of another
/// type, which stays as it is. The dirty checkedness flag stays set.
pub fn undo_checkbox_toggle(dom: &mut EcsDom, entity: Entity, replaced: ReplacedCheckState) {
    let kind = dom
        .world()
        .get::<&FormControlState>(entity)
        .map(|fcs| fcs.kind);
    let checked = match kind {
        Ok(FormControlKind::Checkbox) => {
            set_indeterminateness(dom, entity, replaced.indeterminate);
            replaced.checked
        }
        Ok(FormControlKind::Radio) => false,
        _ => return,
    };
    if write_checkedness(dom, entity, checked, None) {
        dom.selector_state_changed(entity);
    }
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
    if uncheck_group(dom, entity) {
        dom.selector_state_changed(entity);
    }
}

fn set_checkedness(dom: &mut EcsDom, entity: Entity, checked: bool, dirty: bool) {
    let changed = write_checkedness(dom, entity, checked, Some(dirty));
    if uncheck_group(dom, entity) || changed {
        dom.selector_state_changed(entity);
    }
}

/// [`uncheck_other_members`] without the version. Returns whether there was one to
/// uncheck.
fn uncheck_group(dom: &mut EcsDom, entity: Entity) -> bool {
    let members = checked_radio_group_members(dom, entity);
    for &member in &members {
        write_checkedness(dom, member, false, None);
    }
    !members.is_empty()
}

/// Write the checkedness of one control and its dirty flag if given, and return
/// whether the checkedness changed. Every other write but [`toggle_checkbox`] goes
/// through this one; alone it is for a control that joins no group, which a clone is.
pub(crate) fn write_checkedness(
    dom: &mut EcsDom,
    entity: Entity,
    checked: bool,
    dirty: Option<bool>,
) -> bool {
    dom.world_mut()
        .get::<&mut FormControlState>(entity)
        .is_ok_and(|mut fcs| {
            fcs.dirty_checkedness = dirty.unwrap_or(fcs.dirty_checkedness);
            std::mem::replace(&mut fcs.checked, checked) != checked
        })
}
