//! The state of a coroutine that is not running.

use super::super::coroutine_types::GeneratorStatus;
use super::super::frame::CallFrame;
use super::super::value::{JsValue, ObjectId, UpvalueId};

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
