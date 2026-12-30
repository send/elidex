//! The resource-limit checks (P0a-1 §4.2 / §4.3,
//! `docs/plans/2026-11-vm-stack-safety-guard-p0a1.md`) and its test-only
//! injection (§4.4).
//!
//! [`check_entry`] is the one check site of the four VM entries
//! ([`EntryKind`]): each entry calls it as its first statement (CP-3a after
//! its argument coercions) and propagates its error.  There is no wrapper and
//! no rewrite of the entry's result.  For the entries into the interpreter it
//! asks [`crate::stack_guard`] for room on the Rust stack.  The wasm entries
//! need a larger reserve, which depends on wasmtime's own limit; that check is
//! not there yet (`#11-vm-call-depth-guard`, plan PR-1b).
//!
//! [`check_frame`] is asked where a frame that stays is pushed:
//! `push_js_call_frame`, `call_internal` and, for a generator or async
//! function, `resume_generator`.  It limits the number of frames
//! ([`MAX_JS_FRAMES`]) and the length of the value stack
//! ([`MAX_STACK_SLOTS`]), which calls from JS to JS grow without taking any
//! Rust stack (`docs/plans/2026-12-vm-frame-depth-limit.md`).
//!
//! # Test-only injection
//!
//! `inject` arms one failure: the n-th check of one `CheckKind` on the
//! current thread fails with C-1's kind ([`VmError::resource_limit`], or
//! [`CompileErrorKind::ResourceLimit`](crate::compiler::CompileErrorKind::ResourceLimit) for `CheckKind::Compile`).  `CheckKind::Frame` is the
//! question of [`check_frame`].  The rules:
//!
//! - **Per thread.**  The state is a thread-local, so tests running on
//!   parallel threads never see each other's injection.
//! - **One guard at a time.**  Arming while an `Armed` guard is alive (its
//!   injection armed or already fired) panics: dropping the first guard would
//!   otherwise disarm the second's injection.  `n` counts from the arming,
//!   starting at 1; `n == 0` panics.
//! - **Disarms after firing.**  The n-th check fails once; every later check
//!   passes.  `Armed::fired` reports whether it fired.
//! - **Scoped, so nothing leaks.**  `inject` returns an `Armed` guard;
//!   dropping it (at the end of the test, or by unwinding from a failed
//!   assertion) disarms and forgets the fired flag, so a later test on the
//!   same thread (`--test-threads=1`) starts clean.  `count` restores its
//!   state on exit the same way.
//! - **Counting.**  `count` runs a body and returns how many checks of a
//!   kind it performed, so a cell can derive `n` from a dry run of the same
//!   body; the frame cells assert the count as a literal instead.  Counting and an armed injection are
//!   independent; counts do not nest.
//!
//! The boundary hooks (`compile_hook`, `hook`) sit at the entry of
//! `compile_script`, `parse_json_str`, `stringify_for_structured_shortcut` and
//! `dispatch_vm_simple_event`, each as one `#[cfg(test)]`-attributed statement.
//! They are not production probe sites.

use super::value::VmError;
#[cfg(test)]
use crate::compiler::{CompileError, CompileStep};

/// The four VM entries that carry a choke-point check (P0a-1 §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    /// CP-1: `VmInner::with_call_mode`.
    Call,
    /// CP-2: `VmInner::resume_generator`.
    Resume,
    /// CP-3a: `call_wasm_exported_function`.  Its callers are behind
    /// `engine`, like the wasm host module.
    #[cfg_attr(not(feature = "engine"), allow(dead_code))]
    WasmCall,
    /// CP-3b: `instantiate_module`.  Its callers are behind `engine`.
    #[cfg_attr(not(feature = "engine"), allow(dead_code))]
    WasmInstantiate,
}

/// The one check site of the four entries (P0a-1 §4.2): fails when the Rust
/// stack has too little room left for the entry.
#[inline]
pub(crate) fn check_entry(kind: EntryKind) -> Result<(), VmError> {
    #[cfg(test)]
    hook(CheckKind::Entry(kind))?;
    match kind {
        EntryKind::Call | EntryKind::Resume => {
            crate::stack_guard::ensure_stack().map_err(|_| VmError::resource_limit())
        }
        EntryKind::WasmCall | EntryKind::WasmInstantiate => Ok(()),
    }
}

/// The most JS frames there can be.  VM-defined: ECMA-262 limits no program.
pub(crate) const MAX_JS_FRAMES: usize = 1 << 16;

/// The length of the value stack at which no more frame is pushed.  A frame's
/// locals and operands, and what a native keeps across a call into JS, are on
/// it.  VM-defined.
pub(crate) const MAX_STACK_SLOTS: usize = 1 << 24;

/// Asked before one more frame is pushed, with the number of frames and the
/// length of the value stack as they are before the push.
#[inline]
pub(crate) fn check_frame(frames: usize, slots: usize) -> Result<(), VmError> {
    #[cfg(test)]
    hook(CheckKind::Frame)?;
    #[cfg(not(test))]
    let max_slots = MAX_STACK_SLOTS;
    #[cfg(test)]
    let max_slots = slot_limit();
    if frames >= MAX_JS_FRAMES || slots >= max_slots {
        return Err(frame_refused());
    }
    Ok(())
}

#[cold]
fn frame_refused() -> VmError {
    VmError::resource_limit()
}

#[cfg(test)]
pub(crate) use injection::*;

#[cfg(test)]
mod injection {
    use std::cell::{Cell, RefCell};
    use std::marker::PhantomData;

    use super::{CompileError, CompileStep, EntryKind, VmError, MAX_STACK_SLOTS};

    /// A kind of check: one of the four entries, one of the four boundary
    /// hooks, a step of the compiler, or the question before a frame.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum CheckKind {
        Entry(EntryKind),
        /// The entry of `compile_script`.
        Compile,
        /// A step of the compiler's recursion.
        CompileStep(CompileStep),
        /// The entry of `parse_json_str`.
        JsonParse,
        /// The entry of `stringify_for_structured_shortcut`.
        JsonStringify,
        /// The entry of `dispatch_vm_simple_event`.
        SimpleEventDispatch,
        /// [`check_frame`](super::check_frame).
        Frame,
    }

    /// Where an injected failure lands: the n-th check (from 1, counted from
    /// the arming) of that kind on this thread.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum InjectAt {
        Entry(EntryKind, u32),
        Compile(u32),
        CompileStep(CompileStep, u32),
        // Armed by the consumer slices' cells (P0b; P0a-1 §4.4).
        #[allow(dead_code)]
        JsonParse(u32),
        // Armed by the consumer slices' cells (P0b; P0a-1 §4.4).
        #[allow(dead_code)]
        JsonStringify(u32),
        // Its hook and its cell are behind `engine`.
        #[cfg_attr(not(feature = "engine"), allow(dead_code))]
        SimpleEventDispatch(u32),
        Frame(u32),
    }

    impl InjectAt {
        fn split(self) -> (CheckKind, u32) {
            match self {
                Self::Entry(k, n) => (CheckKind::Entry(k), n),
                Self::Compile(n) => (CheckKind::Compile, n),
                Self::CompileStep(k, n) => (CheckKind::CompileStep(k), n),
                Self::JsonParse(n) => (CheckKind::JsonParse, n),
                Self::JsonStringify(n) => (CheckKind::JsonStringify, n),
                Self::SimpleEventDispatch(n) => (CheckKind::SimpleEventDispatch, n),
                Self::Frame(n) => (CheckKind::Frame, n),
            }
        }
    }

    #[derive(Default)]
    struct State {
        /// The armed failure: its kind and the checks left until it fires.
        armed: Option<(CheckKind, u32)>,
        /// The armed failure fired (cleared with the guard).
        fired: bool,
        /// An [`Armed`] guard is alive (set by [`inject`], cleared when the
        /// guard drops).
        live_guard: bool,
        /// An active [`count`]: its kind and the checks seen so far.
        counting: Option<(CheckKind, u32)>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
        static SLOT_LIMIT: Cell<usize> = const { Cell::new(MAX_STACK_SLOTS) };
    }

    /// The slot limit of [`check_frame`](super::check_frame) on this thread.
    pub(super) fn slot_limit() -> usize {
        SLOT_LIMIT.get()
    }

    /// Run `body` with a lower slot limit on this thread: the real one takes
    /// 256 MiB to reach.
    pub(crate) fn with_slot_limit<R>(limit: usize, body: impl FnOnce() -> R) -> R {
        struct Restore(usize);
        impl Drop for Restore {
            fn drop(&mut self) {
                SLOT_LIMIT.set(self.0);
            }
        }
        let _restore = Restore(SLOT_LIMIT.replace(limit));
        body()
    }

    /// Record one check of `kind`; true when the armed failure fires here.
    fn record(kind: CheckKind) -> bool {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some((k, seen)) = s.counting.as_mut() {
                if *k == kind {
                    *seen += 1;
                }
            }
            match s.armed {
                Some((k, left)) if k == kind => {
                    if left == 1 {
                        s.armed = None;
                        s.fired = true;
                        true
                    } else {
                        s.armed = Some((k, left - 1));
                        false
                    }
                }
                _ => false,
            }
        })
    }

    /// The hook of a check whose failure is a [`VmError`] (the entries and
    /// the three VM boundary hooks).
    pub(crate) fn hook(kind: CheckKind) -> Result<(), VmError> {
        if record(kind) {
            Err(VmError::resource_limit())
        } else {
            Ok(())
        }
    }

    /// The hook at the entry of `compile_script`.
    pub(crate) fn compile_hook() -> Result<(), CompileError> {
        fail_compile_at(CheckKind::Compile)
    }

    /// The hook of `check_step` in the compiler.
    pub(crate) fn compile_step_hook(step: CompileStep) -> Result<(), CompileError> {
        fail_compile_at(CheckKind::CompileStep(step))
    }

    fn fail_compile_at(kind: CheckKind) -> Result<(), CompileError> {
        if record(kind) {
            Err(crate::stack_guard::StackExhausted.into())
        } else {
            Ok(())
        }
    }

    /// The guard of an armed injection.  Dropping it disarms the injection
    /// and clears the fired flag.  Not `Send`: the state it guards is this
    /// thread's.
    #[must_use = "dropping the guard disarms the injection"]
    pub(crate) struct Armed {
        _thread_bound: PhantomData<*const ()>,
    }

    impl Armed {
        /// Whether the armed failure has fired.  Takes the guard so the
        /// question is asked of a live injection on this thread.
        #[allow(clippy::unused_self)]
        pub(crate) fn fired(&self) -> bool {
            STATE.with(|s| s.borrow().fired)
        }
    }

    impl Drop for Armed {
        fn drop(&mut self) {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.armed = None;
                s.fired = false;
                s.live_guard = false;
            });
        }
    }

    /// Arm one failure at `at`.  Panics when another [`Armed`] guard is
    /// alive (armed or fired) or when `n == 0`.
    pub(crate) fn inject(at: InjectAt) -> Armed {
        let (kind, n) = at.split();
        assert!(n >= 1, "inject: n counts from 1 ({at:?})");
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            assert!(
                !s.live_guard,
                "inject: an Armed guard is still alive (armed: {:?}, fired: {})",
                s.armed, s.fired
            );
            s.armed = Some((kind, n));
            s.fired = false;
            s.live_guard = true;
        });
        Armed {
            _thread_bound: PhantomData,
        }
    }

    /// Restores the counting slot when [`count`] exits, unwinding included.
    struct CountScope;

    impl Drop for CountScope {
        fn drop(&mut self) {
            STATE.with(|s| s.borrow_mut().counting = None);
        }
    }

    /// Run `body` and return its value with the number of checks of `kind`
    /// it performed.  Panics when a count is already active.
    pub(crate) fn count<R>(kind: CheckKind, body: impl FnOnce() -> R) -> (R, u32) {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            assert!(s.counting.is_none(), "count: counts do not nest");
            s.counting = Some((kind, 0));
        });
        let scope = CountScope;
        let value = body();
        let seen = STATE.with(|s| s.borrow().counting.map_or(0, |(_, seen)| seen));
        drop(scope);
        (value, seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "an Armed guard is still alive")]
    fn inject_while_a_fired_guard_is_alive_panics() {
        let first = inject(InjectAt::Entry(EntryKind::Call, 1));
        assert!(check_entry(EntryKind::Call).is_err());
        assert!(first.fired());
        // The first injection has fired (nothing is armed), but its guard is
        // alive: a second arming would be disarmed by the first guard's drop.
        let _second = inject(InjectAt::Entry(EntryKind::Call, 1));
    }

    #[test]
    fn inject_after_the_guard_dropped_arms_afresh() {
        drop(inject(InjectAt::Entry(EntryKind::Call, 1)));
        let second = inject(InjectAt::Entry(EntryKind::Call, 1));
        assert!(!second.fired());
        assert!(check_entry(EntryKind::Call).is_err());
        assert!(second.fired());
    }
}
