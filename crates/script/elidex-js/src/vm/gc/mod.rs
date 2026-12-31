//! Tracing mark-and-sweep garbage collector for the elidex-js VM.
//!
//! Collects unreachable [`Object`](super::value::Object)s, [`Upvalue`]s and module records.
//! Strings, symbols, shapes, and compiled functions are permanent and not collected.
//!
//! ## Design
//!
//! - **Stop-the-world**: GC pauses all JS execution.
//! - **Bit-vector marks**: `Vec<u64>` cached on `VmInner` to avoid re-allocating.
//! - **Explicit work list**: `Vec<u32>` avoids deep recursion on the object graph.
//! - **Free functions for mark phase**: split borrow — mark bits are `&mut` while
//!   objects/upvalues/stack/frames are `&` (immutable).
//! - **IC invalidation**: after sweep, stale IC entries referencing collected
//!   objects are cleared.
//!
//! ## Module layout
//!
//! Split across this directory to keep each file under the project's
//! 1000-line convention; the natural seams of the GC pipeline give a
//! one-phase-per-file mapping:
//!
//! - [`mod@roots`] — root-set walker (`GcRoots` snapshot + `mark_roots`).
//! - `keepalive` — the keepalive-predicate seam: marks each non-Node
//!   `EventTarget` whose spec keepalive rule holds (engine-only).
//! - `modules` — which module records are kept (`ModuleMarker`).
//! - [`mod@trace`] — work-list closure walker (`trace_work_list`).
//! - [`mod@sweep`] — post-mark slot reclamation + IC invalidation.
//! - `prune` — post-sweep side-store prune (phase 4, `VmInner::prune_side_stores`;
//!   engine-only).
//! - [`mod@collect`] — `VmInner::collect_garbage` orchestrator.
//!
//! Bit-vector helpers, the single-object mark primitives and the
//! frame-level primitive ([`mark_frame`]) live in this file because both
//! halves of the mark phase consume them.
//!
//! ## Future evolution
//!
//! 1. Generational GC (nursery + semi-space scavenger)
//! 2. Incremental marking (write barriers via `PropertyStorage` access points)
//! 3. Lazy sweeping + selective compaction
//! 4. Concurrent marking (separate thread)

mod collect;
#[cfg(feature = "engine")]
mod cssom;
#[cfg(feature = "engine")]
mod keepalive;
mod modules;
#[cfg(feature = "engine")]
mod prune;
mod roots;
mod sweep;
mod trace;
mod weak;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_root_coverage;

use super::coroutine_types::{FrameCompletion, ReactionOwner, ReactionTarget};
use super::frame::{CallFrame, FrameKind, HandlerEntry, ThisEnvEdge, Upvalue, UpvalueState};
use super::value::{CallMode, FuncId, JsValue, ObjectId, UpvalueId};
use modules::ModuleMarker;

// ---------------------------------------------------------------------------
// Bit-vector helpers
// ---------------------------------------------------------------------------

#[inline]
pub(super) fn bit_set(words: &mut [u64], idx: u32) {
    let (word, bit) = (idx as usize / 64, u64::from(idx) % 64);
    if word < words.len() {
        words[word] |= 1u64 << bit;
    }
}

#[inline]
pub(super) fn bit_get(words: &[u64], idx: u32) -> bool {
    let (word, bit) = (idx as usize / 64, u64::from(idx) % 64);
    word < words.len() && (words[word] & (1u64 << bit)) != 0
}

pub(super) fn resize_marks(marks: &mut Vec<u64>, capacity: usize) {
    let needed = capacity.div_ceil(64);
    if marks.len() < needed {
        marks.resize(needed, 0);
    }
}

pub(super) fn clear_marks(marks: &mut [u64]) {
    marks.fill(0);
}

// ---------------------------------------------------------------------------
// Mark phase (free functions for split borrow)
// ---------------------------------------------------------------------------

/// Mark a JsValue: if it's an Object, enqueue for tracing.
#[inline]
pub(super) fn mark_value(val: JsValue, obj_marks: &mut [u64], work: &mut Vec<u32>) {
    if let JsValue::Object(id) = val {
        mark_object(id, obj_marks, work);
    }
    // BigInts, strings, symbols are permanent (pooled) — no tracing needed.
}

/// Mark an ObjectId as live and enqueue it for tracing (if not already marked).
#[inline]
pub(super) fn mark_object(id: ObjectId, obj_marks: &mut [u64], work: &mut Vec<u32>) {
    let idx = id.0;
    if !bit_get(obj_marks, idx) {
        bit_set(obj_marks, idx);
        work.push(idx);
    }
}

/// Mark the ids a promise reaction's target holds: the derived capability,
/// or the internal owner (plan P0a-1 §5.5).  Called from the queued-reaction
/// root (`roots.rs`) and a pending promise's reaction lists (`trace.rs`).
/// The matches are exhaustive with no wildcard, so a new target or owner
/// variant does not compile without an arm.
pub(super) fn mark_reaction_target(
    target: ReactionTarget,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    match target {
        ReactionTarget::Capability(cap) | ReactionTarget::Custom(cap) => {
            mark_object(cap, obj_marks, work);
        }
        ReactionTarget::Internal(owner) => match owner {
            ReactionOwner::AsyncFunction { gen } => mark_object(gen, obj_marks, work),
            ReactionOwner::Promise(p) => mark_object(p, obj_marks, work),
            #[cfg(feature = "engine")]
            ReactionOwner::Stream(stream_id) => mark_object(stream_id, obj_marks, work),
        },
    }
}

/// Mark an Upvalue as live and trace its closed-over value.
#[inline]
pub(super) fn mark_upvalue(
    uv_id: UpvalueId,
    upvalues: &[Upvalue],
    uv_marks: &mut [u64],
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    let idx = uv_id.0;
    if !bit_get(uv_marks, idx) {
        bit_set(uv_marks, idx);
        // Open upvalues reference the stack (already a root).
        // Closed upvalues hold a JsValue that needs marking.
        if let UpvalueState::Closed(val) = upvalues[idx as usize].state {
            mark_value(val, obj_marks, work);
        }
    }
}

/// Mark every GC handle a stored [`CallFrame`] holds.
///
/// Implements no abstract operation; it answers to ECMA-262 §9.9.2 Liveness
/// (with §9.9.1 Objectives): the spec does not require a field to be marked
/// (Note 5: presence of an object or a symbol in a field, an internal slot,
/// or a property does not imply that the value is live), and Note 6 says
/// engines use conservative approximations such as reachability.  Marking
/// every handle field of a frame is that approximation.  The hard requirement
/// is the engine's own soundness, separate from the spec: sweeping an object
/// a frame still holds frees its `ObjectId` for reuse while the frame still
/// reads it, a use-after-free; so every handle a frame holds stays marked.
/// This is the one enumeration for a frame in either storage residency: a
/// live frame on `VmInner::frames` ([`roots`]'s step (b)) and a suspended
/// frame inside a `Generator`'s `SuspendedFrame` ([`trace`]'s `Generator`
/// arm).
///
/// Completeness is compiler-checked: `CallFrame` and `HandlerEntry` are
/// destructured without `..`, `FrameKind`, `CallMode` and `FrameCompletion`
/// are matched without a wildcard, and every untraced field has its type
/// pinned (`let _: &T = field;`), so adding, removing or retyping a field
/// fails to compile here until it is classified.
fn mark_frame(
    frame: &CallFrame,
    upvalues: &[Upvalue],
    uv_marks: &mut [u64],
    obj_marks: &mut [u64],
    modules: &mut ModuleMarker<'_>,
    work: &mut Vec<u32>,
) {
    let CallFrame {
        upvalue_ids,
        local_upvalue_ids,
        shared_upvalues,
        this_env,
        actual_args,
        new_instance,
        mode,
        home_class,
        generator,
        exception_handlers,
        kind,
        func_id,
        module,
        ip,
        base,
        tdz_bits,
        tdz_overflow,
        cleanup_base,
    } = frame;
    // Untraced: no GC handle in these types (permanent / plain data).  Each
    // type is pinned here.
    let _: &FuncId = func_id;
    let _: &usize = ip;
    let _: &usize = base;
    let _: &u64 = tdz_bits;
    #[allow(clippy::borrowed_box)] // pin the exact type; `&[u64]` would accept any slice deref
    let _: &Box<[u64]> = tdz_overflow;
    let _: &usize = cleanup_base;
    let _: &FrameKind = kind;
    match kind {
        FrameKind::Eval | FrameKind::Function => {}
    }
    if let Some(module) = module {
        modules.mark(*module);
    }
    for entry in exception_handlers {
        match entry {
            HandlerEntry::Protected {
                catch_ip,
                finally_ip,
                stack_depth,
            } => {
                let _: &Option<u32> = catch_ip;
                let _: &Option<u32> = finally_ip;
                let _: &usize = stack_depth;
            }
            HandlerEntry::Finally(
                FrameCompletion::Normal(v)
                | FrameCompletion::Return(v)
                | FrameCompletion::Throw(v, _),
            ) => mark_value(*v, obj_marks, work),
        }
    }

    match this_env.gc_edge() {
        ThisEnvEdge::Value(v) => mark_value(v, obj_marks, work),
        ThisEnvEdge::Cell(id) => mark_object(id.object_id(), obj_marks, work),
        ThisEnvEdge::Nothing => {}
    }
    for &uv_id in upvalue_ids.iter() {
        mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
    }
    for &uv_id in local_upvalue_ids
        .iter()
        .chain(shared_upvalues.iter().flatten())
    {
        mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
    }
    if let Some(args) = actual_args {
        for &val in args {
            mark_value(val, obj_marks, work);
        }
    }
    if let Some(id) = new_instance {
        mark_object(*id, obj_marks, work);
    }
    match mode {
        CallMode::Call => {}
        CallMode::Construct { new_target } => mark_object(*new_target, obj_marks, work),
    }
    if let Some(id) = home_class {
        mark_object(*id, obj_marks, work);
    }
    if let Some(id) = generator {
        mark_object(*id, obj_marks, work);
    }
}
