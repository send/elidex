//! Rendering updates and animation frames of the frames of a page.

use std::sync::Arc;

use elidex_ecs::Entity;
use elidex_plugin::Size;
use elidex_script_session::HostDriver;

use super::types::{BrowserToIframe, IframeEntry, IframeHandle, InProcessIframe};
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
    wanted: impl Fn(&InProcessIframe) -> bool,
) -> Option<Vec<usize>> {
    match &entry.handle {
        IframeHandle::InProcess(ip) if wanted(ip) && entry.is_current(&page.dom, entity) => {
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
    wanted: impl Fn(&InProcessIframe) -> bool,
) -> Vec<(Entity, &'a mut InProcessIframe)> {
    let mut frames: Vec<_> = iframes
        .iter_mut()
        .filter_map(|(&entity, entry)| {
            let key = position(page, entity, entry, &wanted)?;
            let IframeHandle::InProcess(ip) = &mut entry.handle else {
                return None;
            };
            Some((key, entity, ip.as_mut()))
        })
        .collect();
    frames.sort_unstable_by(|(a, ..), (b, ..)| a.cmp(b));
    frames
        .into_iter()
        .map(|(_, entity, frame)| (entity, frame))
        .collect()
}

/// The viewport of the document in the `<iframe>` element: the content box of its published
/// layout. `None` if the element has no box.
pub(super) fn frame_viewport(page: &PipelineResult, element: Entity) -> Option<Size> {
    let fragment = page.dom.screen_geometry()?.principal_fragment(element)?;
    Some(fragment.content.size)
}

/// Give each current frame the size of its box. A frame without a box keeps the last one.
fn set_viewports(page: &PipelineResult, iframes: &mut IframeRegistry) {
    let current = iframes
        .iter_mut()
        .filter(|(&e, entry)| entry.is_current(&page.dom, e));
    for (&element, entry) in current {
        match (frame_viewport(page, element), &mut entry.handle) {
            (Some(size), IframeHandle::InProcess(ip)) if ip.pipeline.viewport != size => {
                ip.pipeline.set_viewport(size);
            }
            (Some(size), IframeHandle::OutOfProcess(oop)) if oop.sent_viewport != size => {
                oop.sent_viewport = size;
                let _ = oop.channel.send(BrowserToIframe::SetViewport(size));
            }
            _ => {}
        }
    }
}

/// Update each current frame of this thread that needs it, in tree order, and record its
/// new display list.
pub(in crate::content) fn render_frames(state: &mut ContentState) {
    set_viewports(&state.pipeline, &mut state.iframes);
    let mut frames = frames_in_tree_order(&state.pipeline, &mut state.iframes, |ip| {
        ip.pixels || ip.pipeline.needs_update()
    });
    // HTML §8.1.7.3 "update the rendering": step 8 for each document, then step 10 for each.
    let resized = frames.iter_mut().filter_map(|(_, ip)| {
        let frame = &mut ip.pipeline;
        frame.run_resize_steps().then_some(frame)
    });
    for frame in resized.collect::<Vec<_>>() {
        frame.deliver_media_query_changes();
    }
    let mut lists = Vec::with_capacity(frames.len());
    for (entity, ip) in frames {
        let frame = &mut ip.pipeline;
        if !ip.pixels || frame.needs_update() {
            frame.update_frame();
            frame.settle_backgrounds();
        } else {
            // Repainting a completed image is not a rendering opportunity.
            frame.rebuild_screen_list();
            frame.select_backgrounds();
        }
        ip.pixels = false;
        lists.push((entity, Arc::clone(&frame.display_list)));
    }
    for (entity, list) in lists {
        state.iframes.show(&state.pipeline.dom, entity, list);
    }
}

/// Whether a current frame of this thread needs an update.
pub(in crate::content) fn any_iframe_needs_update(state: &ContentState) -> bool {
    state.iframes.iter().any(|(&entity, entry)| {
        position(&state.pipeline, entity, entry, |ip| {
            ip.pipeline.needs_update()
        })
        .is_some()
    })
}

/// Schedule a rendering opportunity when a child on either side of IPC needs a frame, or when
/// one elsewhere has a request that waits.
pub(in crate::content) fn any_iframe_needs_animation_frame(state: &ContentState) -> bool {
    state.system_visible
        && state.iframes.iter().any(|(_, entry)| match &entry.handle {
            IframeHandle::InProcess(ip) => ip.pipeline.needs_animation_frame(),
            IframeHandle::OutOfProcess(oop) => {
                oop.needs_animation_frame || oop.frame_requested.is_some()
            }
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
    let frames = frames_in_tree_order(&state.pipeline, &mut state.iframes, |ip| {
        ip.pipeline.is_visible()
    });
    let documents = std::iter::once(&mut state.pipeline)
        .chain(frames.into_iter().map(|(_, ip)| &mut ip.pipeline));
    for document in documents {
        if let Some(render) = document.advance_animation_frame(now) {
            document.update_due |= render;
        }
    }
}
