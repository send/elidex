//! The text entry cursor of a text control: where a press puts it, and the scroll of the
//! control that keeps it in view.

use elidex_ecs::Entity;
use elidex_form::{FormControlKind, FormControlState};
use elidex_layout::HitTestResult;
use elidex_plugin::LayoutBox;

use crate::ipc::MouseClickEvent;
use crate::PipelineResult;

/// After the dispatch of `mousedown` at `hit`: put the cursor of a text control at the
/// pressed point, or with Shift extend its selection to there. Only for the primary button,
/// and not if a listener canceled the event. Returns whether the cursor was put.
///
/// The control is taken as the listeners left it.
pub(super) fn place_on_mousedown(
    pipeline: &mut PipelineResult,
    hit: &HitTestResult,
    click: &MouseClickEvent,
    canceled: bool,
) -> bool {
    let control = hit.entity;
    if canceled
        || click.button != 0
        || !pipeline.dom.is_connected(control)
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
    update_scroll_offset(pipeline, control);
    true
}

/// Scroll a single-line text control so that its caret is inside it, and no further than
/// the end of its text.
pub(super) fn update_scroll_offset(pipeline: &mut PipelineResult, control: Entity) {
    let dom = &mut pipeline.dom;
    let is_single_line = dom
        .world()
        .get::<&FormControlState>(control)
        .is_ok_and(|fcs| FormControlKind::is_single_line_text(fcs.kind));
    if !is_single_line {
        return;
    }
    let Ok(width) = dom
        .world()
        .get::<&LayoutBox>(control)
        .map(|layout| layout.content.size.width)
    else {
        return;
    };
    let Some(caret) = elidex_render::text_field_caret(dom, &pipeline.font_db, control) else {
        return;
    };
    if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(control) {
        fcs.scroll_offset_x = fcs
            .scroll_offset_x
            .max(caret.right - width)
            .min(caret.left)
            .clamp(0., (caret.line_right - width).max(0.));
    }
}
