//! One turn of a frame's document.

use super::types::IframeHandle;
use crate::content::ContentState;
use crate::task_turn::TurnRender;
use crate::PipelineResult;

/// Run one turn ([`PipelineResult::run_turn`]) of a frame's document and say whether
/// the frame must be rendered. Both kinds of frame take their turns here.
pub(in crate::content) fn run_frame_turn(pipeline: &mut PipelineResult) -> bool {
    let mut render = TurnRender::default();
    pipeline.run_turn(&mut render);
    render.needs_render(pipeline)
}

/// Run one turn of each frame on the content thread.
///
/// Script always runs (for correctness), but layout and render are deferred to the
/// next `re_render_all_iframes` call via the `needs_render` flag.
pub(in crate::content) fn run_frame_turns(state: &mut ContentState) {
    let dom = &state.pipeline.dom;
    for (&entity, entry) in state.iframes.iter_mut() {
        // The parent's turn can have removed the element. No script of the frame runs
        // then; the rescan of the same loop turn destroys the document.
        if !entry.is_current(dom, entity) {
            continue;
        }
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            ip.needs_render |= run_frame_turn(&mut ip.pipeline);
        }
    }
}
