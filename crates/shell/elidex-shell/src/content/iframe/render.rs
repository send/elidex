//! Rendering updates and animation frames of the frames of a page.

use std::sync::Arc;

use elidex_script_session::HostDriver;

use super::types::IframeHandle;

/// Run the rendering update of each in-process frame whose `needs_render` is set, and
/// record its new display list.
pub(in crate::content) fn re_render_all_iframes(state: &mut crate::content::ContentState) {
    let mut updated = Vec::new();
    for (&entity, entry) in state.iframes.iter_mut() {
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            if ip.needs_render {
                ip.pipeline.render_after_tasks();
                ip.needs_render = false;
                updated.push((entity, Arc::clone(&ip.pipeline.display_list)));
            }
        }
    }
    for (entity, list) in updated {
        state.iframes.show(entity, list);
    }
}

/// Whether any in-process iframe has a pending rendering update
/// (`needs_render` set). PEEK only — [`re_render_all_iframes`] stays the single
/// consumer that runs the child update and clears the flag. The child's
/// rendering update runs only inside the parent's (`ContentState::re_render`),
/// so the event loop feeds this into the parent's render decision.
pub(in crate::content) fn any_iframe_needs_render(state: &crate::content::ContentState) -> bool {
    state.iframes.iter().any(
        |(_, entry)| matches!(entry.handle, IframeHandle::InProcess(ref ip) if ip.needs_render),
    )
}

/// Schedule a rendering opportunity when a child on either side of IPC needs a frame.
pub(in crate::content) fn any_iframe_needs_animation_frame(
    state: &crate::content::ContentState,
) -> bool {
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
    state: &crate::content::ContentState,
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

/// HTML “update the rendering” step 2 selects documents in container order before
/// step 11 dispatches animation events. A listener can reorder containers for the next frame.
/// Returns the parent's render request; each child retains its own request.
pub(in crate::content) fn advance_document_animation_frames(
    state: &mut crate::content::ContentState,
    now: std::time::Instant,
) -> bool {
    // HTML step 3 excludes hidden documents from this opportunity, even if
    // the turn was woken by input or a timer. Descendants share the tab visibility.
    if !state.system_visible {
        return false;
    }
    let dom = &state.pipeline.dom;
    let mut children: Vec<_> = state
        .iframes
        .iter_mut()
        .filter_map(|(&entity, entry)| {
            if !entry.is_current(dom, entity) {
                return None;
            }
            let IframeHandle::InProcess(ip) = &mut entry.handle else {
                return None;
            };
            if !ip.pipeline.is_visible() {
                return None;
            }
            let key = crate::animation::document_order_key(dom, state.pipeline.document, entity)?;
            Some((key, ip))
        })
        .collect();
    children.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    let parent_needs_render = state.pipeline.advance_animation_frame(now);
    for (_, child) in children {
        child.needs_render |= child.pipeline.advance_animation_frame(now);
    }
    parent_needs_render
}
