//! RAII temporary GC root guards.
//!
//! Split out of `mod.rs` to keep that file under the project's
//! 1000-line convention.  Hosts two related guards with
//! different feature gates:
//!
//! - [`VmInner::push_stack_scope`] / [`VmStackScope`] —
//!   **always available**, including without `feature = "engine"`.
//!   The original assumption that only the host bridge produced
//!   un-rooted intermediates was wrong: pure-JS natives (e.g.,
//!   `Array.prototype.reduce`'s accumulator across
//!   `ctx.call_function` boundaries) need the same rooting.
//!   `vm.stack` is in `GcRoots` regardless of feature flags, so
//!   the multi-value scope guard is sound everywhere.
//! - `VmInner::push_temp_root` / `VmTempRoot` —
//!   **engine-only** (`#[cfg(feature = "engine")]`).  Single-
//!   value identity-asserting variant; current callers all live
//!   in the host bridge (event objects, PromiseRejection
//!   synthetic events, etc.), so the per-item gates avoid
//!   pulling unused machinery into non-engine builds.

#[cfg(feature = "engine")]
use super::value::{same_value, JsValue};
use super::VmInner;

#[cfg(feature = "engine")]
impl VmInner {
    /// Protect a detached promise batch until the last settlement. Even
    /// preparing the first result or error can collect later waiters.
    pub(crate) fn root_promise_batch(
        &mut self,
        promises: impl IntoIterator<Item = super::value::ObjectId>,
    ) -> VmStackScope<'_> {
        let mut roots = self.push_stack_scope();
        roots
            .stack
            .extend(promises.into_iter().map(JsValue::Object));
        roots
    }

    /// Push `value` onto the VM stack as a temporary GC root and
    /// return an RAII guard that restores the stack on drop.
    ///
    /// See [`VmTempRoot`] for the rooting contract — the guard
    /// derefs to `&mut VmInner` so the rooted region is written as
    /// method calls on the guard:
    ///
    /// ```rust,ignore
    /// let mut g = vm.push_temp_root(JsValue::Object(id));
    /// let _ = g.call(func_id, this, &[arg]);
    /// match g.get_object(id).kind { ... }
    /// // guard drops here; stack restored to pre-push length
    /// ```
    pub(crate) fn push_temp_root(&mut self, value: JsValue) -> VmTempRoot<'_> {
        let saved_len = self.stack.len();
        let saved_frames = self.frames.len();
        self.stack.push(value);
        VmTempRoot {
            vm: self,
            saved_len,
            saved_frames,
            expected: value,
        }
    }
}

/// RAII guard for a temporary GC root pushed onto the VM stack.
///
/// Created via [`VmInner::push_temp_root`].  Restores the stack to
/// its pre-push length on drop, **including during panic unwinding**
/// — this is the key property over a bare `push` / `pop` pair, which
/// would leak the root through a `catch_unwind` boundary upstream
/// and corrupt subsequent GC cycles.
///
/// On normal (non-panic) drop, two release-enforced asserts catch
/// closure-side stack-corruption bugs:
///
/// - **Length check**: stack must end at `saved_len + 1` (no leaked
///   pushes, no over-pops).
/// - **Slot identity**: `stack[saved_len]` must still hold the
///   pushed value (defends against pop-then-push-different which
///   leaves length unchanged but unroots the original).  Comparison
///   uses `same_value` (NaN-safe) since `JsValue::Number(NaN) !=
///   JsValue::Number(NaN)` under JS strict equality.
///
/// During panic unwinding (`std::thread::panicking()`) both asserts
/// are skipped to avoid double-panic process-abort; frames pushed
/// inside the rooted region are popped (their upvalues closed) and the
/// stack is truncated (`VmInner::unwind_to`), so any propagation
/// through `catch_unwind` upstream sees a clean stack.  A clean exit
/// must leave no frame above the guard: every runner pops its own frame
/// on `Ok` and `Err`.
#[cfg(feature = "engine")]
pub(crate) struct VmTempRoot<'a> {
    vm: &'a mut VmInner,
    saved_len: usize,
    /// Frame depth at push: frames pushed inside the rooted region are
    /// unwound on panic (`VmInner::unwind_to`).
    saved_frames: usize,
    expected: JsValue,
}

#[cfg(feature = "engine")]
impl std::ops::Deref for VmTempRoot<'_> {
    type Target = VmInner;
    #[inline]
    fn deref(&self) -> &VmInner {
        self.vm
    }
}

#[cfg(feature = "engine")]
impl std::ops::DerefMut for VmTempRoot<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut VmInner {
        self.vm
    }
}

#[cfg(feature = "engine")]
impl Drop for VmTempRoot<'_> {
    fn drop(&mut self) {
        self.vm
            .release_temp_root(self.saved_len, self.saved_frames, self.expected);
    }
}

#[cfg(feature = "engine")]
impl VmInner {
    /// The release of a single-value root: `VmTempRoot` and an event under dispatch.
    pub(super) fn release_temp_root(
        &mut self,
        saved_len: usize,
        saved_frames: usize,
        expected: JsValue,
    ) {
        if std::thread::panicking() {
            // Avoid double-panic; just restore.  An assertion failure
            // here while unwinding would abort the process and lose the
            // original panic's diagnostic.
            self.unwind_to(saved_frames, saved_len);
            return;
        }
        let stack = &mut self.stack;
        assert_eq!(
            stack.len(),
            saved_len + 1,
            "VmTempRoot: rooted region left the VM stack at {} entries, \
             expected {} — GC root corruption hazard",
            stack.len(),
            saved_len + 1,
        );
        assert!(
            same_value(stack[saved_len], expected),
            "VmTempRoot: stack[saved_len] no longer holds the rooted value \
             — rooted region pop'd and re-push'd the slot"
        );
        stack.truncate(saved_len);
    }
}

impl VmInner {
    /// Begin a stack-scope: snapshot `stack.len()` and return an
    /// RAII guard that truncates back on drop.
    ///
    /// Companion to `Self::push_temp_root` (engine-only).  Use a stack scope
    /// when the rooted region pushes an arbitrary number of values
    /// (e.g. draining an iterator into the stack) — the
    /// single-value identity check on `VmTempRoot` (engine-only) doesn't fit
    /// that shape, but the same panic-safe restore semantics are
    /// still required to avoid leaking GC roots through a
    /// `catch_unwind` boundary upstream.
    ///
    /// The guard derefs to `&mut VmInner` so the rooted region is
    /// written as method calls / field accesses on the guard:
    ///
    /// ```rust,ignore
    /// let (mut frame, next) = vm.root_iterator(iter)?;
    /// let start = frame.stack.len();
    /// while let Some(v) = frame.iter_next_with_method(iter, next)? { frame.stack.push(v); }
    /// // … consume `frame.stack[start..]` before the guard restores the stack …
    /// ```
    ///
    /// Unlike `VmTempRoot` there is no value-identity check —
    /// the guard only enforces the `len` invariant.  Code that
    /// roots a single known value should prefer
    /// `Self::push_temp_root` for the stronger contract.
    pub(crate) fn push_stack_scope(&mut self) -> VmStackScope<'_> {
        let saved_len = self.stack.len();
        let saved_frames = self.frames.len();
        VmStackScope {
            vm: self,
            saved_len,
            saved_frames,
        }
    }
}

/// RAII guard for a stack-scope region created via
/// [`VmInner::push_stack_scope`].
///
/// Truncates the VM stack back to the saved length on drop —
/// **including during panic unwinding**, where frames pushed inside the
/// scope are popped first (their upvalues closed; `VmInner::unwind_to`)
/// — so any rooted values pushed during the scope are released
/// regardless of exit path.  A clean exit must leave no frame above the
/// scope: every runner pops its own frame on `Ok` and `Err`.
/// Unlike `VmTempRoot` (engine-only) no value-identity is asserted on clean
/// drop; the guard is only useful when the rooted region pushes
/// an arbitrary (data-dependent) number of values.
pub(crate) struct VmStackScope<'a> {
    vm: &'a mut VmInner,
    saved_len: usize,
    /// Frame depth at scope entry: frames pushed inside the scope are
    /// unwound on panic (`VmInner::unwind_to`).
    saved_frames: usize,
}

#[cfg(feature = "engine")]
impl VmStackScope<'_> {
    /// The stack length captured at scope entry.  Useful when the
    /// scope body needs to compute index offsets relative to the
    /// snapshot point.
    #[inline]
    pub(crate) fn saved_len(&self) -> usize {
        self.saved_len
    }
}

impl std::ops::Deref for VmStackScope<'_> {
    type Target = VmInner;
    #[inline]
    fn deref(&self) -> &VmInner {
        self.vm
    }
}

impl std::ops::DerefMut for VmStackScope<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut VmInner {
        self.vm
    }
}

impl Drop for VmStackScope<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // Avoid double-panic during unwinding; just restore
            // unconditionally so any `catch_unwind` upstream sees a
            // clean stack.  An assertion failure here would abort
            // the process and lose the original panic's diagnostic.
            self.vm.unwind_to(self.saved_frames, self.saved_len);
            return;
        }
        let stack = &mut self.vm.stack;
        // On clean drop, catch under-pops: scoped code that pops
        // below `saved_len` would make a bare `truncate` silently
        // no-op and hide the corruption.  Match `VmTempRoot`'s
        // assertion style.  Over-pushes (stack.len() > saved_len)
        // are fine — they're the expected shape (drained values,
        // etc.) and `truncate` releases them.
        assert!(
            stack.len() >= self.saved_len,
            "VmStackScope: stack underflow on drop (len={} < saved_len={}) \
             — scoped region over-popped beyond the scope entry point",
            stack.len(),
            self.saved_len,
        );
        stack.truncate(self.saved_len);
    }
}
