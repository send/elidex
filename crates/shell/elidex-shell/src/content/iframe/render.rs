//! Rendering updates and animation frames of the frames of a page.

use std::sync::Arc;

use elidex_ecs::Entity;
use elidex_script_session::HostDriver;

use super::types::{IframeEntry, IframeHandle};
use super::IframeRegistry;
use crate::content::ContentState;
use crate::PipelineResult;

/// The position in the shadow-including tree order of the page of a current frame of this
/// thread that `wanted` selects. The wait and the updates both ask here, so no frame is
/// waited for that is not updated.
fn position(
    page: &PipelineResult,
    entity: Entity,
    entry: &IframeEntry,
    wanted: impl Fn(&PipelineResult) -> bool,
) -> Option<Vec<usize>> {
    match &entry.handle {
        IframeHandle::InProcess(ip)
            if wanted(&ip.pipeline) && entry.is_current(&page.dom, entity) =>
        {
            crate::animation::document_order_key(&page.dom, page.document, entity)
        }
        _ => None,
    }
}

/// The frames that have a [`position`], in that order (HTML §8.1.7.3 "update the rendering"
/// step 2).
fn frames_in_tree_order<'a>(
    page: &PipelineResult,
    iframes: &'a mut IframeRegistry,
    wanted: impl Fn(&PipelineResult) -> bool,
) -> Vec<(Entity, &'a mut PipelineResult)> {
    let mut frames: Vec<_> = iframes
        .iter_mut()
        .filter_map(|(&entity, entry)| {
            let key = position(page, entity, entry, &wanted)?;
            let IframeHandle::InProcess(ip) = &mut entry.handle else {
                return None;
            };
            Some((key, entity, &mut ip.pipeline))
        })
        .collect();
    frames.sort_unstable_by(|(a, ..), (b, ..)| a.cmp(b));
    frames
        .into_iter()
        .map(|(_, entity, frame)| (entity, frame))
        .collect()
}

/// Update each current frame of this thread that needs it, in tree order, and record its
/// new display list.
pub(in crate::content) fn render_frames(state: &mut ContentState) {
    let updated: Vec<_> = frames_in_tree_order(
        &state.pipeline,
        &mut state.iframes,
        PipelineResult::needs_update,
    )
    .into_iter()
    .map(|(entity, frame)| {
        frame.update_frame();
        (entity, Arc::clone(&frame.display_list))
    })
    .collect();
    for (entity, list) in updated {
        state.iframes.show(entity, list);
    }
}

/// Whether a current frame of this thread needs an update.
pub(in crate::content) fn any_iframe_needs_update(state: &ContentState) -> bool {
    state.iframes.iter().any(|(&entity, entry)| {
        position(&state.pipeline, entity, entry, PipelineResult::needs_update).is_some()
    })
}

/// Schedule a rendering opportunity when a child on either side of IPC needs a frame.
pub(in crate::content) fn any_iframe_needs_animation_frame(state: &ContentState) -> bool {
    state.system_visible
        && state.iframes.iter().any(|(_, entry)| match &entry.handle {
            IframeHandle::InProcess(ip) => ip.pipeline.needs_animation_frame(),
            IframeHandle::OutOfProcess(oop) => oop.needs_animation_frame,
        })
}

/// Earliest pending timer deadline across in-process iframes. PEEK only —
/// [`run_frame_turns`](super::run_frame_turns) stays the single consumer. Folded into the event
/// loop's idle-wait timeout so a child timer wakes the parent's wait.
pub(in crate::content) fn next_iframe_timer_deadline(
    state: &ContentState,
) -> Option<std::time::Instant> {
    state
        .iframes
        .iter()
        .filter_map(|(_, entry)| match entry.handle {
            IframeHandle::InProcess(ref ip) => ip.pipeline.runtime.next_timer_deadline(),
            IframeHandle::OutOfProcess(_) => None,
        })
        .min()
}

/// The animation events of one rendering opportunity (HTML §8.1.7.3 "update the rendering"
/// step 11), of the page and of its visible frames in tree order. Step 2 fixes the list of
/// documents: a listener that moves or removes an `<iframe>` element changes the next
/// opportunity, not this one. A document whose animations moved or got an event is due for
/// an update.
pub(in crate::content) fn run_document_frames(state: &mut ContentState, now: std::time::Instant) {
    let frames = frames_in_tree_order(
        &state.pipeline,
        &mut state.iframes,
        PipelineResult::is_visible,
    );
    let documents =
        std::iter::once(&mut state.pipeline).chain(frames.into_iter().map(|(_, frame)| frame));
    for document in documents {
        if let Some(render) = document.advance_animation_frame(now) {
            document.update_due |= render;
        }
    }
}
