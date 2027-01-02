//! Content-mode history/navigation drain — Slice A phase-separation, **core
//! same-turn drain** half
//! (`docs/plans/2026-07-session-history-slice-A-content-phase-separation.md`).
//!
//! The cross-task-boundary phase-separation conformance (I1 ordering, later-turn
//! `pump_turn` application, bounded-drain loop-inert, peek-classify partition,
//! default-suppression frame-ship, call-time-URL binding) lives in the sibling
//! module `content_history_phase_sep_tests` — carved out at the file's authored
//! section boundary (touch-time 1000-line split, Codex PR#469 R3). This module
//! keeps the **core same-turn drain**: navigation ordering, FIFO commit,
//! error documents, the `apply_traversal_delta` outcome contract, and the
//! same-turn traversal supersede-and-discard.
//!
//! The single synchronous `process_pending_actions` drain is retired: these tests
//! drive the shared [`DrainCoordinator`] — [`DrainCoordinator::drain_synchronous_phase`]
//! (Phase 1, in-task: window-opens → §7.4.4 sync updates → last-wins nav,
//! enqueuing in-range traversals) and [`DrainCoordinator::run_deferred_traversals`]
//! (Phase 2, §7.4.6.1 *apply the history step*). The oracle is the shell-owned
//! `NavigationController` (entry commit + cursor), the traversal queue
//! (`has_pending_traversal`), and the browser channel's picture count.
//!
//! **Harness reachability:** cross-document loads fail over the disconnected test
//! network, so a *successful* cross-document rebuild is **not** reachable here.
//! Resolution-D `SyncUpdate` cancel is now GENERALIZED (Codex PR#469 R6 — a
//! straddle sync behind ANY traversal is canceled, same-document included), pinned
//! by the substrate isolation tests
//! (`traversal_queue_tests::syncupdate_canceled_after_{document_changing,same_document}_traversal`)
//! and the content-level
//! `content_history_phase_sep_tests::deferred_syncupdate_canceled_behind_same_document_traversal`.
//! Supersede / cross-turn / peek-classify are asserted at the queue + coordinator
//! level (plan §5).

use elidex_navigation::{DrainCoordinator, DrainHost, TraversalDelta};
use elidex_script_session::HistoryAction;

use super::drain_host::apply_traversal_delta;
use super::navigation::{handle_history_action, handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, count_pictures, drain_browser, eval, eval_request,
    finish_loading, take_send_calls,
};
use super::ContentState;
use crate::ipc::ContentToBrowser;

/// The action that the VM gives for a `pushState` to `path`: its URL is resolved.
fn push_state(path: &str) -> HistoryAction {
    HistoryAction::PushState {
        url: Some(base().join(path).unwrap().into()),
        title: String::new(),
        serialized_state: None,
    }
}

fn entry_urls(state: &ContentState) -> Vec<&str> {
    (0..state.nav_controller.len())
        .map(|i| state.nav_controller.entry(i).unwrap().url.as_str())
        .collect()
}

/// The core fix: a same-turn `pushState('/a'); location.href='/b'` commits the
/// pushState `/a` entry (drained FIRST) rather than dropping it. The old
/// navigation-first order early-returned and never drained the history. The load of
/// `/b` fails, so `/b` is the entry of an error document, after `/a`.
#[test]
fn history_drains_before_navigation() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    finish_loading(&mut state.pipeline);
    eval_request(
        &mut state.pipeline,
        "history.pushState(null, '', '/a'); location.assign('/b');",
    );
    take_send_calls(&mut state);

    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);

    assert!(
        outcome.own_context_action,
        "a same-turn navigation is an own-context action"
    );
    assert_eq!(
        entry_urls(&state),
        ["https://example.com/a", "https://example.com/b"],
        "the pushState /a entry is committed BEFORE the /b navigation drained"
    );
    assert_eq!(state.nav_controller.current_index(), 1);
    // No redundant double-send: the pushState (which renders nothing) adds no
    // display list; the navigation ships its pre-send and that of the new document.
    assert_eq!(
        take_send_calls(&mut state),
        2,
        "history + navigation ships exactly the navigation's display lists (no redundant history send)"
    );
}

/// Multiple synchronous pushStates in one turn commit in FIFO order — the shell
/// applies the two §7.4.4 sync updates in issue order via the sync-update-only
/// `handle_history_action` seam (the VM produces the real two-element `Vec`
/// post-flip — `elidex-js` `tests_engine_s1c`).
#[test]
fn multiple_pushstates_commit_in_fifo_order() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());

    handle_history_action(&mut state, &push_state("/a"));
    handle_history_action(&mut state, &push_state("/b"));

    assert_eq!(
        state.nav_controller.len(),
        2,
        "both pushState entries committed"
    );
    assert_eq!(
        state.nav_controller.current_url().map(url::Url::as_str),
        Some("https://example.com/b"),
        "the last pushState is the current entry"
    );
    assert_eq!(
        state.nav_controller.go_back().map(url::Url::as_str),
        Some("https://example.com/a"),
        "FIFO order: /a committed before /b"
    );
}

/// A same-turn `replaceState(…, '/a'); location.href='/b'` applies the
/// replaceState (in place) before the navigation drains. The load of `/b` fails, so
/// `/b` is the entry of an error document, after `/a`.
#[test]
fn replacestate_then_navigation_ordering() {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    finish_loading(&mut state.pipeline);
    // Seed the initial document's session-history entry (the real load pushes
    // it; the harness builds the pipeline directly) so replaceState replaces IN
    // PLACE rather than acting as a push.
    state.nav_controller.push(base());

    eval_request(
        &mut state.pipeline,
        "history.replaceState(null, '', '/a'); location.assign('/b');",
    );
    drain_browser(&browser);

    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);

    assert!(outcome.own_context_action);
    assert_eq!(
        entry_urls(&state),
        ["https://example.com/a", "https://example.com/b"],
        "replaceState /a replaced the initial entry in place BEFORE the /b navigation"
    );
}

/// A pure-navigation turn (no history) pre-sends the current display list, reports
/// the own-context action, and commits. The load fails, so the second display list is
/// that of the error document.
#[test]
fn pure_navigation_turn_ships_both_documents() {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    finish_loading(&mut state.pipeline);
    eval_request(&mut state.pipeline, "location.assign('/next');");
    drain_browser(&browser);

    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);

    assert!(
        outcome.own_context_action,
        "a pure-navigation turn reports the own-context action"
    );
    assert_eq!(entry_urls(&state), ["https://example.com/next"]);
    assert_eq!(
        count_pictures(&browser),
        2,
        "the pre-send of the old document, and the error document"
    );
}

/// Regression pin: a pure-history (pushState) turn is untouched — it commits the
/// entry, ships exactly one display list, and reports the own-context action.
#[test]
fn pure_pushstate_turn_unchanged() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    eval(&mut state.pipeline, "history.pushState(null, '', '/a');");
    take_send_calls(&mut state);

    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);

    assert!(
        outcome.own_context_action,
        "a pure-history turn reports the own-context action"
    );
    assert_eq!(state.nav_controller.len(), 1);
    assert_eq!(
        state.nav_controller.current_url().map(url::Url::as_str),
        Some("https://example.com/a"),
    );
    assert_eq!(
        take_send_calls(&mut state),
        1,
        "a pure-history turn ships exactly one display list (unchanged single-action behavior)"
    );
}

/// `handle_navigate` reports whether the step was **handled**. A load that fails commits
/// an error document, so it reports `true` and a `Push` pushes the requested URL. A URL
/// whose scheme gives no document commits nothing: it reports `false`, and the document
/// and the history stay.
#[test]
fn handle_navigate_reports_whether_a_document_was_committed() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    let old = state.pipeline.document;
    let no_document = url::Url::parse("about:blank").unwrap();
    assert!(!handle_navigate(
        &mut state,
        &no_document,
        HistoryCursorOp::Push,
        None
    ));
    assert_eq!(state.nav_controller.len(), 0, "no document, no entry");
    assert_eq!(state.pipeline.url, Some(base()));
    assert!(state.pipeline.dom.contains(old));

    let target = url::Url::parse("https://example.com/a").unwrap();
    assert!(
        handle_navigate(&mut state, &target, HistoryCursorOp::Push, None),
        "a failed load commits an error document"
    );
    assert!(state.pipeline.is_error_document());
    assert_eq!(entry_urls(&state), ["https://example.com/a"]);
}

/// `HistoryCursorOp::Commit` moves the cursor together with the document: an error
/// document moves it, and a target URL that gives no document leaves it.
#[test]
fn handle_navigate_commit_op_is_gated_on_a_document() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    let no_document = url::Url::parse("about:blank").unwrap();
    state.nav_controller.push(base()); // index 0
    state.nav_controller.push(no_document.clone()); // index 1
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap()); // index 2 (current)

    assert!(!handle_navigate(
        &mut state,
        &no_document,
        HistoryCursorOp::Commit(1),
        None
    ));
    assert_eq!(state.nav_controller.current_index(), 2, "still on /a");

    assert!(handle_navigate(
        &mut state,
        &base(),
        HistoryCursorOp::Commit(0),
        None
    ));
    assert_eq!(state.nav_controller.current_index(), 0);
    assert_eq!(state.nav_controller.len(), 3, "a traversal adds no entry");
}

/// The traversal-apply outcome contract: `shipped = true` for a traversal that
/// committed a document, also an error document, and `false` for one that applied
/// nothing — an out-of-range `Go(999)` (no target, no `handle_navigate`), or a target
/// whose URL gives no document. A `false` does not over-suppress the caller's fallback.
#[test]
fn apply_traversal_delta_reports_a_supersede_only_with_a_document() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state.nav_controller.push(base());
    state
        .nav_controller
        .push(url::Url::parse("about:blank").unwrap());
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap());

    assert!(
        !apply_traversal_delta(&mut state, TraversalDelta::Go(999)),
        "an out-of-range go is a no-op (no handle_navigate) → reports no supersede"
    );
    assert!(
        !apply_traversal_delta(&mut state, TraversalDelta::Back),
        "about:blank gives no document → reports no supersede"
    );
    assert!(
        apply_traversal_delta(&mut state, TraversalDelta::Go(-2)),
        "a traversal whose load fails commits an error document"
    );
}

/// A traversal that applied nothing (its target's URL gives no document) leaves the
/// document that a trailing same-turn `pushState` came from, so the `pushState` is
/// applied to it.
#[test]
fn a_traversal_without_a_document_does_not_drop_trailing_history() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state
        .nav_controller
        .push(url::Url::parse("about:blank").unwrap());
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap());

    assert!(!apply_traversal_delta(&mut state, TraversalDelta::Back));
    handle_history_action(&mut state, &push_state("/kept"));

    assert_eq!(
        state.nav_controller.current_url().map(url::Url::as_str),
        Some("https://example.com/kept"),
        "the trailing pushState IS applied"
    );
}

/// Traversal atomicity (peek-then-commit): a traversal peeks its target WITHOUT moving
/// the cursor and commits the move together with the document. One whose target gives no
/// document leaves the cursor, so a trailing `pushState` is added after the current
/// entry. One whose load fails moves it, because it commits an error document.
#[test]
fn a_traversal_moves_the_cursor_only_with_a_document() {
    let (mut state, _browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state
        .nav_controller
        .push(url::Url::parse("about:blank").unwrap()); // index 0
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap()); // index 1

    assert!(!apply_traversal_delta(&mut state, TraversalDelta::Back));
    assert_eq!(state.nav_controller.current_index(), 1);

    // Had the cursor moved, this pushState would TRUNCATE /a (len 2).
    handle_history_action(&mut state, &push_state("/kept"));
    assert_eq!(
        entry_urls(&state),
        [
            "about:blank",
            "https://example.com/a",
            "https://example.com/kept"
        ]
    );

    let a = url::Url::parse("https://example.com/b").unwrap();
    assert!(handle_navigate(&mut state, &a, HistoryCursorOp::Push, None));
    assert!(apply_traversal_delta(&mut state, TraversalDelta::Back));
    assert_eq!(state.nav_controller.current_index(), 2);
    assert_eq!(state.nav_controller.len(), 4);
}

/// FLIP (#283 re-anchor — plan §5): under phase-separation the same-turn
/// `history.back(); location.assign('/b')` no longer "falls through and drains
/// /b." An **in-range** back() is peek-classified into the traversal queue in
/// Phase 1b, so Phase 1c **drain-and-DISCARDS** the /b navigation (§7.4.6.1 step
/// 12 splits the traversal onto a later task). The /b nav is dropped WITHOUT
/// applying (and WITHOUT stranding to re-fire a turn late, F1); the traversal
/// defers to Phase 2. The old-model "the /b navigation drained (1 display list)"
/// flips to "the /b nav is discarded (0 display lists)."
///
/// **The discard is a deliberate DIVERGENCE, not §7.4.2.2 step 20**
/// (webref-verified 2026-12-13; slot
/// `#11-nav-supersede-window-vs-ongoing-navigation`). Step 20's gate — *ongoing
/// navigation* == "traversal" — is read when `navigate` runs and is set only by
/// the §7.4.6.1 step-8.4 APPLY, so a `location.*` issued while the traversal is
/// merely QUEUED never meets it. This test pins elidex's enqueue-time behavior
/// (unchanged), not a step-20 derivation of it.
///
/// The Phase-2 back() here is CROSS-document ([base, /a] via `push`, distinct
/// `document_sequence`s), so its load fails over the disconnected harness: it lands on
/// the back target with an error document, and /b is never navigated to. The
/// same-document complement is `nav_vs_traversal_supersede_lands_on_back_target`.
#[test]
fn same_turn_traversal_supersedes_and_discards_navigation() {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    finish_loading(&mut state.pipeline);
    state.nav_controller.push(base());
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap());
    // index=1 on /a; a same-turn in-range Back + a location nav.
    eval_request(
        &mut state.pipeline,
        "history.back(); location.assign('/b');",
    );
    drain_browser(&browser);

    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);

    // The in-range back() enqueued (Phase 1b) → the nav is drain-and-discarded
    // (Phase 1c), so NO own-context nav applied this turn — but the default IS
    // suppressed via the queue-pending signal (the shell's suppression predicate).
    assert!(
        !outcome.own_context_action,
        "the nav was discarded (not applied) — no own-context nav in Phase 1"
    );
    assert!(
        state.traversal_queue().has_pending_traversal(),
        "the in-range back() is queued for Phase 2 (supersedes the same-turn nav)"
    );
    // Documents the production default-suppression predicate: the coordinator's
    // single `suppress_default` field (own-context effect OR a pending traversal) is
    // exactly what the shell's click path reads to drop the `<a href>` default.
    assert!(
        outcome.suppress_default,
        "the shell suppresses the <a href> default (a pending traversal supersedes)"
    );
    // The /b nav was DISCARDED, not drained-and-applied: it shipped no display
    // list (the old model shipped its pre-send DL = 1; this flips to 0).
    assert_eq!(
        count_pictures(&browser),
        0,
        "the discarded /b nav ships no display list (FLIP: was 1 under the fall-through model)"
    );
    assert_eq!(
        state.nav_controller.len(),
        2,
        "no /b entry: the nav was discarded, not applied"
    );
    assert_eq!(
        state.nav_controller.current_url().map(url::Url::as_str),
        Some("https://example.com/a"),
        "cursor still on /a — Phase 1 only enqueued the traversal (Phase 2 not yet run)"
    );

    // Phase 2: the cross-document back() applies, and its load fails (harness): the
    // cursor is on the entry of the error document, and the queue is drained.
    let _ = DrainCoordinator::run_deferred_traversals(&mut state);
    assert!(
        state.traversal_queue().is_empty(),
        "Phase 2 drained the queue (no re-enqueue — loop-inert)"
    );
    assert_eq!(
        entry_urls(&state),
        ["https://example.com/", "https://example.com/a"],
        "/b never navigated"
    );
    assert_eq!(state.nav_controller.current_index(), 0);
    assert!(state.pipeline.is_error_document());
}

/// The cursor moves (`HistoryCursorOp::Commit`) before `notify_navigation` ships the
/// chrome's `NavigationState`, also when the load failed and the document is an error
/// document: a `Back` from the last entry reports `can_go_forward = true`, once.
#[test]
fn failed_traversal_ships_the_moved_navigation_state() {
    let (mut state, browser) = build_test_content_state_with_url("<p>doc</p>", base());
    state.nav_controller.push(base());
    state
        .nav_controller
        .push(url::Url::parse("https://example.com/a").unwrap());
    // index=1 on /a; a Back peeks index 0, and the harness gives no answer.
    drain_browser(&browser);

    let shipped = apply_traversal_delta(&mut state, TraversalDelta::Back);

    assert!(shipped, "the traversal committed an error document");
    let mut states = Vec::new();
    while let Ok(message) = browser.try_recv() {
        if let ContentToBrowser::NavigationState {
            can_go_back,
            can_go_forward,
        } = message
        {
            states.push((can_go_back, can_go_forward));
        }
    }
    assert_eq!(states, [(false, true)], "the state after the cursor moved");
    assert_eq!(
        state.nav_controller.current_url().map(url::Url::as_str),
        Some("https://example.com/"),
        "the cursor is on the entry of the error document"
    );
}
