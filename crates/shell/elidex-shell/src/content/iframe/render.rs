//! Iframe rendering: display list management for parent compositing.

use elidex_script_session::HostDriver;

use super::types::IframeHandle;

/// Set the `IframeDisplayList` component on an entity in the parent DOM.
///
/// Handles the hecs quirk where `insert_one` fails if the component already
/// exists — removes first, then inserts.
pub(in crate::content) fn set_iframe_display_list(
    dom: &mut elidex_ecs::EcsDom,
    entity: elidex_ecs::Entity,
    display_list: std::sync::Arc<elidex_render::DisplayList>,
) {
    let _ = dom
        .world_mut()
        .remove_one::<elidex_render::IframeDisplayList>(entity);
    let _ = dom
        .world_mut()
        .insert_one(entity, elidex_render::IframeDisplayList(display_list));
}

/// Re-render all in-process iframes that need it.
///
/// Iterates registered iframes and calls `crate::re_render()` on each
/// in-process iframe whose `needs_render` flag is set. Updates the
/// `IframeDisplayList` component on the parent DOM for compositing.
pub(in crate::content) fn re_render_all_iframes(state: &mut crate::content::ContentState) {
    let mut updated: Vec<(
        elidex_ecs::Entity,
        std::sync::Arc<elidex_render::DisplayList>,
    )> = Vec::new();

    for (&entity, entry) in state.iframes.iter_mut() {
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            if ip.needs_render {
                crate::re_render(&mut ip.pipeline);
                ip.needs_render = false;
                let arc_dl = std::sync::Arc::new(ip.pipeline.display_list.clone());
                ip.cached_display_list = Some(std::sync::Arc::clone(&arc_dl));
                updated.push((entity, arc_dl));
            }
        }
    }

    for (entity, dl) in updated {
        set_iframe_display_list(&mut state.pipeline.dom, entity, dl);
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
/// [`tick_iframe_timers`] stays the single consumer. Folded into the event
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

/// Run the tasks that in-process iframes left queued, also in hidden ones.
/// Like a timer, a task may change the child, so its layout and render follow
/// in the next `re_render_all_iframes` call.
pub(in crate::content) fn run_iframe_tasks(state: &mut crate::content::ContentState) {
    for (_, entry) in state.iframes.iter_mut() {
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            ip.needs_render |= ip.pipeline.run_queued_tasks();
        }
    }
}

/// Drain timers for in-process (same-origin) iframes.
///
/// Timers always run (for correctness), but layout/render is deferred
/// to the next `re_render_all_iframes` call via the `needs_render` flag.
pub(in crate::content) fn tick_iframe_timers(
    state: &mut crate::content::ContentState,
    now: std::time::Instant,
) {
    for (_, entry) in state.iframes.iter_mut() {
        if let IframeHandle::InProcess(ref mut ip) = entry.handle {
            if ip
                .pipeline
                .runtime
                .next_timer_deadline()
                .is_some_and(|d| d <= now)
            {
                ip.pipeline.drain_timers();
                ip.needs_render = true;
            }
        }
    }
}
