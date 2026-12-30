//! Navigation and history action handling for the content thread.

use std::rc::Rc;
use std::sync::Arc;

use elidex_script_session::{HistoryStepEvents, HostDriver};

use crate::app::navigation::resolve_nav_url;
use crate::ipc::ContentToBrowser;
use crate::pipeline::error_document::{error_document, LoadFailure, NavigableFacts};

use super::unload_prompt::{UnloadReason, UnloadScope};
use super::ContentState;

/// How a [`handle_navigate`] load moves the session-history cursor — resolved
/// BEFORE `notify_navigation` (symmetric with the fresh-nav push) so the browser
/// chrome's `NavigationState` (`can_go_back`/`can_go_forward`, derived from the
/// controller's cursor) reflects the POST-move position. A JS traversal
/// previously committed the cursor in the *caller* AFTER `handle_navigate`
/// returned, so `notify_navigation` shipped a stale pre-move state (Codex R5).
#[derive(Clone, Copy)]
pub(super) enum HistoryCursorOp {
    /// Fresh navigation: push a new entry (cursor → the new last entry).
    Push,
    /// Fresh navigation with history handling "replace" (`location.replace()`): the new
    /// document takes the place of the current entry.
    Replace,
    /// JS traversal (`back`/`forward`/`go`): commit the peeked target index — the
    /// atomic half of peek-then-commit, moved INSIDE `handle_navigate` (before
    /// `notify_navigation`) so the chrome sees the committed position.
    Commit(usize),
    /// Reload, or a chrome-button traversal that already moved the cursor eagerly
    /// (`go_back`/`go_forward`): no cursor change here.
    Keep,
}

/// A navigation or traversal from its start to its commit, and the session-history
/// entry it writes.
///
/// While one waits for the service worker, the messages it re-dispatches can start
/// another one, which commits first. The earlier one then no longer applies
/// ([`Self::still_applies`]) and stops before it tears down the document or reads an
/// entry's state: HTML §7.4.5 *create navigation params by fetching* waits "until
/// either response is non-null, or navigable's ongoing navigation changes to no
/// longer equal navigationId", and in the latter case returns.
pub(super) struct OngoingNavigation {
    /// This navigation's number; the navigable's ongoing navigation is the one whose
    /// number equals [`ContentState::last_navigation`].
    id: u64,
    /// The existing entry a reload or a traversal commits; `None` for a fresh
    /// navigation. One that replaces an entry replaces the entry that is current when it
    /// commits (HTML §7.4.2.3.1 *finalize a cross-document navigation* step 5).
    target: Option<TargetEntry>,
}

struct TargetEntry {
    index: usize,
    /// The entry's `navigation_api_key`, which no other entry has. A push while this
    /// navigation waits can put another entry at `index`. `None` when there is no
    /// entry at `index`.
    key: Option<String>,
}

impl OngoingNavigation {
    /// Start a navigation or traversal, which ends the one before it. A fragment
    /// navigation does not call this: *navigate* (§7.4.2.2) returns for it before it
    /// sets the ongoing navigation.
    fn begin(state: &mut ContentState, cursor_op: HistoryCursorOp) -> Self {
        state.last_navigation += 1;
        let index = match cursor_op {
            HistoryCursorOp::Push | HistoryCursorOp::Replace => None,
            HistoryCursorOp::Commit(index) => Some(index),
            HistoryCursorOp::Keep => Some(state.nav_controller.current_index()),
        };
        Self {
            id: state.last_navigation,
            target: index.map(|index| TargetEntry {
                index,
                key: entry_key(state, index),
            }),
        }
    }

    /// Whether no other navigation or traversal started since, and the target entry
    /// is still the one at its index.
    fn still_applies(&self, state: &ContentState) -> bool {
        self.id == state.last_navigation
            && self
                .target
                .as_ref()
                .is_none_or(|target| entry_key(state, target.index) == target.key)
    }

    fn target_index(&self) -> Option<usize> {
        self.target.as_ref().map(|target| target.index)
    }
}

fn entry_key(state: &ContentState, index: usize) -> Option<String> {
    state
        .nav_controller
        .entry(index)
        .map(|entry| entry.navigation_api_key.clone())
}

/// Navigate to a URL, loading the document and updating state.
///
/// A step that builds a new document asks the current one (`beforeunload`) before the
/// fetch and unloads it at the commit.
///
/// `cursor_op` selects how this load moves the session-history cursor (see
/// [`HistoryCursorOp`]) — applied BEFORE `notify_navigation`, so the chrome's
/// `NavigationState` reflects the post-move cursor. A load that fails commits an
/// [`error_document`] (HTML §7.4.5 *attempt to populate the history entry's document*,
/// step 5.4) and moves the cursor as any other; `NavigationFailed` follows its
/// notifications.
///
/// When `request` is `Some`, that request is sent instead of a default GET
/// (used for POST form submissions).
///
/// Returns `true` iff the step was **handled**: a document was committed (a loaded one
/// or an error document, also for a `go(0)` reload), or a same-document step was applied
/// in place (a fresh fragment nav, or a same-document traversal that restored + fired
/// popstate — no rebuild). Returns `false` when this step applied nothing: the scheme of
/// `url` gives a top-level navigation no document
/// ([`DocumentScheme::NoDocument`](elidex_navigation::DocumentScheme::NoDocument)), the
/// user chose to stay ([`ContentState::may_unload`]), or the step stopped while it waited
/// for the service worker (the document ended, or [`OngoingNavigation::still_applies`]).
/// The document, the history and the URL shown then stay, and the browser is told of no
/// navigation.
#[allow(clippy::too_many_lines)]
pub(super) fn handle_navigate(
    state: &mut ContentState,
    url: &url::Url,
    cursor_op: HistoryCursorOp,
    request: Option<elidex_net::Request>,
) -> bool {
    // Capture the departing entry's scroll BEFORE any same-document gate or
    // rebuild reset (WHATWG HTML §7.4.6.1 *activate history entry* step 1 "save
    // persisted state to the navigable's active session history entry" is the
    // common chokepoint on leaving ANY entry — fresh nav, fragment, traversal, or
    // reload). The cursor has not moved yet (Commit/Push happen below), so this
    // writes the entry being left; `re_render`/rebuild reset `viewport_scroll`
    // after (CR-6/DR-4). A step that applies nothing only writes the current scroll to
    // the still-current entry.
    capture_scroll_on_leave(state);

    // The no-rebuild same-document path, split by `cursor_op`:
    //   - `Push` / `Replace` (a FRESH navigation) → the URL-based fragment classifier
    //     (`classify_navigation`, navigate step 16): a `/a` → `/a#x` fragment nav.
    //     `request.is_none()` = `documentResource is null` (a POST body ⇒ rebuild).
    //   - `Commit` (a TRAVERSAL) → the DOCUMENT-IDENTITY classifier
    //     (`resolve_traversal`, §7.4.6.1 step 14.11 — NOT URL): a same-document
    //     traversal (incl. `pushState` routing across different URLs) restores
    //     state + scroll and fires popstate in place; a cross-document traversal
    //     OR a `go(0)` reload falls through to the rebuild + seed.
    //   - `Keep` (a reload) → always rebuilds.
    // A same-document step does NO fetch, so it never reaches the SW check below.
    let replace = matches!(cursor_op, HistoryCursorOp::Replace);
    if request.is_none() && (replace || matches!(cursor_op, HistoryCursorOp::Push)) {
        if let Some(current) = state.pipeline.url.clone() {
            if elidex_navigation::classify_navigation(&current, url)
                == elidex_navigation::NavClass::SameDocument
            {
                return same_document_step(
                    state,
                    &current,
                    url,
                    SameDocStep::FragmentNav { replace },
                );
            }
        }
    }

    if let (None, HistoryCursorOp::Commit(target_index)) = (&request, cursor_op) {
        if let elidex_navigation::TraversalKind::SameDocument {
            state: popstate_state,
            scroll: scroll_position,
        } = state.nav_controller.resolve_traversal(target_index)
        {
            if let Some(current) = state.pipeline.url.clone() {
                // It ends the navigation that waits, and asks no document.
                OngoingNavigation::begin(state, cursor_op);
                return same_document_step(
                    state,
                    &current,
                    url,
                    SameDocStep::Traversal {
                        target_index,
                        popstate_state,
                        scroll_position,
                    },
                );
            }
        }
    }

    // A new document follows, so the old one is asked first. *navigate* (§7.4.2.2)
    // sets the ongoing navigation in step 21 and asks in step 25.1. *apply the history
    // step* (§7.4.6.1), for a reload or a traversal, asks in step 5 and sets the
    // ongoing navigation in step 8.4. So a refused fresh navigation has ended the one
    // before it, and a refused reload or traversal has not.
    let makes_document =
        elidex_navigation::document_scheme(url) != elidex_navigation::DocumentScheme::NoDocument;
    let reason = UnloadReason::Navigation { makes_document };
    let ongoing = match cursor_op {
        HistoryCursorOp::Push | HistoryCursorOp::Replace => {
            let ongoing = OngoingNavigation::begin(state, cursor_op);
            if !state.may_unload(UnloadScope::WithFrames, reason) {
                return false;
            }
            ongoing
        }
        HistoryCursorOp::Commit(_) | HistoryCursorOp::Keep => {
            // The top document alone: its frames "would end up unloaded, not traversed".
            if !state.may_unload(UnloadScope::TopDocument, reason) {
                return false;
            }
            OngoingNavigation::begin(state, cursor_op)
        }
    };

    // HTML §7.4.2.3.1 *finalize a cross-document navigation* step 3: with no document
    // there is no entry and no commit.
    if !makes_document {
        return false;
    }

    // WHATWG SW Handle Fetch — a rebuilding navigation consults the controlling
    // service worker. A fragment nav early-returned above; the other skip cases
    // (embed/object destination — §1; shift+reload) are handled by the browser
    // thread for subresource requests.
    if let Some(sw_scope) = state.pipeline.runtime.sw_controller_scope() {
        if elidex_api_sw::matches_scope(&sw_scope, url) {
            // Send FetchEvent relay request to browser thread.
            static FETCH_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let fetch_id = FETCH_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

            let (method, headers, body) = match &request {
                Some(req) => (req.method.clone(), req.headers.clone(), req.body.to_vec()),
                None => ("GET".into(), vec![], vec![]),
            };
            let sw_request = elidex_api_sw::SwRequest {
                url: url.clone(),
                method,
                headers,
                body,
                mode: "navigate".into(),
                destination: "document".into(),
                integrity: None,
                redirect: "follow".into(),
                referrer: "about:client".into(),
                referrer_policy: String::new(),
                cache_mode: "default".into(),
                keepalive: false,
            };

            let client_id = state.client_id.clone();
            let _ = state
                .channel
                .send(crate::ipc::ContentToBrowser::SwFetchRequest {
                    fetch_id,
                    request: Box::new(sw_request),
                    client_id,
                    // The resulting document's client ID (for FetchEvent.resultingClientId).
                    resulting_client_id: uuid::Uuid::new_v4().to_string(),
                });

            // Wait for SW response. This blocks the content thread; fully async
            // navigation interception requires M4-10 (elidex-js VM event loop).
            // Loop to avoid consuming unrelated messages. A non-matching message is
            // re-dispatched — but NOT synchronously if this `handle_navigate` is
            // itself running INSIDE a Phase-2 traversal apply (the reentrant vector,
            // reachable when this navigation is an SW-controlled cross-document
            // traversal): the re-dispatch is then buffered (see
            // `dispatch_or_buffer_reentrant`) so a nav-mutating message cannot mutate
            // session history between the traversal's peek and its commit (Codex
            // PR#469 R4).
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    break; // Timeout — fall through to normal fetch.
                }
                // Navigation lookahead may have held an input that precedes
                // every reply on the channel. A traversal keeps its guard.
                let next = if state.traversal_queue.is_applying() {
                    None
                } else {
                    state
                        .looked_ahead
                        .take()
                        .or_else(|| state.deferred_reentrant_messages.pop_front())
                };
                match next.map_or_else(|| state.channel.recv_timeout(remaining), Ok) {
                    Ok(crate::ipc::BrowserToContent::SwFetchResponse {
                        fetch_id: resp_id,
                        response: Some(resp),
                    }) if resp_id == fetch_id => {
                        tracing::debug!(
                            url = %elidex_net::display_url(url),
                            status = resp.status,
                            "SW intercepted navigation"
                        );
                        // TODO: construct document from SW response body.
                        break;
                    }
                    Ok(crate::ipc::BrowserToContent::SwFetchResponse {
                        fetch_id: resp_id,
                        response: None,
                    }) if resp_id == fetch_id => {
                        break; // Passthrough.
                    }
                    Ok(other) => {
                        // Re-dispatch (or, mid-apply, BUFFER) a non-matching
                        // message (including a `SwFetchResponse` with the wrong
                        // fetch_id). See `drain_host::dispatch_or_buffer_reentrant`.
                        super::drain_host::dispatch_or_buffer_reentrant(state, other);
                        // A close re-dispatched here is handled IMMEDIATELY (unless refused, it
                        // ran teardown, which destroyed the document); stop waiting NOW
                        // rather than block to the ~30s deadline (Codex PR#469 R8).
                        // The same holds when the message ended this navigation.
                        if state.pipeline.is_destroyed() || !ongoing.still_applies(state) {
                            break;
                        }
                    }
                    Err(_) => break, // Timeout or disconnected.
                }
            }
        }
    }

    // A `Close` or `Shutdown` seen during the SW-wait already ran unload/teardown
    // (`dispatch_or_buffer_reentrant`). Do NOT load/rebuild/commit against the
    // torn-down pipeline — return WITHOUT applying (Codex PR#469 R8). `pump_turn`
    // observes `is_destroyed` right after the drain and breaks the loop.
    if state.pipeline.is_destroyed() {
        return false;
    }
    // Another navigation started during the wait, or the target entry is gone. What
    // that one committed stays as it is. Nothing below dispatches a message, so this
    // holds until the commit.
    if !ongoing.still_applies(state) {
        return false;
    }

    let network_handle = state.pipeline.navigation_source();
    let accepted = elidex_navigation::receive_navigation(
        url,
        request,
        network_handle,
        state.channel.navigation,
    )
    .and_then(|response| response.accept(elidex_navigation::Embedding::TopLevel));
    // The answer makes no document: as for a scheme that makes none, nothing is replaced.
    let Some(accepted) = accepted.transpose() else {
        return false;
    };
    if network_handle.retirement().retired() || !ongoing.still_applies(state) {
        return false;
    }
    replace_document(state, url, accepted, ongoing.target_index(), replace)
}

/// Replace the current document with the result of a load of `requested`: the accepted
/// answer's document, or the error document of a failed load. One tail for both kinds:
/// it unloads the old document, builds and installs the new one, commits the history entry
/// ([`commit_document`]) and notifies the browser.
fn replace_document(
    state: &mut ContentState,
    requested: &url::Url,
    accepted: Result<elidex_navigation::AcceptedResponse, elidex_navigation::LoadError>,
    target_index: Option<usize>,
    replace: bool,
) -> bool {
    let network_handle = Rc::clone(state.pipeline.navigation_source());
    let font_db = Arc::clone(&state.pipeline.font_db);
    // Unload the OUTGOING document before the new one is built (cross-document
    // navigation / history-traversal rebuild both funnel through this single
    // `handle_navigate` chokepoint). Building it fetches its sub-resources and runs
    // its scripts, which in HTML are tasks of the active document (§7.4.6.1 *apply
    // the history step*, step 14.12 is before 14.13).
    let queued = state
        .pipeline
        .unload_with_frames(|page| super::iframe::unload_frames(&mut state.iframes, page));
    state.focused_iframe = None;
    super::event_loop::send_queued_for_others(state, queued);
    let Some(crate::document_activation::PublishedDocument {
        input,
        loaded,
        retry_source,
    }) = crate::document_activation::publish_top_level(&network_handle, accepted)
    else {
        return false;
    };
    let failed = loaded.as_ref().err().map(ToString::to_string);
    // The entry has the committed document's URL, which is the post-redirect
    // `LoadedDocument::url` and not the requested one. An error document has no URL, and
    // its entry has the requested one. Read here, before `loaded` moves into the builder.
    let (entry_url, redirected) = match &loaded {
        Ok(document) => (document.url.clone(), document.redirected),
        Err(_) => (requested.clone(), false),
    };
    // Preserve cookie jar across navigations.
    let cookie_jar = state.pipeline.cookie_jar.clone();
    // Rebuild at the tab's CURRENT viewport + device facts (not `DEFAULT`) so
    // the new document's initial scripts + layout see the real
    // `innerWidth`/`@media`/`devicePixelRatio` (C1/C3; the new runtime's JS
    // bridge is seeded from this snapshot inside the builder — the fresh
    // document's bridge would otherwise default to 1×/Light). Read the
    // **latest browser-published** snapshot from the viewport cell *after* the
    // blocking load above returns: a resize/scale change that landed
    // during the load is observed by construction, where the old
    // `state.pipeline.viewport` snapshot would be stale. `seq` re-bases this
    // document's high-water mark below.
    let snapshot = state.viewport_cell.read();
    let (viewport, seq, facts_seq) = (snapshot.size, snapshot.seq, snapshot.facts_seq);
    // A rebuild restores the target entry's `history.state` in the rebuilt
    // document (§7.4.6.1 restore state, BEFORE "scripts may run" — J5)
    // WITHOUT firing popstate (`documentIsNew=true` — J6): a restore-only
    // seed, NOT a `deliver_history_step_events` call.
    // The target entry is the PEEKED one of a cross-document traversal (the
    // same-document case early-returned), NEVER `current()`: the cursor
    // commits (`commit_document`, below) only AFTER this rebuild, so
    // `current()` still points at the departing document (DR-1). For a reload
    // it is the entry the reload started from. A fresh navigation has no
    // target entry and no prior state. A redirected load seeds `None`
    // (`LoadedDocument::redirected`).
    // An error document gets neither the state nor the scroll of the entry, which keeps
    // both for a later load.
    let restore_index = target_index.filter(|_| loaded.is_ok());
    let history_seed = restore_index.and_then(|index| {
        state
            .nav_controller
            .rebuild_history_state(index, redirected)
    });
    // Restore persisted scroll after layout of the new document
    // (HTML §7.4.6.2 step 7.5.2, scrollRestoration=auto). `capture_scroll_on_leave`
    // stored it on the departing entry; the return trip reapplies it — for a
    // cross-document Commit traversal (the PEEKED TARGET entry — DR-1) and a
    // reload (the current entry). A fresh navigation lands at the top
    // (a new entry, no captured offset). Without this, a cross-document Back
    // rebuilds at the top even though the offset was captured (F3).
    let restored_scroll = restore_index
        .and_then(|index| state.nav_controller.entry(index))
        .and_then(|entry| entry.scroll_position);
    let activation = crate::DocumentActivation::new(state.system_visible).after_publication();
    let backgrounds = loaded.is_ok().then(Box::default);
    let mut new_pipeline = match loaded {
        Ok(loaded) => crate::pipeline::build_pipeline_from_loaded_for_activation(
            loaded,
            input,
            &font_db,
            cookie_jar,
            // Re-install the SAME process-wide manager into the rebuilt
            // document so a cross-document nav keeps same-origin localStorage
            // persistent + shared (F14).
            Some(std::sync::Arc::clone(&state.web_storage)),
            viewport,
            snapshot.facts,
            activation,
            // Top-level document: no frame security (URL-derived origin).
            None,
            history_seed,
        ),
        Err(e) => error_document(
            NavigableFacts::top_level(),
            LoadFailure::from(&e),
            requested.host_str(),
            &font_db,
            input,
            Arc::clone(&state.pipeline.registry),
            cookie_jar,
            viewport,
            snapshot.facts,
            activation,
        ),
    };
    if network_handle.retirement().retired() {
        return false;
    }
    new_pipeline.retry_source = retry_source;
    new_pipeline.backgrounds = backgrounds;
    new_pipeline.transition_generation = state.pipeline.transition_generation.clone();
    state.pipeline = new_pipeline;
    #[cfg(test)]
    if let Some(observe) = state.on_top_publication.take() {
        observe(&state.pipeline);
    }
    state.pipeline.run_initial_scripts();
    // Focus lives in the new pipeline's `EcsDom` (empty by construction
    // — a fresh document); no field to reset, no blur to dispatch.
    state.hover_chain.clear();
    state.active_chain.clear();
    state.focusable_cache = None;
    state.viewport_scroll = elidex_ecs::ScrollState::default();
    // Re-base the viewport + facts high-water marks to the rebuild's cell-read
    // generations, in the per-pipeline reset cluster: every rebuild re-anchors
    // them so a queued `SetViewport` / `SetDeviceFacts` is judged against THIS
    // document's build, not the prior document's (else a post-nav resize / DPI
    // change is mis-dropped as stale, or a stale pre-nav delivery mis-applies).
    // Unconditional — the new document consumed exactly `seq` / `facts_seq`.
    state.applied_viewport_seq = seq;
    state.applied_facts_seq = facts_seq;
    super::scroll::update_viewport_scroll_dimensions(state);

    // Move the session-history cursor BEFORE `notify_navigation` below,
    // so the `NavigationState` it ships reads the post-move
    // `can_go_back`/`can_go_forward` (Codex R5). A JS traversal commits
    // here (the peeked target), symmetric with the fresh-nav push — the
    // caller no longer commits after we return.
    commit_document(state, entry_url, redirected, target_index, replace);
    state.pipeline.runtime.set_session_history(
        state.nav_controller.current_index(),
        state.nav_controller.len(),
    );
    // Restore the persisted scroll onto the freshly-laid-out document, then
    // `re_render` clamps it against the rebuilt content size + echoes
    // `scrollX`/`scrollY`, so the display list `notify_navigation` ships is
    // already scrolled (not an un-applied 0 offset). Only for a traversal /
    // reload with a captured offset (F3).
    super::iframe::scan_initial_iframes(state);
    if let Some((x, y)) = restored_scroll {
        state.viewport_scroll.scroll_offset = super::scroll::scroll_offset_from_position((x, y));
        state.page_changed();
    } else {
        select_initial_backgrounds(state);
    }
    state.notify_navigation();
    if let Some(error) = failed {
        eprintln!("Content thread navigation error: {error}");
        state.notify_browser(ContentToBrowser::NavigationFailed {
            url: requested.clone(),
            error,
        });
    }
    true
}

/// Use the initial list, even for a partial layout, if the frame scan left it current.
fn select_initial_backgrounds(state: &mut ContentState) {
    if state.pipeline.background_current() {
        state.pipeline.select_backgrounds();
    } else {
        state.refresh_backgrounds();
    }
}

/// Move the session-history cursor onto the document [`replace_document`] just
/// installed. `entry_url` becomes the URL of its entry, and `redirected` is
/// `LoadedDocument::redirected`.
///
/// `target_index` is the entry of a cross-document traversal (the same-document case
/// early-returned via `same_document_step`) or of a reload. That entry's document was
/// just rebuilt as a FRESH document, so the cursor commits AND the entry's document
/// identity is re-stamped (§7.4.6.1 — a reload / traversal populates a new
/// Document): without it a neighbor entry that shared the pre-rebuild
/// `document_sequence` would mis-classify same-document on a later traversal. `None`
/// is a fresh navigation: it replaces the current entry if `replace`, else pushes one.
fn commit_document(
    state: &mut ContentState,
    entry_url: url::Url,
    redirected: bool,
    target_index: Option<usize>,
    replace: bool,
) {
    match target_index {
        None if replace => state.nav_controller.replace(entry_url),
        None => state.nav_controller.push(entry_url),
        Some(index) => {
            state
                .nav_controller
                .commit_rebuilt_document(index, entry_url, redirected);
        }
    }
}

/// Which same-document history-step application [`same_document_step`] is applying
/// — the two consumers of the shared no-rebuild primitive. Each parameterizes the
/// three facets that differ between a fresh fragment navigation (WHATWG HTML
/// §7.4.2.3.3) and a same-document traversal (§7.4.6.2 step 7.4): the
/// session-history cursor move, the popstate `history.state`, and the scroll
/// source. One primitive, incrementally parameterized — NOT a fork
/// (One-issue-one-way).
enum SameDocStep {
    /// A fresh fragment navigation replaces the current entry if `replace` or if the
    /// URL is identical, and otherwise pushes. Popstate carries null state
    /// (§7.4.2.3.3 step 12.1 for push); scroll resolved from the target fragment against
    /// the live (un-rebuilt) layout (§7.4.6.4).
    FragmentNav { replace: bool },
    /// A same-document traversal (`back`/`forward`/`go`): commit the cursor to the
    /// peeked target index; popstate `state` = the target entry's serialized state
    /// (§7.4.6.2 step 7.3 → 7.4.3, the general form — a `None`-state entry ⇒
    /// popstate fires with `null`); scroll = the target entry's persisted
    /// `scroll_position` (step 7.4.4 "restore persisted state").
    Traversal {
        target_index: usize,
        popstate_state: Option<Vec<u8>>,
        scroll_position: Option<(f64, f64)>,
    },
}

/// Apply a same-document history-step IN PLACE (no pipeline rebuild) — the shared
/// primitive [`handle_navigate`] early-returns into for BOTH a fresh fragment
/// navigation (WHATWG HTML §7.4.2.3.3) and a same-document traversal (§7.4.6.2),
/// selected by `step`. `current` is the pre-step document URL, `target` the
/// destination URL.
///
/// Replicates the normal `Push` path's post-nav bookkeeping MINUS the pipeline
/// rebuild, so the existing document and its `EcsDom` — including
/// `ElementState::FOCUS` — persist (the focus-persist fix; no ad-hoc focus reset).
/// The document origin stays correct BY CONSTRUCTION: `set_current_url` re-derives
/// the same URL-tuple origin (only the fragment/entry changed) and never touches
/// an installed opaque/sandbox override, so `fetch` / `new WebSocket()` keep
/// keying on the unchanged origin. Returns `true` — a same-document step is
/// handled in place (mirrors `handle_navigate`'s success return).
fn same_document_step(
    state: &mut ContentState,
    current: &url::Url,
    target: &url::Url,
    step: SameDocStep,
) -> bool {
    // Update the current document URL: the shell copy (the relative-URL base for
    // the next navigation) + the runtime's `current_url` (`location.*` /
    // `document.URL`). No fetch, no pipeline rebuild.
    state.pipeline.url = Some(target.clone());
    state.pipeline.runtime.set_current_url(Some(target.clone()));
    // A fresh fragment navigation replaces when its history handling is "replace" or
    // on URL equality (including the fragment), and otherwise pushes. A traversal commits the
    // peeked entry. HTML §7.4.2.2 step 14.1 applies only to automatic history
    // handling. It requires a match with the active document's URL plus either
    // browser UI involvement or an initiator of the same origin as that
    // document. An explicit push skips step 14.
    match &step {
        SameDocStep::FragmentNav { replace } => {
            // A fragment navigation stays in the CURRENT document, so it inherits
            // its `document_sequence` (same-document push/replace) — a later
            // traversal between it and its document-siblings restores in place.
            if *replace || current == target {
                state.nav_controller.replace_same_document(target.clone());
            } else {
                state.nav_controller.push_same_document(target.clone());
            }
            // A fragment push sets `history.state` to null (§7.4.2.3.3 step
            // 12.1 — the popstate below fires `Some(None)`), so the entry must carry
            // NO classic state. A push already reset it, but a replace (a same-URL
            // re-nav) would keep the prior `pushState`'d entry's state — clear it so
            // a later reload/traversal restores null, not the stale value (F4).
            state.nav_controller.set_current_state(None);
        }
        SameDocStep::Traversal { target_index, .. } => {
            state.pipeline.set_visible(state.system_visible);
            state.nav_controller.commit_index(*target_index);
        }
    }
    state.pipeline.runtime.set_session_history(
        state.nav_controller.current_index(),
        state.nav_controller.len(),
    );
    // Resolve the scroll offset BEFORE firing popstate (below) so it reads live
    // geometry unaffected by a popstate handler; the existing document's layout is
    // current (no rebuild). Applied AFTER popstate via the post-layout `re_render`
    // seam. A FRAGMENT nav resolves the offset from the target fragment against
    // the current layout (§7.4.6.4); a TRAVERSAL restores the target entry's
    // persisted `scroll_position` (§7.4.6.2 step 7.4.4).
    let offset = match &step {
        SameDocStep::FragmentNav { .. } => super::scroll::scroll_offset_for_fragment(
            &state.pipeline.dom,
            state.pipeline.document,
            target.fragment().unwrap_or_default(),
            state.viewport_scroll.scroll_offset,
            state.viewport_scroll.client_size.width,
        ),
        SameDocStep::Traversal {
            scroll_position, ..
        } => scroll_position.map(super::scroll::scroll_offset_from_position),
    };
    // §7.4.6.2 step 7.3 + 7.4.3 (also §7.4.2.3.3 step 15): restore `history.state`
    // then fire popstate SYNCHRONOUSLY, BEFORE the scroll — a synchronous popstate
    // handler must observe the PRE-scroll scroll position (`window.scrollY`).
    // popstate is state-AGNOSTIC (fires whenever the entry changed, §4.5): a
    // fragment nav carries `null` (`Some(None)`), a traversal the target entry's
    // serialized state (`Some(Some(bytes))` → `StructuredDeserialize`,
    // `Some(None)` → `null`). hashchange is a queued task that fires AFTER the
    // scroll (below). The VM fires (popstate SYNC); boa stubs it — flip-inert
    // until S5-6.
    // Consume `step` here (moving the serialized state out — no clone).
    let popstate_state = match step {
        SameDocStep::FragmentNav { .. } => None,
        SameDocStep::Traversal { popstate_state, .. } => popstate_state,
    };
    state
        .pipeline
        .deliver_history_step_events(HistoryStepEvents {
            popstate_state: Some(popstate_state),
            hashchange: None,
        });
    // scroll (§7.4.6.2 step 7.4.4 / §7.4.2.3.3 step 16) through the post-layout
    // `re_render` seam — set the resolved offset on `viewport_scroll`, then
    // `re_render` applies + clamps it against the content size, echoes
    // `scrollX`/`scrollY` + the document-root `ScrollState`, flushes any popstate
    // handler's DOM mutations, and rebuilds the display list — NOT an inline set +
    // `send_picture` (which would ship the offset un-applied).
    if let Some(offset) = offset {
        state.viewport_scroll.scroll_offset = offset;
    }
    state.page_changed();
    // Ship the scrolled frame + the new title / URL / nav-state (mirrors the
    // normal `Push` path's `notify_navigation`, MINUS the rebuild).
    state.notify_navigation();
    // HTML §7.4.6.2 step 7.4.5 queues hashchange if the fragments differ.
    // The second delivery call below queues it after the synchronous scroll.
    if let Some(hashchange) =
        (current.fragment() != target.fragment()).then(|| (current.to_string(), target.to_string()))
    {
        // The update for this step has run already.
        state.pipeline.with_baseline(|page| {
            page.deliver_history_step_events(HistoryStepEvents {
                popstate_state: None,
                hashchange: Some(hashchange),
            });
        });
    }
    true
}

/// Capture the current viewport scroll offset onto the entry being LEFT, BEFORE a
/// traversal moves the cursor or rebuilds. HTML §7.4.6.2 restores persisted
/// state at step 7.4.4 for an existing document or 7.5.2 for a new one. Called in
/// `handle_history_action` BEFORE `handle_navigate` (DR-4), whose cross-document
/// rebuild resets `viewport_scroll` to `(0,0)` (the per-pipeline reset, ABOVE the
/// `commit_index`) — so a capture placed after that reset would persist the top of
/// the page. `set_current_scroll` writes the CURRENT entry: the cursor has not
/// moved (peek does not commit). Auto mode only (the `Manual`-mode suppression is
/// `#11-history-scroll-restoration-manual-mode`). An error document saves nothing
/// (HTML §7.4.5 *attempt to populate the history entry's document*, step 5.4.3): its
/// entry keeps the offset of the document that was there before.
fn capture_scroll_on_leave(state: &mut ContentState) {
    if state.pipeline.is_error_document() {
        return;
    }
    let offset = state.viewport_scroll.scroll_offset;
    state
        .nav_controller
        .set_current_scroll((f64::from(offset.x), f64::from(offset.y)));
}

/// The observable outcome of routing a `window.open` intent batch — what the
/// caller needs to decide render + "did an action happen".
pub(crate) struct WindowOpenOutcome {
    /// A named HIT navigated an iframe, whose new document needs its first update before
    /// the caller sends.
    pub navigated_iframe: bool,
    /// Any REAL browser effect occurred — a tab was opened (`OpenNewTab`) or an
    /// iframe was navigated — as opposed to every intent being a dropped no-op
    /// (a sandbox-blocked named MISS, an empty-url HIT, a blocked-scheme URL).
    /// Callers that suppress a fallback (e.g. a link's default navigation when
    /// an onclick called `window.open`) gate on THIS, not on the queue being
    /// non-empty — a no-op `window.open` must not swallow the default action.
    pub any_effect: bool,
}

/// Route the drained ordered `window.open` intents (WHATWG HTML §7.2.2.1) in
/// call order — popup and named opens interleaved on ONE queue so a later
/// `_blank` never surfaces before an earlier named MISS. Shared by BOTH drain
/// pumps (the Phase-1a `DrainHost::route_window_opens` seam, driven by
/// `drain_synchronous_phase`, and the async `run_event_loop`) so the routing has
/// one home — a named open from a pure-async turn (a timer / postMessage with no
/// later user input) reaches the same routing as an input-driven one (edge E4).
///
/// Every produced tab / iframe URL is run through the shell navigation
/// chokepoint [`resolve_nav_url`] (same as link / location navigation), so a
/// `javascript:` / `vbscript:` `window.open` URL is blocked rather than
/// forwarded as an `OpenNewTab` for a scheme the normal paths reject.
///
/// Per intent:
/// - **`WindowOpenIntent::Popup`** → `OpenNewTab` (blocked-scheme-filtered).
///   It consumes the user activation of the tree, and so does a named MISS that
///   opens a tab: §7.3.1.7 step 8.1, before the navigation, so also when the
///   scheme is then refused.
/// - **`WindowOpenIntent::NamedFrame`** resolved against the current
///   document's iframe tree:
///   - **HIT** (`find_iframe_by_name` matches a descendant iframe) →
///     `navigate_iframe`, **ungated**. Spec-correct: `find_iframe_by_name`
///     (`content/iframe/lifecycle.rs`) searches only the current document's
///     iframes, so the source is an ancestor of the target ⇒ HTML §7.4.2.4
///     step 2 discharges the *allowed by sandboxing to navigate* check
///     unconditionally. Revisit if the lookup ever widens beyond descendants
///     (folded into slot `#11-browsing-context-model-window-open-postmessage`).
///   - **MISS** → promote to a new tab **only when** the payload's call-time
///     `aux_nav_allowed` snapshot permits (§7.3.1.7 step 3 snapshots the
///     sandboxing flag set at call time — never re-read live flags). A
///     sandboxed no-`allow-popups` MISS is dropped silently (§7.3.1.7 step 8
///     sandboxed auxiliary navigation — "may report to a developer console").
///     The previously-ungated promotion was the sandbox bypass this slice
///     closes.
///   - `url == None` (empty-url open, null urlRecord): a HIT is a NO-OP
///     (§7.2.2.1 step 16.1 navigates only for a non-null urlRecord); a MISS
///     defaults to about:blank (step 15.3).
pub(crate) fn route_window_opens(
    state: &mut ContentState,
    intents: Vec<elidex_script_session::WindowOpenIntent>,
) -> WindowOpenOutcome {
    use elidex_script_session::WindowOpenIntent;
    let base = state.pipeline.url.clone();
    let mut navigated_iframe = false;
    let mut any_effect = false;
    for intent in intents {
        match intent {
            WindowOpenIntent::Popup(req) => {
                state.consume_user_activation();
                if let Some(url) = resolve_nav_url(base.as_ref(), &req.url) {
                    state.notify_browser(crate::ipc::ContentToBrowser::OpenNewTab(url));
                    any_effect = true;
                }
            }
            WindowOpenIntent::NamedFrame(nav) => {
                if let Some(iframe_entity) =
                    super::iframe::find_iframe_by_name(state, &nav.name.as_str().into())
                {
                    // HIT — existing navigable: navigate only for a non-null
                    // urlRecord (§7.2.2.1 step 16.1); an empty-url open is a no-op.
                    if let Some(url) = nav
                        .url
                        .as_deref()
                        .and_then(|u| resolve_nav_url(base.as_ref(), u))
                    {
                        super::iframe::navigate_iframe(state, iframe_entity, &url);
                        navigated_iframe = true;
                        any_effect = true;
                    }
                } else if nav.aux_nav_allowed {
                    state.consume_user_activation();
                    // MISS — new navigable: a null urlRecord defaults to
                    // about:blank (§7.2.2.1 step 15.3).
                    let url_str = nav.url.as_deref().unwrap_or("about:blank");
                    if let Some(url) = resolve_nav_url(base.as_ref(), url_str) {
                        state.notify_browser(crate::ipc::ContentToBrowser::OpenNewTab(url));
                        any_effect = true;
                    }
                }
                // else: MISS without an aux-nav grant → drop (sandboxed
                // auxiliary navigation, §7.3.1.7 step 8).
            }
        }
    }
    WindowOpenOutcome {
        navigated_iframe,
        any_effect,
    }
}

/// Apply a synchronous §7.4.4 history *update* — a `pushState` / `replaceState`
/// (Phase 1, in-task) or a deferred `SyncUpdate` step (Phase 2). This is the
/// sync-update body behind the `DrainHost::handle_history_action` seam: after
/// phase-separation the coordinator routes ONLY `PushState` / `ReplaceState` here
/// (the `Back` / `Forward` / `Go` traversals go through `classify_traversal` in
/// Phase 1b and `super::drain_host::apply_traversal_delta` in Phase 2, §7.4.6.1 *apply the history
/// step*).
///
/// It commits a session-history entry in place (no pipeline rebuild, no cursor
/// peek/commit) and never ships its own frame — the coordinator ships once at
/// end-of-turn. A `Back` / `Forward` / `Go` reaching this seam would be a
/// coordinator-routing bug, guarded by a `debug_assert` (the production dispatch
/// never constructs a traversal `SyncUpdate`).
pub(super) fn handle_history_action(
    state: &mut ContentState,
    action: &elidex_script_session::HistoryAction,
) {
    match action {
        elidex_script_session::HistoryAction::PushState {
            url,
            serialized_state,
            ..
        }
        | elidex_script_session::HistoryAction::ReplaceState {
            url,
            serialized_state,
            ..
        } => {
            let replace = matches!(
                action,
                elidex_script_session::HistoryAction::ReplaceState { .. }
            );
            apply_push_replace_state(state, url.as_deref(), replace, serialized_state.clone());
        }
        // Traversals are never routed to the sync-update seam (Phase 1b
        // `classify_traversal` + Phase 2 `apply_traversal_delta` own them). A
        // traversal here means the coordinator mis-partitioned a step.
        elidex_script_session::HistoryAction::Back
        | elidex_script_session::HistoryAction::Forward
        | elidex_script_session::HistoryAction::Go(_) => {
            debug_assert!(
                false,
                "a traversal reached the sync-update handle_history_action — it must route \
                 through apply_traversal_delta (Phase 2)"
            );
        }
    }
}

/// Apply a `pushState`/`replaceState` history action.
///
/// Resolves the URL (if any), enforces same-origin, updates the pipeline URL,
/// navigation controller, and notifies the browser thread.
fn apply_push_replace_state(
    state: &mut ContentState,
    url_str: Option<&str>,
    replace: bool,
    serialized_state: Option<Vec<u8>>,
) {
    if let Some(url_str) = url_str {
        let Some(resolved_url) = resolve_nav_url(state.pipeline.url.as_ref(), url_str) else {
            return;
        };
        // Same-origin check (scheme + host + port).
        if let Some(current) = &state.pipeline.url {
            let current_origin: url::Origin = current.origin();
            let resolved_origin: url::Origin = resolved_url.origin();
            if current_origin != resolved_origin {
                eprintln!(
                    "SecurityError: pushState/replaceState URL {} has different origin than {}",
                    elidex_net::display_url(&resolved_url),
                    elidex_net::display_url(current)
                );
                return;
            }
        }
        state.pipeline.url = Some(resolved_url.clone());
        // A `pushState` (non-replace) pushes a NEW entry, leaving the current one —
        // capture its scroll first (WHATWG HTML §7.4.6.1 save-persisted-state on
        // leaving any entry), else a later Back to it restores no scroll. This drain
        // path bypasses `handle_navigate`'s capture, so it needs its own (CR-6/F1).
        if !replace {
            capture_scroll_on_leave(state);
        }
        state.push_or_replace(resolved_url.clone(), replace);
        // Store the StructuredSerializeForStorage bytes on the just-committed
        // entry (§7.4.4 step 3) so a later cross-document traversal restores it.
        state.nav_controller.set_current_state(serialized_state);
        state
            .pipeline
            .runtime
            .set_current_url(state.pipeline.url.clone());
        state.pipeline.runtime.set_session_history(
            state.nav_controller.current_index(),
            state.nav_controller.len(),
        );

        let title = crate::chrome::window_title(&resolved_url);
        state.send_title(title);
        state.send_url_changed(&resolved_url);
        state.send_navigation_state();
    } else {
        // No URL change — just update history.
        let Some(current) = state.pipeline.url.clone() else {
            return;
        };
        if !replace {
            capture_scroll_on_leave(state);
        }
        state.push_or_replace(current, replace);
        state.nav_controller.set_current_state(serialized_state);
        state.pipeline.runtime.set_session_history(
            state.nav_controller.current_index(),
            state.nav_controller.len(),
        );
        state.send_navigation_state();
    }
}
