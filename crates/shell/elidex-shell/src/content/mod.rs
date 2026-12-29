//! Content thread: owns the DOM, JS runtime, and rendering pipeline.
//!
//! The content thread runs a message loop, processing events from the browser
//! thread and sending back display list updates.

mod browser_channel;
pub(crate) use browser_channel::BrowserChannel;
mod caret;
#[cfg(test)]
mod caret_tests;
mod drain_host;
mod event_handlers;
mod event_loop;
pub(crate) mod focus;
mod form_input;
pub(crate) mod iframe;
mod ime;
mod link_nav;
mod message_dispatch;
mod navigation;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod place_alignment_tests;
#[cfg(test)]
mod pointer_events_tests;
pub(crate) mod scroll;
mod unload_prompt;
pub(crate) mod user_activation;
#[cfg(test)]
mod user_activation_tests;
#[cfg(test)]
mod visibility_tests;

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use elidex_ecs::Entity;
use elidex_navigation::{NavigationController, TraversalQueue};
use elidex_render::PictureUpdate;
use elidex_script_session::HostDriver;

use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};
use crate::pipeline::error_document::{error_document, LoadFailure, NavigableFacts};
use crate::PipelineResult;

/// Default poll interval when no timers or animations are active.
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Target frame interval (~60 fps) for the animation frame loop.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Caret blink interval (500ms per HTML spec recommendation).
const CARET_BLINK_INTERVAL: Duration = Duration::from_millis(500);

/// State owned by the content thread.
///
/// `hover_chain` and `active_chain` are bounded by [`elidex_ecs::MAX_ANCESTOR_DEPTH`]
/// (the depth limit enforced by [`collect_hover_chain`](crate::app::hover::collect_hover_chain)).
struct ContentState {
    /// Latest visibility input accepted by the traversable owner (HTML §6.2).
    system_visible: bool,
    #[cfg(test)]
    on_top_publication: Option<fn(&crate::PipelineResult)>,
    pipeline: PipelineResult,
    /// This content thread's clone of the process-wide `localStorage` backend
    /// (WHATWG HTML §12.2.3). Threaded from the browser process at spawn so every
    /// same-origin tab shares ONE registry + disk tree. Held here so (a) the
    /// per-turn `flush_dirty` in the content event loop persists dirty origins,
    /// and (b) in-thread navigation / iframe rebuilds re-install the SAME manager
    /// into the fresh pipeline (F14 / §4.3.3).
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    /// This page/browsing-context's Service Worker client id (WHATWG SW §4.2
    /// `Client.id`). The shell is the SOLE minter (the VM has no window-side
    /// client id); minted once per `ContentState` at construction and fed to
    /// `SwFetchRequest.client_id` (→ `FetchEvent.clientId`, SW §4.6.3) and, when
    /// the PostMessage arm lands (2e-b), `ContentToSw::PostMessage.client_id` —
    /// the ONE generator so all SW client-id reads agree (§6.4).
    client_id: String,
    channel: BrowserChannel,
    nav_controller: NavigationController,
    /// The traversable's **session history traversal queue** (WHATWG HTML
    /// §7.3.1.1) — the deferred Phase-2 traversal-apply queue the
    /// [`DrainCoordinator`](elidex_navigation::DrainCoordinator) drives. Homed
    /// here beside `nav_controller` (both survive pipeline rebuild), so a
    /// same-turn `history.back()` enqueued by an input turn's Phase 1
    /// (`drain_synchronous_phase`) survives to be applied on the async pump's
    /// Phase 2 (`run_deferred_traversals`). CLAUDE.md side-store exception (b)
    /// (browsing-context/session-level state, not a per-entity ECS component).
    traversal_queue: TraversalQueue,
    /// Messages deferred by navigation lookahead and the
    /// **interim reentrancy guard buffer** (Codex PR#469 R4). The SW-fetch wait
    /// loop in `content/navigation.rs` synchronously re-dispatches non-matching
    /// `BrowserToContent` messages while blocked. If that re-dispatch fires DURING
    /// a Phase-2 traversal apply (the §7.3.1.1 "running nested apply history step"
    /// guard is set — [`TraversalQueue::is_applying`](elidex_navigation::TraversalQueue::is_applying)),
    /// a nav-mutating message (`Navigate` / `Reload` / chrome `GoBack`/`GoForward`
    /// / `MouseClick` / `KeyDown`) would mutate the [`NavigationController`] entry
    /// list/cursor BETWEEN the traversal's peek and its commit, committing a stale
    /// index against a mutated list. To close that window, such a message is
    /// BUFFERED here instead of dispatched, and re-delivered ONE per turn through
    /// [`pump_turn`](event_loop::pump_turn)'s single buffer-first held-message
    /// intake (once `is_applying()` has cleared and the apply fully committed), so it
    /// inherits that turn's Phase-2 apply and R9 bottom drain. This is the bounded
    /// interim guard; the FULL canonical serialization (routing every nav-mutating
    /// step through the traversal queue) is Slice 4.
    deferred_reentrant_messages: std::collections::VecDeque<BrowserToContent>,
    // We read ahead on the channel only after exhausting the deferred queue,
    // so this message precedes anything deferred subsequently.
    looked_ahead: Option<BrowserToContent>,
    /// Number of the navigation or traversal that started last
    /// ([`navigation::OngoingNavigation`]).
    last_navigation: u64,
    hover_chain: Vec<Entity>,
    active_chain: Vec<Entity>,
    /// Whether the caret is currently visible (toggles every 500ms).
    caret_visible: bool,
    /// Last time the caret toggled visibility.
    caret_last_toggle: Instant,
    /// Cached list of focusable entities for Tab navigation (invalidated on DOM changes).
    focusable_cache: Option<Vec<Entity>>,
    /// Viewport-level scroll state (not attached to a DOM entity).
    viewport_scroll: elidex_ecs::ScrollState,
    /// Registry of child iframes (same-origin in-process + cross-origin out-of-process).
    iframes: iframe::IframeRegistry,
    /// Which iframe currently has focus (`None` = parent document has focus).
    /// Set by `try_route_click_to_iframe`, checked by `try_route_key_to_iframe`.
    focused_iframe: Option<Entity>,
    /// Latest browser-published content-area viewport (a *pull* source) — read at
    /// every build site, including the navigation rebuild in `handle_navigate`, so a
    /// resize landing during a blocking load is observed by construction
    /// rather than reconciled after the fact. Shared `Arc` (one per window; all tabs
    /// share the content area). See [`crate::ipc::ViewportCell`].
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
    /// High-water mark of the [`crate::ipc::ViewportCell`] `seq` this thread has
    /// consumed — set to the seq the current document **built** at, then advanced by
    /// each applied `SetViewport`. A delivery with `seq ≤` this is dropped as stale
    /// (already consumed by the build or a prior apply), which is what prevents the
    /// cell-read build from flashing backward to a queued intermediate resize.
    applied_viewport_seq: u64,
    /// High-water mark of the [`crate::ipc::ViewportCell`] `facts_seq` this thread has
    /// consumed — the device-facts analog of `applied_viewport_seq`, tracked
    /// separately because facts are orthogonal to the size `seq` (D3). Set to the
    /// `facts_seq` the current document **built** at, then advanced by each applied
    /// `SetDeviceFacts`. A delivery with `facts_seq ≤` this is dropped as stale (a
    /// device fact already folded into the facts the build read from the cell),
    /// so a navigation racing rapid DPI/theme changes or window moves does not
    /// replay an obsolete fact backward.
    applied_facts_seq: u64,
    /// The document-root `inclusive_descendants_version` as of the last completed
    /// `re_render` — the §4.3.8 version-delta baseline replacing the boa
    /// flush-record stream + `needs_render` bool.
    last_render_dom_version: u64,
    /// The page was painted for a prompt, without the parts of a render that run script. The
    /// next turn renders in full, also if the tree did not change. [`Self::re_render`] clears
    /// it.
    render_owed: bool,
    /// The page's display list sent last, an empty one before the first send. Holding it
    /// keeps its address from being used again, and makes `Arc::make_mut` patch a copy.
    sent_list: Arc<elidex_render::DisplayList>,
    /// Calls of [`Self::send_picture`] for a document that is not destroyed, with or
    /// without a message.
    #[cfg(test)]
    picture_sends: usize,
}

impl ContentState {
    fn notify_browser(&self, msg: ContentToBrowser) {
        let _ = self.channel.send(msg);
    }

    /// Send the browser thread what is new in the picture (+ wake): the page's display
    /// list if it is not the one sent last, and the changes of its frames. If nothing is
    /// new, there is no message. A destroyed document sends nothing: the ends of its
    /// frames would take them out of the last picture, which the tab goes on showing.
    ///
    /// HTML §8.1.7.3 "update the rendering" step 22: the user interface reflects the
    /// current state of each document.
    fn send_picture(&mut self) {
        if self.pipeline.is_destroyed() {
            return;
        }
        #[cfg(test)]
        {
            self.picture_sends += 1;
        }
        let list = &self.pipeline.display_list;
        let page = if Arc::ptr_eq(&self.sent_list, list) {
            None
        } else {
            self.sent_list = Arc::clone(list);
            Some(Arc::clone(list))
        };
        let frames = self.iframes.take_changes();
        let update = PictureUpdate { page, frames };
        if !update.is_empty() {
            self.notify_browser(ContentToBrowser::Picture(update));
        }
    }

    /// Send current navigation state (`can_go_back`/`can_go_forward`) (+ wake).
    fn send_navigation_state(&self) {
        self.notify_browser(ContentToBrowser::NavigationState {
            can_go_back: self.nav_controller.can_go_back(),
            can_go_forward: self.nav_controller.can_go_forward(),
        });
    }

    /// Send URL change notification to the browser thread (+ wake).
    fn send_url_changed(&self, url: &url::Url) {
        self.notify_browser(ContentToBrowser::UrlChanged {
            url: url.clone(),
            error_document: self.pipeline.is_error_document(),
        });
    }

    /// Send a window-title change to the browser thread (+ wake). The single
    /// `TitleChanged` chokepoint (previously raw `channel.send` at two sites).
    fn send_title(&self, title: String) {
        self.notify_browser(ContentToBrowser::TitleChanged(title));
    }

    /// Send all post-navigation notifications to the browser thread
    /// (title, URL, navigation state, picture).
    ///
    /// Title and URL come from the current history entry, because an error document
    /// has no URL of its own; with no entry they are skipped.
    fn notify_navigation(&mut self) {
        if let Some(url) = self.nav_controller.current_url() {
            self.send_title(crate::chrome::window_title(url));
            self.send_url_changed(url);
        }
        self.send_navigation_state();
        self.send_picture();
    }

    /// Push or replace a URL in the navigation controller for a
    /// `pushState`/`replaceState` — a **same-document** history mutation, so the
    /// entry inherits the current document's identity (`document_sequence`); a
    /// later traversal between it and its document-siblings restores in place.
    fn push_or_replace(&mut self, url: url::Url, replace: bool) {
        if replace {
            self.nav_controller.replace_same_document(url);
        } else {
            self.nav_controller.push_same_document(url);
        }
    }

    /// Create a new `ContentState` from an initialized pipeline and channel.
    ///
    /// `applied_viewport_seq` must be the [`crate::ipc::ViewportCell`] seq the
    /// `pipeline` **built** at (the seq returned by the build site's `cell.read()`) —
    /// never a `0` default, or a queued `SetViewport` with `seq <` the real build seq
    /// would satisfy the staleness guard and apply a pre-build intermediate (the
    /// backward flash the seq exists to prevent). `applied_facts_seq` is the same
    /// contract for the device-facts generation (`ViewportSnapshot::facts_seq`).
    // cohesive content-pipeline signature; a params struct is a separate refactor
    #[allow(clippy::too_many_arguments)]
    fn new(
        channel: BrowserChannel,
        nav_controller: NavigationController,
        pipeline: PipelineResult,
        web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
        viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
        applied_viewport_seq: u64,
        applied_facts_seq: u64,
    ) -> Self {
        let mut state = Self {
            channel,
            web_storage,
            nav_controller,
            traversal_queue: TraversalQueue::new(),
            deferred_reentrant_messages: std::collections::VecDeque::new(),
            looked_ahead: None,
            last_navigation: 0,
            hover_chain: Vec::new(),
            active_chain: Vec::new(),
            caret_visible: true,
            caret_last_toggle: Instant::now(),
            focusable_cache: None,
            viewport_scroll: elidex_ecs::ScrollState::default(),
            system_visible: pipeline.is_visible(),
            #[cfg(test)]
            on_top_publication: None,
            pipeline,
            client_id: uuid::Uuid::new_v4().to_string(),
            iframes: iframe::IframeRegistry::new(),
            focused_iframe: None,
            viewport_cell,
            applied_viewport_seq,
            applied_facts_seq,
            // §4.3.8: 0 → the first `re_render` sees a delta and harmlessly
            // invalidates the fresh (`None`) focusable cache + walks iframes
            // (`scan_initial_iframes` still owns the initial load).
            last_render_dom_version: 0,
            render_owed: false,
            sent_list: Arc::default(),
            #[cfg(test)]
            picture_sends: 0,
        };
        state.pipeline.run_initial_scripts();
        state
    }

    /// Echo the committed viewport scroll offset to the two JS-observable
    /// consumers: the document-root `ScrollState` component (read by
    /// `getBoundingClientRect` via `accumulated_scroll_offset`, CSSOM View §5)
    /// and the script bridge (`window.scrollX` / `scrollY`).
    ///
    /// Both viewport-scroll commit paths route through this single sink so they
    /// cannot diverge: the `re_render` path (JS `scrollTo` / `scrollBy` applied
    /// via `take_pending_scroll`) and the wheel fast path
    /// (`scroll::handle_wheel`), which patches the display list in place without
    /// re-rendering and would otherwise leave `scrollX` / `scrollY` and
    /// `getBoundingClientRect` stale after user wheel scrolling until some
    /// unrelated render happened.
    fn echo_viewport_scroll(&mut self) {
        // Store viewport scroll on the document root so getBoundingClientRect
        // includes it via accumulated_scroll_offset (CSSOM View §5).
        let _ = self
            .pipeline
            .dom
            .world_mut()
            .insert_one(self.pipeline.document, self.viewport_scroll.clone());
        // Sync scroll offset to the script bridge so scrollX/scrollY reflect
        // current state.
        // The `HostDriver` scroll surface is f64 (DOM coordinates); the shell's
        // `viewport_scroll` is f32 (render space) — widen at the seam.
        self.pipeline.runtime.set_scroll_offset(
            self.viewport_scroll.scroll_offset.x.into(),
            self.viewport_scroll.scroll_offset.y.into(),
        );
    }

    /// Bring the page up to date and build its display list: script gets what is due
    /// before and after the paint, and the frames follow the tree.
    ///
    /// Canvas `ImageData` sync is deferred to this point (once per frame)
    /// instead of per-draw-call for efficiency.
    ///
    /// After re-render, delivers observer callbacks (`MutationObserver`,
    /// `ResizeObserver`, `IntersectionObserver`) per WHATWG spec ordering:
    /// mutations first, then resize, then intersection.
    ///
    /// Invalidates `focusable_cache` on any document-tree version change.
    fn re_render(&mut self) {
        // First, because a prompt inside this render (a frame that the rescan below
        // navigates) owes the next one.
        self.render_owed = false;
        self.pipeline.sync_dirty_canvases();

        // Drain any pending JS scroll (scrollTo/scrollBy) and apply the requested
        // offset so the display list builds toward it. The CLAMP is deferred to
        // AFTER [`Self::paint`] recomputes layout: a script that
        // mutated layout and scrolled in the same turn — e.g. appended tall
        // content then `scrollTo` its bottom — must clamp against the NEW content
        // size, not the stale pre-layout one (Codex R6 "clamp script scrolls
        // after layout is refreshed").
        let pending_scroll = self.pipeline.runtime.take_pending_scroll();
        if let Some((x, y)) = pending_scroll {
            // f64 (DOM coordinates) → f32 (render-space `Vector`) at the seam.
            #[allow(clippy::cast_possible_truncation)]
            // render coords are f32; the f64→f32 narrowing is intentional
            let offset = elidex_plugin::Vector::new(x as f32, y as f32);
            self.viewport_scroll.scroll_offset = offset;
        }

        // Echo to the JS-observable consumers (scrollX/scrollY + the document-root
        // ScrollState for getBoundingClientRect) through the shared chokepoint.
        self.echo_viewport_scroll();
        // Reconcile the focused-iframe side field against the parent's canonical
        // FOCUS bit — pass 1 of 2, the SYNCHRONOUS case, BEFORE the iframe render
        // pass below. A parent-side script `focus()` this turn may have moved the
        // FOCUS bit off the `<iframe>` element without `handle_click`'s blur path,
        // leaving a STILL-VISIBLE in-process child painting `:focus` / caret with
        // a stale `activeElement`. `current_focus` reads the canonical bit the
        // script already moved, so `reconcile_focused_iframe` blurs the child and
        // flags it `needs_render` here, before `re_render_all_iframes` rebuilds
        // the child display list — otherwise the visible iframe's blur lands a
        // frame late (Codex S2 R5). The complementary ASYNCHRONOUS case (the
        // iframe element made non-focusable by any mutation, VM-native included,
        // e.g. `iframe.hidden = true`) is reconciled only by the ungated step-17
        // focus fixup inside `crate::settle_before_paint` — see pass 2 below.
        event_handlers::reconcile_focused_iframe(self);

        // The update of a frame in this thread runs in the page's. Its new list is
        // recorded for the message that also carries the page's.
        iframe::re_render_all_iframes(self);

        crate::settle_before_paint(&mut self.pipeline);
        let clamped = self.paint();
        if pending_scroll.is_some() && !clamped {
            // The echo above had the content size from before this layout.
            self.echo_viewport_scroll();
        }

        // §4.3.8 version-delta — the ONE "did the DOM tree change this turn?"
        // signal replacing the boa flush-record stream. Snapshot AFTER
        // `crate::settle_before_paint` so any external-record flush mutations are folded in.
        // Every DOM-mutation class (childList / attribute / characterData) bumps
        // the document root's `inclusive_descendants_version` via `rev_version`'s
        // ancestor propagation; a detached-subtree mutation does NOT move the root
        // version, which is correct — rendering / in-document iframes / focusables
        // are document-tree facts.
        let current_dom_version = self
            .pipeline
            .dom
            .inclusive_descendants_version(self.pipeline.document);
        let dom_changed = current_dom_version != self.last_render_dom_version;
        self.last_render_dom_version = current_dom_version;

        // Invalidate the focusable cache on any document-tree change. The
        // §4.3.8 version-delta replaces the record-fed
        // `should_invalidate_focusable_cache`: under the VM flip the flush record
        // stream starves, so the coarser "tree changed at all" signal is used —
        // a superset of the old childList/focusability-attribute triggers (a
        // stale Tab order is never worse than an occasional harmless rebuild).
        if dom_changed {
            self.focusable_cache = None;
        }

        // Reconcile the focused-iframe side field — pass 2 of 2, the ASYNCHRONOUS
        // case, AFTER the step-17 focus fixup of `crate::settle_before_paint`. When a parent
        // mutation makes the focused `<iframe>` non-focusable (e.g.
        // `iframe.hidden = true`), the fixup (WHATWG HTML "update the rendering"
        // step 17) runs INSIDE `crate::settle_before_paint` above — after pass 1 ran with the
        // bit still set — and moves the parent's focus to the viewport through the
        // canonical transition, which also fired `blur` at the `<iframe>` element.
        // By now the bit is cleared, so `current_focus` no longer points at the
        // `<iframe>` and this pass blurs the child, clearing
        // its JS-observable `activeElement` and dropping `focused_iframe` so key
        // routing stops. A non-focusable iframe is not composited, so its display
        // list staleness is moot — `blur_iframe_focus` flags `needs_render`, which the
        // next turn consumes (`any_iframe_needs_render`; Codex S2 R8). (The parent / in-process / OOP step-17
        // fixup itself shares the one `crate::settle_before_paint` chokepoint — see there.)
        event_handlers::reconcile_focused_iframe(self);

        // `MutationObserver` + CE delivery for the flushed records is now internal
        // to `crate::settle_before_paint` (via `deliver_records_and_drain`); re-delivering
        // here would DOUBLE-FIRE observers, so this stage no longer delivers the
        // records after layout — only the layout-derived observers below.

        // Deliver the queued ResizeObserver + IntersectionObserver callbacks
        // (spec order: resize before intersection) after layout is complete. The
        // VM reads the viewport from bound state, so no `Rect` is passed.
        self.pipeline.deliver_layout_observations();

        // Detect iframe additions/removals/re-navigations via the §4.3.8
        // version-delta: when the document tree changed this turn, a full-document
        // diff-scan reconciles the registry (the record-fed `detect_iframe_mutations`
        // starved under the VM flush). Gated on `dom_changed` so the full walk runs
        // only when something actually moved.
        let iframes_changed = if dom_changed {
            iframe::rescan_iframes_by_diff(self)
        } else {
            false
        };

        // Check lazy iframes: load those that have entered the viewport.
        let lazy_loaded = iframe::check_lazy_iframes(self);

        // A second list, of what script changed after the first one was built: the
        // observer callbacks above, and a frame's `load` listener that ran in the rescan.
        // The message that has a frame's end must show the page as that script left it.
        // `docs/plans/2026-12-frame-display-lists.md` §6.2 removes this build.
        if !self.refresh_backgrounds() {
            if iframes_changed || lazy_loaded {
                self.pipeline.rebuild_screen_list();
            }
            self.pipeline.select_backgrounds();
        }
    }

    // A callback or synchronous read can invalidate the list without changing frames.
    // Refresh at most once, even when the new pass cannot be retained.
    fn refresh_backgrounds(&mut self) -> bool {
        if self.pipeline.backgrounds.is_none() || self.pipeline.background_current() {
            return false;
        }
        self.render_owed |= self.pipeline.background_inputs_changed();
        self.pipeline.refresh_background_layout();
        scroll::update_viewport_scroll_dimensions(self);
        self.pipeline.scroll_offset = self.viewport_scroll.scroll_offset;
        self.echo_viewport_scroll();
        self.pipeline.rebuild_screen_list();
        self.pipeline.select_backgrounds();
        true
    }

    /// Style, layout and display list of the page as it is now, with this thread's scroll
    /// offset and caret. It runs no script and waits for no frame thread. Returns whether the
    /// offset was clamped; then it has been echoed.
    fn paint(&mut self) -> bool {
        self.pipeline.caret_visible = self.caret_visible;
        let offset = self.viewport_scroll.scroll_offset;
        self.pipeline.scroll_offset = offset;
        crate::paint(&mut self.pipeline);

        // Clamp to the new layout: a script that added content and scrolled to its end
        // means the new end, and content that shrank can leave the offset past it. The
        // clamp only shrinks the offset, so the list has a `PushScrollOffset` to patch.
        scroll::update_viewport_scroll_dimensions(self);
        let clamped = self.viewport_scroll.scroll_offset;
        if clamped == offset {
            return false;
        }
        self.pipeline.scroll_offset = clamped;
        Arc::make_mut(&mut self.pipeline.display_list).update_scroll_offset(clamped);
        self.echo_viewport_scroll();
        true
    }

    /// Reset caret blink timer (call on key input to keep caret visible).
    fn reset_caret_blink(&mut self) {
        self.caret_visible = true;
        self.caret_last_toggle = Instant::now();
    }

    /// Update caret blink state. Returns true if visibility changed.
    ///
    /// Only blinks for editable text controls (not buttons/checkboxes/links)
    /// to avoid unnecessary 500ms re-render loops for non-text focus.
    fn update_caret_blink(&mut self) -> bool {
        let is_text_focused =
            elidex_dom_api::focus::current_focus(&self.pipeline.dom, self.pipeline.document)
                .is_some_and(|target| {
                    self.pipeline
                        .dom
                        .world()
                        .get::<&elidex_form::FormControlState>(target)
                        .is_ok_and(|fcs| fcs.kind.is_text_control() && !fcs.disabled)
                });
        if !is_text_focused {
            return false;
        }
        if self.caret_last_toggle.elapsed() >= CARET_BLINK_INTERVAL {
            self.caret_visible = !self.caret_visible;
            self.caret_last_toggle = Instant::now();
            return true;
        }
        false
    }
}

/// Spawn the content thread with initial HTML/CSS.
///
/// Returns a `JoinHandle` for the thread. The thread will run until it
/// receives `Close` or `Shutdown`, or the channel disconnects.
// Cohesive spawn entry: the content thread inherently needs its channel plus
// the browser-broker handles (network / cookies / web-storage), initial
// HTML/CSS, viewport cell, and wake handle — grouping them behind a struct
// would only relocate the same fields (matches the crate's other spawn/thread
// entry points).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_content_thread(
    channel: LocalChannel<ContentToBrowser, BrowserToContent>,
    network_handle: elidex_net::broker::NetworkHandle,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    html: String,
    css: String,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
    wake: crate::WakeHandle,
) -> JoinHandle<()> {
    let channel = BrowserChannel::new(channel, wake);
    elidex_plugin::spawn_script_thread(move || {
        content_thread_main(
            channel,
            network_handle,
            cookie_jar,
            web_storage,
            &html,
            &css,
            viewport_cell,
        );
    })
}

/// Spawn the content thread with a URL to load.
///
/// Returns a `JoinHandle` for the thread.
pub(crate) fn spawn_content_thread_url(
    channel: LocalChannel<ContentToBrowser, BrowserToContent>,
    network_handle: elidex_net::broker::NetworkHandle,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    url: url::Url,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
    wake: crate::WakeHandle,
) -> JoinHandle<()> {
    let channel = BrowserChannel::new(channel, wake);
    elidex_plugin::spawn_script_thread(move || {
        content_thread_main_url(
            channel,
            network_handle,
            cookie_jar,
            web_storage,
            &url,
            viewport_cell,
        );
    })
}

/// Spawn a blank new-tab content thread.
///
/// Renders a minimal "New Tab" page.
pub(crate) fn spawn_content_thread_blank(
    channel: LocalChannel<ContentToBrowser, BrowserToContent>,
    network_handle: elidex_net::broker::NetworkHandle,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
    wake: crate::WakeHandle,
) -> JoinHandle<()> {
    let channel = BrowserChannel::new(channel, wake);
    elidex_plugin::spawn_script_thread(move || {
        content_thread_main(
            channel,
            network_handle,
            cookie_jar,
            web_storage,
            crate::BLANK_TAB_HTML,
            crate::BLANK_TAB_CSS,
            viewport_cell,
        );
    })
}

#[allow(clippy::too_many_arguments)]
fn content_thread_main(
    channel: BrowserChannel,
    network_handle: elidex_net::broker::NetworkHandle,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    html: &str,
    css: &str,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
) {
    if let Err(e) = elidex_sandbox::apply_sandbox(&elidex_plugin::PlatformSandbox::Unsandboxed) {
        eprintln!("Sandbox enforcement failed (fatal): {e}");
        return;
    }

    // Read the latest published viewport + device facts by construction (no
    // fetch blocks this HTML path, so the read is immediate). `build_seq`
    // becomes the document's high-water mark so the resume-time
    // `broadcast_viewport(seq)` re-delivery — and any queued resize at
    // `seq ≤ build_seq` — is dropped instead of double-painting. The device facts
    // (dppx / color-scheme / geometry) seed the bridge before initial scripts (C3), so a tab on
    // a HiDPI / dark display is born with the right `devicePixelRatio` / `matchMedia`.
    let snapshot = viewport_cell.read();
    let (viewport, build_seq, build_facts_seq) = (snapshot.size, snapshot.seq, snapshot.facts_seq);
    let nh = std::rc::Rc::new(network_handle);
    let retirement = nh.retirement();
    if retirement.retired() {
        return;
    }
    let pipeline = crate::build_pipeline_interactive_with_network(
        html,
        css,
        std::rc::Rc::clone(&nh),
        cookie_jar,
        std::sync::Arc::clone(&web_storage),
        viewport,
        snapshot.facts,
    );
    if retirement.retired() {
        return;
    }
    let mut state = ContentState::new(
        channel,
        NavigationController::new(),
        pipeline,
        web_storage,
        viewport_cell,
        build_seq,
        build_facts_seq,
    );
    scroll::update_viewport_scroll_dimensions(&mut state);
    // Scan for <iframe> elements present in the initial parsed DOM.
    // Mutation-based detection only catches dynamically added iframes;
    // statically parsed iframes need an explicit initial scan.
    iframe::scan_initial_iframes(&mut state);
    // Render after the initial scan, so that the frames have run their first update
    // before the first send.
    state.re_render();
    state.send_picture();
    event_loop::run_event_loop(&mut state);
}

fn content_thread_main_url(
    channel: BrowserChannel,
    network_handle: elidex_net::broker::NetworkHandle,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    url: &url::Url,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
) {
    if let Err(e) = elidex_sandbox::apply_sandbox(&elidex_plugin::PlatformSandbox::Unsandboxed) {
        eprintln!("Sandbox enforcement failed (fatal): {e}");
        return;
    }

    let Some(mut state) = load_initial_document(
        channel,
        &std::rc::Rc::new(network_handle),
        cookie_jar,
        web_storage,
        url,
        viewport_cell,
    ) else {
        return;
    };
    event_loop::run_event_loop(&mut state);
}

/// Load `url` as the tab's first document: build its pipeline, push the history
/// entry, and send the first-load notifications. A load that fails gives an error
/// document (HTML §7.4.5 *attempt to populate the history entry's document*, step 5.4),
/// and `NavigationFailed` follows the notifications. `None`, with nothing sent, when the
/// scheme of `url` or the answer gives the navigation no document.
///
/// The entry has the committed document's URL (the post-redirect
/// `LoadedDocument::url`), and `url` for an error document.
fn load_initial_document(
    channel: BrowserChannel,
    nh: &std::rc::Rc<elidex_net::broker::NetworkHandle>,
    cookie_jar: std::sync::Arc<elidex_net::CookieJar>,
    web_storage: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    url: &url::Url,
    viewport_cell: std::sync::Arc<crate::ipc::ViewportCell>,
) -> Option<ContentState> {
    if elidex_navigation::document_scheme(url) == elidex_navigation::DocumentScheme::NoDocument {
        return None;
    }
    let accepted = elidex_navigation::receive_document(url, None, nh)
        .and_then(|response| response.accept(elidex_navigation::Embedding::TopLevel))
        .transpose()?;
    let crate::document_activation::PublishedDocument {
        input,
        loaded,
        retry_source,
    } = crate::document_activation::publish_top_level(nh, accepted)?;
    let failed = loaded.as_ref().err().map(ToString::to_string);
    // Read the cell **after** the blocking load returns, so a resize that landed
    // during the load is observed by construction (the build's `innerWidth`/`@media`
    // see the real size, never the spawn-time snapshot). `build_seq` is the document's
    // high-water mark: queued `SetViewport`s at `seq ≤ build_seq` (the resizes already
    // folded into this read) are dropped instead of flashing the document backward.
    // Device facts (dppx / color-scheme / geometry) ride the same construction read (C3).
    let snapshot = viewport_cell.read();
    let (viewport, build_seq, build_facts_seq) = (snapshot.size, snapshot.seq, snapshot.facts_seq);
    let font_db = std::sync::Arc::clone(elidex_text::FontDatabase::system());
    // The manifest URL and the entry's URL are read before the builder consumes `loaded`.
    let (mut pipeline, entry_url, manifest_url) = match loaded {
        Ok(loaded) => {
            let (entry_url, manifest_url) = (loaded.url.clone(), loaded.manifest_url.clone());
            let mut pipeline = crate::pipeline::build_pipeline_from_loaded_for_activation(
                loaded,
                input,
                font_db,
                Some(cookie_jar),
                Some(std::sync::Arc::clone(&web_storage)),
                viewport,
                snapshot.facts,
                crate::DocumentActivation::new(true).after_publication(),
                // Top-level document: no frame security (URL-derived origin).
                None,
                // Initial document load (not a traversal) → no `history.state` seed.
                None,
            );
            pipeline.backgrounds = Some(Box::default());
            (pipeline, entry_url, manifest_url)
        }
        Err(e) => {
            let pipeline = error_document(
                NavigableFacts::top_level(),
                LoadFailure::from(&e),
                url.host_str(),
                font_db,
                input,
                std::sync::Arc::new(crate::create_css_property_registry()),
                Some(cookie_jar),
                viewport,
                snapshot.facts,
                crate::DocumentActivation::new(true).after_publication(),
            );
            (pipeline, url.clone(), None)
        }
    };

    pipeline.retry_source = retry_source;
    let mut nav_controller = NavigationController::new();
    nav_controller.push(entry_url);

    #[cfg(test)]
    drop(error_document_tests::RETIRE_BEFORE_INSTALL.take());
    if nh.retirement().retired() {
        return None;
    }
    let mut state = ContentState::new(
        channel,
        nav_controller,
        pipeline,
        web_storage,
        viewport_cell,
        build_seq,
        build_facts_seq,
    );
    scroll::update_viewport_scroll_dimensions(&mut state);

    // Notify browser thread of manifest discovery.
    if let Some(manifest) = manifest_url {
        let _ = state
            .channel
            .send(ContentToBrowser::ManifestDiscovered { url: manifest });
    }

    // Scan for <iframe> elements present in the initial parsed DOM.
    iframe::scan_initial_iframes(&mut state);
    state.re_render();
    state.notify_navigation();
    if let Some(error) = failed {
        eprintln!(
            "Content thread: failed to load {}: {error}",
            elidex_net::display_url(url)
        );
        state.notify_browser(ContentToBrowser::NavigationFailed {
            url: url.clone(),
            error,
        });
    }
    Some(state)
}

// run_event_loop + pump_turn are in event_loop.rs; the BrowserToContent dispatch
// (handle_message + chrome traversal) is in message_dispatch.rs.

/// Dispatch a `storage` event on window (WHATWG HTML §12.2.1).
///
/// Fired when another tab changes `localStorage` for the same origin.
/// The target is the runtime's Window entity, with the document entity
/// as the fallback before the runtime binds.
fn dispatch_storage_event(
    state: &mut ContentState,
    key: Option<String>,
    old_value: Option<String>,
    new_value: Option<String>,
    url: String,
) {
    // `storage` is a Window event (`WindowEventHandlers` onstorage) — after the
    // VM flip `window.addEventListener('storage', …)` / `window.onstorage`
    // record against the dedicated Window entity, so target it (falling back to
    // `document` pre-bind), the same routing as `message`/`resize`.
    let window_target = state
        .pipeline
        .runtime
        .window_entity()
        .unwrap_or(state.pipeline.document);
    let mut event = elidex_script_session::DispatchEvent::new_composed("storage", window_target);
    event.bubbles = false;
    event.cancelable = false;
    event.payload = elidex_plugin::EventPayload::Storage {
        key,
        old_value,
        new_value,
        url,
    };
    state.pipeline.dispatch_event(&mut event);
}

#[cfg(test)]
#[path = "../render_constructs_effects/content.rs"]
pub(crate) mod render_constructs_content;

#[cfg(test)]
#[path = "../content_test_support.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "../content_tests.rs"]
mod content_tests;

#[cfg(test)]
#[path = "../content_key_target_tests.rs"]
mod key_target_tests;

#[cfg(test)]
#[path = "../content_button_tests.rs"]
mod button_tests;

#[cfg(test)]
#[path = "../content_iframe_security_tests.rs"]
mod iframe_security_tests;

#[cfg(test)]
#[path = "../content_error_document_tests.rs"]
mod error_document_tests;

#[cfg(test)]
mod document_network_tests;
#[cfg(test)]
mod document_turn_tests;
#[cfg(test)]
mod idb_document_end_tests;
#[cfg(test)]
mod worker_end_tests;

#[cfg(test)]
mod no_document_answer_tests;

#[cfg(test)]
mod iframe_about_base_url_tests;

#[cfg(test)]
mod iframe_document_url_tests;

#[cfg(test)]
mod iframe_error_document_tests;

#[cfg(test)]
mod iframe_framing_tests;

#[cfg(test)]
mod iframe_load_event_tests;

#[cfg(test)]
mod top_level_framing_header_tests;

#[cfg(test)]
mod iframe_message_tests;
#[cfg(test)]
mod reuse_tests;

#[cfg(test)]
mod frame_render_timing_tests;

#[cfg(test)]
mod loading_navigation_tests;
#[cfg(test)]
mod location_replace_tests;

#[cfg(test)]
#[path = "../content_unload_tests.rs"]
mod unload_tests;

#[cfg(test)]
#[path = "../content_unload_prompt_tests.rs"]
mod unload_prompt_tests;

#[cfg(test)]
#[path = "../content_eh_attrs_bind_tests.rs"]
mod eh_attrs_bind_tests;

#[cfg(test)]
#[path = "../content_window_open_tests.rs"]
mod window_open_tests;

#[cfg(test)]
#[path = "../content_redirect_commit_tests.rs"]
mod redirect_commit_tests;

#[cfg(test)]
#[path = "../content_history_drain_tests.rs"]
mod history_drain_tests;

#[cfg(test)]
#[path = "../content_history_phase_sep_tests.rs"]
mod history_phase_sep_tests;

#[cfg(test)]
#[path = "../content_history_pump_turn_tests.rs"]
mod history_pump_turn_tests;

#[cfg(test)]
#[path = "../content_fragment_nav_tests.rs"]
mod fragment_nav_tests;

#[cfg(test)]
#[path = "../viewport_tests.rs"]
mod viewport_tests;

#[cfg(test)]
#[path = "../device_facts_tests.rs"]
mod device_facts_tests;

#[cfg(test)]
#[path = "../content_event_path_window_tests.rs"]
mod event_path_window_tests;

#[cfg(test)]
#[path = "../content_change_on_blur_tests.rs"]
mod change_on_blur_tests;

#[cfg(test)]
#[path = "../content_focus_fixup_tests.rs"]
mod focus_fixup_tests;

#[cfg(test)]
#[path = "../pass_output_tests.rs"]
mod pass_output_tests;

#[cfg(test)]
#[path = "../content_origin_notice_tests.rs"]
mod origin_notice_tests;
