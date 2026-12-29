//! Runtime state types for Promise / Generator / async-function coroutines.
//!
//! Referenced by `ObjectKind` variants in `value.rs`, by the coroutine
//! dispatch paths (`dispatch.rs` / `interpreter_call.rs`), and by the
//! implementation modules (`natives_promise`, `natives_promise_combinator`,
//! `natives_generator`).  `value.rs` re-exports everything here so
//! external `vm::value::X` paths continue to work.

use super::frame::CallFrame;
use super::value::{JsValue, ObjectId, ThrowScript, UpvalueId};

/// `[[GeneratorState]]` internal slot.  Tracks where in its lifecycle the
/// generator is, so `.next()` can reject invalid re-entry (running into
/// yourself).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorStatus {
    /// Just created, body hasn't started.  First `.next()` enters the body.
    SuspendedStart,
    /// Paused at a `yield` expression.  Next `.next(arg)` pushes `arg` as
    /// the value of that `yield`.
    SuspendedYield,
    /// Paused at yield*. Forward the next completion to the delegate
    /// and expose its original iterator result to the caller.
    SuspendedDelegate,
    /// Currently executing body.  Re-entering via `.next()` throws TypeError.
    Running,
    /// Body returned or threw.  Subsequent `.next()` returns
    /// `{value: undefined, done: true}`.
    Completed,
}

/// Runtime state of a Generator object.  The inactive-phase frame state
/// (when `status != Running`) lives in `suspended`.
///
/// Async functions share this type: they're generators whose yielded
/// values are awaited Promises and whose completion settles an outer
/// wrapper Promise.  `wrapper` is `Some(promise_id)` for async
/// coroutines and `None` for user-visible generators.
pub struct GeneratorState {
    pub status: GeneratorStatus,
    pub suspended: Option<SuspendedFrame>,
    pub wrapper: Option<ObjectId>,
}

/// ECMA-262 §6.2.4. A resumption passed to a generator, or the completion
/// saved by an active finally (§14.15.3). Normal entry to finally uses
/// undefined here; script completion values are tracked independently.
/// The script beside a thrown value is set in a saved completion, and not in a
/// resumption: that value is thrown anew, by the coroutine.
#[derive(Clone, Copy, Debug)]
pub enum FrameCompletion {
    Normal(JsValue),
    Return(JsValue),
    Throw(JsValue, ThrowScript),
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<FrameCompletion>() == 24);

/// Saved state of a generator's call frame while the generator is paused.
///
/// `frame` is the original [`CallFrame`] moved out of `VmInner::frames`;
/// on resume it goes back, after rebasing `base`, `cleanup_base`, handler
/// stack depths, and any open upvalues pointing at this frame (stored in
/// `upvalue_slots`).  `stack_slice` is the portion of `VmInner::stack`
/// from `frame.base` up to `yield`'s pop point.
pub struct SuspendedFrame {
    pub frame: CallFrame,
    pub stack_slice: Vec<JsValue>,
    /// `(upvalue id, local slot)` pairs for every open upvalue that was
    /// referring to this frame's locals when the yield ran.  On save the
    /// upvalue is temporarily `Closed(value)`; on resume we write the
    /// closed value back into the stack slot and reopen.
    pub upvalue_slots: Vec<(UpvalueId, u16)>,
}

/// Shared VM state for the Promise combinators
/// (ECMA-262 §27.5.4). `values` doubles
/// as the output array for `all`/`allSettled` and as the rejection-reasons
/// array for `any`; a single field keeps the variant compact.
pub struct PromiseCombinatorState {
    pub kind: CombinatorKind,
    /// Custom capability record or intrinsic result promise.
    pub capability: ObjectId,
    pub resolve: ObjectId,
    pub reject: ObjectId,
    pub values: Vec<JsValue>,
    /// The initial count belongs to the open iterator.
    pub remaining: u32,
    /// The iterator and every contributing element completed.
    pub settled: bool,
}

/// Which combinator this state serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombinatorKind {
    All,
    AllSettled,
    Any,
    Race,
}

/// A per-item combinator callback.  Inline `state: ObjectId` + `index` keep
/// allocation O(1) per input, and the enum tag selects the semantic.
#[derive(Clone, Copy, Debug)]
pub enum PromiseCombinatorStep {
    /// `all`: fulfill → `values[index] = value`, dec counter, maybe resolve.
    AllFulfill { state: ObjectId, index: u32 },
    /// `allSettled`: fulfill → build `{status:'fulfilled', value}` at index.
    AllSettledFulfill { state: ObjectId, index: u32 },
    /// `allSettled`: reject → build `{status:'rejected', reason}` at index.
    AllSettledReject { state: ObjectId, index: u32 },
    /// `any`: reject → store reason at index; last reject constructs
    /// AggregateError.
    AnyReject { state: ObjectId, index: u32 },
}

/// State of a Promise (ECMA-262 §27.5.6).
///
/// - `status` is the `[[PromiseState]]` internal slot.
/// - `result` is the `[[PromiseResult]]` (fulfilment value or rejection reason).
/// - `fulfill_reactions` / `reject_reactions` are appended by `.then()` while
///   the promise is Pending, and drained (queued as microtasks) on settle.
///   The lists are emptied on settle so they cannot hold GC roots beyond
///   that point.
/// - `handled` tracks whether a reject reaction has been attached — the
///   end-of-microtask-drain scan in `natives_promise` uses it to decide
///   whether to emit an unhandled-rejection warning.
/// - `already_resolved` models CreateResolvingFunctions' `promiseOrEmpty`
///   record (step 1) shared by the resolve/reject pair: once the first
///   resolver call fires, all later calls become no-ops — even if the
///   status is still `Pending` because we adopted a pending thenable.
pub struct PromiseState {
    pub status: PromiseStatus,
    pub result: JsValue,
    pub fulfill_reactions: Vec<Reaction>,
    pub reject_reactions: Vec<Reaction>,
    pub handled: bool,
    pub already_resolved: bool,
}

/// `[[PromiseState]]` (ECMA-262 §27.5.6, Properties of Promise Instances).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromiseStatus {
    Pending,
    Fulfilled,
    Rejected,
}

/// Which side of a reaction this is: the fulfill handler or the reject handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionKind {
    Fulfill,
    Reject,
}

/// A PromiseReaction Record (ECMA-262 §27.5.1.2).
///
/// - `handler` is the user callback; `None` indicates the default passthrough
///   (identity for Fulfill, rethrow for Reject) used when `.then()` omits an
///   argument.
/// - `target` is where the reaction's outcome goes: the derived promise
///   (`Capability`), or, for an internal subscriber that observes no
///   derived promise, the owner a failed handler call settles (`Internal`).
/// - `script` is what `VmInner::job_script_for` keeps for `handler`.
#[derive(Clone, Copy, Debug)]
pub struct Reaction {
    pub kind: ReactionKind,
    pub handler: Option<ObjectId>,
    pub target: ReactionTarget,
    pub script: ThrowScript,
}

const _: () = assert!(size_of::<Reaction>() == 24);

/// Where a promise reaction's outcome goes (plan P0a-1 §5.5).  There is no
/// "no target" value: every subscription states where a failed handler call
/// goes, so a new internal subscriber does not compile until it names its
/// owner.
///
/// `Capability` is the PromiseReaction Record's \[\[Capability\]\] (ECMA-262
/// NewPromiseReactionJob step 1.a; an abrupt handler completion rejects it
/// at step 1.h.i).  `Internal` has no spec counterpart: it stands where the
/// spec has no capability (Await step 7, NewPromiseReactionJob step 1.f) or
/// a derived one elidex omits (the stream start / pull steps, the
/// combinator steps with intrinsic outer and child capabilities).
/// The spec asserts an internal handler cannot fail (NewPromiseReactionJob
/// step 1.f.i "Assert: handlerResult is not an abrupt completion"); a failed
/// internal handler call here is a VM-defined resource limit.
#[derive(Clone, Copy, Debug)]
pub enum ReactionTarget {
    /// The derived promise the reaction settles with the handler's result.
    Capability(ObjectId),
    /// Public NewPromiseCapability with arbitrary constructor callbacks.
    Custom(ObjectId),
    /// An internal subscriber: the handler settles its owner itself; a
    /// failed handler call settles `owner` on its own channel
    /// (`natives_promise_reaction::fail_reaction_owner`).
    Internal(ReactionOwner),
}

/// The owner of an internal subscription: where a failed handler call goes
/// (plan P0a-1 §5.5's table).  elidex-internal, no spec counterpart: the
/// destination is the principle's choice per owner, except the cancel
/// promise's rejection (Streams ReadableStreamCancel step 8, spec-exact).
#[derive(Clone, Copy, Debug)]
pub enum ReactionOwner {
    /// The async-function driver: `gen` is the coroutine, whose wrapper is
    /// rejected (AsyncBlockStart step 1.h's channel).
    AsyncFunction { gen: ObjectId },
    /// A promise rejected on failure: the promise `ReadableStream.cancel()`
    /// returned, or a combinator's result promise.
    Promise(ObjectId),
    /// A `ReadableStream` whose start or pull step failed; errored through
    /// `host::readable_stream::fail_step`.
    #[cfg(feature = "engine")]
    Stream(ObjectId),
}
