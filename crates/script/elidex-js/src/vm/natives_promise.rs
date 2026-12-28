//! Promise (ECMA-262 §27.5).
//!
//! Implements the core Promise state machine — constructor, static
//! `resolve`/`reject`, and `prototype.then` — with reactions dispatched via
//! the VM's microtask queue alongside thenable jobs.
//!
//! Entry points from outside this module:
//! - [`settle_promise`] — called from `interpreter::call` when a
//!   `PromiseResolver` object is invoked.
//! - [`create_promise`] — public helper used by the constructor.
//! - Registration lives in [`VmInner::register_promise_global`].

use super::natives_promise_reaction::{run_reaction, then_impl_internal};
use super::script_table::ScriptId;
use super::shape;
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PromiseState, PromiseStatus,
    PropertyStorage, Reaction, ReactionKind, ReactionTarget, ThrowScript, VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Microtask queue payload
// ---------------------------------------------------------------------------

/// A queued microtask.  Lives here (rather than in `mod.rs`) because every
/// variant concerns Promise / queueMicrotask semantics and keeping the
/// enum next to its dispatch logic makes ownership clear.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Microtask {
    /// ECMA-262 §27.5.2.2. Capture then synchronously, invoke it later.
    ResolveThenable {
        promise: ObjectId,
        receiver: ObjectId,
        then: ObjectId,
        script: ThrowScript,
    },
    /// A pending Promise reaction: run `handler(resolution)` (or propagate
    /// the resolution directly if `handler` is `None`) and settle `target`
    /// accordingly.  `target` is [`ReactionTarget::Internal`] for reactions
    /// whose derived promise is never observed (the async-function driver,
    /// the stream start / pull / cancel steps and combinator subscriptions
    /// with intrinsic outer and child capabilities), which skips allocation of that otherwise-wasted
    /// Promise and names the owner a failed handler call settles.  Mirrors
    /// ECMA-262 `NewPromiseReactionJob`.
    PromiseReaction {
        kind: ReactionKind,
        handler: Option<ObjectId>,
        target: ReactionTarget,
        resolution: JsValue,
        script: ThrowScript,
    },
    /// A bare callback enqueued via `globalThis.queueMicrotask(fn)`
    /// (HTML §8.8).  Invoked with `this = undefined` and no arguments;
    /// exceptions are reported to the host and do not propagate out of the
    /// drain loop (spec: "If the callback throws an exception, report the
    /// exception.").
    Callback { func: ObjectId },
    /// WHATWG DOM §4.3 "notify mutation observers" microtask —
    /// coalesced per-tick by [`VmInner::mutation_observer_microtask_queued`].
    /// When dispatched, snapshots the signal-slots set, delivers the pending
    /// records to the mutation observers and fires a `slotchange` Event at
    /// each slot of the snapshot.  Ordering relative to
    /// `Promise.then` reactions matches the spec: the microtask is
    /// enqueued at signal time, not at drain-tail.
    #[cfg(feature = "engine")]
    NotifyMutationObservers,
    /// HTML §4.13.7, invoke the backup element queue.
    #[cfg(feature = "engine")]
    InvokeBackupReactions,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Microtask>() == 40);

// ---------------------------------------------------------------------------
// Low-level helpers (crate-internal)
// ---------------------------------------------------------------------------

/// Create a fresh Pending Promise inheriting from `Promise.prototype`.
pub(super) fn create_promise(vm: &mut VmInner) -> ObjectId {
    let proto = vm.promise_prototype;
    vm.alloc_object(Object {
        kind: ObjectKind::Promise(PromiseState {
            status: PromiseStatus::Pending,
            result: JsValue::Undefined,
            fulfill_reactions: Vec::new(),
            reject_reactions: Vec::new(),
            handled: false,
            already_resolved: false,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    })
}

/// Create a `(resolve, reject)` pair bound to `promise`.
pub(super) fn create_resolver_pair(vm: &mut VmInner, promise: ObjectId) -> (ObjectId, ObjectId) {
    resolver_pair(vm, promise, false)
}

fn resolver_pair(vm: &mut VmInner, target: ObjectId, continuation: bool) -> (ObjectId, ObjectId) {
    let promise = std::rc::Rc::new(std::cell::Cell::new(Some(target)));
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(target));
    let vm = &mut *scope;
    let resolve = vm.alloc_object(Object {
        kind: ObjectKind::PromiseResolver {
            promise: promise.clone(),
            continuation,
            is_reject: false,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.function_prototype,
        extensible: true,
    });
    vm.stack.push(JsValue::Object(resolve));
    let reject = vm.alloc_object(Object {
        kind: ObjectKind::PromiseResolver {
            promise,
            continuation,
            is_reject: true,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.function_prototype,
        extensible: true,
    });
    super::natives_promise_capability::define_callback(vm, resolve, 1.0);
    super::natives_promise_capability::define_callback(vm, reject, 1.0);
    (resolve, reject)
}

/// The answer of an owner-settling gate: whether the settle took effect.
///
/// Each owner channel has a gate that makes a settle a no-op once the owner
/// is final: [`settle_promise_gated`]'s already-resolved check
/// (ECMA-262 CreateResolvingFunctions, the resolve function's step 2.a and
/// the reject function's step 4.a: "If `promiseOrEmpty.[[Value]]` is empty,
/// return undefined"), `host::readable_stream`'s `error_stream` on a stream
/// that is not readable (Streams *ReadableStreamDefaultControllerError*
/// step 2) and `readable_stream::fail_step`'s missing-entry guard.  The spec
/// returns early there; this type returns that early return as a value, so
/// a caller holding a failure can report it instead of losing it when the
/// owner is already final (plan P0a-1 §5.5 "An owner already final").
/// elidex-internal: no spec counterpart (§5.6).
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settle {
    /// The gate let the settle through: the owner was not final and the
    /// settle has been applied (for a promise, it is settled or locked in
    /// to the promise it adopted).
    Applied,
    /// The gate's early return: the owner was already final and nothing
    /// changed.
    AlreadyFinal,
}

/// Settle `promise` from an external `PromiseResolver` invocation.
///
/// The native-facing wrapper over [`settle_promise_gated`]: the resolver
/// natives return `undefined` whether or not the gate applied the settle,
/// so the gate's answer is discarded here.
pub(super) fn settle_promise(
    vm: &mut VmInner,
    promise: ObjectId,
    is_reject: bool,
    value: JsValue,
) -> Result<JsValue, VmError> {
    let _ = settle_promise_gated(vm, promise, is_reject, value);
    Ok(JsValue::Undefined)
}

/// The gated core of [`settle_promise`]: settle `promise` and answer
/// whether the already-resolved gate let it through.
///
/// Idempotent via the promise's `already_resolved` flag — the spec models
/// this as CreateResolvingFunctions' `promiseOrEmpty` record (step 1)
/// shared between the resolve / reject pair: the first call empties it
/// (resolve step 2.c / reject step 4.c) and a later call returns early
/// (resolve step 2.a / reject step 4.a).  Checking `status == Pending` alone is
/// not sufficient: when `resolve(p2)` adopts a pending thenable, the
/// outer promise stays `Pending` until `p2` settles, but any subsequent
/// resolver call must still be a no-op.
///
/// `promise` not being a Promise answers `AlreadyFinal`: nothing was
/// settled, so a caller holding a failure takes its report branch (the
/// fail-safe direction for a case no caller is expected to reach).
pub(super) fn settle_promise_gated(
    vm: &mut VmInner,
    promise: ObjectId,
    is_reject: bool,
    value: JsValue,
) -> Settle {
    if !take_gate(vm, promise) {
        return Settle::AlreadyFinal;
    }
    finish_resolution(vm, promise, is_reject, value);
    Settle::Applied
}

/// The already-resolved gate: whether this is the first settle.  Once any
/// resolver call has fired (either settling directly or adopting a pending
/// thenable), a later one is a no-op even while `status` is still `Pending`.
fn take_gate(vm: &mut VmInner, promise: ObjectId) -> bool {
    match &mut vm.get_object_mut(promise).kind {
        ObjectKind::Promise(state) => !std::mem::replace(&mut state.already_resolved, true),
        _ => false,
    }
}

/// Reject `promise` with an exception, which the rejection's tracker gets with
/// the script of the exception.  Gated as [`settle_promise_gated`]; every place
/// that holds a [`VmError`] and settles a promise with it goes through here.
/// The caller keeps `promise` rooted: making the error object can collect.
pub(super) fn reject_with_error(vm: &mut VmInner, promise: ObjectId, error: &VmError) -> Settle {
    if !take_gate(vm, promise) {
        return Settle::AlreadyFinal;
    }
    reject_claimed(vm, promise, error);
    Settle::Applied
}

/// [`reject_with_error`] for a caller that holds the gate.
fn reject_claimed(vm: &mut VmInner, promise: ObjectId, error: &VmError) {
    let script = vm.script_of(error);
    let reason = vm.vm_error_to_thrown(error);
    reject_with_script(vm, promise, reason, script);
}

/// Call the reject function of a capability with an exception.  A built-in one
/// takes the gates that a call of it takes, and the script of the exception goes
/// with the rejection; any other function gets the value.
pub(super) fn reject_capability(
    vm: &mut VmInner,
    reject: ObjectId,
    error: &VmError,
) -> Result<(), VmError> {
    let ObjectKind::PromiseResolver {
        promise,
        continuation,
        is_reject: true,
    } = &vm.get_object(reject).kind
    else {
        let reason = vm.vm_error_to_thrown(error);
        return vm.call(reject, JsValue::Undefined, &[reason]).map(drop);
    };
    let Some(target) = promise.take() else {
        return Ok(());
    };
    let continuation = *continuation;
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(target));
    if continuation {
        reject_claimed(&mut scope, target, error);
    } else {
        let _ = reject_with_error(&mut scope, target, error);
    }
    Ok(())
}

/// ECMA-262 §27.5.1.3 after claiming the original capability or a job pair.
pub(super) fn finish_resolution(
    vm: &mut VmInner,
    promise: ObjectId,
    is_reject: bool,
    value: JsValue,
) {
    if is_reject {
        return reject_promise(vm, promise, value);
    }
    let JsValue::Object(receiver) = value else {
        return fulfill_promise(vm, promise, value);
    };
    let mut roots = vm.push_stack_scope();
    roots.stack.extend([JsValue::Object(promise), value]);
    let vm = &mut *roots;
    let then = if receiver == promise {
        Err(VmError::type_error("Chaining cycle detected for promise"))
    } else {
        vm.get_property_value(
            receiver,
            super::value::PropertyKey::String(vm.well_known.window_then),
        )
    };
    match then {
        Err(err) => reject_claimed(vm, promise, &err),
        Ok(JsValue::Object(then)) if vm.get_object(then).kind.is_callable() => {
            #[cfg(feature = "engine")]
            vm.schedule_pending_notifications();
            let [script] = vm.job_script_for([Some(then)]);
            vm.microtask_queue.push_back(Microtask::ResolveThenable {
                promise,
                receiver,
                then,
                script,
            });
        }
        Ok(_) => fulfill_promise(vm, promise, value),
    }
}

/// Transition `promise` to Fulfilled and queue each fulfill reaction.
pub(super) fn fulfill_promise(vm: &mut VmInner, promise: ObjectId, value: JsValue) {
    let reactions = {
        let obj = vm.get_object_mut(promise);
        let ObjectKind::Promise(state) = &mut obj.kind else {
            return;
        };
        if state.status != PromiseStatus::Pending {
            return;
        }
        state.status = PromiseStatus::Fulfilled;
        state.result = value;
        // Swap both reaction vecs out with empty ones so we don't hold
        // refs to handler/capability objects beyond their scheduled run.
        let fulfill = std::mem::take(&mut state.fulfill_reactions);
        state.reject_reactions.clear();
        fulfill
    };
    for r in reactions {
        enqueue_reaction(vm, r, value);
    }
}

/// [`reject_with_script`] for a rejection that no exception made: its script is
/// the active one.
pub(super) fn reject_promise(vm: &mut VmInner, promise: ObjectId, reason: JsValue) {
    let script = vm.active_script();
    reject_with_script(vm, promise, reason, script);
}

/// Transition `promise` to Rejected and queue each reject reaction.
///
/// Also tracks unhandled rejections: if no reject reactions were attached
/// when we settle, add the promise to `VmInner::pending_rejections` so the
/// end-of-drain check can warn about it (HTML *HostPromiseRejectionTracker*,
/// "reject"), unless the muted errors of `script` are true (step 2).
fn reject_with_script(
    vm: &mut VmInner,
    promise: ObjectId,
    reason: JsValue,
    script: Option<ScriptId>,
) {
    let (reactions, unhandled) = {
        let obj = vm.get_object_mut(promise);
        let ObjectKind::Promise(state) = &mut obj.kind else {
            return;
        };
        if state.status != PromiseStatus::Pending {
            return;
        }
        state.status = PromiseStatus::Rejected;
        state.result = reason;
        state.fulfill_reactions.clear();
        let taken = std::mem::take(&mut state.reject_reactions);
        // If we have no reactions to dispatch AND no prior .catch/.then(_, f)
        // has marked us handled, queue an unhandled-rejection check.
        let unhandled = taken.is_empty() && !state.handled;
        (taken, unhandled)
    };
    if unhandled && !vm.has_muted_errors(script) {
        vm.pending_rejections.push(promise);
    }
    for r in reactions {
        enqueue_reaction(vm, r, reason);
    }
}

/// §27.5.2.2 step 1. The current task roots all three inputs. Keep the
/// reject function across the call, including error materialisation.
fn run_thenable(
    vm: &mut VmInner,
    promise: ObjectId,
    receiver: ObjectId,
    then: ObjectId,
    script: ThrowScript,
) {
    let (resolve, reject) = resolver_pair(vm, promise, true);
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(reject));
    let args = [JsValue::Object(resolve), JsValue::Object(reject)];
    if let Err(err) = scope.call_job_callback(then, JsValue::Object(receiver), &args, script) {
        let _ = reject_capability(&mut scope, reject, &err);
    }
}

/// Enqueue a single reaction as a PromiseReaction microtask.
pub(super) fn enqueue_reaction(vm: &mut VmInner, reaction: Reaction, resolution: JsValue) {
    #[cfg(feature = "engine")]
    vm.schedule_pending_notifications();
    vm.microtask_queue.push_back(Microtask::PromiseReaction {
        kind: reaction.kind,
        handler: reaction.handler,
        target: reaction.target,
        resolution,
        script: reaction.script,
    });
}

// ---------------------------------------------------------------------------
// Microtask drain (used by interpreter::eval() and ScriptEngine::run_microtasks)
// ---------------------------------------------------------------------------

impl VmInner {
    /// Drain all pending microtasks.  Runs until the queue is empty,
    /// including microtasks enqueued by earlier microtasks in the same drain.
    /// Reentrancy-guarded: a nested `drain_microtasks` call is a no-op so
    /// that native functions or event listeners invoked from within a
    /// microtask do not reorder the rest of the queue.
    ///
    /// HTML §8.1.7.3 "perform a microtask checkpoint".  It runs at the end of
    /// a task or an embedder call, and after a page callback when nothing runs
    /// below it (`invoke_callback`).
    pub(crate) fn drain_microtasks(&mut self) {
        if self.microtask_drain_depth > 0 {
            return;
        }
        self.microtask_drain_depth += 1;
        #[cfg(feature = "engine")]
        self.schedule_pending_notifications();
        // Drain the queue in FIFO order.  `NotifyMutationObservers`
        // microtasks (queued at signal time, not at drain-tail) are
        // interleaved naturally with `PromiseReaction` / `Callback`
        // entries so `Promise.then` callbacks queued AFTER a
        // `slot.assign()` observe the post-slotchange state, while
        // those queued BEFORE the signal still fire first.
        drain_queue_pass(self);
        // Step 4: a rejected promise without a handler is reported in a task of
        // its own, never inside the event whose callback ended here.
        notify_about_rejected_promises(self);
        // Step 5, "Cleanup Indexed Database transactions": a transaction that
        // script created since the last checkpoint is deactivated, and one
        // without requests commits (IndexedDB §2.7.1), before any later task
        // can observe it as still `Active`.
        #[cfg(feature = "engine")]
        self.idb_cleanup_transactions();
        self.microtask_drain_depth -= 1;
    }
}

/// Drain every entry currently in `vm.microtask_queue`, in FIFO
/// order, rooting the popped task across user-code invocation.
/// Tasks enqueued during a callback are processed by the same loop
/// (they land on `microtask_queue` before the next `pop_front`).
fn drain_queue_pass(vm: &mut VmInner) {
    while let Some(task) = vm.microtask_queue.pop_front() {
        // Install the popped task as a GC root before invoking user
        // code — the callback we're about to run can trigger GC, and
        // without this slot the reaction's handler/capability/resolution
        // (or bare callback func) are only held in Rust locals and
        // would be collected.  `Microtask` is `Copy`, so we hold a
        // snapshot locally for dispatch while `current_microtask`
        // keeps the originals rooted.
        vm.current_microtask = Some(task);
        match task {
            Microtask::ResolveThenable {
                promise,
                receiver,
                then,
                script,
            } => run_thenable(vm, promise, receiver, then, script),
            Microtask::PromiseReaction {
                kind,
                handler,
                target,
                resolution,
                script,
            } => {
                run_reaction(vm, kind, handler, target, resolution, script);
            }
            Microtask::Callback { func } => {
                run_callback(vm, func);
            }
            #[cfg(feature = "engine")]
            Microtask::InvokeBackupReactions => vm.invoke_backup_reactions(),
            #[cfg(feature = "engine")]
            Microtask::NotifyMutationObservers => {
                // WHATWG DOM §4.3 "notify mutation observers".
                // Step 1: clear the queued flag BEFORE dispatch so a
                // signal raised during a callback body (re-entrant
                // `mo.observe` / `slot.assign()`) enqueues a fresh
                // microtask for the next checkpoint.
                vm.mutation_observer_microtask_queued = false;
                // Steps 4–5: snapshot + empty the signal-slots set BEFORE
                // the observer callbacks (step 6), so a slotchange signaled
                // by a callback body fires from a fresh notify-MO microtask,
                // not this one (WHATWG DOM §4.3 ordering; Codex PR379 R2).
                let slot_snapshot =
                    super::host::html_slot_proto::snapshot_pending_slot_change_signals(vm);
                // Steps 2–6: deliver each observer's queued records to
                // its JS callback.
                vm.deliver_pending_mutation_records();
                // Step 7: fire the pre-callback slotchange snapshot.
                super::host::html_slot_proto::fire_slot_change_signals(vm, slot_snapshot);
            }
        }
        vm.current_microtask = None;
    }
}

/// HTML §8.1.4.7 "notify about rejected promises": empty the list and queue
/// one task for what was on it.
fn notify_about_rejected_promises(vm: &mut VmInner) {
    if vm.pending_rejections.is_empty() {
        return;
    }
    // The handled bit logically removes a promise on first subscription.
    // Compact once here instead of scanning the list for every catch.
    let mut promises = std::mem::take(&mut vm.pending_rejections);
    promises.retain(
        |&id| matches!(&vm.get_object(id).kind, ObjectKind::Promise(state) if !state.handled),
    );
    if promises.is_empty() {
        return;
    }
    #[cfg(feature = "engine")]
    vm.queue_task(super::host::pending_tasks::PendingTask::NotifyRejectedPromises { promises });
    // Without the engine there are no events and no task queue: only stderr.
    #[cfg(not(feature = "engine"))]
    report_rejected_promises(vm, &promises);
}

/// The task of [`notify_about_rejected_promises`] (step 4): dispatch a
/// `PromiseRejectionEvent` for each promise that still has no handler, and
/// fall back to `eprintln!` when no listener has called `preventDefault`.
/// Reporting alone does not attach a handler.
pub(super) fn report_rejected_promises(vm: &mut VmInner, promises: &[ObjectId]) {
    // The dispatch allocates, and the list has left the GC roots (the common
    // `Promise.reject('x')` has no other reference): keep them on the stack.
    let mut frame = vm.push_stack_scope();
    frame
        .stack
        .extend(promises.iter().map(|&id| JsValue::Object(id)));
    let vm = &mut *frame;
    for &id in promises {
        let Some(obj) = vm.objects.get(id.0 as usize).and_then(|o| o.as_ref()) else {
            continue;
        };
        let ObjectKind::Promise(state) = &obj.kind else {
            continue;
        };
        if state.status != PromiseStatus::Rejected || state.handled {
            continue;
        }
        let reason = state.result;

        // Try host-side dispatch first; only fall back to stderr if
        // no listener prevented the default.
        #[cfg(feature = "engine")]
        let suppressed = vm.fire_rejection_event(id, true);
        #[cfg(not(feature = "engine"))]
        let suppressed = false;
        if !suppressed {
            // Format the reason for display.  Intern via `to_display_string`
            // so Error instances render as "TypeError: msg" etc.
            let reason_id = super::coerce::to_display_string(vm, reason);
            let reason_str = vm.strings.get_utf8(reason_id);
            eprintln!("Uncaught (in promise): {reason_str}");
        }
        // HTML §8.1.4.7 step 4.1.4: a listener may have attached a handler.
        if matches!(&vm.get_object(id).kind, ObjectKind::Promise(state) if !state.handled) {
            vm.outstanding_rejections.insert(id);
        }
    }
}

/// Execute a bare `queueMicrotask` callback (HTML §8.8).  Exceptions are
/// swallowed with a best-effort `eprintln!` report so that a misbehaving
/// callback cannot abort the drain loop and strand the rest of the queue.
/// Once a proper host error-reporting channel exists (PR6), the eprintln
/// should be swapped for `host.session().report_error(...)`.
fn run_callback(vm: &mut VmInner, func: ObjectId) {
    if let Err(e) = vm.call(func, JsValue::Undefined, &[]) {
        eprintln!("queueMicrotask callback threw: {e}");
    }
}

// ---------------------------------------------------------------------------
// Native functions exposed to JS
// ---------------------------------------------------------------------------

/// `new Promise(executor)` — §27.5.3.1
pub(super) fn native_promise_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let executor = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(executor_id) = executor else {
        return Err(VmError::type_error("Promise resolver is not a function"));
    };
    if !ctx.get_object(executor_id).kind.is_callable() {
        return Err(VmError::type_error("Promise resolver is not a function"));
    }

    // `do_new` has already pre-allocated an Ordinary instance at `this`.  We
    // repurpose that slot as the Promise to avoid a second allocation — the
    // prototype was already wired from `Promise.prototype`.
    let promise_id = match this {
        JsValue::Object(id) => {
            let obj = ctx.vm.get_object_mut(id);
            obj.kind = ObjectKind::Promise(PromiseState {
                status: PromiseStatus::Pending,
                result: JsValue::Undefined,
                fulfill_reactions: Vec::new(),
                reject_reactions: Vec::new(),
                handled: false,
                already_resolved: false,
            });
            id
        }
        _ => create_promise(ctx.vm),
    };

    let (resolve, reject) = create_resolver_pair(ctx.vm, promise_id);
    // Promise(executor), ECMA-262 §27.5.3.1 step 10: Call with undefined as thisArgument.
    let exec_args = [JsValue::Object(resolve), JsValue::Object(reject)];
    let mut scope = ctx.vm.push_stack_scope();
    scope
        .stack
        .extend([JsValue::Object(promise_id), JsValue::Object(reject)]);
    if let Err(e) = scope.call(executor_id, JsValue::Undefined, &exec_args) {
        // The very same pair, even when a previous resolve is still pending.
        let _ = reject_capability(&mut scope, reject, &e);
    }
    Ok(JsValue::Object(promise_id))
}

/// `Promise.reject` (ECMA-262 §27.5.4.6).
pub(super) fn native_promise_reject(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(ctor) = this else {
        return Err(VmError::type_error("Expected a Promise constructor"));
    };
    let reason = args.first().copied().unwrap_or(JsValue::Undefined);
    super::natives_promise_capability::static_call(ctx.vm, ctor, true, reason).map(JsValue::Object)
}

/// `Promise.prototype.then(onFulfilled, onRejected)` — §27.5.5.4
pub(super) fn native_promise_prototype_then(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(src) = this else {
        return Err(VmError::type_error(
            "Promise.prototype.then called on non-object",
        ));
    };
    if !matches!(ctx.get_object(src).kind, ObjectKind::Promise(_)) {
        return Err(VmError::type_error(
            "Promise.prototype.then called on non-Promise",
        ));
    }
    let on_fulfilled = coerce_then_handler(ctx, args.first().copied())?;
    let on_rejected = coerce_then_handler(ctx, args.get(1).copied())?;

    then_impl(ctx.vm, src, on_fulfilled, on_rejected)
}

/// `Promise.prototype.catch(onRejected)` — §27.5.5.1
/// Implemented as sugar for `then(undefined, onRejected)`.
pub(super) fn native_promise_prototype_catch(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let then = ctx
        .vm
        .get_property_val(this, ctx.vm.well_known.window_then)?;
    ctx.vm.call_value(
        then,
        this,
        &[
            JsValue::Undefined,
            args.first().copied().unwrap_or(JsValue::Undefined),
        ],
    )
}

/// PerformPromiseThen (ECMA-262 §27.5.5.4.1 steps 3–6) selects each handler
/// according to whether it is callable.
fn coerce_then_handler(
    ctx: &NativeContext<'_>,
    val: Option<JsValue>,
) -> Result<Option<ObjectId>, VmError> {
    let Some(v) = val else { return Ok(None) };
    let JsValue::Object(id) = v else {
        return Ok(None);
    };
    if ctx.get_object(id).kind.is_callable() {
        Ok(Some(id))
    } else {
        Ok(None)
    }
}

/// `queueMicrotask(callback)` — HTML §8.8.
///
/// Validates the callback is callable and appends a `Microtask::Callback`
/// to the VM queue.  Drain happens at the next microtask checkpoint (end
/// of `eval`, end of event listener invocation, etc.).
pub(super) fn native_queue_microtask(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let callback = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(func) = callback else {
        return Err(VmError::type_error(
            "queueMicrotask argument is not a function",
        ));
    };
    if !ctx.get_object(func).kind.is_callable() {
        return Err(VmError::type_error(
            "queueMicrotask argument is not a function",
        ));
    }
    #[cfg(feature = "engine")]
    ctx.vm.schedule_pending_notifications();
    ctx.vm
        .microtask_queue
        .push_back(Microtask::Callback { func });
    Ok(JsValue::Undefined)
}

/// Allocate the species capability before touching the source reaction lists.
pub(super) fn then_impl(
    vm: &mut VmInner,
    src: ObjectId,
    on_fulfilled: Option<ObjectId>,
    on_rejected: Option<ObjectId>,
) -> Result<JsValue, VmError> {
    let mut roots = vm.push_stack_scope();
    roots.stack.push(JsValue::Object(src));
    roots.stack.extend(
        on_fulfilled
            .into_iter()
            .chain(on_rejected)
            .map(JsValue::Object),
    );
    let ctor = super::natives_promise_capability::species(&mut roots, src)?;
    let (capability, target) = super::natives_promise_capability::capability(&mut roots, ctor)?;
    then_impl_internal(&mut roots, src, on_fulfilled, on_rejected, target)?;
    Ok(JsValue::Object(capability))
}

#[test]
fn a_thenable_that_resolves_to_itself_keeps_scheduling_jobs() {
    let mut vm = super::Vm::new();
    let script = crate::compiler::compile_script(
        "const t={then(r){r(t)}}; Promise.resolve(t)",
        super::CompileOptions::not_installed(),
    )
    .unwrap();
    vm.run_script(script).unwrap();
    // A checkpoint would never terminate. Bound only this test's dequeue.
    for _ in 0..16 {
        let task = vm.inner.microtask_queue.pop_front().unwrap();
        let Microtask::ResolveThenable {
            promise,
            receiver,
            then,
            script,
        } = task
        else {
            panic!("expected another thenable job")
        };
        assert_ne!(promise, receiver);
        vm.inner.current_microtask = Some(task);
        run_thenable(&mut vm.inner, promise, receiver, then, script);
        vm.inner.current_microtask = None;
        assert_eq!(vm.inner.microtask_queue.len(), 1);
    }
}
