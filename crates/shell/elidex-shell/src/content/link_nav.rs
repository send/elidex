//! The `<a href>` **default-navigation** path for a primary-button click — the
//! WHATWG HTML §4.6.5 Following hyperlinks / §7.4.2.4 link-activation resolution
//! (target attribute §4.6.2 + `_blank` / `_top` / `_parent` / named-frame sandbox
//! gates [§7.1.5 Sandboxing `allow-popups` / §7.4.2.4 allowed-to-navigate] + navigate), carved
//! out of [`super::event_handlers::handle_click`] as a cohesive unit distinct
//! from event dispatch (touch-time split, CLAUDE.md "1000-line debt = touch-time
//! split").

use elidex_ecs::Entity;
use elidex_script_session::{HostDriver, NavigationType};

use crate::app::navigation::{nav_scheme_allowed, parse_nav_url};

use super::navigation::{handle_navigate, HistoryCursorOp};
use super::ContentState;

/// Whether the Window of the document that has the link has transient activation (HTML
/// §6.4.1). The default action reads it after the listeners of the click, which can
/// consume it.
pub(super) fn link_source_has_activation(state: &ContentState) -> bool {
    state.pipeline.has_transient_activation()
}

/// Perform an `<a href>` element's **default navigation** for a click that the
/// Phase-1 drain did NOT suppress: resolve the hit entity's link-ancestor target,
/// apply the `_blank` / `_top` / `_parent` / named-frame sandbox gates, and
/// navigate — or, when there is no eligible link, ship the current frame.
///
/// `eligible` is the caller's `click.button == 0 && !click_prevented`: a
/// non-primary button (auxclick) or a `preventDefault()`'d primary click skips
/// the default action and simply ships the re-rendered frame. Every navigate path
/// ships its own display list before returning, so this is the sole owner of the
/// click turn's post-drain frame shipping (its callers do not ship again).
pub(super) fn perform_link_default_navigation(
    state: &mut ContentState,
    hit_entity: Entity,
    eligible: bool,
) {
    // Link navigation: if click was not prevented, check for <a href>.
    if eligible {
        if let Some((href, target_attr)) =
            crate::app::events::find_link_ancestor_with_target(&state.pipeline.dom, hit_entity)
        {
            let target = target_attr
                .as_ref()
                .and_then(elidex_plugin::DomString::as_scalar);
            // HTML §4.6.5 parses the URL (step 4) before it chooses the navigable
            // (step 7). The `_blank` arm tests the scheme after that choice.
            let resolved = parse_nav_url(&state.pipeline.url_environment(), &href)
                .filter(|url| target == Some("_blank") || nav_scheme_allowed(url));
            if let Some(target_url) = resolved {
                match target {
                    Some("_blank") => {
                        // Sandbox allow-popups check (WHATWG HTML §7.1.5 Sandboxing,
                        // `allow-popups` keyword / sandboxed auxiliary navigation
                        // browsing context flag):
                        // block popup navigation from sandboxed iframes without
                        // the allow-popups flag.
                        if !state.pipeline.runtime.popups_allowed() {
                            state.send_picture();
                            return;
                        }
                        // Open in a new tab (§7.3.1.7 step 8.1 consumes).
                        state.consume_user_activation();
                        if nav_scheme_allowed(&target_url) {
                            state.notify_browser(crate::ipc::ContentToBrowser::OpenNewTab(
                                target_url,
                            ));
                        }
                        state.send_picture();
                        return;
                    }
                    Some("_top" | "_parent")
                        if !elidex_plugin::sandbox::top_navigation_allowed(
                            state.pipeline.runtime.sandbox_flags(),
                            link_source_has_activation(state),
                        ) =>
                    {
                        // Sandbox top-navigation check (WHATWG HTML §7.4.2.4
                        // *allowed by sandboxing to navigate* steps 3.1/3.2):
                        // block navigation to parent/top from a sandboxed iframe
                        // lacking a top-navigation grant.
                        state.send_picture();
                        return;
                    }
                    Some("_top" | "_parent") => {
                        // Fall through to navigate current document
                        // (true parent/top navigation requires multi-process IPC).
                    }
                    _ if target_attr.as_ref().is_some_and(|name| {
                        !name.is_empty() && name.units().next() != Some(u16::from(b'_'))
                    }) =>
                    {
                        // Named target: look for an iframe with matching name.
                        if let Some(iframe_entity) = target_attr
                            .as_ref()
                            .and_then(|name| super::iframe::find_iframe_by_name(state, name))
                        {
                            super::iframe::navigate_iframe(state, iframe_entity, &target_url);
                            state.update_documents();
                            state.send_picture();
                            return;
                        }
                        // No matching iframe → fall through to normal navigation.
                    }
                    _ => {
                        // _self or no target → navigate current document.
                    }
                }
                state.send_picture();
                let document_url = state.pipeline.runtime.current_url();
                let cursor_op = HistoryCursorOp::for_request(
                    NavigationType::Push,
                    &target_url,
                    document_url.as_ref(),
                );
                handle_navigate(state, &target_url, cursor_op, None);
                return;
            }
        }
    }

    state.send_picture();
}
