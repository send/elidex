//! The Promise reaction seam: registering a reaction ([`then_impl_internal`],
//! [`subscribe_then`]), running a queued reaction job ([`run_reaction`]) and
//! settling the owner of an internal reaction whose handler call failed
//! ([`fail_reaction_owner`], D-16).
//!
//! Split out of `natives_promise` under the 1000-line touch-time rule
//! (PM 1227); a pure move.  The state machine the job settles
//! (`settle_promise` & co.), the microtask drain that calls it and the
//! user-visible `.then` entry stay in `natives_promise`.

use super::natives_promise::{enqueue_reaction, settle_promise, settle_promise_gated, Settle};
use super::value::{
    JsValue, ObjectId, ObjectKind, PromiseStatus, Reaction, ReactionKind, ReactionOwner,
    ReactionTarget, VmError,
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
) {
    if let ReactionTarget::Custom(record) = target {
        let ObjectKind::PromiseCapability {
            resolve,
            reject,
            combinator,
            ..
        } = vm.get_object(record).kind
        else {
            unreachable!()
        };
        let (callback, value) = match handler {
            Some(id) => match vm.call(id, JsValue::Undefined, &[resolution]) {
                Ok(v) => (resolve, v),
                Err(e) => {
                    if let Some(owner) = combinator.filter(|_| e.is_resource_limit()) {
                        fail_reaction_owner(vm, ReactionOwner::Promise(owner), &e);
                        return;
                    }
                    (reject, vm.vm_error_to_thrown(&e))
                }
            },
            None if kind == ReactionKind::Reject => (reject, resolution),
            None => (resolve, resolution),
        };
        if let Err(e) = vm.call(callback, JsValue::Undefined, &[value]) {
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
    match vm.call(handler, JsValue::Undefined, &[resolution]) {
        Ok(value) => {
            if let ReactionTarget::Capability(cap) = target {
                let _ = settle_promise(vm, cap, false, value);
            }
        }
        Err(e) => match target {
            ReactionTarget::Capability(cap) => {
                let thrown = vm.vm_error_to_thrown(&e);
                let _ = settle_promise(vm, cap, true, thrown);
            }
            ReactionTarget::Custom(_) => unreachable!(),
            ReactionTarget::Internal(owner) => fail_reaction_owner(vm, owner, &e),
        },
    }
}

/// Settle the owner of an internal reaction whose handler call failed
/// (plan P0a-1 §5.5, D-16).  Materialises the error once and settles the
/// owner on its own channel, running no script:
///
/// - `AsyncFunction { gen }` rejects `gen`'s wrapper through
///   [`super::natives_generator::reject_async_wrapper`], the function
///   `drive_async_coroutine`'s `Err` arm also calls; the generator stays
///   suspended.
/// - `Promise(p)` rejects `p` through [`settle_promise_gated`], so the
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
    let reason = vm.vm_error_to_thrown(error);
    let answer = match owner {
        ReactionOwner::AsyncFunction { gen } => {
            super::natives_generator::reject_async_wrapper(vm, gen, reason)
        }
        ReactionOwner::Promise(p) => settle_promise_gated(vm, p, true, reason),
        #[cfg(feature = "engine")]
        ReactionOwner::Stream(stream_id) => {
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
    let fulfill_r = Reaction {
        kind: ReactionKind::Fulfill,
        handler: on_fulfilled,
        target,
    };
    let reject_r = Reaction {
        kind: ReactionKind::Reject,
        handler: on_rejected,
        target,
    };

    // Inspect the source promise's status; if still Pending, attach
    // reactions.  Otherwise queue the matching reaction immediately so that
    // `.then` on an already-settled promise still fires asynchronously.
    // HTML §8.1.6.4: only the first subscription after notification
    // removes the promise from the outstanding weak set.
    if vm.outstanding_rejections.remove(&src) {
        #[cfg(feature = "engine")]
        vm.queue_task(super::host::pending_tasks::PendingTask::RejectionHandled { promise: src });
    }
    let (status, resolution) = {
        let ObjectKind::Promise(state) = &mut vm.get_object_mut(src).kind else {
            unreachable!("then_impl_internal caller verified Promise kind");
        };
        // ECMA-262 §27.5.5.4.1 PerformPromiseThen step 12: handled, also without
        // a rejection handler.  The rejection then passes to the derived
        // promise, which is reported in its place.
        state.handled = true;
        match state.status {
            PromiseStatus::Pending => {
                state.fulfill_reactions.push(fulfill_r);
                state.reject_reactions.push(reject_r);
                (PromiseStatus::Pending, JsValue::Undefined)
            }
            other => (other, state.result),
        }
    };
    match status {
        PromiseStatus::Fulfilled => enqueue_reaction(vm, fulfill_r, resolution),
        PromiseStatus::Rejected => enqueue_reaction(vm, reject_r, resolution),
        PromiseStatus::Pending => {}
    }
    Ok(())
}
