//! One turn of a frame's document.

use super::types::IframeHandle;
use crate::content::ContentState;
use crate::task_turn::TurnRender;
use crate::PipelineResult;

/// Run one turn ([`PipelineResult::run_turn`]) of a frame's document. An update is due if
/// the turn changed something that is painted. Both kinds of frame take their turns here.
pub(in crate::content) fn run_frame_turn(pipeline: &mut PipelineResult) {
    let mut render = TurnRender::default();
    pipeline.run_turn(&mut render);
    pipeline.update_due |= render.needs_render(pipeline);
}

/// Run one turn of each frame on the content thread.
///
/// Script always runs (for correctness), but layout and render are deferred to
/// [`render_frames`](super::render_frames), which updates the frames that need it.
pub(in crate::content) fn run_frame_turns(state: &mut ContentState) {
    let dom = &state.pipeline.dom;
    for (&entity, entry) in state.iframes.iter_mut() {
        // The parent's turn can have removed the element. No script of the frame runs
        // then; the rescan of the same loop turn destroys the document.
        if !entry.is_current(dom, entity) {
            continue;
        }
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            run_frame_turn(&mut ip.pipeline);
        }
    }
}
