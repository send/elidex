//! The Promise reaction seam: registering a reaction ([`then_impl_internal`],
//! [`subscribe_then`]), running a queued reaction job ([`run_reaction`]) and
//! settling the owner of an internal reaction whose handler call failed
//! ([`fail_reaction_owner`], D-16).
//!
//! Split out of `natives_promise` under the 1000-line touch-time rule
//! (PM 1227); a pure move.  The state machine the job settles
//! (`settle_promise` & co.), the microtask drain that calls it and the
//! user-visible `.then` entry stay in `natives_promise`.

use super::natives_promise::{
    enqueue_reaction, reject_capability, reject_with_error, settle_promise, settle_promise_gated,
    Settle,
};
use super::value::{
    JsValue, ObjectId, ObjectKind, PromiseStatus, Reaction, ReactionKind, ReactionOwner,
    ReactionTarget, ThrowScript, VmError,
};
use super::VmInner;

/// Execute a single PromiseReaction (ECMA-262 NewPromiseReactionJob).
///
/// - If the reaction has a handler, call `handler(resolution)`:
///   - success ⇒ resolve a `Capability` target with the return value; an
///     `Internal` target's handler settles its owner itself, and its
///     result is discarded
///   - failure (a throw, or any other `Err` such as the call's own
///     entry check) ⇒ reject a `Capability` target with the thrown value
///     (step 1.h.i); an `Internal` target's owner is settled on its own
///     channel by [`fail_reaction_owner`]
/// - No handler ⇒ propagate the resolution directly: Fulfill-kind
///   resolves the capability; Reject-kind rejects it (spec default
///   passthrough behaviour).
pub(super) fn run_reaction(
    vm: &mut VmInner,
    kind: ReactionKind,
    handler: Option<ObjectId>,
    target: ReactionTarget,
    resolution: JsValue,
    script: ThrowScript,
) {
    if let ReactionTarget::Custom(record) = target {
        let ObjectKind::PromiseCapability {
            resolve, reject, ..
        } = vm.get_object(record).kind
        else {
            unreachable!()
        };
        let settle = |vm: &mut VmInner, callback, value| {
            vm.call(callback, JsValue::Undefined, &[value]).map(drop)
        };
        let settled = match handler {
            Some(id) => match vm.call_job_callback(id, JsValue::Undefined, &[resolution], script) {
                Ok(v) => settle(vm, resolve, v),
                Err(e) => reject_capability(vm, reject, &e),
            },
            None if kind == ReactionKind::Reject => settle(vm, reject, resolution),
            None => settle(vm, resolve, resolution),
        };
        if let Err(e) = settled {
            vm.report_exception("JS Promise Reaction Error", &e);
        }
        return;
    }
    let Some(handler) = handler else {
        // §27.5.2.1 steps 1.d/h/i. Even the identity result can now be a thenable.
        if let ReactionTarget::Capability(cap) = target {
            let _ = settle_promise_gated(vm, cap, kind == ReactionKind::Reject, resolution);
        }
        return;
    };
    match vm.call_job_callback(handler, JsValue::Undefined, &[resolution], script) {
        Ok(value) => {
            if let ReactionTarget::Capability(cap) = target {
                let _ = settle_promise(vm, cap, false, value);
            }
        }
        Err(e) => match target {
            ReactionTarget::Capability(cap) => {
                let _ = reject_with_error(vm, cap, &e);
            }
            ReactionTarget::Custom(_) => unreachable!(),
            ReactionTarget::Internal(owner) => fail_reaction_owner(vm, owner, &e),
        },
    }
}

/// Settle the owner of an internal reaction whose handler call failed
/// (plan P0a-1 §5.5, D-16) on its own channel, running no script:
///
/// - `AsyncFunction { gen }` rejects `gen`'s wrapper through
///   [`super::natives_generator::reject_async_wrapper`], the function
///   `drive_async_coroutine`'s `Err` arm also calls; the generator stays
///   suspended.
/// - `Promise(p)` rejects `p` through [`reject_with_error`], so the
///   resolver pair's `promiseOrEmpty` record (CreateResolvingFunctions
///   step 1) is honoured.
/// - `Stream(id)` errors the stream through
///   `host::readable_stream::fail_step`.
///
/// The spec asserts an internal handler cannot fail (NewPromiseReactionJob
/// step 1.f.i "Assert: handlerResult is not an abrupt completion"); the
/// failure routed here is a VM-defined resource limit.
///
/// Every arm returns its gate's answer.  On [`Settle::AlreadyFinal`] the
/// owner was already final and its state stays as it is; the error is then
/// reported through [`VmInner::report_exception`] instead of dropped.  The branch is the gate's answer, not a list of owner states.
/// elidex-internal routing, no spec counterpart (§5.6).
fn fail_reaction_owner(vm: &mut VmInner, owner: ReactionOwner, error: &VmError) {
    let answer = match owner {
        ReactionOwner::AsyncFunction { gen } => {
            super::natives_generator::reject_async_wrapper(vm, gen, error)
        }
        ReactionOwner::Promise(p) => reject_with_error(vm, p, error),
        #[cfg(feature = "engine")]
        ReactionOwner::Stream(stream_id) => {
            let reason = vm.vm_error_to_thrown(error);
            super::host::readable_stream::fail_step(vm, stream_id, reason)
        }
    };
    match answer {
        Settle::Applied => {}
        Settle::AlreadyFinal => {
            vm.report_exception("JS Promise Reaction Error", error);
        }
    }
}

/// Thin wrapper around [`then_impl`](super::natives_promise::then_impl) for internal callers that already
/// hold the fulfil/reject handler ObjectIds (the async-function driver's
/// continuations, the stream start / pull / cancel steps).  Skips the
/// derived-promise allocation — the internal handlers settle their owner
/// directly, so the capability would be immediately unreachable anyway —
/// and names `owner`, which a failed handler call settles
/// ([`fail_reaction_owner`]).
pub(super) fn subscribe_then(
    vm: &mut VmInner,
    src: ObjectId,
    on_fulfilled: ObjectId,
    on_rejected: ObjectId,
    owner: ReactionOwner,
) {
    // `then_impl_internal` only errors if the src isn't a Promise;
    // callers here are expected to have verified that already.
    let _ = then_impl_internal(
        vm,
        src,
        Some(on_fulfilled),
        Some(on_rejected),
        ReactionTarget::Internal(owner),
    );
}

/// Internal entry: registers reactions against `src` with `target`, where
/// each reaction's outcome goes.  A [`ReactionTarget::Capability`] is a
/// derived Promise that settles on each reaction's result; a
/// [`ReactionTarget::Internal`] elides that wasted allocation for internal
/// subscribers (async driver continuations, stream steps, Promise
/// combinator reactions with intrinsic outer and child capabilities),
/// and names the owner a failed handler call settles.
///
/// The capability-bearing path is the user-visible `.then` / `.catch` /
/// `.finally`; those go through [`then_impl`](super::natives_promise::then_impl).
pub(super) fn then_impl_internal(
    vm: &mut VmInner,
    src: ObjectId,
    on_fulfilled: Option<ObjectId>,
    on_rejected: Option<ObjectId>,
    target: ReactionTarget,
) -> Result<(), VmError> {
    let [fulfill_script, reject_script] = vm.job_script_for([on_fulfilled, on_rejected]);
    let fulfill_r = Reaction {
        kind: ReactionKind::Fulfill,
        handler: on_fulfilled,
        target,
        script: fulfill_script,
    };
    let reject_r = Reaction {
        kind: ReactionKind::Reject,
        handler: on_rejected,
        target,
        script: reject_script,
    };

    // Inspect the source promise's status; if still Pending, attach
    // reactions.  Otherwise queue the matching reaction immediately so that
    // `.then` on an already-settled promise still fires asynchronously.
    let (status, resolution, was_handled) = {
        let ObjectKind::Promise(state) = &mut vm.get_object_mut(src).kind else {
            unreachable!("then_impl_internal caller verified Promise kind");
        };
        // ECMA-262 §27.5.5.4.1 PerformPromiseThen step 12: handled, also without
        // a rejection handler.  The rejection then passes to the derived
        // promise, which is reported in its place.
        let was_handled = std::mem::replace(&mut state.handled, true);
        match state.status {
            PromiseStatus::Pending => {
                state.fulfill_reactions.push(fulfill_r);
                state.reject_reactions.push(reject_r);
                (PromiseStatus::Pending, JsValue::Undefined, was_handled)
            }
            other => (other, state.result, was_handled),
        }
    };
    match status {
        PromiseStatus::Fulfilled => enqueue_reaction(vm, fulfill_r, resolution),
        PromiseStatus::Rejected => {
            // PerformPromiseThen 11.3.
            if !was_handled {
                track_handled(vm, src);
            }
            enqueue_reaction(vm, reject_r, resolution);
        }
        PromiseStatus::Pending => {}
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// How often this thread has told the tracker "handle".
    pub(crate) static HANDLE_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// HTML §8.1.6.4 *HostPromiseRejectionTracker*, "handle": a promise that was
/// reported as rejected leaves the outstanding weak set and its event is queued,
/// unless the muted errors of the active script are true (step 2).
fn track_handled(vm: &mut VmInner, promise: ObjectId) {
    #[cfg(test)]
    HANDLE_CALLS.with(|calls| calls.set(calls.get() + 1));
    if !vm.has_muted_errors(vm.active_script()) && vm.outstanding_rejections.remove(&promise) {
        #[cfg(feature = "engine")]
        vm.queue_task(super::host::pending_tasks::PendingTask::RejectionHandled { promise });
    }
}
