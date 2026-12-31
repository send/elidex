//! `ScriptEngine` + `HostDriver` trait implementations for the elidex-js VM.
//!
//! Enabled by the `engine` feature flag. Provides a thin delegation layer from
//! the engine-agnostic `elidex-script-session` contracts ([`ScriptEngine`] =
//! "execute JS / dispatch an event"; [`HostDriver`] = "the shell pumps the loop
//! and exchanges host effects across the host boundary") to the VM's native API.
//! The contract docs live on the trait declarations; the impls here are thin
//! forwarders to the verified `Vm` / `HostData` bodies.

use std::time::Instant;

use elidex_css::media::{ColorScheme, ReducedMotion};
use elidex_ecs::Entity;
use elidex_script_session::{
    DispatchEvent, EvalResult, HistoryAction, HistoryStepEvents, HostDriver,
    IdbVersionChangeRequest, ListenerId, MutationRecord, NavigationRequest, ScriptContext,
    ScriptEngine, ScriptFailure, StorageChange, WindowOpenIntent,
};

use crate::vm::host_data::HostData;
use crate::vm::value::{JsValue, ObjectId};
use crate::vm::Vm;
use elidex_script_session::event_dispatch::FinalTargets;

/// elidex-js VM backed [`ScriptEngine`] + [`HostDriver`] implementation.
///
/// BATCH-BIND model: `Vm::bind`/`unbind` are heavy browsing-context-cycle
/// operations, so the shell brackets each engine-driving *batch* with one
/// [`bind`](HostDriver::bind)/[`unbind`](HostDriver::unbind); the per-turn
/// methods (`eval` / `drain_*`) run **assuming bound**. The engine keeps no
/// bind flag of its own: its bind state is the VM's ([`Vm::is_bound`], i.e.
/// `HostData`'s `session_ptr`/`dom_ptr`), so a bind made directly through
/// [`vm`](Self::vm) is observed too.
pub struct ElidexJsEngine {
    vm: Vm,
    // One lazy slot per nested shell dispatch. The VM's dispatched_events
    // set roots the object and rejects recursive dispatch of that Event.
    dispatches: Vec<Option<ObjectId>>,
}

impl ElidexJsEngine {
    /// Consume this document's parser notifications in its existing binding.
    pub fn run_parser_scripts(
        &mut self,
        document: elidex_ecs::Entity,
        scripts: elidex_ecs::ParserScripts,
    ) {
        use elidex_script_element::ScriptHost;
        for (deferred, list) in [(false, scripts.ordinary), (true, scripts.deferred)] {
            if deferred {
                let vm = &mut self.vm.inner;
                if !vm
                    .dom()
                    .advance_document_loading(document, elidex_ecs::DocumentLoading::Deferred)
                {
                    return;
                }
                vm.fire(document, "readystatechange");
                vm.script_checkpoint();
            }
            for entity in list {
                let host = self.vm.inner.host_data.as_deref();
                if self.scripts_allowed()
                    && host.and_then(HostData::document_entity_opt) == Some(document)
                    && elidex_script_element::execute_ready(&mut self.vm.inner, document, entity)
                {
                    self.vm.inner.script_checkpoint();
                }
            }
        }
    }

    /// HTML §13.2.7 step 8, after the initial stylesheet notifications.
    pub fn finish_parsing(&mut self, document: elidex_ecs::Entity) {
        self.vm.inner.finish_parsing(document);
    }

    /// Run reactions without starting another task during parsing or unload.
    pub fn script_checkpoint(&mut self) {
        self.vm.inner.script_checkpoint();
    }

    /// Create a new engine with a fresh VM under [`EngineMode::BrowserCompat`]
    /// (the full compat surface — zero behavior change).
    ///
    /// [`EngineMode::BrowserCompat`]: elidex_plugin::EngineMode::BrowserCompat
    pub fn new() -> Self {
        let mut vm = Vm::new();
        vm.install_host_data(HostData::new());
        Self {
            vm,
            dispatches: Vec::new(),
        }
    }

    /// Exclude the synthetic wake used to resume deferred tasks.
    pub fn has_due_timer(&self, now: Instant) -> bool {
        self.vm
            .inner
            .next_timer_deadline()
            .is_some_and(|d| d <= now)
    }

    /// Whether a queued turn contains window messages alone.
    pub fn has_only_window_messages(&self) -> bool {
        self.has_queued_tasks() && self.vm.inner.only_window_messages()
    }

    /// Like ScriptEngine::drain_timers, inside the same bound bracket.
    /// Report real timers at the actual cutoff, including AbortSignal.timeout
    /// and timers scheduled by the preceding message handlers.
    pub fn drain_timers_with_activity(
        &mut self,
        _ctx: &mut ScriptContext<'_>,
    ) -> (bool, Vec<EvalResult>) {
        // WHATWG HTML §8.7 — fire every expired setTimeout/setInterval callback
        // through the bound VM, one `EvalResult` per callback. Assume-bound:
        // runs within the shell's batch bracket. `inner.drain_timers` runs the
        // full post-callback checkpoint (microtask + same-window task + CE
        // reaction drain) **per fired timer** — matching boa, which runs each
        // ready timer through `eval` — so a `postMessage` / `checkValidity` /
        // DOM mutation an earlier callback made is settled before a later
        // expired timer observes it. The `scripts_allowed` gate is transitive
        // (a script-disabled context never ran the `setTimeout`).
        if self.has_queued_tasks() {
            self.settle_tasks_and_reactions();
        }
        let now = Instant::now();
        let due = self.has_due_timer(now);
        let results = self
            .vm
            .inner
            .drain_timers(now)
            .into_iter()
            .map(eval_result)
            .collect();
        (due, results)
    }

    /// Order this document's self-posts against its children's accepted messages.
    pub fn install_window_inbox(
        &mut self,
        take: impl Fn(&elidex_plugin::SecurityOrigin) -> Vec<elidex_script_session::WindowMessage>
            + Send
            + Sync
            + 'static,
    ) {
        if let Some(host) = self.vm.host_data() {
            host.window_inbox = Some(Box::new(take));
        }
    }

    /// Enqueue a child message for the next bound turn (HTML §9.3.3).
    pub fn queue_window_message(
        &mut self,
        data: &str,
        origin: &str,
        target_origin: elidex_script_session::TargetOrigin,
    ) {
        self.vm
            .inner
            .queue_window_message(data, origin, target_origin);
    }

    /// Evaluate `src` in the VM's global scope and marshal the completion value
    /// to a Rust `String` — an **embedder-test read-back oracle** (marshal-scale
    /// surface: read by shell/embedder tests, never by page script), mirroring
    /// the [`Vm::console_messages`] precedent. It is the cross-crate value-return
    /// path over the `pub` [`Self::vm`] + [`Vm::eval`] the elidex-js-internal
    /// `eval_string` test helper uses in-crate. Panics if eval fails or the
    /// completion is not a string, so a mis-authored oracle expression fails
    /// loudly rather than silently asserting nothing.
    ///
    /// [`Vm::console_messages`]: crate::vm::Vm::console_messages
    /// [`Vm::eval`]: crate::vm::Vm::eval
    #[must_use]
    pub fn eval_string(&mut self, src: &str) -> String {
        match self
            .vm()
            .eval(src)
            .expect("embedder-test eval_string succeeds")
        {
            JsValue::String(sid) => self.vm().inner.strings.get_utf8(sid),
            other => panic!("eval_string expected a String completion, got {other:?}"),
        }
    }

    /// Evaluate `src` in the VM's global scope and marshal the completion value
    /// to `f64` — the numeric sibling of [`Self::eval_string`] (embedder-test
    /// oracle). Panics if eval fails or the completion is not a number.
    #[must_use]
    pub fn eval_f64(&mut self, src: &str) -> f64 {
        match self
            .vm()
            .eval(src)
            .expect("embedder-test eval_f64 succeeds")
        {
            JsValue::Number(n) => n,
            other => panic!("eval_f64 expected a Number completion, got {other:?}"),
        }
    }

    /// Create a new engine with a fresh VM under an explicit
    /// [`EngineMode`](elidex_plugin::EngineMode).
    ///
    /// **`#[cfg(test)]` — not a production surface (F10).** The engine-wide mode
    /// is fixed at VM construction and governs the Web-API core/compat install
    /// gate, but `BrowserCore` / `App` must not be selected for a real session
    /// until the async core storage (`#11-async-core-storage-cookiestore`) lands
    /// — see [`EngineMode`](elidex_plugin::EngineMode). Production embedders use
    /// [`ElidexJsEngine::new`] (BrowserCompat); the cfg gate enforces this by
    /// construction. The async-core PR removes the gate.
    #[cfg(test)]
    #[must_use]
    pub fn new_with_mode(engine_mode: elidex_plugin::EngineMode) -> Self {
        let mut vm = Vm::new_with_mode(engine_mode);
        vm.install_host_data(HostData::new());
        Self {
            vm,
            dispatches: Vec::new(),
        }
    }

    /// Monotonic origin shared by this global's performance clock and event timestamps.
    #[must_use]
    pub fn time_origin(&self) -> Instant {
        self.vm.inner.start_instant
    }

    /// Access the underlying VM (e.g., for setting globals from host).
    ///
    /// This is the one remaining concrete touchpoint into VM internals; the
    /// per-turn drive surface is on the [`HostDriver`] trait. The S5 flip audits
    /// the shell so no per-turn drive path reaches through here.
    pub fn vm(&mut self) -> &mut Vm {
        &mut self.vm
    }

    /// Whether a shared [`WebStorageManager`](elidex_storage_core::WebStorageManager)
    /// backend is installed on the host context (`HostData`), bound or not.
    ///
    /// `true` only after
    /// [`install_web_storage`](HostDriver::install_web_storage)
    /// landed on an installed `HostData` — so a construction seam can
    /// `debug_assert!` its production `localStorage` is manager-backed
    /// (disk-persisted + same-origin shared) rather than the per-VM in-memory
    /// `fallback_local_storage` (the F14 no-silent-regression invariant).
    #[cfg(feature = "compat-webapi")]
    #[must_use]
    pub fn web_storage_installed(&self) -> bool {
        self.vm
            .inner
            .host_data
            .as_deref()
            .is_some_and(|hd| hd.web_storage().is_some())
    }

    /// Whether scripting is enabled for the bound browsing context
    /// (WHATWG HTML §8.1.3.4 "scripting is disabled"; the gate consulted by
    /// [`run a classic script`](https://html.spec.whatwg.org/#run-a-classic-script)
    /// §8.1.4.4). `true` when no `HostData` is installed or the context is
    /// unsandboxed / grants `allow-scripts`. Reads `HostData::sandbox_flags`,
    /// which requires `HostData` installed but **not** bound — so the gate is
    /// valid before/outside a batch bracket.
    fn scripts_allowed(&self) -> bool {
        self.vm
            .inner
            .host_data
            .as_deref()
            .is_none_or(HostData::scripts_allowed)
    }

    /// Settle the same-window task queue, then custom-element reactions — the
    /// post-turn checkpoint that [`Vm::eval`] runs internally (`interpreter.rs`:
    /// `drain_tasks` → `flush_ce_reactions`) but that the **non-`eval` JS turns**
    /// reach only through the trait `drain_*` methods.
    ///
    /// The VM fires listeners / timers through `VmInner::invoke_callback`, not
    /// `eval`. That runs their microtasks, but without this the tasks an event
    /// handler or timer callback enqueues (`postMessage`, IndexedDB
    /// completions, coalesced `selectionchange`) and the custom-element
    /// reactions in the backup element queue would sit pending until some later
    /// `eval` instead of settling on this turn. Order mirrors `eval`:
    /// `drain_tasks` (which runs a microtask checkpoint between tasks) before
    /// the CE flush (a task body may enqueue reactions). Both are
    /// reentrancy-guarded, so re-running them after an `eval`-only batch (whose
    /// queues are already empty) is an idempotent no-op.
    fn settle_tasks_and_reactions(&mut self) {
        self.vm.inner.settle_tasks_and_reactions();
    }
}

/// The one place `EvalResult`'s `outcome.is_err() <=> error.is_some()`
/// pairing is built: a failure carries its message in `error`.  The message
/// is [`VmInner::exception_text`](crate::vm::VmInner::exception_text) of the failure (one formatter for one
/// `VmError`), produced by the caller while the thrown value is still live
/// (`drain_timers` does so at fire time).
fn eval_result(r: Result<(), String>) -> EvalResult {
    match r {
        Ok(()) => EvalResult {
            outcome: Ok(()),
            error: None,
        },
        Err(e) => EvalResult {
            outcome: Err(ScriptFailure),
            error: Some(e),
        },
    }
}

impl Default for ElidexJsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptEngine for ElidexJsEngine {
    fn eval(&mut self, source: &str, _ctx: &mut ScriptContext<'_>) -> EvalResult {
        // HTML §8.1.4.4 "run a classic script": if scripting is disabled for
        // this browsing context (a sandboxed iframe without `allow-scripts`,
        // §8.1.3.4), the script does not run — a silent success, not an error.
        if !self.scripts_allowed() {
            return eval_result(Ok(()));
        }
        // Assume-bound (BATCH-BIND model): the caller's batch bracket
        // (`bind`/`unbind` or `with_bound`) has bound the VM; `_ctx` is ignored
        // here so the bound raw pointers stay valid. `vm.eval` runs the full
        // post-script microtask + task + CE checkpoint internally (HTML §8.1.4.4
        // "clean up after running script").
        //
        // A failure is reported here, once, so a caller may ignore the result
        // (step 8.3.1 "Report an exception").  HTML reports before the
        // clean-up; `vm.eval` has run it already, so the drains' own reports
        // come first (`#11-html-report-an-exception`).
        let r = self.vm.eval(source).map(|_| ());
        eval_result(r.map_err(|e| {
            self.vm.inner.report_exception("JS Script Error", &e);
            self.vm.inner.exception_text(&e)
        }))
    }

    fn with_event_dispatch(&mut self, targets: FinalTargets, invoke: impl FnOnce(&mut Self)) {
        struct Frame<'a>(&'a mut ElidexJsEngine, FinalTargets);
        impl Drop for Frame<'_> {
            fn drop(&mut self) {
                if let Some(Some(id)) = self.0.dispatches.pop() {
                    let vm = &mut self.0.vm.inner;
                    vm.finish_node_dispatch(id, Some(self.1));
                    vm.dispatched_events.remove(&id);
                }
            }
        }
        self.dispatches.push(None);
        let frame = Frame(self, targets);
        invoke(frame.0);
    }

    fn finish_event_listener(&mut self, event: &mut DispatchEvent) {
        if let Some(&Some(id)) = self.dispatches.last() {
            self.vm.inner.leave_ua_listener(id, event);
        }
    }

    fn call_listener(
        &mut self,
        listener_id: ListenerId,
        event: &mut DispatchEvent,
        current_target: Entity,
        passive: bool,
        is_handler: bool,
        _ctx: &mut ScriptContext<'_>,
    ) -> Result<(), ScriptFailure> {
        // Fail-loud BATCH-BIND contract, for every listener kind: dispatch runs
        // assuming bound (see the `ElidexJsEngine` BATCH-BIND doc). The batch-bind bracket in
        // pipeline.rs relies on this assert, independent of whether a
        // reconcile runs. An uninstalled `HostData` is legitimate (no
        // listeners can exist; the lookup below returns without invoking) and
        // stays a no-op.
        assert!(
            self.vm.host_data().is_none_or(|h| h.is_bound()),
            "call_listener while unbound: dispatch requires the BATCH-BIND bracket \
             (HostDriver::bind ... unbind) around the whole dispatch"
        );

        // HTML §8.1.8.1 *get the current value of the event handler*: bring
        // an event-handler entry up to date (decided by
        // `elidex_script_session::reconcile_event_handler`) before resolving
        // its callable. Step 1 of *the event handler processing algorithm* is
        // WebDriver BiDi (vacuous here): there is no §8.1.3.4 check at
        // invocation, so the callable the reconcile leaves is invoked as is.
        // No-op for `addEventListener` listeners.
        if is_handler {
            if let Err(error) = self
                .vm
                .inner
                .ensure_event_handler_current(current_target, listener_id)
            {
                self.vm.inner.report_exception("JS Listener Error", &error);
                return Err(ScriptFailure);
            }
        }

        // 1. Resolve the listener function ObjectId from HostData's
        //    listener_store.  A miss means the listener was removed
        //    between dispatch-plan freezing and this invocation —
        //    silently no-op (matches WHATWG DOM §2.9 "inner invoke"
        //    step 2, which processes only listeners "whose removed is
        //    false").
        let Some(host) = self.vm.host_data() else {
            return Ok(());
        };
        let Some(listener_obj_id) = host.get_listener(listener_id) else {
            return Ok(());
        };

        // 2. Build target / currentTarget wrappers via the cached
        //    `create_element_wrapper`.  Both end up rooted in
        //    `wrapper_cache`, so they survive any GC triggered by the
        //    listener body.
        let target_wrapper = self.vm.inner.create_element_wrapper(event.target);
        let current_wrapper = self.vm.inner.create_element_wrapper(current_target);

        // Only materialize the Event once a callable has resolved. A direct
        // call outside a dispatch frame needs just the temporary root below.
        let event_obj_id = if let Some(&Some(id)) = self.dispatches.last() {
            self.vm
                .inner
                .update_ua_event(id, event, target_wrapper, current_wrapper, passive);
            id
        } else {
            let id =
                self.vm
                    .inner
                    .create_event_object(event, target_wrapper, current_wrapper, passive);
            if let Some(slot) = self.dispatches.last_mut() {
                self.vm.inner.dispatched_events.insert(id);
                *slot = Some(id);
            }
            id
        };
        let mut g = self.vm.push_temp_root(JsValue::Object(event_obj_id));
        let called =
            g.call_event_listener(listener_obj_id, current_wrapper, event_obj_id, is_handler);
        drop(g);
        // A standalone call has no dispatch frame that keeps the event for
        // `finish_event_listener`.
        if self.dispatches.is_empty() {
            self.vm.inner.leave_ua_listener(event_obj_id, event);
        }
        // WHATWG DOM §2.9 *inner invoke* step 2.13.1: a listener that throws
        // is reported, after the microtask checkpoint of its own cleanup.
        called.map_err(|err| {
            self.vm.inner.report_exception("JS Listener Error", &err);
            ScriptFailure
        })
    }

    fn remove_listener(&mut self, listener_id: ListenerId) {
        // Goes through `VmInner::remove_listener_and_prune_back_ref`
        // (not `host.remove_listener` directly) so that any
        // AbortSignal back-ref to this listener is also dropped.
        // The {once} auto-removal path that `event_dispatch` invokes
        // through this trait method would otherwise leak both the
        // back-ref entry and the reverse-index slot — see
        // `VmInner::remove_listener_and_prune_back_ref`'s doc.
        self.vm
            .inner
            .remove_listener_and_prune_back_ref(listener_id);
    }

    fn run_microtasks(&mut self, _ctx: &mut ScriptContext<'_>) {
        // HTML §8.1.7.3 perform a microtask checkpoint — drain Promise reactions
        // and queueMicrotask callbacks (PR2 commits 1-5 supply the queue).
        self.vm.inner.drain_microtasks();
    }

    fn drain_reactions(&mut self, _ctx: &mut ScriptContext<'_>) {
        // The post-dispatch checkpoint `script_dispatch_event` runs after the
        // 3-phase listener walk (WHATWG DOM §2.9 "Dispatching events"): deliver
        // the same-window
        // tasks the listeners enqueued (`postMessage`, IndexedDB completions,
        // coalesced `selectionchange`) AND drain the custom-element reactions
        // (WHATWG HTML §4.13.7) their DOM mutations enqueued. boa's
        // `drain_reactions` does exactly this (`drain_queued_events` then CE
        // reactions); the VM reaches both via `settle_tasks_and_reactions`.
        // This is NOT CE-only: listeners run via `call_listener` (the call
        // path, not `eval`), so unlike a script the dispatch turn has no
        // internal `drain_tasks` — it happens here. Assume-bound (runs within
        // the batch bracket); re-draining empty queues after an `eval`-only
        // batch is a no-op. A throwing reaction is contained inside the CE
        // flush and does not propagate (matching the `()` return).
        self.settle_tasks_and_reactions();
    }

    fn drain_timers(&mut self, ctx: &mut ScriptContext<'_>) -> Vec<EvalResult> {
        self.drain_timers_with_activity(ctx).1
    }

    fn bound_dom_mut(&mut self) -> Option<&mut elidex_ecs::EcsDom> {
        // The single-derivation-chain source for bound-path dispatch: whenever
        // the VM is bound — any bind, a `HostDriver` bracket or a direct
        // `vm().bind` — i.e. `HostData::is_bound` (both `session_ptr` and
        // `dom_ptr` non-null), hand out the bound `EcsDom` reconstructed from
        // `dom_ptr` so the shared dispatch loop routes dom access through the
        // same raw pointer the VM's natives hold — never a fresh `ctx.dom`
        // reborrow that would invalidate `dom_ptr` under Stacked Borrows
        // (`#11-bound-safe-dispatch-dom-aliasing`). `None` when unbound (no
        // bracket) → the caller falls back to `ctx.dom`.
        self.vm.bound_dom_mut()
    }
}

impl HostDriver for ElidexJsEngine {
    // ── batch lifecycle (BATCH-BIND; consolidated from the S1a inherent pair) ─

    #[allow(unsafe_code)]
    unsafe fn bind(&mut self, ctx: &mut ScriptContext<'_>) {
        debug_assert!(
            !self.vm.is_bound(),
            "ElidexJsEngine::bind: already bound — batch brackets must not nest"
        );
        // SAFETY: the caller's contract (see `HostDriver::bind`) keeps
        // `ctx.session`/`ctx.dom` valid + unaliased until `unbind`. `Vm::bind`
        // no-ops without an installed `HostData`.
        //
        // Event dispatch under a bracket is sound because the shared
        // `script_dispatch_event_core` routes every dom access through
        // `bound_dom_mut` (the bound `dom_ptr`) while bound: one derivation
        // chain, no `ctx.dom` reborrow (slot
        // `#11-bound-safe-dispatch-dom-aliasing`). The Stacked-Borrows
        // regression is
        // `tests_dispatch_integration::bound_dispatch_routing_is_stacked_borrows_clean`.
        unsafe {
            self.vm.bind(
                std::ptr::from_mut(ctx.session),
                std::ptr::from_mut(ctx.dom),
                ctx.document,
            );
        }
    }

    fn unbind(&mut self) {
        self.vm.unbind();
    }

    #[allow(unsafe_code)]
    unsafe fn teardown_document(&mut self, ctx: &mut ScriptContext<'_>) {
        // Inside the one bracket form, so a panic in the release leaves the VM
        // unbound like any other bracket. The release runs WHILE BOUND: the
        // realtime force-close is gated on `is_bound()`.
        // SAFETY: forwarded from `HostDriver::teardown_document`'s `# Safety`
        // contract — `ctx` stays valid + unaliased for this call, and the
        // closure does not touch it.
        unsafe { self.with_bound(ctx, |engine, _| engine.vm.release_document_state()) }
    }

    #[allow(unsafe_code)]
    unsafe fn with_bound<R>(
        &mut self,
        ctx: &mut ScriptContext<'_>,
        f: impl FnOnce(&mut Self, &mut ScriptContext<'_>) -> R,
    ) -> R {
        // Declared before any statement to satisfy clippy::items_after_statements.
        struct UnbindGuard<'a>(&'a mut ElidexJsEngine);
        impl Drop for UnbindGuard<'_> {
            fn drop(&mut self) {
                self.0.unbind();
            }
        }
        // SAFETY: forwarded to the caller via `HostDriver::with_bound`'s own
        // `# Safety` contract — `ctx` stays valid + unaliased for the bracket
        // and `f` does not touch `ctx.session`/`ctx.dom` directly.
        unsafe { self.bind(ctx) };
        let guard = UnbindGuard(self);
        f(&mut *guard.0, ctx)
    }

    // ── host → engine deliver (per-turn) ──────────────────────────────────

    fn deliver_mutation_records(&mut self, records: &[MutationRecord]) {
        self.vm.deliver_mutation_records(records);
    }

    fn deliver_resize_observations(&mut self) {
        self.vm.deliver_resize_observations();
    }

    fn deliver_intersection_observations(&mut self) {
        self.vm.deliver_intersection_observations();
    }

    fn deliver_arrivals(&mut self) {
        self.vm.inner.deliver_arrivals();
    }

    fn sync_dirty_canvases(&mut self) {
        self.vm.sync_dirty_canvases();
    }

    fn deliver_sw_client_update(&mut self, update: elidex_api_sw::SwClientUpdate) {
        self.vm.deliver_sw_client_update(update);
    }

    fn seed_sw_client(
        &mut self,
        controller: Option<url::Url>,
        registrations: &[(url::Url, elidex_api_sw::SwWorkerSnapshot)],
    ) {
        self.vm.seed_sw_client(controller, registrations);
    }

    fn deliver_idb_versionchange(
        &mut self,
        db_name: &str,
        old_version: u64,
        new_version: Option<u64>,
    ) {
        // Marshal-only forward to the VM's reconstruct+fire body (the in-VM
        // IDBVersionChangeEvent UA-fire seam), reaching `vm.inner` directly
        // like `deliver_history_step_events`.
        self.vm
            .inner
            .deliver_idb_versionchange(db_name, old_version, new_version);
    }

    // ── engine → host drain / read (per-turn) ─────────────────────────────

    fn has_deliveries(&self) -> bool {
        self.vm.has_deliveries()
    }

    fn drain_sw_client_requests(&mut self) -> Vec<elidex_api_sw::SwClientRequest> {
        self.vm.drain_sw_client_requests()
    }

    // ── cross-context effect drains (per-turn; S5-6a) ─────────────────────
    //
    // All four queues live on the per-VM `HostData` (the transient
    // event-queue standing of the navigation back-channel) and survive
    // `unbind`, so the shell can drain them after the batch bracket closes.
    // Each drains empty on an engine without an installed host context.

    fn take_pending_storage_changes(&mut self) -> Vec<StorageChange> {
        // A2: the Web Storage family (queue included) is compat-webapi-gated;
        // an app-profile build has no storage natives to enqueue, so the
        // drain is a constant empty Vec there.
        #[cfg(feature = "compat-webapi")]
        {
            self.vm
                .host_data()
                .map_or_else(Vec::new, HostData::take_pending_storage_changes)
        }
        #[cfg(not(feature = "compat-webapi"))]
        {
            Vec::new()
        }
    }

    fn take_pending_idb_versionchange_requests(&mut self) -> Vec<IdbVersionChangeRequest> {
        self.vm
            .host_data()
            .map_or_else(Vec::new, HostData::take_pending_idb_versionchange_requests)
    }

    fn take_pending_focus(&mut self) -> bool {
        self.vm
            .host_data()
            .is_some_and(HostData::take_pending_focus)
    }

    fn install_window_routes(&mut self, routes: elidex_script_session::WindowRoutes) {
        if let Some(host) = self.vm.host_data() {
            host.window_routes = Some(routes);
        }
    }

    fn next_timer_deadline(&self) -> Option<Instant> {
        // Wake the content loop as for an expired timer, even without input.
        // Worker loops already call pump_once on recv_timeout.
        if !self.vm.inner.deferred_tasks.is_empty() {
            return Some(self.vm.inner.start_instant);
        }
        self.vm.inner.next_timer_deadline()
    }

    fn has_queued_tasks(&self) -> bool {
        let vm = &self.vm.inner;
        !vm.pending_tasks.is_empty()
            || !vm.pending_rejections.is_empty()
            || !vm.deferred_tasks.is_empty()
    }

    fn sw_controller_scope(&self) -> Option<url::Url> {
        self.vm.inner.sw_controller_scope_url()
    }

    // ── navigation / history back-channel (consolidated from S1c inherent) ─
    //
    // The session history of record is the shell's `NavigationController`; the
    // VM holds only a current-document view. `current_url` is always `Some`
    // (the VM's browsing context always has an active document, `about:blank`
    // by default — unlike boa's `None`-when-unset). `set_current_url` commits
    // only the URL — an S5 integrator must call `set_origin` alongside it after
    // a cross-origin navigation so the S1b `document_origin` override is not
    // left stale (slot `#11-vm-navigation-origin-resync`).

    fn set_current_url(&mut self, url: Option<url::Url>) {
        self.vm.inner.navigation.set_current_url(url);
    }

    fn current_url(&self) -> Option<url::Url> {
        Some(self.vm.inner.navigation.current_url.clone())
    }

    fn take_pending_navigation(&mut self) -> Option<NavigationRequest> {
        self.vm.inner.navigation.pending_navigation.take()
    }

    fn take_pending_history(&mut self) -> Vec<HistoryAction> {
        std::mem::take(&mut self.vm.inner.navigation.pending_history).into()
    }

    fn take_pending_window_opens(&mut self) -> Vec<WindowOpenIntent> {
        std::mem::take(&mut self.vm.inner.navigation.pending_window_open).into()
    }

    fn has_pending_session_history_work(&self) -> bool {
        // Peek exactly the three channels the three drains above consume, and
        // only those — the trait's predicate invariant (predicate set ≡ the
        // drain loop's Phase-1 consumed set). Adding a channel to this
        // expression without a Phase-1 drain behind it makes a turn-completion
        // loop spin to its round cap; dropping one lets the loop exit
        // "quiescent" with residue still staged.
        let nav = &self.vm.inner.navigation;
        !nav.pending_history.is_empty()
            || nav.pending_navigation.is_some()
            || !nav.pending_window_open.is_empty()
    }

    fn set_session_history(&mut self, index: usize, length: usize) {
        // index + length pushed together so they never desync (a `back` moves
        // the index without changing length, so pushing only length would leave
        // synchronous `pushState`'s `length = index + 1` over-counting).
        self.vm.inner.navigation.current_index = index;
        self.vm.inner.navigation.history_length = length;
    }

    fn history_length(&self) -> usize {
        self.vm.inner.navigation.history_length
    }

    fn set_navigation_referrer(&mut self, referrer: Option<url::Url>) {
        self.vm.set_navigation_referrer(referrer);
    }

    fn set_history_state(&mut self, serialized_state: Option<Vec<u8>>) {
        // Restore-WITHOUT-fire (§7.4.6.2 step 7.3): StructuredDeserialize the
        // bytes → `history.state`, no popstate (the cross-document traversal case
        // is `documentIsNew=true`). Marshal-only; reaches `vm.inner` directly.
        self.vm.inner.seed_history_state(serialized_state);
    }

    // ── history-step event delivery (per-navigation; §7.4.6.2) ────────────

    fn deliver_history_step_events(&mut self, ev: HistoryStepEvents) {
        // Marshal-only: decompose the engine-independent decision and forward to
        // the VM's reconstruct+fire body (popstate SYNC, hashchange ENQUEUED),
        // reaching `vm.inner` directly like the navigation back-channel above.
        self.vm
            .inner
            .deliver_history_step_events(ev.popstate_state, ev.hashchange);
    }

    // ── security context (consolidated from S1b inherent) ─────────────────
    //
    // The read accessors take `&self` and read `self.vm.inner.host_data`
    // directly (like `origin`), rather than the `&mut`-returning
    // `Vm::host_data()`, so the S5 shell read-sites need only a shared borrow.
    // Each defaults permissive on an un-`HostData`-installed VM (so the absence
    // of a security context never silently denies), exactly like
    // `scripts_allowed`.

    fn set_origin(&mut self, origin: elidex_plugin::SecurityOrigin) {
        if let Some(hd) = self.vm.host_data() {
            hd.set_origin(origin);
        }
    }

    fn origin(&self) -> elidex_plugin::SecurityOrigin {
        self.vm.inner.document_origin()
    }

    fn storage_origin_key(&self) -> String {
        self.vm.inner.storage_origin_key()
    }

    fn set_sandbox_flags(&mut self, flags: elidex_plugin::SandboxingFlagSet) {
        if let Some(hd) = self.vm.host_data() {
            hd.set_sandbox_flags(flags);
        }
    }

    fn sandbox_flags(&self) -> elidex_plugin::SandboxingFlagSet {
        // Unbound default keeps the allow-form type's permissive read
        // (`docs/plans/2026-09-ibp-sandbox.md` J2 makes it fail closed at N4).
        self.vm.inner.host_data.as_deref().map_or(
            elidex_plugin::SandboxingFlagSet::unsandboxed(),
            HostData::sandbox_flags,
        )
    }

    fn forms_allowed(&self) -> bool {
        self.vm
            .inner
            .host_data
            .as_deref()
            .is_none_or(HostData::forms_allowed)
    }

    fn popups_allowed(&self) -> bool {
        self.vm
            .inner
            .host_data
            .as_deref()
            .is_none_or(HostData::popups_allowed)
    }

    fn iframe_depth(&self) -> usize {
        self.vm
            .inner
            .host_data
            .as_deref()
            .map_or(0, HostData::iframe_depth)
    }

    fn set_iframe_depth(&mut self, depth: usize) {
        if let Some(hd) = self.vm.host_data() {
            hd.set_iframe_depth(depth);
        }
    }

    fn window_entity(&self) -> Option<Entity> {
        self.vm
            .inner
            .host_data
            .as_deref()
            .and_then(HostData::window_entity)
    }

    fn active_document(&self) -> Option<elidex_script_session::ActiveDocument> {
        self.vm
            .inner
            .host_data
            .as_deref()
            .and_then(HostData::active_document)
    }

    fn take_pending_scroll(&mut self) -> Option<(f64, f64)> {
        self.vm.take_pending_scroll()
    }

    fn has_pending_scroll(&self) -> bool {
        self.vm.has_pending_scroll()
    }

    fn set_scroll_offset(&mut self, x: f64, y: f64) {
        self.vm.set_scroll_offset(x, y);
    }

    fn set_media_environment(
        &mut self,
        viewport_width: f64,
        viewport_height: f64,
        device_pixel_ratio: f64,
        color_scheme: ColorScheme,
        reduced_motion: ReducedMotion,
    ) {
        self.vm.set_media_environment(
            viewport_width,
            viewport_height,
            device_pixel_ratio,
            color_scheme,
            reduced_motion,
        );
    }

    fn deliver_media_query_changes(&mut self) {
        self.vm.deliver_media_query_changes();
    }

    fn set_window_geometry(&mut self, geometry: elidex_script_session::WindowGeometry) {
        self.vm.set_window_geometry(geometry);
    }

    fn deliver_visual_viewport_events(&mut self) {
        self.vm.deliver_visual_viewport_events();
    }

    // ── host-resource install (construction-adjacent) ─────────────────────

    fn install_network_handle(&mut self, handle: std::rc::Rc<elidex_net::broker::NetworkHandle>) {
        self.vm.install_network_handle(handle);
    }

    fn install_idb_backend(&mut self, backend: std::rc::Rc<elidex_indexeddb::IdbBackend>) {
        self.vm.install_idb_backend(backend);
    }

    fn install_cookie_jar(&mut self, jar: std::sync::Arc<elidex_net::CookieJar>) {
        // The cookie jar lives on `HostData` (a shared cross-cutting host
        // resource), so a host context must already be installed; a no-op
        // otherwise, like the other `HostData`-backed setters above.
        if let Some(hd) = self.vm.host_data() {
            hd.install_cookie_jar(jar);
        }
    }

    // The trait gates this method on elidex-script-session's `web-storage`
    // feature, which this crate's `compat-webapi` enables (Cargo.toml) — so
    // the method and this impl always appear together.
    #[cfg(feature = "compat-webapi")]
    fn install_web_storage(
        &mut self,
        manager: std::sync::Arc<elidex_storage_core::WebStorageManager>,
    ) {
        // Like the cookie jar: a shared cross-cutting session resource on
        // `HostData`; a no-op without an installed host context.  Without an
        // installed manager the Storage natives fall back to the per-VM
        // in-memory `fallback_local_storage` (the hermetic test /
        // unconfigured path).
        if let Some(hd) = self.vm.host_data() {
            hd.install_web_storage(manager);
        }
    }
}

impl Drop for ElidexJsEngine {
    fn drop(&mut self) {
        // Backstop for a pipeline dropped WITHOUT an explicit `teardown_document`
        // (panic-unwind, or an iframe teardown path that forgets the explicit
        // call): release the document-scoped resources so a leaked pipeline does
        // not strand the broker I/O thread + worker OS threads until process
        // exit. Runs UNBOUND: `Vm::teardown_document`'s realtime force-close is
        // `is_bound()`-gated and so is skipped here (the broker connections fall
        // back to `NetworkHandle` Drop), but the pending fetches ARE cancelled and
        // the worker OS threads terminated (neither needs a binding). Idempotent:
        // a no-op when an explicit `teardown_document` already drained the tables.
        //
        // GATED on the VM being UNBOUND (`!self.vm.is_bound()`). An unbound VM
        // has NULL pointers, so `Vm::teardown_document`'s internal `unbind`
        // cannot dereference them. The real forget-paths reach `Drop` unbound:
        // `with_bound`'s RAII guard unbinds even on panic-unwind, and the shell's
        // document boundaries are all outside any bracket. A STILL-bound VM at
        // `Drop` means the pointers may be non-null but dangling (e.g. a fixture
        // that binds via `engine.vm().bind(..)` and panics before `unbind()`, so
        // `dom`/`session` drop first; or the `nested_bind_trips_non_reentrancy_assert`
        // `should_panic` test that dies mid-second-bind) — running the teardown
        // there would deref freed memory (SIGBUS), so skip it. Live and dangling
        // non-null pointers cannot be told apart, so a still-bound engine whose
        // `dom`/`session` are in fact alive is skipped too: its worker OS threads
        // then outlive it (test-only — a bind through `vm()` without `unbind()`).
        #[cfg(feature = "engine")]
        if !self.vm.is_bound() {
            self.vm.teardown_document();
        }
    }
}

#[cfg(test)]
mod tests_handler_return;
