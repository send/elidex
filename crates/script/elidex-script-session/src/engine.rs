//! Engine-agnostic script execution interface.
//!
//! Enables the shell and navigation layers to work with any script engine
//! (boa, future elidex-js) without depending on engine-specific types.

use std::time::Instant;

use elidex_css::media::{ColorScheme, ReducedMotion};
use elidex_ecs::{EcsDom, Entity};

use crate::event_dispatch::DispatchEvent;
use crate::event_listener::ListenerId;
use crate::host_effects::{IdbVersionChangeRequest, StorageChange};
use crate::mutation::MutationRecord;
use crate::navigation::{HistoryAction, HistoryStepEvents, NavigationRequest, WindowOpenIntent};
use crate::outcome::ScriptFailure;
use crate::session::SessionCore;

/// Result of evaluating a script.
#[derive(Clone, Debug)]
pub struct EvalResult {
    /// `Ok` if the script completed, `Err` if it failed (its message is in
    /// `error`).
    pub outcome: Result<(), ScriptFailure>,
    /// Error message if the script failed, `None` if it completed.
    pub error: Option<String>,
}

/// Grouped context for script engine calls.
///
/// Bundles the session state, ECS DOM, and document entity that every
/// `ScriptEngine` method needs. Constructed at call sites to avoid
/// repeating the same three arguments everywhere.
pub struct ScriptContext<'a> {
    pub session: &'a mut SessionCore,
    pub dom: &'a mut EcsDom,
    pub document: Entity,
}

impl<'a> ScriptContext<'a> {
    /// Create a new script context.
    pub fn new(session: &'a mut SessionCore, dom: &'a mut EcsDom, document: Entity) -> Self {
        Self {
            session,
            dom,
            document,
        }
    }
}

/// Engine-agnostic script execution interface — the reusable JS-execution
/// primitive (also the model workers / service workers run on directly).
///
/// The shell's per-turn *host-drive* surface — pumping the event loop,
/// exchanging host effects (mutation records, network ticks, navigation
/// intents), and the security/navigation context — lives in the sibling
/// [`HostDriver`] trait, not here: executing a script and driving the shell
/// pipeline are two different kinds of processing with two cohesive homes.
pub trait ScriptEngine {
    /// Evaluate a JavaScript source string as a classic script.
    ///
    /// The engine reports a failure itself (HTML §8.1.4.4 *run a classic
    /// script* step 8.3.1), so the caller must not report it again;
    /// `EvalResult::error` is for a caller that needs the outcome.
    fn eval(&mut self, source: &str, ctx: &mut ScriptContext<'_>) -> EvalResult;

    /// Scope a single, lazily materialized Event across all listeners.
    fn with_event_dispatch(
        &mut self,
        _targets: crate::event_dispatch::FinalTargets,
        invoke: impl FnOnce(&mut Self),
    ) where
        Self: Sized,
    {
        invoke(self);
    }

    /// DOM §2.9 inner invoke 2.14. Clear the passive flag of the engine's event
    /// and copy its flags to `event`. The dispatch loop calls this after each
    /// [`Self::call_listener`], which has run the listener's microtasks, so what
    /// they did to the event is included. Runs no script. An engine that keeps
    /// no event of its own between listeners has nothing to do.
    fn finish_event_listener(&mut self, _event: &mut DispatchEvent) {}

    /// Invoke a single event listener by ID.
    ///
    /// Called by the shared `script_dispatch_event` function for each
    /// matching listener during the 3-phase dispatch loop. The engine
    /// creates the JS event object and invokes the JS function (Web IDL §3.12):
    /// it calls it, cleans up after running script (HTML §8.1.4.4: a microtask
    /// checkpoint if the JavaScript execution context stack is empty), and
    /// only then reports an exception. `event.flags` is synced by
    /// [`Self::finish_event_listener`], or here when the call is not inside
    /// [`Self::with_event_dispatch`].
    ///
    /// `passive` indicates whether the listener was registered with
    /// `{ passive: true }` — if so, `preventDefault()` must be a no-op.
    ///
    /// `is_handler` is the dispatch plan's
    /// [`ListenerPlanEntry::is_handler`](crate::event_dispatch::ListenerPlanEntry::is_handler)
    /// snapshot — `true` for event-handler-derived listeners, whose value the
    /// engine reconciles (HTML §8.1.8.1 *get the current value of the event
    /// handler*) before resolving the callable; plain `addEventListener`
    /// listeners are not reconciled. There is no §8.1.3.4 check at invocation
    /// (step 1 of the processing algorithm is WebDriver BiDi, vacuous here).
    ///
    /// Returns `Err(ScriptFailure)` when the listener's call failed; the
    /// engine has reported the error (WHATWG DOM §2.9 *inner invoke* step
    /// 2.13.1: *report an exception*; the engine's reporting is scoped in
    /// `VmInner::report_exception` of `elidex-js`) before returning. A listener that no longer resolves is not
    /// called and returns `Ok(())` (step 2: only listeners whose removed is
    /// false).
    #[must_use = "the dispatch loop consumes the listener's outcome (DOM §2.9 inner invoke step 2.13)"]
    fn call_listener(
        &mut self,
        listener_id: ListenerId,
        event: &mut DispatchEvent,
        current_target: Entity,
        passive: bool,
        is_handler: bool,
        ctx: &mut ScriptContext<'_>,
    ) -> Result<(), ScriptFailure>;

    /// Remove the engine-side callback for a listener (e.g. from `HostBridge`).
    ///
    /// Called by the shared dispatch function after removing a `{ once: true }`
    /// listener from `EventListeners` to prevent leaking the JS function object.
    fn remove_listener(&mut self, listener_id: ListenerId);

    /// Drain the microtask queue (Promise .then(), queueMicrotask, etc.).
    fn run_microtasks(&mut self, ctx: &mut ScriptContext<'_>);

    /// Drain queued events and custom element lifecycle reactions.
    fn drain_reactions(&mut self, ctx: &mut ScriptContext<'_>);

    /// Drain and execute all ready timers.
    fn drain_timers(&mut self, ctx: &mut ScriptContext<'_>) -> Vec<EvalResult>;

    /// `Some(&mut EcsDom)` when a batch-bind bracket is active — dispatch and
    /// other bound-path code MUST route dom access through this (the single
    /// derivation chain), never a fresh `ctx.dom` reborrow, to avoid aliasing
    /// the engine's bound `*mut dom` (Stacked-Borrows). `None` = unbound
    /// (self-binding engines / no bracket) → callers use `ctx.dom`.
    ///
    /// The default returns `None`, so an engine that never holds a raw
    /// pointer to the DOM (boa, whose shell path passes `ctx.dom` through) gets
    /// the correct behavior with zero code — dispatch falls back to `ctx.dom`.
    /// A bound engine (elidex-js under a `HostDriver` bracket) overrides this
    /// to hand out its bound dom so dispatch does not reborrow `ctx.dom`.
    ///
    /// Interim during the S5-6 flip: the `None` branch keeps boa's unbound
    /// dispatch path compiling and correct; it dies when boa is deleted.
    fn bound_dom_mut(&mut self) -> Option<&mut EcsDom> {
        None
    }
}

/// The shell↔engine host-drive contract — how the main-thread shell pipeline
/// pumps the event loop and exchanges host effects with the script engine.
///
/// Sibling to [`ScriptEngine`] (which is "execute JS / dispatch an event").
/// `HostDriver` is "the shell drives the loop + configures the browsing
/// context across the host boundary": batch lifecycle (binding the engine to a
/// run of calls), per-turn host→engine deliveries (mutation records, network
/// ticks, observer firings), engine→host drains (worker / service-worker
/// requests, the next timer deadline), the navigation/history back-channel, the
/// per-browsing-context security context, and one-time host-resource install.
///
/// Each method is a distinct host-boundary exchange the engine genuinely
/// performs — the size is intrinsic to the contract, not a God-object grab-bag.
/// The trait reflects the **engine-native** event-loop model, not any single
/// engine's internal shape: `deliver_arrivals` is one fused step (fetch settlement,
/// WebSocket/`EventSource` dispatch, workers' messages, and what they queue), realtime/worker
/// shutdown is folded into [`teardown_document`](Self::teardown_document) rather
/// than exposed as separate methods, and same-window `postMessage` is
/// internalized — so this surface is *smaller* than a per-effect-drain contract in those places.
///
/// **Object-safety**: [`with_bound`](Self::with_bound) is generic, so the trait
/// is intentionally not object-safe. There is exactly one engine type, so the
/// shell pipeline is generic `E: ScriptEngine + HostDriver` (monomorphised),
/// never `dyn HostDriver`.
///
/// **Accretion**: the contract grows one cohesive method-group per capability
/// as the engine gains features (media queries, visibility/scroll/focus,
/// `window.open` + cross-context `postMessage`, Web Animations) — one home,
/// incremental membership, never two ways.
pub trait HostDriver {
    // ── batch lifecycle (BATCH-BIND model) ────────────────────────────────
    //
    // The engine's bind/unbind are heavy browsing-context-cycle operations, so
    // the shell brackets each engine-driving *batch* (a script-exec loop, a UA
    // event dispatch, a frame drain) with one bind/unbind; the per-turn methods
    // (`ScriptEngine::eval` / `drain_*`, and the deliver/drain methods below)
    // run **assuming bound**. Binding is per-batch, never per-call — a per-call
    // unbind would tear down cross-script wrapper / open-IDB state mid-batch.

    /// Open a batch bracket: bind the engine to `ctx` for a run of calls.
    ///
    /// Call **once** at the start of a batch, paired with [`unbind`](Self::unbind)
    /// at the end. Non-re-entrant — batch brackets must not nest.
    ///
    /// # Panics
    ///
    /// Panics, in release builds too, if this engine was bound before to a
    /// different `EcsDom` World. An engine belongs to the first World it is
    /// bound to, for its whole life; `teardown_document` does not change that.
    /// A new document in another World needs a new engine. Moving the `EcsDom`
    /// in memory between batches is fine.
    ///
    /// # Safety
    ///
    /// `ctx.session` / `ctx.dom` must stay valid and **unaliased** until the
    /// paired [`unbind`](Self::unbind): while bound, the engine may hold raw
    /// pointers to them, so neither the caller nor any trait method may access
    /// `ctx.session` / `ctx.dom` through a `&mut` (the per-turn methods do not
    /// touch `ctx` — they use the bound pointers). The type system cannot
    /// enforce this, hence `unsafe`.
    #[allow(unsafe_code)]
    unsafe fn bind(&mut self, ctx: &mut ScriptContext<'_>);

    /// Close the batch bracket opened by [`bind`](Self::bind), running the
    /// engine's browsing-context-cycle teardown. Safe (and a no-op) when not
    /// bound, so it doubles as the panic-safe `Drop` hook in
    /// [`with_bound`](Self::with_bound).
    fn unbind(&mut self);

    /// Release the document-scoped resources this engine holds — force-close
    /// every live `WebSocket` / `EventSource` connection and terminate every
    /// dedicated worker — at a **document-destruction boundary** (shutdown /
    /// cross-document navigation / pipeline replacement), NOT a per-turn
    /// [`unbind`](Self::unbind). Runs the teardown in a bracket of its own (it
    /// needs the live network handle + worker registry + wrappers), which closes
    /// **even if the teardown panics**, as in [`with_bound`](Self::with_bound).
    /// Call it outside any bracket. Idempotent: a second call after the tables
    /// are drained is a no-op, so an explicit call followed by the engine-`Drop`
    /// backstop is safe.
    ///
    /// # Panics
    ///
    /// As [`bind`](Self::bind).
    ///
    /// # Safety
    ///
    /// Same contract as [`bind`](Self::bind): `ctx.session` / `ctx.dom` must stay
    /// valid + **unaliased** for the call (the engine binds raw pointers to them).
    #[allow(unsafe_code)]
    unsafe fn teardown_document(&mut self, ctx: &mut ScriptContext<'_>);

    /// RAII sugar over [`bind`](Self::bind)/[`unbind`](Self::unbind): binds, runs
    /// `f`, then unbinds **even if `f` panics**. `f` receives the bound engine
    /// plus `ctx` (the per-turn methods ignore `ctx` under the assume-bound
    /// model). The interleaved shell batch (eval + dispatch + drain, where
    /// dispatch takes the engine and `ctx` separately) uses the explicit
    /// `bind`/`unbind` pair instead; `with_bound` serves tests and single-closure
    /// batches.
    ///
    /// # Panics
    ///
    /// As [`bind`](Self::bind).
    ///
    /// # Safety
    ///
    /// Same contract as [`bind`](Self::bind): `ctx` stays valid + unaliased for
    /// the bracket and **`f` must not access `ctx.session` / `ctx.dom` directly**
    /// (only via the bound engine). The method hands the same `ctx` back to
    /// arbitrary closure code, so the caller must uphold this for `f`.
    #[allow(unsafe_code)]
    unsafe fn with_bound<R>(
        &mut self,
        ctx: &mut ScriptContext<'_>,
        f: impl FnOnce(&mut Self, &mut ScriptContext<'_>) -> R,
    ) -> R;

    // ── host → engine deliver (per-turn; WHATWG HTML §8.1.7.3) ─────────────

    /// Deliver the layout-derived mutation records the shell collected this turn
    /// to any registered `MutationObserver`, and run the custom element
    /// reactions that they give, in one microtask checkpoint.
    fn deliver_mutation_records(&mut self, records: &[MutationRecord]);

    /// Fire queued `ResizeObserver` callbacks for boxes whose size changed.
    fn deliver_resize_observations(&mut self);

    /// Fire queued `IntersectionObserver` callbacks for targets whose
    /// intersection changed.
    fn deliver_intersection_observations(&mut self);

    /// Deliver what has arrived: settle resolved `fetch()` promises, dispatch
    /// `WebSocket` / `EventSource` messages, and then dispatch the messages of
    /// workers. A microtask checkpoint runs after each of these tasks. The tasks
    /// and custom element reactions that they queue run before this returns,
    /// except posted window messages, which wait for the next turn.
    fn deliver_arrivals(&mut self);

    /// Flush every dirty `<canvas>` into its display-list source (HTML §4.12.5),
    /// called before each paint.
    fn sync_dirty_canvases(&mut self);

    /// Deliver an inbound `navigator.serviceWorker` client update (controller
    /// change / message) staged by the service-worker coordinator.
    fn deliver_sw_client_update(&mut self, update: elidex_api_sw::SwClientUpdate);

    /// Seed the initial `navigator.serviceWorker` controller + registrations the
    /// page is controlled by AT navigation (WHATWG SW §3.4.1), before any runtime
    /// [`deliver_sw_client_update`](Self::deliver_sw_client_update). An
    /// uncontrolled page passes `None` + an empty slice.
    fn seed_sw_client(
        &mut self,
        controller: Option<url::Url>,
        registrations: &[(url::Url, elidex_api_sw::SwWorkerSnapshot)],
    );

    /// Fire `versionchange` at this engine's open IndexedDB connections to
    /// `db_name` (IndexedDB-3 §4.2 Event interfaces, dfn *fire a version
    /// change event*) — the receive half of the cross-context version-change
    /// wire whose emit half is
    /// [`take_pending_idb_versionchange_requests`](Self::take_pending_idb_versionchange_requests):
    /// another context's upgrade-opening engine enqueued the request, the
    /// shell broadcast it, and this call delivers it.  `new_version` is
    /// `None` for a database-deletion version change (the event's
    /// `newVersion` member is null).  A no-op when this engine holds no open
    /// connection to `db_name`.  Runs assuming bound, like the other
    /// `deliver_*` methods.
    fn deliver_idb_versionchange(
        &mut self,
        db_name: &str,
        old_version: u64,
        new_version: Option<u64>,
    );

    // ── engine → host drain / read (per-turn) ──────────────────────────────

    /// Whether a network event or a worker's message or end has arrived, which
    /// [`deliver_arrivals`](Self::deliver_arrivals) delivers. A peek: it takes
    /// nothing and needs no bracket.
    #[must_use]
    fn has_deliveries(&self) -> bool;

    /// Take the outbound `navigator.serviceWorker` client requests
    /// (register / update / unregister / postMessage) the page staged this turn,
    /// for the shell to forward to the service-worker coordinator.
    fn drain_sw_client_requests(&mut self) -> Vec<elidex_api_sw::SwClientRequest>;

    // ── cross-context effect drains (per-turn) ─────────────────────────────
    //
    // Effects a bound engine cannot deliver itself because the receiver is
    // another browsing context or the OS window: localStorage `storage`
    // broadcasts, cross-tab IndexedDB `versionchange` requests, `window.focus()`
    // requests, and iframe→parent `postMessage`.  Each is enqueued as an
    // intent (the navigation back-channel model) and drained here in FIFO
    // order; the shell routes them through its own IPC / window machinery.

    /// Take the `localStorage` mutation broadcasts staged this turn (WHATWG
    /// HTML §12.2.1 — `setItem` step 7 / `removeItem` step 5 / `clear` step 3
    /// "Broadcast this…"), in mutation order, for the shell to fan out to the
    /// OTHER same-origin contexts (§12.2.1 *broadcast a Storage object* step 3
    /// excludes the originating storage, so the shell never routes one back to
    /// this engine).  The engine enqueues only actual changes — a same-value
    /// `setItem` (step 3.2 "If oldValue is value, then return"), a
    /// `removeItem` of an absent key (step 1), and a `clear` of an empty map
    /// (step 1) all broadcast nothing.
    fn take_pending_storage_changes(&mut self) -> Vec<StorageChange>;

    /// Take the cross-context IndexedDB version-change requests staged this
    /// turn (IndexedDB-3 §4.2, dfn *fire a version change event*) — one per
    /// `indexedDB.open()` that needed an upgrade — for the shell to broadcast
    /// to the other same-origin contexts, whose engines deliver via
    /// [`deliver_idb_versionchange`](Self::deliver_idb_versionchange) (the
    /// receive half of the same wire).
    fn take_pending_idb_versionchange_requests(&mut self) -> Vec<IdbVersionChangeRequest>;

    /// Take the pending `window.focus()` request (WHATWG HTML §6.6.6 Focus
    /// management APIs, the `Window` `focus()` method — `#dom-window-focus`),
    /// draining it: `true` at most once per staged request, then `false`
    /// until a script calls `window.focus()` again.  The engine only relays
    /// the flag — the shell owns focusing the OS window; the §6.6.6 *window
    /// focusing steps*' fidelity (focus stealing gates etc.) is the focus
    /// program's scope, not this transport's.
    fn take_pending_focus(&mut self) -> bool;

    /// Install the shell endpoints before running a child document's scripts.
    fn install_window_routes(&mut self, routes: crate::WindowRoutes);

    /// The earliest pending timer deadline (WHATWG HTML §8.7) — the shell
    /// event-loop scheduler's next-wake hint, or `None` when no timer is
    /// scheduled. The next timer that will *actually* fire (lazily-cancelled
    /// timers are skipped), not merely the heap head.
    #[must_use]
    fn next_timer_deadline(&self) -> Option<Instant>;

    /// Whether a task, or a rejected promise that the next checkpoint turns
    /// into one, waits for a turn of the event loop (WHATWG HTML §8.1.7).
    /// Peek, don't consume: [`drain_reactions`](ScriptEngine::drain_reactions)
    /// runs them.
    #[must_use]
    fn has_queued_tasks(&self) -> bool;

    /// The `navigator.serviceWorker.controller`'s registration scope
    /// (WHATWG SW §3.4.1), or `None` when the page is uncontrolled.
    #[must_use]
    fn sw_controller_scope(&self) -> Option<url::Url>;

    // ── navigation / history back-channel ──────────────────────────────────
    //
    // The engine's `location` / `history` globals only *enqueue* intents; the
    // shell drains them after each turn, runs the navigate algorithm against its
    // `NavigationController` (the session-history SoT), and pushes the committed
    // URL + history position back. The engine holds only a current-document view.

    /// Commit the current document URL after a navigation load (WHATWG HTML
    /// §7.4.2.2). `None` resets to `about:blank` (the "no active document"
    /// state). Commits **only** the URL — an integrator must call
    /// [`set_origin`](Self::set_origin) alongside it after a cross-origin
    /// navigation so the document origin does not go stale.
    fn set_current_url(&mut self, url: Option<url::Url>);

    /// The current document URL (always `Some` — the engine's browsing context
    /// always has an active document, `about:blank` by default).
    #[must_use]
    fn current_url(&self) -> Option<url::Url>;

    /// Drain the pending navigation request enqueued by `location.assign` / `href=`
    /// / `replace` / `reload` (WHATWG HTML §7.4.2.2). The shell runs the navigate
    /// algorithm with it, then commits via [`set_current_url`](Self::set_current_url).
    fn take_pending_navigation(&mut self) -> Option<NavigationRequest>;

    /// Drain the pending history actions enqueued by `history.back` / `forward` /
    /// `go` / `pushState` / `replaceState` (WHATWG HTML §7.2.5), in FIFO order —
    /// a `Vec` because several synchronous `pushState`/`replaceState` calls in one
    /// turn each commit an independent session-history mutation.
    fn take_pending_history(&mut self) -> Vec<HistoryAction>;

    /// Drain the `window.open` tab-creation / named-navigation intents
    /// (WHATWG HTML §7.2.2.1) as ONE ordered [`Vec`] in **call order** —
    /// popup (`_blank`) and named opens interleaved on a single FIFO, because
    /// both become user-visible browser actions and the page's issue order
    /// must be preserved (two separate queues would let a later `_blank`
    /// surface before an earlier named MISS). The shell drains this each pump
    /// (see [`WindowOpenIntent`] for how each variant
    /// routes); the enqueue is popup-gated (a sandbox-blocked popup never
    /// enters the queue). boa's private bridge channels coexist with this
    /// drain only until the S5-6 flip deletes the crate.
    fn take_pending_window_opens(&mut self) -> Vec<WindowOpenIntent>;

    /// Non-consuming peek at whether **session-history work is staged** on this
    /// engine's channels — the history FIFO
    /// ([`take_pending_history`](Self::take_pending_history)) is non-empty (WHATWG
    /// HTML §7.4.4 *Non-fragment synchronous "navigations"* — the *URL and history
    /// update steps*, step 13; §7.4.3 *Reloading and traversing* for the traversal
    /// actions on the same FIFO), OR the own-context navigation slot
    /// ([`take_pending_navigation`](Self::take_pending_navigation)) is occupied
    /// (§7.4.2.2 *Beginning navigation*), OR the `window.open` queue
    /// ([`take_pending_window_opens`](Self::take_pending_window_opens)) is
    /// non-empty (§7.2.2.1 *Opening and closing windows*). The predicate itself has
    /// no spec algorithm — it is a drain-schedule question about those three
    /// staging channels. The [`has_pending_scroll`](Self::has_pending_scroll) shape:
    /// **peek, don't consume** — the shell's drain remains the single drain point.
    ///
    /// A shell that drains in a *loop* needs "is anything still staged?" as a
    /// question, and all three drains above answer it only by destroying it — such a
    /// loop's quiescence predicate is the reader.
    ///
    /// **Membership, stated intrinsically**: exactly the three channels above — the
    /// ones this engine stages session-history and navigation intent onto. That is
    /// the whole rule at this layer. The three channels a caller might reach for and
    /// must not — [`take_pending_storage_changes`](Self::take_pending_storage_changes),
    /// [`take_pending_idb_versionchange_requests`](Self::take_pending_idb_versionchange_requests),
    /// [`take_pending_focus`](Self::take_pending_focus) — plus
    /// [`take_pending_scroll`](Self::take_pending_scroll), are not session-history
    /// staging at all; each has its own drain point. `window.open` IS included
    /// despite being §7.2.2.1 rather than session history, because it is staged and
    /// drained on the same schedule as the other two and stranding it would leak an
    /// intent onto a runtime the next navigation replaces.
    ///
    /// **⚠ The consumer-side rule, and why it is NOT stated as an invariant here.**
    /// A drain loop is correct only while *predicate set ≡ the set its own Phase 1
    /// consumes*: predicate ⊃ consumed spins to the loop's round cap on work no
    /// iteration can drain; predicate ⊂ consumed exits "quiescent" with residue
    /// staged. That equivalence is **per consumer**, not a property this trait can
    /// assert — and it already fails for one shape in tree:
    /// `DrainCoordinator::drain_same_turn`'s Phase 1 consumes all three, but
    /// `drain_synchronous_updates`' Phase 1 is Phase 1a+1b only and does **not**
    /// consume [`take_pending_navigation`](Self::take_pending_navigation), so a loop
    /// built on that shape would read this predicate as ⊃ its consumed set and
    /// cap-loop on a held navigation. (That shape is exactly what the fenced
    /// residue-bounding slice is designed around — see `elidex-shell`
    /// `app/drain_host/mod.rs`.) So: adding a channel here is governed by the
    /// intrinsic rule above; whether *this* predicate is the right question for a
    /// given drain loop is that loop's own obligation to check.
    #[must_use]
    fn has_pending_session_history_work(&self) -> bool;

    /// Push the authoritative session-history position — the current entry's
    /// 0-based `index` and total `length` — together (so they never desync) after
    /// a navigation/traversal commit, so `history.length` reads correctly and the
    /// synchronous `pushState` length update (`index + 1`) starts from the right
    /// index.
    fn set_session_history(&mut self, index: usize, length: usize);

    /// `history.length` — the session-history entry count.
    #[must_use]
    fn history_length(&self) -> usize;

    /// Install the navigation referrer exposed as `document.referrer` / the
    /// `Referer` header (already stripped of fragment + credentials per the
    /// referrer-serialisation rules).
    fn set_navigation_referrer(&mut self, referrer: Option<url::Url>);

    /// Seed `history.state` on document construction from the current
    /// session-history entry's serialized state (WHATWG HTML §7.4.6.2 step 7.3
    /// "restore the history object state" — via `StructuredDeserialize`). This is
    /// **restore-WITHOUT-fire**: step 7.3 runs regardless of `documentIsNew`, and
    /// precedes step 9.4 "scripts may run", so a **cross-document traversal** to a
    /// pushState'd entry rebuilds the pipeline (a fresh engine) whose *initial*
    /// scripts must read the restored `history.state` — but fires **no** popstate
    /// (step 7.4 is gated on `documentIsNew=false`; a fresh document is
    /// `documentIsNew=true`). Distinct from [`deliver_history_step_events`], which
    /// FIRES popstate. Installed at the pre-eval chokepoint (alongside the origin /
    /// referrer / viewport seeds). `None` = null state (the common case, and the
    /// **boa** engine, which passes `None` — light-touch).
    ///
    /// [`deliver_history_step_events`]: Self::deliver_history_step_events
    fn set_history_state(&mut self, serialized_state: Option<Vec<u8>>);

    // ── history-step event delivery (per-navigation; WHATWG HTML §7.4.6.2) ──
    //
    // A same-document history-step application (fragment nav — 5b; traversal —
    // 5c) fires popstate + hashchange at the Window. The shell decides WHICH
    // events fire (its session-history entry model, engine-independent) and
    // hands the decision here as a [`HistoryStepEvents`]; the engine
    // reconstructs `history.state` and fires. Mirrors the media group's
    // decision-then-deliver split, but the decision is a per-navigation value,
    // not a stored environment — so this is a single deliver method, not a
    // `set_*` + `deliver_*` pair.

    /// Deliver the popstate / hashchange of a same-document history-step
    /// application (WHATWG HTML §7.4.6.2 "update document for history step
    /// application"). popstate fires **synchronously** with the reconstructed
    /// `history.state` (step 7.4.3); hashchange is **enqueued** as a task
    /// (step 7.4.5), so popstate is observed strictly before hashchange. A
    /// no-op if `ev` fires neither.
    fn deliver_history_step_events(&mut self, ev: HistoryStepEvents);

    // ── security context (per-browsing-context) ────────────────────────────

    /// Install the document's security origin (WHATWG HTML §7.1.1) — the
    /// embedder's load path computes it (`SecurityOrigin::from_url`, or the opaque
    /// sandbox origin) and installs it before scripts run.
    fn set_origin(&mut self, origin: elidex_plugin::SecurityOrigin);

    /// The document's resolved security origin (the installed override, else
    /// derived from `current_url`).
    #[must_use]
    fn origin(&self) -> elidex_plugin::SecurityOrigin;

    /// The identity-preserving key used for origin-partitioned storage.
    #[must_use]
    fn storage_origin_key(&self) -> String;

    /// Install the sandboxing flag set for this document's browsing context
    /// (the embedder parses `sandbox=""` via
    /// `elidex_plugin::parse_sandboxing_directive`; a document that is not a
    /// sandboxed iframe holds `SandboxingFlagSet::unsandboxed()`).
    fn set_sandbox_flags(&mut self, flags: elidex_plugin::SandboxingFlagSet);

    /// The sandboxing flag set for this document's browsing context
    /// (`SandboxingFlagSet::unsandboxed()` when it is not sandboxed).
    #[must_use]
    fn sandbox_flags(&self) -> elidex_plugin::SandboxingFlagSet;

    /// Whether form submission is allowed (sandboxed forms flag unset; §7.1.5).
    /// `true` on an unsandboxed / un-configured engine. Implementations
    /// answer via the canonical predicate home `elidex_plugin::sandbox`
    /// over their stored flags.
    #[must_use]
    fn forms_allowed(&self) -> bool;

    /// Whether popups are allowed (sandbox `allow-popups` = the §7.1.5
    /// *sandboxed auxiliary navigation* flag). `true` on an unsandboxed /
    /// un-configured engine. Implementations answer via the canonical
    /// predicate home `elidex_plugin::sandbox` over their stored flags.
    #[must_use]
    fn popups_allowed(&self) -> bool;

    // `modals_allowed` is intentionally NOT on this trait. The *sandboxed
    // modals flag* (§7.1.5) has two gates: the engine's `alert`/`confirm`/
    // `prompt` natives (HTML §8.9.1 *cannot show simple dialogs* step 1) use
    // the engine-internal `HostData::modals_allowed`, and the shell's
    // `beforeunload` (HTML §7.4.2.4 *steps to fire beforeunload* step 6) asks
    // `elidex_plugin::sandbox::modals_allowed` over `sandbox_flags()`. Both
    // answer via the one predicate, so a method here would add nothing.

    /// The iframe nesting depth of this document (`0` = top-level).
    #[must_use]
    fn iframe_depth(&self) -> usize;

    /// Set the iframe nesting depth (the embedder's iframe load path drives it).
    fn set_iframe_depth(&mut self, depth: usize);

    /// The ECS entity backing `globalThis` / `window` (WHATWG HTML §7.2), or
    /// `None` before the engine has ever bound (the entity is created on first
    /// bind). Dispatch Window-targeted UA events such as resize (CSSOM View
    /// §13.1) directly at this entity. A dispatch at Document would give
    /// listeners a different target and phase (DOM §2.9).
    #[must_use]
    fn window_entity(&self) -> Option<Entity>;

    /// The bound document and its Window for DOM §4.5 get the parent.
    /// Read inside the binding bracket. Unbound engines return None.
    #[must_use]
    fn active_document(&self) -> Option<crate::ActiveDocument>;

    /// Drain the scroll offset a script requested via `window.scrollTo` /
    /// `scrollBy` (CSSOM View §4) since the last turn, for the shell to apply to
    /// the viewport and then echo back via [`set_scroll_offset`](Self::set_scroll_offset).
    /// `None` when no script scroll is pending.
    #[must_use]
    fn take_pending_scroll(&mut self) -> Option<(f64, f64)>;

    /// Non-consuming peek at whether a script requested a scroll via
    /// `window.scrollTo` / `scrollBy` (CSSOM View §4) this turn, WITHOUT draining
    /// it. The event loop uses this to schedule the render pass (whose drain is
    /// [`take_pending_scroll`](Self::take_pending_scroll)) on a turn whose only
    /// visible effect is a scroll: a `scrollTo` moves no DOM-tree version, so the
    /// tree-delta render-dirty signal would otherwise miss it and the scroll would
    /// stall until a later render. Peek, don't consume — the render pass remains
    /// the single drain point.
    #[must_use]
    fn has_pending_scroll(&self) -> bool;

    /// Push the viewport's current scroll offset into the engine (CSSOM View §4)
    /// so `window.scrollX` / `scrollY` read the live value after a user
    /// (wheel/keyboard) scroll the shell applied.
    fn set_scroll_offset(&mut self, x: f64, y: f64);

    // ── media-query environment transport (per-window; S2 Slice 2b) ────────
    //
    // The window's device facts the media-query evaluator reads (CSSOM-View
    // §4 / Media Queries L4): viewport geometry + resolution + the
    // `prefers-color-scheme` / `prefers-reduced-motion` user preferences.
    // Like visibility/scroll, these are shell-driven transport (not per-entity
    // DOM facts). Split into a state push + a delivery turn, mirroring
    // scroll's `set_scroll_offset` + the observer `deliver_*` pair: the shell
    // pushes facts whenever they change (winit `Resized` / `ScaleFactorChanged`
    // / `ThemeChanged`), then runs the report-changes pass once per
    // update-the-rendering step. (Producer wiring beyond viewport geometry is
    // carved to `#11-media-prefers-features`; the VM path is exercised by VM
    // tests and goes live with the boa→VM cutover, S5.)

    /// Push the window's media-query device facts (CSSOM-View §4.2). Updates
    /// the engine's environment so `window.innerWidth` / `innerHeight` /
    /// `devicePixelRatio` and every live `MediaQueryList.matches` read the new
    /// values. Does NOT fire `change` on its own — the shell calls
    /// [`deliver_media_query_changes`](Self::deliver_media_query_changes) at
    /// the update-the-rendering step to report flips (mirroring
    /// `set_scroll_offset` + the observer deliver split).
    fn set_media_environment(
        &mut self,
        viewport_width: f64,
        viewport_height: f64,
        device_pixel_ratio: f64,
        color_scheme: ColorScheme,
        reduced_motion: ReducedMotion,
    );

    /// Run the CSSOM-View §4.2 "evaluate media queries and report changes"
    /// pass: re-evaluate every live `MediaQueryList` against the current
    /// environment and fire `change` at each whose result flipped since the
    /// last delivery. Idempotent and cheap when nothing flips. The shell calls
    /// this once per update-the-rendering step (the media sibling of
    /// [`deliver_resize_observations`](Self::deliver_resize_observations)).
    fn deliver_media_query_changes(&mut self);

    // ── window-geometry transport (per-window) ──────────────────────────────
    //
    // The client window's place and size and the monitor's size are device
    // facts beside the viewport. Unlike those of `set_media_environment` they
    // are not a media-query input and have no `change` event, so this is a pure
    // state push with no paired delivery turn.

    /// Push where the client window is, how big it is and how big its monitor
    /// is, so that `screenX` / `screenLeft` / `screenY` / `screenTop` /
    /// `outerWidth` / `outerHeight` and `screen.width` / `.height` /
    /// `.availWidth` / `.availHeight` read the new values. The monitor's size is
    /// also the available size until a work-area source lands
    /// (`#11-screen-available-area-workarea-source`).
    fn set_window_geometry(&mut self, geometry: crate::WindowGeometry);

    /// Run the CSSOM-View §13.1 `VisualViewport` report-changes pass: diff the
    /// current viewport size against the producer's stored prior and fire
    /// `resize` (a `(width, height)` change) at the `visualViewport` singleton.
    /// It does NOT fire `scroll`/`scrollend`: per §13.2 those fire only on a
    /// visual-viewport *offset* change (pinch-zoom pan), which elidex does not
    /// model, so an ordinary layout-viewport scroll is a document scroll
    /// (delivered as `window`/document `scroll`), not a visual-viewport scroll.
    /// The first deliver after a bind fires nothing (the prior is seeded at
    /// `Vm::bind`, the load-time baseline). The shell calls this from its
    /// update-the-rendering step after a resize (the `VisualViewport` sibling of
    /// [`deliver_media_query_changes`](Self::deliver_media_query_changes)).
    fn deliver_visual_viewport_events(&mut self);

    // ── host-resource install (construction-adjacent) ──────────────────────

    /// Install the network handle before the first request. Without a handle,
    /// the next eligible tick delivers a network failure for pending fetches.
    /// Reinstalling the same handle is a no-op.
    ///
    /// # Panics
    ///
    /// Panics if a different handle is already installed or if this VM
    /// has already submitted a request without a handle.
    fn install_network_handle(&mut self, handle: std::rc::Rc<elidex_net::broker::NetworkHandle>);

    /// Install the per-origin IndexedDB backend. When none is installed, the
    /// `indexedDB` host code lazily creates an in-memory backend on first use.
    fn install_idb_backend(&mut self, backend: std::rc::Rc<elidex_indexeddb::IdbBackend>);

    /// Install the cookie jar backing `document.cookie`. Requires a host context
    /// to already be installed on the engine (a no-op otherwise).
    fn install_cookie_jar(&mut self, jar: std::sync::Arc<elidex_net::CookieJar>);

    /// Install the shared `WebStorageManager` backing `localStorage` (WHATWG
    /// HTML §12.2 — origin-keyed, persistent).  The shell owns ONE
    /// process-wide manager (a shared cross-cutting session resource, the
    /// cookie-jar precedent) and installs it at pipeline construction; an
    /// engine without one falls back to a per-engine in-memory store (the
    /// hermetic test / unconfigured path — data is lost with the engine).
    /// Requires a host context to already be installed (a no-op otherwise),
    /// like [`install_cookie_jar`](Self::install_cookie_jar).
    ///
    /// Feature-gated on `web-storage` (unlike its siblings) because the
    /// backend type carries the A2 absence guarantee — an app-profile build
    /// compiles the whole Web Storage family out; see this crate's
    /// `Cargo.toml` `[features]` note.
    ///
    /// **Gating contract — why this method (uniquely on this trait) has a
    /// default body**: the method's existence is gated on THIS crate's
    /// `web-storage` feature, while an implementor's override may be gated
    /// on the implementor's OWN feature (elidex-js: `compat-webapi`, which
    /// enables `web-storage` — but the implication is one-directional).
    /// Cargo feature unification can therefore compile the trait WITH the
    /// method while the implementor's override is compiled out; with a
    /// required method that combination is an E0046 no `--all-features`
    /// build ever exercises.  The default ignores the install — exactly the
    /// no-backend engine's semantics (it stays on its in-memory fallback).
    #[cfg(feature = "web-storage")]
    fn install_web_storage(
        &mut self,
        manager: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    ) {
        let _ = manager;
    }
}
