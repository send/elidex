//! S1c (boa→VM cutover): the navigation back-channel — the shell-facing
//! inherent methods on [`ElidexJsEngine`] (`set_current_url` / `current_url` /
//! `take_pending_navigation` / `take_pending_history` / `set_session_history` /
//! `history_length`), driven through the engine's PUBLIC API (not the internal
//! `vm.inner.navigation` the `vm/host` unit tests poke).
//!
//! See `memory/boa-vm-cutover-s1c-plan.md` §6. Like S1a/S1b these exercise the
//! VM while boa stays live; the S5 flip rewrites the shell's `runtime.X()` /
//! `runtime.bridge().X()` to these.

#![cfg(feature = "engine")]

use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::{
    HistoryAction, HostDriver, NavigationType, ScriptContext, ScriptEngine, SessionCore,
};
use url::Url;

use crate::engine::ElidexJsEngine;

/// Construct an unbound engine + session + dom with a fresh `document_root`
/// (mirrors `tests_engine_s1b::fresh_unbound`).
fn fresh_unbound() -> (ElidexJsEngine, SessionCore, EcsDom, Entity) {
    let engine = ElidexJsEngine::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (engine, session, dom, doc)
}

/// Open the engine's batch bracket (see `tests_engine_s1a::bind_engine`).
#[allow(unsafe_code)]
fn bind_engine(engine: &mut ElidexJsEngine, ctx: &mut ScriptContext<'_>) {
    // SAFETY: the bracket stays open until the paired `unbind`, and no test body
    // aliases `ctx.session`/`ctx.dom` while bound.
    unsafe { engine.bind(ctx) }
}

fn url(s: &str) -> Url {
    Url::parse(s).expect("valid test URL")
}

// ---------------------------------------------------------------------------
// current_url / set_current_url — the shell-commit path
// ---------------------------------------------------------------------------

#[test]
fn set_current_url_round_trips_and_none_resets_to_about_blank() {
    let mut engine = ElidexJsEngine::new();
    // Default: the VM always has an active document → Some(about:blank) (unlike
    // boa's None-when-unset; this is the documented S5-integrator divergence).
    assert_eq!(engine.current_url(), Some(url("about:blank")));

    engine.set_current_url(Some(url("https://example.com/a?x=1#y")));
    assert_eq!(
        engine.current_url(),
        Some(url("https://example.com/a?x=1#y"))
    );

    // None → reset to about:blank (the spec's "no active document").
    engine.set_current_url(None);
    assert_eq!(engine.current_url(), Some(url("about:blank")));
}

// ---------------------------------------------------------------------------
// history_length — shell-pushed
// ---------------------------------------------------------------------------

#[test]
fn history_length_round_trips_with_default_one() {
    let mut engine = ElidexJsEngine::new();
    // Default is the spec-minimum single current entry (index 0, length 1).
    assert_eq!(engine.history_length(), 1);
    // The shell pushes the authoritative (index, length) together; at the end of
    // a 7-entry history the index is 6.
    engine.set_session_history(6, 7);
    assert_eq!(engine.history_length(), 7);
}

// ---------------------------------------------------------------------------
// take_pending_navigation — drained after the location setters enqueue
// ---------------------------------------------------------------------------

#[test]
fn eval_location_assign_then_take_pending_navigation() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // Until then the request is a replacement (HTML §7.2.4).
    dom.mark_completely_loaded(doc);
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "location.assign('https://a.example/b');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    let nav = engine
        .take_pending_navigation()
        .expect("assign enqueued a navigation");
    assert_eq!(nav.url, "https://a.example/b");
    assert_eq!(nav.nav_type, NavigationType::Push);
    // Drain-once: a second take is empty.
    assert!(engine.take_pending_navigation().is_none());
}

#[test]
fn eval_location_assign_last_wins_single_slot() {
    // The pending slot is single-Option last-wins (boa parity) — a second
    // un-drained enqueue overwrites the first.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "location.assign('https://first.example/'); location.assign('https://second.example/');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    let nav = engine.take_pending_navigation().expect("a navigation");
    assert_eq!(nav.url, "https://second.example/");
}

// ---------------------------------------------------------------------------
// take_pending_history — drained after the history methods enqueue
// ---------------------------------------------------------------------------

#[test]
fn eval_history_push_state_then_take_pending_history() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // pushState needs a hierarchical, same-origin base.
    engine.set_current_url(Some(url("https://localhost/")));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "history.pushState({n: 1}, '', '/x');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    let actions = engine.take_pending_history();
    assert_eq!(
        actions.len(),
        1,
        "pushState enqueued one history action, got {actions:?}"
    );
    match &actions[0] {
        HistoryAction::PushState { url, .. } => {
            assert_eq!(url.as_deref(), Some("https://localhost/x"));
        }
        other => panic!("expected PushState, got {other:?}"),
    }
    // Drain-once: a second take is empty.
    assert!(engine.take_pending_history().is_empty());
}

#[test]
fn eval_history_back_then_take_pending_history() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(&mut engine, "history.back();", &mut ctx);
    assert!(r.outcome.is_ok());
    engine.unbind();
    assert!(matches!(
        engine.take_pending_history().as_slice(),
        [HistoryAction::Back]
    ));
}

#[test]
fn eval_multiple_push_states_drain_in_fifo_order() {
    // Two synchronous pushStates in one turn each commit an independent
    // session-history entry; the back-channel must hand the shell both, in order.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    engine.set_current_url(Some(url("https://localhost/")));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "history.pushState(null, '', '/a'); history.pushState(null, '', '/b');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    let actions = engine.take_pending_history();
    assert_eq!(
        actions.len(),
        2,
        "both pushStates preserved, got {actions:?}"
    );
    match (&actions[0], &actions[1]) {
        (HistoryAction::PushState { url: a, .. }, HistoryAction::PushState { url: b, .. }) => {
            assert_eq!(a.as_deref(), Some("https://localhost/a"));
            assert_eq!(b.as_deref(), Some("https://localhost/b"));
        }
        other => panic!("expected two PushState actions in order, got {other:?}"),
    }
}

#[test]
fn eval_push_state_grows_history_length_via_index() {
    // pushState advances the index and sets `history.length = index + 1`
    // synchronously (§7.4.4); replaceState changes neither.  Computing from the
    // index (not `length += 1`) is what stays correct when the current entry is
    // not the last: starting mid-history (index 1 of a length-3 stack, as the
    // shell would push after a `back`), pushState discards the forward entry and
    // yields length 3 — NOT 4.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    engine.set_current_url(Some(url("https://localhost/")));
    // At-end shell state: 2 entries, current index 1.
    engine.set_session_history(1, 2);
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "history.pushState(null, '', '/x'); history.replaceState(null, '', '/y');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    // index 1 → 2 (push); length = 3; replaceState leaves both.
    assert_eq!(engine.history_length(), 3);
    // Mid-history: the shell pushes (index 1, length 3) after a back(); a push
    // then discards the forward entry → length 3 (the index prevents over-count).
    engine.set_session_history(1, 3);
    let r2 = ScriptEngine::eval(&mut engine, "history.pushState(null, '', '/z');", &mut ctx);
    assert!(r2.outcome.is_ok());
    engine.unbind();
    assert_eq!(engine.history_length(), 3); // index 2 → length 3, not 4
}

#[test]
fn eval_push_state_gate_uses_document_url_not_inherited_origin() {
    // §7.2.5 step 6.3 is the document-URL-rewrite check, not an origin compare:
    // an `about:blank` document carrying an inherited tuple origin (an S1b
    // `set_origin` override) must STILL reject a pushState to that origin's URL,
    // because `about:blank` cannot be rewritten to an `https:` URL (scheme
    // differs) — even though the inherited origin would match.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // current_url stays the about:blank default; install the inherited origin.
    engine.set_origin(elidex_plugin::SecurityOrigin::from_url(&url(
        "https://parent.example/",
    )));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "var ok = false;\
         try { history.pushState(null, '', 'https://parent.example/x'); }\
         catch (e) { ok = e instanceof DOMException && e.name === 'SecurityError'; }\
         ok;",
        &mut ctx,
    );
    assert!(r.outcome.is_ok()); // the script runs; the SecurityError is caught inside it
    engine.unbind();
    // The rejected pushState neither rewrote the URL nor enqueued an action.
    assert_eq!(engine.current_url(), Some(url("about:blank")));
    assert!(engine.take_pending_history().is_empty());
}

// ---------------------------------------------------------------------------
// has_pending_session_history_work — the non-consuming quiescence peek
// ---------------------------------------------------------------------------
//
// The predicate invariant on the trait contract is *predicate set ≡ the channel
// set the drain loop's Phase 1 consumes*, and its consumer (the app-mode
// turn-completion loop, `elidex-shell` `app/drain_host/mod.rs`) cannot pin either
// direction from the shell: the peek is also how a shell test would ASK whether
// work is staged, so a predicate that wrongly omits a channel reads "quiescent"
// to the assertion as well as to the loop. These tests pin the membership
// directly, per channel, where the answer is not circular.

#[test]
fn peek_reports_and_does_not_consume_the_history_fifo() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    // A tuple base URL — a `pushState` to a relative URL from `about:blank` is a
    // SecurityError (the scheme cannot be rewritten) and would stage nothing.
    engine.set_current_url(Some(url("https://example.com/")));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    assert!(
        !engine.has_pending_session_history_work(),
        "nothing staged yet"
    );
    let r = ScriptEngine::eval(&mut engine, "history.pushState(null, '', '/a');", &mut ctx);
    assert!(r.outcome.is_ok());
    engine.unbind();

    assert!(
        engine.has_pending_session_history_work(),
        "a staged pushState is session-history work"
    );
    assert!(
        engine.has_pending_session_history_work(),
        "PEEK, DON'T CONSUME — the drain remains the single drain point, so asking \
         never answers destructively: two reads in a row agree, and the staged work \
         survives both"
    );
    assert_eq!(engine.take_pending_history().len(), 1);
    assert!(
        !engine.has_pending_session_history_work(),
        "and the real drain clears it"
    );
}

#[test]
fn peek_reports_and_does_not_consume_the_navigation_slot() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "location.assign('https://a.example/b');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    assert!(engine.has_pending_session_history_work());
    assert!(engine.take_pending_navigation().is_some());
    assert!(!engine.has_pending_session_history_work());
}

#[test]
fn peek_includes_window_opens() {
    // The membership a shell test CANNOT pin: `window.open` intents are
    // drained-and-DROPPED in app-mode (Phase 1a), so their consumption has no
    // observable except this peek. Excluding them would make the loop exit
    // "quiescent" with opens still staged on a runtime the next navigation
    // replaces — and `own_context_action` cannot stand in, because the
    // coordinator deliberately excludes window-opens from it (they act on OTHER
    // browsing contexts).
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    engine.set_current_url(Some(url("https://example.com/")));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(
        &mut engine,
        "window.open('https://example.com/opened', '_blank');",
        &mut ctx,
    );
    assert!(r.outcome.is_ok());
    engine.unbind();

    assert!(
        engine.has_pending_session_history_work(),
        "a staged window.open counts — Phase 1a consumes it, so the predicate must \
         see it (predicate set ≡ Phase-1 consumed set)"
    );
    assert!(!engine.take_pending_window_opens().is_empty());
    assert!(!engine.has_pending_session_history_work());
}

#[test]
fn peek_excludes_channels_phase_one_does_not_consume() {
    // The other direction of the invariant: a channel with its own drain point
    // elsewhere must NOT widen the predicate, or the app-mode turn-completion loop
    // spins to its round cap on work no iteration can drain — every click and
    // keypress paying eight Phase-1/Phase-2 passes and printing the cap warning,
    // for work that was never session-history work.
    //
    // `window.scrollTo` (CSSOM View §4, drained by the render pass via
    // `take_pending_scroll`) is one representative; `localStorage.setItem`
    // (drained by the shell's storage broker via `take_pending_storage_changes`)
    // is the second, and the more valuable of the two — a page that writes
    // `localStorage` on input is ordinary, so widening the predicate to that
    // channel would degrade every such page rather than an exotic one.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    engine.set_current_url(Some(url("https://example.com/")));
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    bind_engine(&mut engine, &mut ctx);
    let r = ScriptEngine::eval(&mut engine, "window.scrollTo(0, 100);", &mut ctx);
    assert!(r.outcome.is_ok());
    #[cfg(feature = "compat-webapi")]
    {
        let r = ScriptEngine::eval(&mut engine, "localStorage.setItem('k', 'v');", &mut ctx);
        assert!(r.outcome.is_ok());
    }
    engine.unbind();

    assert!(
        engine.has_pending_scroll(),
        "precondition: the scroll really is staged"
    );
    assert!(
        !engine.has_pending_session_history_work(),
        "a staged scroll is NOT session-history work — no Phase 1 of the drain loop \
         consumes it, so counting it would be an un-drainable cap-loop"
    );

    // Coverage statement, so the 2-of-5 is not read as a 3-channel gap.
    //
    // The forbidden five split on WHERE they live, and that split is what actually
    // bounds the risk. `pending_scroll` lives on `vm.inner` (`vm_api_viewport.rs`),
    // which `has_pending_session_history_work(&self)` can reach — so it is the one
    // channel a careless `||` really could add, and it is pinned above. The other
    // four (`take_pending_storage_changes`, `take_pending_focus`,
    // `take_pending_idb_versionchange_requests`)
    // all live on the per-VM `HostData`, whose ONLY accessor is
    // `Vm::host_data(&mut self)` — so widening the peek to any of them does not
    // compile without also changing the trait method's `&self`, which is a visible
    // signature change rather than a quiet `||`. That is a structural exclusion,
    // stronger than any assertion here.
    //
    // The storage leg below is kept anyway because it is the one of the four with a
    // script trigger this harness can reach, and it exercises the composed predicate
    // end-to-end against a channel that a real page fills on ordinary input. It also
    // guards the `&self`/`HostData` argument itself: that argument holds only while
    // those four channels stay `HostData`-homed, so if a future consolidation moves
    // one onto `vm.inner` the structural exclusion silently becomes prose — this leg
    // is what would still fail.
    // `focus` / `parent.postMessage` / IDB-versionchange have no such trigger here
    // (`element.focus()` fails without an installed host context, `parent` needs a
    // parent navigable, a versionchange needs a real upgrade transaction).
    #[cfg(feature = "compat-webapi")]
    {
        // Order matters and is the whole test: peek FIRST, drain second. The drain
        // is consuming, so asserting the peek after it would pass whether or not the
        // predicate wrongly ORs the storage channel in — vacuous.
        assert!(
            !engine.has_pending_session_history_work(),
            "a staged storage change is NOT session-history work — this is the \
             channel whose accidental inclusion would cap-loop every input on any \
             page that writes localStorage"
        );
        assert_eq!(
            engine.take_pending_storage_changes().len(),
            1,
            "postcondition: the localStorage write really WAS staged for that peek \
             to have been a meaningful negative"
        );
    }
}
