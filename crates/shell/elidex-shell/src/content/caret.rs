//! Where a press puts the text entry cursor of a text control. The next
//! display list has the control scrolled to it.

use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_layout::HitTestResult;

use crate::ipc::MouseClickEvent;
use crate::screen_list::ShowCursor;
use crate::PipelineResult;

/// Whether the press goes on to the cursor and then the focus after the dispatch of
/// `mousedown` at `target`: no listener canceled the event or removed the target.
///
/// Pointer Events 4 §11.2.12 "handle native mouse down", steps 8 and 9: the focusing steps
/// follow the dispatch, if it was not canceled. The cursor comes between the two, so that
/// what a `focus` listener selects stays (elidex; the specification has no such step).
pub(super) fn follows_mousedown(pipeline: &PipelineResult, target: Entity, canceled: bool) -> bool {
    !canceled && pipeline.dom.is_connected(target)
}

/// Put the cursor of a text control at the pressed point, or with Shift extend its
/// selection to there. Only for the primary button. Returns whether the cursor was put.
///
/// To be called if [`follows_mousedown`]. The control is taken as the listeners left it.
pub(super) fn place_on_mousedown(
    pipeline: &mut PipelineResult,
    hit: &HitTestResult,
    click: &MouseClickEvent,
) -> bool {
    let control = hit.box_entity;
    if click.button != 0
        || elidex_form::is_fieldset_disabled(control, &pipeline.dom)
        || !pipeline
            .dom
            .world()
            .get::<&FormControlState>(control)
            .is_ok_and(|fcs| fcs.kind.is_text_control() && !fcs.disabled)
    {
        return false;
    }
    let position =
        elidex_render::text_field_position_at(&pipeline.dom, &pipeline.font_db, control, hit.point);
    let Some(position) = position else {
        return false;
    };
    if let Ok(mut fcs) = pipeline
        .dom
        .world_mut()
        .get::<&mut FormControlState>(control)
    {
        if click.mods.shift {
            fcs.extend_selection_to(position);
        } else {
            fcs.set_cursor(position);
        }
    }
    let _ = pipeline.dom.world_mut().insert_one(control, ShowCursor);
    true
}
