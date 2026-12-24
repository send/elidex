//! URL navigation, history actions, and chrome action handling.

use elidex_script_session::{HistoryStepEvents, HostDriver, NavigationType};

use super::App;
use super::InteractiveState;

/// Which same-document history-step application [`App::same_document_step`] is
/// applying — the app-mode mirror of `content/navigation.rs::SameDocStep`. One
/// primitive, parameterized over the two consumers (a fresh fragment navigation
/// vs a same-document traversal); NOT a fork.
enum AppSameDocStep {
    /// A fresh fragment navigation (HTML §7.4.2.3.3). App mode replaces an
    /// identical URL and otherwise follows the navigation type. The target
    /// fragment determines the scroll position and popstate carries null state.
    FragmentNav(NavigationType),
    /// A same-document traversal (§7.4.6.2 step 7.4): commit the cursor to the
    /// peeked target; popstate `state` = the target entry's serialized state (the
    /// general form — a `None`-state entry ⇒ `null`); scroll = the target entry's
    /// persisted `scroll_position` (step 7.4.4).
    Traversal {
        target_index: usize,
        popstate_state: Option<Vec<u8>>,
        scroll_position: Option<(f64, f64)>,
    },
}

impl App {
    /// Navigate to a new URL, rebuilding the current pipeline.
    ///
    /// The [`NavigationType`] decides what happens to the session history:
    /// - `Push` (`href=`/`assign`/`<a href>`) pushes a new history entry;
    /// - `Replace` (`location.replace()`) replaces the current entry in place;
    /// - `Reload` (`location.reload()`) rebuilds with **no** cursor move — a
    ///   fragment-URL reload must neither push an entry nor (Phase 2b) take the
    ///   fragment no-rebuild path (§7.4.3 reload, `isSameDocument = false`). The
    ///   enum distinguishes `Reload` from `Replace`, which a `replace: bool`
    ///   could not.
    pub(super) fn navigate(&mut self, url: &url::Url, nav_type: NavigationType) {
        // Capture the departing entry's scroll BEFORE any same-document gate or
        // rebuild (WHATWG HTML §7.4.6.1 *activate history entry* step 1 — the common
        // save-persisted-state chokepoint on leaving ANY entry, CR-6/F4), so a later
        // `back()` to it restores the scroll.
        self.capture_scroll_on_leave();
        // --- Same-document (fragment) navigation (WHATWG HTML §7.4.2.2 navigate
        // step 16) --- App-mode is GET-only (no `documentResource` — that step-16
        // conjunct is vacuous) and honors the nav-type directly, so the fresh-nav
        // conjunct is `nav_type != Reload` (a `Reload` rebuilds with no cursor move,
        // §7.4.3 `isSameDocument = false`; the enum distinguishes it from a same-page
        // `replace()`). Take the no-rebuild path iff the URL classifies SameDocument
        // AND it is not a reload.
        if nav_type != NavigationType::Reload {
            if let Some(current) = self
                .interactive
                .as_ref()
                .and_then(|i| i.pipeline.url.clone())
            {
                if elidex_navigation::classify_navigation(&current, url)
                    == elidex_navigation::NavClass::SameDocument
                {
                    self.same_document_step(&current, url, AppSameDocStep::FragmentNav(nav_type));
                    return;
                }
            }
        }

        if !self.load_url_into_pipeline(url) {
            return;
        }
        let Some(interactive) = self.interactive.as_mut() else {
            return;
        };
        // The installed pipeline carries the committed document's URL (post-redirect,
        // `LoadedDocument::url`), not the requested `url`; a successful load always
        // sets it.
        let Some(committed_url) = interactive.pipeline.url.clone() else {
            return;
        };
        match nav_type {
            // Cross-document (the fragment path early-returned above): a fresh
            // navigation and `location.replace()` are both NEW-document events.
            NavigationType::Push => interactive.nav_controller.push(committed_url),
            NavigationType::Replace => interactive.nav_controller.replace(committed_url),
            // A reload replaces the navigable's *document* without moving the cursor
            // — re-stamp the current entry's document identity (else a neighbor entry
            // sharing its pre-reload `document_sequence` mis-classifies same-document
            // on a later traversal).
            NavigationType::Reload => {
                let index = interactive.nav_controller.current_index();
                interactive.nav_controller.commit_rebuilt_document(
                    index,
                    committed_url,
                    interactive.pipeline.redirected,
                );
                // The pre-reload scroll offset was captured onto the current entry
                // (`capture_scroll_on_leave`) and `load_url_into_pipeline` reset
                // `pipeline.scroll_offset` to 0; reapply it so `location.reload()` /
                // chrome Reload lands where the user was (browsers preserve scroll on
                // reload). Mirror of the content-thread `HistoryCursorOp::Keep` restore
                // — the cursor did not move, so the CURRENT entry holds the offset.
                if let Some((x, y)) = interactive.nav_controller.current_scroll_position() {
                    interactive.pipeline.scroll_offset =
                        crate::content::scroll::scroll_offset_from_position((x, y));
                    crate::re_render(&mut interactive.pipeline);
                }
            }
        }
        interactive.pipeline.runtime.set_session_history(
            interactive.nav_controller.current_index(),
            interactive.nav_controller.len(),
        );
        if let Some(state) = &self.render_state {
            state.window.set_title(&interactive.window_title);
        }
    }

    /// Capture the current viewport scroll offset onto the entry being LEFT, BEFORE
    /// a navigation moves the cursor or rebuilds the pipeline (WHATWG HTML §7.4.6.1
    /// *activate history entry* step 1 — save persisted state on leaving any entry;
    /// CR-6). App-mode's mirror of `content/navigation.rs::capture_scroll_on_leave`.
    fn capture_scroll_on_leave(&mut self) {
        if let Some(interactive) = self.interactive.as_mut() {
            let off = interactive.pipeline.scroll_offset;
            interactive
                .nav_controller
                .set_current_scroll((f64::from(off.x), f64::from(off.y)));
        }
    }

    /// Apply a same-document history-step IN PLACE (no pipeline rebuild) — app-mode's
    /// mirror of `content/navigation.rs::same_document_step`, the shared primitive for
    /// BOTH a fresh fragment navigation (WHATWG HTML §7.4.2.3.3) and a same-document
    /// traversal (§7.4.6.2), selected by `step`. `current` is the pre-step URL,
    /// `target` the destination. No rebuild, so the document + its `EcsDom` (incl.
    /// focus) persist; the document origin stays correct BY CONSTRUCTION
    /// (`set_current_url` re-derives the same URL-tuple origin — only the
    /// fragment/entry changed). The nav-type decides between a push and a
    /// replace.
    fn same_document_step(&mut self, current: &url::Url, target: &url::Url, step: AppSameDocStep) {
        let Some(interactive) = self.interactive.as_mut() else {
            return;
        };
        // Update the current document URL (shell copy + runtime `current_url`) —
        // no `load_url_into_pipeline`, no rebuild.
        interactive.pipeline.url = Some(target.clone());
        interactive
            .pipeline
            .runtime
            .set_current_url(Some(target.clone()));
        // For fresh fragment navigations, app mode replaces on URL equality
        // (including the fragment) regardless of nav_type. Otherwise it follows
        // nav_type. A traversal commits the peeked entry.
        // HTML §7.4.2.2 step 14.1 applies only to automatic history handling.
        // It requires a match with the active document's URL plus either
        // browser UI involvement or an initiator of the same origin as that
        // document. An explicit push skips step 14.
        match &step {
            AppSameDocStep::FragmentNav(nav_type) => {
                // A fragment navigation stays in the CURRENT document → inherit its
                // `document_sequence` (same-document push/replace).
                if current == target {
                    interactive
                        .nav_controller
                        .replace_same_document(target.clone());
                } else {
                    match nav_type {
                        NavigationType::Push => {
                            interactive
                                .nav_controller
                                .push_same_document(target.clone());
                        }
                        NavigationType::Replace => {
                            interactive
                                .nav_controller
                                .replace_same_document(target.clone());
                        }
                        NavigationType::Reload => {
                            unreachable!(
                                "reload never takes the same-document fragment path (excluded by `navigate`)"
                            )
                        }
                    }
                }
                // A fragment push sets `history.state` to null (§7.4.2.3.3 step
                // 12.1 — the popstate below fires `Some(None)`); a same-URL replace
                // would keep the prior `pushState`'d state, so clear it (F4).
                interactive.nav_controller.set_current_state(None);
            }
            AppSameDocStep::Traversal { target_index, .. } => {
                interactive.nav_controller.commit_index(*target_index);
            }
        }
        interactive.pipeline.runtime.set_session_history(
            interactive.nav_controller.current_index(),
            interactive.nav_controller.len(),
        );
        interactive.window_title = crate::chrome::window_title(target);
        interactive.chrome.set_url(target);
        // Resolve the scroll offset against the current (pre-step) layout, BEFORE
        // firing popstate (below) so it reads live geometry. App-mode has no
        // viewport-scroll application seam (unlike the content thread's `re_render`
        // clamp/echo/`ScrollState` path), so the offset is set on the pipeline for
        // the free `re_render` to read; the missing clamp/echo is an app-mode-wide
        // gap (folds into the driver-unification backlog, cluster §8-D4), not a
        // 5c one. A FRAGMENT nav resolves from the target fragment (§7.4.6.4, the
        // shared engine-independent helper — One-issue-one-way with the content
        // thread); a TRAVERSAL restores the target entry's persisted scroll
        // (§7.4.6.2 step 7.4.4).
        let offset = match &step {
            AppSameDocStep::FragmentNav(_) => crate::content::scroll::scroll_offset_for_fragment(
                &interactive.pipeline.dom,
                interactive.pipeline.document,
                target.fragment().unwrap_or_default(),
                interactive.pipeline.scroll_offset,
                interactive.pipeline.viewport.width,
            ),
            AppSameDocStep::Traversal {
                scroll_position, ..
            } => scroll_position.map(crate::content::scroll::scroll_offset_from_position),
        };
        // §7.4.6.2 step 7.3 + 7.4.3 (also §7.4.2.3.3 step 15): restore
        // `history.state` then fire popstate SYNCHRONOUSLY, BEFORE the scroll — a
        // synchronous popstate handler observes the PRE-scroll position. popstate
        // is state-AGNOSTIC (fires whenever the entry changed): a fragment nav
        // carries `null` (`Some(None)`), a traversal the target entry's serialized
        // state (`Some(Some(bytes))`/`Some(None)`). hashchange is a queued task
        // that fires AFTER the scroll (below). The VM fires; boa stubs — flip-inert
        // until S5-6.
        // Consume `step` here (moving the serialized state out — no clone).
        let popstate_state = match step {
            AppSameDocStep::FragmentNav(_) => None,
            AppSameDocStep::Traversal { popstate_state, .. } => popstate_state,
        };
        interactive
            .pipeline
            .deliver_history_step_events(HistoryStepEvents {
                popstate_state: Some(popstate_state),
                hashchange: None,
            });
        // step 7.4.4 / §7.4.2.3.3 step 16: scroll.
        if let Some(offset) = offset {
            interactive.pipeline.scroll_offset = offset;
        }
        crate::re_render(&mut interactive.pipeline);
        // HTML §7.4.6.2 step 7.4.5 queues hashchange if the fragments differ.
        // The second delivery call below queues it after the synchronous scroll.
        if let Some(hashchange) = (current.fragment() != target.fragment())
            .then(|| (current.to_string(), target.to_string()))
        {
            interactive
                .pipeline
                .deliver_history_step_events(HistoryStepEvents {
                    popstate_state: None,
                    hashchange: Some(hashchange),
                });
        }
        if let Some(state) = &self.render_state {
            state.window.set_title(&interactive.window_title);
        }
    }

    /// Navigate to a URL from the history (back/forward). Returns `true` iff the
    /// pipeline was **replaced (the load succeeded)** — the inline mirror of
    /// `content/navigation.rs::handle_navigate`'s success signal (Codex R2).
    ///
    /// That `bool` flows out through [`Self::traverse_to`] as
    /// [`DrainHost::apply_traversal`](elidex_navigation::DrainHost::apply_traversal)'s
    /// `shipped`, which gates the coordinator's Resolution-D **cursor-moved
    /// latch**: a FAILED load never moved the cursor, so it sets no latch, marks no
    /// own-context action, and a trailing straddle `SyncUpdate` still applies
    /// coherently against the (still-active) call-time entry instead of being
    /// canceled.
    pub(super) fn navigate_to_history_url(&mut self, url: &url::Url) -> bool {
        if !self.load_url_into_pipeline(url) {
            return false;
        }
        let Some(interactive) = self.interactive.as_mut() else {
            return false;
        };
        interactive.pipeline.runtime.set_session_history(
            interactive.nav_controller.current_index(),
            interactive.nav_controller.len(),
        );
        if let Some(state) = &self.render_state {
            state.window.set_title(&interactive.window_title);
        }
        true
    }

    /// Load a URL into the current pipeline, updating interactive state.
    ///
    /// Shared by `navigate` and `navigate_to_history_url`.
    /// Returns `true` on success, `false` on error (the old document stays active).
    /// On success the caller reads the committed URL and `redirected` from
    /// `interactive.pipeline` (`LoadedDocument::url` / `LoadedDocument::redirected`).
    fn load_url_into_pipeline(&mut self, url: &url::Url) -> bool {
        // Clone the process-wide manager before the `&mut self.interactive` borrow
        // so the rebuilt (legacy inline) pipeline re-installs the SAME localStorage
        // backend (F14).
        let web_storage = std::sync::Arc::clone(&self.web_storage);
        let Some(interactive) = &mut self.interactive else {
            return false;
        };
        let network_handle = std::rc::Rc::clone(&interactive.pipeline.network_handle);
        let font_db = std::sync::Arc::clone(&interactive.pipeline.font_db);
        let accepted = elidex_navigation::receive_document(url, None, &network_handle)
            .and_then(|response| response.accept(elidex_navigation::Embedding::TopLevel));
        match accepted {
            Ok(accepted) => {
                let loaded = elidex_navigation::publish_document(
                    accepted,
                    &network_handle,
                    elidex_plugin::SandboxingFlagSet::unsandboxed(),
                );
                let cookie_jar = interactive.pipeline.cookie_jar.clone();
                // Rebuild at the current viewport + device facts, not `DEFAULT`
                // (C1/C3 — same as the content-thread navigation path). The fresh
                // document's bridge would default to 1×/Light, so carry the current
                // facts forward like the cookie jar (legacy inline mode has no
                // viewport-cell; the bridge is the SoT here).
                let viewport = interactive.pipeline.viewport;
                // Carry the current facts forward from the shell-owned SoT (B20 — the
                // getterless VM can no longer answer; inline mode's facts are static
                // after construction, so the SoT is the seed the pipeline was built with).
                let device_facts = interactive.device_facts;
                // Document-destruction boundary (WHATWG HTML §7.1 "destroy a
                // document"): tear the OUTGOING document down BEFORE constructing +
                // running the replacement — force-close its live WS/SSE connections
                // + terminate its workers, then unbind. The per-turn `unbind` keeps
                // realtime connections alive and the engine-`Drop` backstop skips
                // the close (it runs unbound, `is_bound()`-gated), so a bare
                // replacement would LEAK the broker connection. Tearing down BEFORE
                // the build (not after) means the outgoing document's workers /
                // sockets never run concurrently with the new document's initial
                // scripts — mirroring the content-thread path, which unloads the old
                // document before creating the replacement pipeline. All inputs the
                // build needs (`network_handle` / `font_db` / `cookie_jar` /
                // `viewport` / `device_facts`) were cloned out above, so teardown
                // does not invalidate them.
                interactive.pipeline.teardown_document();
                let new_pipeline = crate::pipeline::build_pipeline_from_loaded_for_activation(
                    loaded,
                    network_handle,
                    font_db,
                    cookie_jar,
                    Some(web_storage),
                    viewport,
                    device_facts,
                    crate::DocumentActivation::new(interactive.pipeline.is_visible())
                        .after_publication(),
                    // Top-level document: no frame security (URL-derived origin).
                    None,
                    // App-mode does not seed the rebuilt document's `history.state`,
                    // so it reads `null` after a reload or a cross-document traversal
                    // even when the entry carries a state
                    // (`#11-app-mode-second-navigation-driver`). Same-document
                    // traversals never reach here at all: they restore + fire in
                    // place in `same_document_step` (via `traverse_to`, which routes
                    // them there instead of rebuilding).
                    None,
                );
                interactive.pipeline = new_pipeline;
                interactive.pipeline.run_initial_scripts();
                if let Some(committed_url) = &interactive.pipeline.url {
                    interactive.window_title = crate::chrome::window_title(committed_url);
                    interactive.chrome.set_url(committed_url);
                }
                // Focus lives in the new pipeline's `EcsDom` (fresh document,
                // empty by construction) — no field to reset.
                interactive.hover_chain.clear();
                interactive.active_chain.clear();
                true
            }
            Err(e) => {
                eprintln!("Navigation error: {e}");
                false
            }
        }
    }

    /// Apply a session-history traversal to an already-resolved `target_index`
    /// (WHATWG HTML §7.4.6.1 *Updating the traversable*), classified by document
    /// identity (`resolve_traversal`). Returns `true` iff it handled the turn — a
    /// cross-document rebuild that loaded (cursor committed; a `go(0)` reload is
    /// this arm), OR a same-document traversal applied in place. Returns `false`
    /// only on a cross-document load FAILURE (old document still active, no
    /// rollback — the cursor never moved). Mirrors
    /// `content/navigation.rs::handle_navigate`'s Commit arm.
    ///
    /// **The single traversal-apply body, reached by three entry points** — it stays
    /// **index-keyed** because two of them resolve their own `(index, url)` pair and
    /// are fenced OUT of the coordinator this slice:
    /// 1. the deferred Phase-2 apply
    ///    (`drain_host::apply_traversal_delta`, which resolves the queued
    ///    [`TraversalDelta`](elidex_navigation::TraversalDelta) via `peek_delta`
    ///    first — the delta is carried un-resolved because the delta→index
    ///    arithmetic belongs to the *queued* §7.4.3 *traverse the history by a
    ///    delta* steps 4.1–4.3 ("Let allSteps be…" / "Let currentStepIndex be…" /
    ///    "Let targetStepIndex be currentStepIndex plus delta"), which run against
    ///    the possibly-Phase-1-mutated list; §7.4.6.1 *apply the history step* is
    ///    downstream and takes an already-resolved non-negative integer step, which
    ///    is what THIS function receives);
    /// 2. the chrome toolbar Back/Forward ([`Self::handle_chrome_action`]);
    /// 3. Alt+←/→ (`inline.rs::handle_keyboard_inline`).
    ///
    /// (2) and (3) call it directly with `UserInvolvement::BrowserUi` semantics and
    /// are NOT routed through the traversal queue in this slice — they collapse into
    /// Slice 4's canonical DIRECT-nav serialization
    /// (`#11-session-history-task-queue-model`), the same fence content-mode's
    /// chrome-direct traversal sits behind. What they share with (1) is THIS body,
    /// not the resolve prologue: each hand-rolls its own `peek_back`/`peek_forward`
    /// + clone, so that prologue is triplicated until Slice 4 restructures them.
    pub(super) fn traverse_to(&mut self, target_index: usize, target: &url::Url) -> bool {
        // Scoped borrow: capture scroll-on-leave, then classify the traversal by
        // DOCUMENT IDENTITY (`resolve_traversal`, §7.4.6.1 step 14.11 — NOT URL, so
        // `pushState` routing across different URLs is same-document, and a `go(0)`
        // reload is `Rebuild`). Drop the borrow before the `&mut self`
        // restore/rebuild below.
        // Capture scroll-on-leave onto the entry being LEFT, BEFORE the cursor moves
        // or a cross-document rebuild resets `pipeline.scroll_offset` (DR-4/CR-6).
        self.capture_scroll_on_leave();
        let (kind, current) = {
            let Some(interactive) = self.interactive.as_mut() else {
                return false;
            };
            let current = interactive.pipeline.url.clone();
            let kind = interactive.nav_controller.resolve_traversal(target_index);
            (kind, current)
        };

        match kind {
            // Same-document → restore state + scroll and fire popstate in place.
            elidex_navigation::TraversalKind::SameDocument {
                state: popstate_state,
                scroll: scroll_position,
            } => {
                // A same-document traversal implies a current document URL.
                let current =
                    current.expect("same-document traversal implies a current document URL");
                self.same_document_step(
                    &current,
                    target,
                    AppSameDocStep::Traversal {
                        target_index,
                        popstate_state,
                        scroll_position,
                    },
                );
                return true;
            }
            // Cross-document (incl. a `go(0)` reload) → fall through to the rebuild.
            elidex_navigation::TraversalKind::Rebuild => {}
        }

        // Cross-document → rebuild + commit the cursor only on a successful load
        // (atomic peek-then-commit — a failed load leaves the cursor on the still-
        // active document, no rollback). The rebuilt target is a FRESH document, so
        // re-stamp its identity (mirror of the content-thread Commit-rebuild arm) —
        // else the rebuilt target keeps the `document_sequence` it shared with its
        // former pushState/fragment siblings and a later traversal to such a sibling
        // mis-classifies same-document. App-mode does NOT seed the rebuilt
        // document's `history.state`, although the target entry carries it: that
        // needs one navigation driver for both modes, not a second copy of
        // content-mode's seeding (`#11-app-mode-second-navigation-driver`).
        // Read the target entry's persisted scroll BEFORE the rebuild resets
        // `pipeline.scroll_offset`; reapply it after the commit (mirror of the
        // content-thread `restored_scroll`, R2-F3). App-mode's scroll seam is a plain
        // set-offset + `re_render` — no clamp/echo (the §8-D4 gap), but the offset
        // still lands instead of the page staying at the top.
        let restored_scroll = self
            .interactive
            .as_ref()
            .and_then(|i| i.nav_controller.entry(target_index))
            .and_then(|e| e.scroll_position);
        if self.navigate_to_history_url(target) {
            if let Some(interactive) = self.interactive.as_mut() {
                // The entry takes the installed document's URL (post-redirect,
                // `LoadedDocument::url`) and drops its state on a redirect
                // (`LoadedDocument::redirected`).
                if let Some(committed_url) = interactive.pipeline.url.clone() {
                    interactive.nav_controller.commit_rebuilt_document(
                        target_index,
                        committed_url,
                        interactive.pipeline.redirected,
                    );
                }
                if let Some((x, y)) = restored_scroll {
                    interactive.pipeline.scroll_offset =
                        crate::content::scroll::scroll_offset_from_position((x, y));
                    crate::re_render(&mut interactive.pipeline);
                }
            }
            true
        } else {
            false
        }
    }

    /// Handle a chrome action (navigation, back, forward, reload).
    pub(super) fn handle_chrome_action(&mut self, action: crate::chrome::ChromeAction) {
        match action {
            crate::chrome::ChromeAction::Navigate(url_str) => {
                // Try parsing as-is first, then with https:// prefix.
                let parsed = url::Url::parse(&url_str)
                    .or_else(|_| url::Url::parse(&format!("https://{url_str}")));
                match parsed {
                    // navigate() calls chrome.set_url() on success internally.
                    Ok(url) => self.navigate(&url, NavigationType::Push),
                    Err(e) => eprintln!("Invalid URL: {e}"),
                }
            }
            crate::chrome::ChromeAction::Back | crate::chrome::ChromeAction::Forward => {
                // Route the toolbar Back/Forward through the SAME peek-then-commit
                // path as JS `history.back()`/`forward()` (`traverse_to` →
                // `resolve_traversal`), so a same-document toolbar traversal restores
                // state + scroll and fires popstate in place (One-issue-one-way with
                // the JS API), and the eager `go_back`/`go_forward` non-atomic commit
                // is retired.
                let is_back = matches!(action, crate::chrome::ChromeAction::Back);
                let peeked = self.interactive.as_ref().and_then(|i| {
                    if is_back {
                        i.nav_controller.peek_back()
                    } else {
                        i.nav_controller.peek_forward()
                    }
                    .map(|(idx, u)| (idx, u.clone()))
                });
                if let Some((target_index, url)) = peeked {
                    self.traverse_to(target_index, &url);
                }
            }
            crate::chrome::ChromeAction::Reload => {
                let url = self
                    .interactive
                    .as_ref()
                    .and_then(|i| i.pipeline.url.clone());
                if let Some(url) = url {
                    // Chrome reload is `Reload`, NOT `Replace` (the old `true`
                    // meant reload) — else a fragment-URL (`/a#x`) chrome-reload
                    // would take Phase 2b's fragment no-rebuild path and skip the
                    // rebuild (the exact `reload()`-vs-`replace()` collision the
                    // enum fixes).
                    self.navigate(&url, NavigationType::Reload);
                }
            }
            // Tab actions are only handled in threaded mode.
            crate::chrome::ChromeAction::NewTab
            | crate::chrome::ChromeAction::CloseTab(_)
            | crate::chrome::ChromeAction::SwitchTab(_) => {}
        }
    }
}

/// Apply ONE **synchronous history update** (WHATWG HTML §7.4.4 *Non-fragment
/// synchronous "navigations"* — the *URL and history update steps*): a
/// `pushState`/`replaceState` committed to the session history **in the current
/// task**. App-mode's mirror of `content/navigation.rs::handle_history_action`, and
/// the body behind the [`DrainHost::handle_history_action`](elidex_navigation::DrainHost::handle_history_action)
/// seam — reached in Phase 1b (issued before any same-turn traversal) and in the
/// Phase-2 `SyncUpdate` tail (issued after a traversal that then did not move the
/// cursor).
///
/// It does NOT ship its own frame — the coordinator ships once at the end of the
/// drain (`DrainHost::ship_frame`) — but it DOES keep the window title in sync,
/// co-located with the `window_title` write it derives from.
///
/// **Sync-update-only.** Traversals are never routed here: `Back`/`Forward`/`Go` are
/// peek-classified in Phase 1b (`DrainHost::classify_traversal`) and applied in
/// Phase 2 (`drain_host::apply_traversal_delta`). A traversal reaching this function
/// means the coordinator mis-partitioned a step — a routing regression, which must
/// fail loudly rather than silently apply a traversal inside the synchronous phase
/// (the collapsed §7.4.3-vs-§7.4.4 boundary this slice removed).
pub(super) fn handle_history_action(app: &mut App, action: &elidex_script_session::HistoryAction) {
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
            // The one inline-only reach-through that CANNOT go through
            // `App::inline_state_mut`: the `set_title` tail below reads
            // `app.render_state` while this `&mut` is still live, which the borrow
            // checker allows only for DISJOINT FIELD borrows — through a method the
            // whole `*app` is borrowed and it is `E0502`. Same invariant, same
            // message ([`super::INTERACTIVE_DRIVE_ONLY`]), open-coded here alone.
            let interactive = app
                .interactive
                .as_mut()
                .expect(super::INTERACTIVE_DRIVE_ONLY);
            let Some(resolved_url) =
                resolve_state_url(interactive.pipeline.url.as_ref(), url.as_deref())
            else {
                return;
            };
            apply_state_change(
                interactive,
                &resolved_url,
                replace,
                serialized_state.clone(),
            );
            interactive.window_title = crate::chrome::window_title(&resolved_url);
            if let Some(state) = &app.render_state {
                state.window.set_title(&interactive.window_title);
            }
        }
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

/// Resolve a `pushState`/`replaceState` URL, enforcing same-origin.
///
/// Per the History API spec, `pushState`/`replaceState` must not change the
/// origin. Returns `None` if the URL is cross-origin or cannot be parsed.
/// If `url_str` is `None`, returns the current URL (no URL change).
fn resolve_state_url(base: Option<&url::Url>, url_str: Option<&str>) -> Option<url::Url> {
    let Some(url_str) = url_str else {
        return base.cloned();
    };
    let resolved = resolve_nav_url(base, url_str)?;
    // Same-origin check: scheme + host + port must match.
    if let Some(current) = base {
        if current.origin() != resolved.origin() {
            eprintln!(
                "SecurityError: pushState/replaceState URL {} has different origin than {}",
                elidex_net::display_url(&resolved),
                elidex_net::display_url(current)
            );
            return None;
        }
    }
    Some(resolved)
}

/// Apply a `pushState`/`replaceState` URL change to interactive state.
///
/// When `replace` is `true`, the current history entry is replaced;
/// otherwise a new entry is pushed.
fn apply_state_change(
    interactive: &mut InteractiveState,
    url: &url::Url,
    replace: bool,
    serialized_state: Option<Vec<u8>>,
) {
    interactive.pipeline.url = Some(url.clone());
    // `pushState`/`replaceState` are SAME-document mutations → inherit the current
    // document's `document_sequence` (a later traversal between this entry and its
    // document-siblings restores in place, not a rebuild).
    if replace {
        interactive
            .nav_controller
            .replace_same_document(url.clone());
    } else {
        // A `pushState` (non-replace) pushes a NEW entry, leaving the current one —
        // capture its scroll first (§7.4.6.1 save-persisted-state; CR-6/F1) so a
        // later Back to it restores scroll. App-mode's mirror of the content path.
        let off = interactive.pipeline.scroll_offset;
        interactive
            .nav_controller
            .set_current_scroll((f64::from(off.x), f64::from(off.y)));
        interactive.nav_controller.push_same_document(url.clone());
    }
    // Store the StructuredSerializeForStorage bytes on the just-committed entry
    // (§7.4.4 step 3) for a later cross-document traversal to restore.
    interactive
        .nav_controller
        .set_current_state(serialized_state);
    interactive.chrome.set_url(url);
    interactive
        .pipeline
        .runtime
        .set_current_url(Some(url.clone()));
    interactive.pipeline.runtime.set_session_history(
        interactive.nav_controller.current_index(),
        interactive.nav_controller.len(),
    );
}

/// URL schemes that must not be navigated to.
///
/// `javascript:` and `vbscript:` URLs execute code in the current context
/// rather than navigating. Allowing them would bypass security boundaries.
const BLOCKED_NAV_SCHEMES: &[&str] = &["javascript", "vbscript"];

/// Resolve a navigation URL string against the current page URL.
///
/// Returns `None` if the URL cannot be parsed or has a blocked scheme
/// (e.g. `javascript:`, `vbscript:`).
pub(crate) fn resolve_nav_url(base: Option<&url::Url>, url_str: &str) -> Option<url::Url> {
    parse_nav_url(base, url_str).filter(nav_scheme_allowed)
}

/// Parse a navigation URL string against the current page URL.
pub(crate) fn parse_nav_url(base: Option<&url::Url>, url_str: &str) -> Option<url::Url> {
    match base {
        Some(base_url) => base_url.join(url_str).ok(),
        None => url::Url::parse(url_str).ok(),
    }
}

/// Whether the shell navigates to the scheme of `url`. Logs a refusal.
pub(crate) fn nav_scheme_allowed(url: &url::Url) -> bool {
    let allowed = !BLOCKED_NAV_SCHEMES.contains(&url.scheme());
    if !allowed {
        eprintln!("Blocked navigation to {}: scheme not allowed", url.scheme());
    }
    allowed
}
