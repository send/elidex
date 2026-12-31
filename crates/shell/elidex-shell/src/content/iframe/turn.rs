//! One turn of a frame's document.

use super::types::IframeHandle;
use crate::content::ContentState;
use crate::task_turn::TurnRender;
use crate::PipelineResult;

/// Run one turn ([`PipelineResult::run_turn`]) of a frame's document. An update is due if
/// script changed something that is painted. Return whether only image pixels
/// changed, so the host can repaint without advancing its frame clock.
pub(in crate::content) fn run_frame_turn(pipeline: &mut PipelineResult) -> bool {
    let mut render = TurnRender::default();
    pipeline.run_turn(&mut render);
    if matches!(render, TurnRender::Pixels(_)) {
        return true;
    }
    pipeline.update_due |= render.needs_render(pipeline);
    false
}

impl PipelineResult {
    /// Do not reenter the parent from a listener in the child.
    pub(super) fn take_parent_load(&mut self) -> Option<crate::DocumentGeneration> {
        if !self.dom.is_completely_loaded(self.document) || self.dom.is_destroyed(self.document) {
            return None;
        }
        self.parent_load
            .take()
            .filter(|generation| *generation == self.generation)
    }
}

/// Run one turn of each frame on the content thread.
///
/// Script always runs (for correctness), but layout and render are deferred to
/// [`render_frames`](super::render_frames), which updates the frames that need it.
pub(in crate::content) fn run_frame_turns(state: &mut ContentState) {
    run_local_turns(state, run_frame_turn);
}

#[cfg(test)]
pub(in crate::content) fn run_frame_tasks(state: &mut ContentState) {
    run_local_turns(state, |page| {
        page.run_queued_tasks();
        false
    });
}

fn run_local_turns(state: &mut ContentState, run: impl Fn(&mut PipelineResult) -> bool) {
    let dom = &state.pipeline.dom;
    let start = state.iframes.finished_documents.len();
    for (&entity, (entry, _)) in &mut state.iframes.entries {
        // The parent's turn can have removed the element. No script of the frame runs
        // then; the rescan of the same loop turn destroys the document.
        if !entry.is_current(dom, entity) {
            continue;
        }
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            ip.pixels |= run(&mut ip.pipeline);
            if let Some(generation) = ip.pipeline.take_parent_load() {
                state.iframes.finished_documents.push((entity, generation));
            }
        }
    }
    // The registry is unordered. For local documents finishing in the
    // same turn, retain creation order without reordering earlier reports.
    state.iframes.finished_documents[start..].sort_unstable_by_key(|&(_, generation)| generation);
}
