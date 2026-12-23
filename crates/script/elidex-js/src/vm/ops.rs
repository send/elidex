//! VM operation helpers: function calls, exception handling, upvalue management,
//! and operator helpers. Property access methods live in `ops_property.rs`.

use super::coerce::{get_property, to_boolean, to_number, to_string, PropertyResult};
use super::coerce_ops::{
    abstract_relational, op_bitwise, op_numeric_binary, BitwiseOp, NumericBinaryOp,
};
use super::frame::{Upvalue, UpvalueState};
use super::value::{FuncId, JsValue, ObjectKind, PropertyKey, PropertyValue, VmError, VmErrorKind};
use super::VmInner;
use crate::bytecode::compiled::Constant;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// ES array index upper bound: 2^32 − 2 (§6.1.7, max valid array index).
pub(crate) const MAX_ES_ARRAY_INDEX: usize = (u32::MAX as usize) - 1;

/// Dense array element count limit (exclusive). Arrays must have strictly
/// fewer than this many elements. 2^27 ≈ 2 GiB at 16 B/JsValue.
pub(crate) const DENSE_ARRAY_LEN_LIMIT: usize = 1 << 27;

/// Maximum string length in UTF-16 code units (inclusive). 2^24 = 16M code units ≈ 32 MB.
/// Separate from array limit since strings are denser (2 bytes/unit vs 16 bytes/JsValue).
pub(crate) const STRING_LEN_LIMIT: usize = 1 << 24;

/// VM-defined limit for bytecode argument layout and bound argument joins.
pub(super) const MAX_CALL_ARGS: usize = 65_536;

pub(super) fn checked_arg_count(prefix: usize, tail: usize) -> Result<usize, VmError> {
    prefix
        .checked_add(tail)
        .filter(|&count| count <= MAX_CALL_ARGS)
        .ok_or_else(|| VmError::range_error("Too many call arguments"))
}

impl VmInner {
    /// Collect every value produced by `iterator` into a `Vec`.  Caps at
    /// [`DENSE_ARRAY_LEN_LIMIT`] to prevent a hostile user iterator from
    /// forcing unbounded allocation.  `iterator` must already be an
    /// Iterator object (post-`@@iterator`).
    ///
    /// GC-safe against user-defined `.next()` methods: the iterator and
    /// each collected value are pushed onto `self.stack` while iteration
    /// runs, so a GC cycle triggered by user code inside `iter_next_with_method` sees
    /// them as roots.  Mirrors the pattern in
    /// [`Self::op_iterator_rest`].  The returned `Vec` is not itself a
    /// GC root; callers that allocate further before the values are
    /// placed into a GC-reachable container must re-root (or pass the
    /// `Vec` to [`Self::create_array_object`], which roots internally).
    pub(crate) fn collect_iterator(&mut self, iterator: JsValue) -> Result<Vec<JsValue>, VmError> {
        let (mut frame, next) = self.root_iterator(iterator)?;
        frame.collect_remaining(iterator, next, "iterable exceeds implementation limit")
    }

    /// Caller keeps both record fields rooted until the last step returns.
    pub(super) fn collect_remaining(
        &mut self,
        iterator: JsValue,
        next: JsValue,
        limit_error: &'static str,
    ) -> Result<Vec<JsValue>, VmError> {
        let mut frame = self.push_stack_scope();
        let start = frame.stack.len();
        while let Some(value) = frame.iter_next_with_method(iterator, next)? {
            if frame.stack.len() - start >= DENSE_ARRAY_LEN_LIMIT {
                frame.stack.truncate(start);
                return Err(frame.close_on_throw(iterator, VmError::range_error(limit_error)));
            }
            frame.stack.push(value);
        }
        Ok(frame.stack[start..].to_vec())
    }
}

/// Action signalled by [`VmInner::op_end_finally`] back to the dispatch
/// loop.  Keeps the loop's control-flow (return / continue) local to
/// dispatch while the decision logic lives alongside other ops.
pub(crate) enum EndFinallyAction {
    /// No pending completion — fall through to the next opcode.
    Continue,
    /// The helper rewrote `frame.ip` (routed to an outer finally, or a
    /// catch via `handle_exception`) or popped an inline frame; the
    /// dispatch loop should continue normally.
    Jumped,
    /// Entry-frame return — the helper popped the entry frame; the
    /// dispatch loop must return `Ok(v)` from `run()`.
    EntryReturn(JsValue),
    /// Uncaught throw — helper already unwound frames; dispatch must
    /// return `Err(VmError::throw(e))`.
    ThrowUncaught(JsValue),
}

/// Try to interpret an `f64` as a valid ES array index (0..=2^32−2).
/// Returns `None` for negative, non-integer, or out-of-range values.
#[inline]
pub(crate) fn try_as_array_index(n: f64) -> Option<usize> {
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation
    )]
    let i = n as usize;
    #[allow(clippy::cast_precision_loss)]
    if n >= 0.0 && (i as f64) == n && i <= MAX_ES_ARRAY_INDEX {
        Some(i)
    } else {
        None
    }
}

/// Parse a WTF-16 string as a valid ES array index (0..=2^32−2).
/// Returns `None` for empty strings, leading zeros (except "0"), non-digit chars,
/// overflow, or values beyond the ES array index range.
pub(crate) fn parse_array_index_u16(units: &[u16]) -> Option<usize> {
    if units.is_empty() {
        return None;
    }
    // Reject leading zeros (except "0" itself).
    if units.len() > 1 && units[0] == u16::from(b'0') {
        return None;
    }
    let mut n: usize = 0;
    for &u in units {
        let digit = u.wrapping_sub(u16::from(b'0'));
        if digit > 9 {
            return None;
        }
        n = n.checked_mul(10)?.checked_add(digit as usize)?;
    }
    if n > MAX_ES_ARRAY_INDEX {
        return None;
    }
    Some(n)
}

// ---------------------------------------------------------------------------
// Error-to-thrown-value conversion
// ---------------------------------------------------------------------------

impl VmInner {
    /// Create a thrown JS error object from a `VmError` and attempt to dispatch
    /// it through the exception handling chain.  Returns `Ok(())` if the
    /// exception was caught (caller should `continue` the dispatch loop) or
    /// `Err(error)` if no handler exists (caller should `return Err`).
    pub(crate) fn throw_error(
        &mut self,
        error: VmError,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let thrown = self.vm_error_to_thrown(&error);
        if self.handle_exception(thrown, entry_frame_depth) {
            Ok(()) // caught — caller continues
        } else {
            Err(error) // uncaught
        }
    }

    /// Convert a `VmError` into a `JsValue` suitable for `handle_exception`.
    /// `ThrowValue` errors pass through; other runtime errors are wrapped
    /// in a proper Error object (TypeError, ReferenceError, etc.).
    pub(crate) fn vm_error_to_thrown(&mut self, error: &VmError) -> JsValue {
        match &error.kind {
            VmErrorKind::ThrowValue(val) => *val,
            // DOMException instances route through a dedicated
            // builder so the resulting object has
            // `DOMException.prototype` in its chain and the out-of-band
            // `dom_exception_states` entry populated.  Engine-gated
            // because every call site that builds a DomException
            // lives behind `engine` too.
            #[cfg(feature = "engine")]
            VmErrorKind::DomException { name } => self.build_dom_exception(*name, &error.message),
            kind => {
                let error_name = kind.js_error_class().unwrap_or("Error");
                let name_id = self.strings.intern(error_name);
                let msg_id = self.strings.intern(&error.message);
                // Inherit from `Error.prototype` (§20.5.3) so
                // VM-thrown TypeError/RangeError/... satisfy
                // `e instanceof Error` and pick up
                // `Error.prototype.toString`.  Fallback to
                // `object_prototype` only if `error_prototype` hasn't
                // been registered yet (register_error_constructors
                // runs during `register_globals`; the fallback covers
                // a narrow bootstrap window).
                let error_obj = self.alloc_object(super::value::Object {
                    kind: ObjectKind::Error { name: name_id },
                    storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
                    prototype: self.error_prototype.or(self.object_prototype),
                    extensible: true,
                });
                // §20.5.1.1 step 3/4: own `.name` + `.message` are
                // non-enumerable (`{W, ¬E, C}` = METHOD).
                self.define_shaped_property(
                    error_obj,
                    PropertyKey::String(self.well_known.name),
                    PropertyValue::Data(JsValue::String(name_id)),
                    super::shape::PropertyAttrs::METHOD,
                );
                self.define_shaped_property(
                    error_obj,
                    PropertyKey::String(self.well_known.message),
                    PropertyValue::Data(JsValue::String(msg_id)),
                    super::shape::PropertyAttrs::METHOD,
                );
                JsValue::Object(error_obj)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ToPrimitive / op_add (ECMA-262 §7.1.1, §13.8)
// ---------------------------------------------------------------------------

impl VmInner {
    /// ToPrimitive (ECMA-262 §7.1.1). Checks `@@toPrimitive` on objects and calls
    /// it if present. Falls back to OrdinaryToPrimitive (§7.1.1.1) — invokes
    /// `valueOf` / `toString` in hint-specific order, returning the first
    /// non-Object result. Throws TypeError if neither yields a primitive.
    #[allow(clippy::wrong_self_convention)] // matches ES2020 abstract operation name
    pub(crate) fn to_primitive(&mut self, val: JsValue, hint: &str) -> Result<JsValue, VmError> {
        match val {
            JsValue::Object(obj_id) => {
                // §7.1.1 steps 1.a-1.b: @@toPrimitive takes precedence for ANY
                // Object, including primitive wrappers — a user-defined
                // Symbol.toPrimitive on a wrapper must be honored.
                let to_prim_key = PropertyKey::Symbol(self.well_known_symbols.to_primitive);
                let exotic_to_prim = match self.lookup_property(obj_id, to_prim_key)? {
                    Some(PropertyResult::Data(v)) => Some(v),
                    Some(PropertyResult::Getter(g)) => Some(self.call(g, val, &[])?),
                    None => None,
                }
                // §7.1.1 step 1.a is `? GetMethod(input, @@toPrimitive)`, and
                // §7.3.10 GetMethod step 2 returns undefined when the property is
                // `undefined` OR `null` — i.e. a nullish @@toPrimitive is treated
                // as ABSENT (not called), falling through to OrdinaryToPrimitive
                // below (e.g. `x[Symbol.toPrimitive] = undefined; +x`).
                .filter(|v| !v.is_nullish());
                if let Some(exotic_to_prim) = exotic_to_prim {
                    let hint_id = self.strings.intern(hint);
                    let result =
                        self.call_value(exotic_to_prim, val, &[JsValue::String(hint_id)])?;
                    if matches!(result, JsValue::Object(_)) {
                        return Err(VmError::type_error(
                            "Cannot convert object to primitive value",
                        ));
                    }
                    return Ok(result);
                }
                // No @@toPrimitive → ToPrimitive step 1.d calls
                // OrdinaryToPrimitive (§7.1.1.1). Factored into a reusable method so
                // `Date.prototype[Symbol.toPrimitive]` (§21.4.4.45 step 6) can
                // invoke it directly, without re-checking @@toPrimitive (which
                // would recurse back into this function).
                //
                // There is deliberately NO primitive-wrapper shortcut here.
                // Unwrapping a Number/String/Boolean wrapper straight to its inner
                // primitive looks equivalent — the built-in `valueOf` does exactly
                // that — but it bypasses a user override of `valueOf` / `toString`
                // on the wrapper's prototype, which §7.1.1.1 must honor:
                // `Number.prototype.valueOf = () => Infinity; +new Number(5)` is
                // `Infinity`, not `5`. `Date.prototype.toJSON` (§21.4.4.37 step 2)
                // depends on that too: borrowed onto a number it must see the
                // override, get a non-finite value, and return `null` instead of
                // invoking `toISOString`. Codex R7.
                self.ordinary_to_primitive(val, obj_id, hint == "string")
            }
            // Symbols (and all other primitives) are already primitive.
            other => Ok(other),
        }
    }

    /// OrdinaryToPrimitive (ECMA-262 §7.1.1.1) — `Get` + `Call` `valueOf` /
    /// `toString` (or `toString` / `valueOf` when `prefer_string`), returning
    /// the first primitive result; `TypeError` if neither yields one.
    ///
    /// Does **not** consult `@@toPrimitive` — the caller already handled it
    /// ([`to_primitive`](Self::to_primitive) at §7.1.1 steps 1.a-1.b, or
    /// `Date.prototype[Symbol.toPrimitive]` at §21.4.4.45 step 6), so reusing
    /// this from a `@@toPrimitive` implementation does not recurse.
    ///
    /// `val` is rooted as `this` for the duration of every `call_value`;
    /// nothing between iterations triggers GC, so the local `val` / `obj_id`
    /// survive each loop turn unchanged. The `"toString"` / `"valueOf"`
    /// identifiers are pre-interned on `WellKnownStrings`, so the hot path
    /// (every `+`, mixed-type `==`, and WebIDL coercion) skips a per-call
    /// `strings.intern(...)` lookup.
    pub(crate) fn ordinary_to_primitive(
        &mut self,
        val: JsValue,
        obj_id: super::value::ObjectId,
        prefer_string: bool,
    ) -> Result<JsValue, VmError> {
        let method_keys: [PropertyKey; 2] = if prefer_string {
            [
                PropertyKey::String(self.well_known.to_string_method),
                PropertyKey::String(self.well_known.value_of),
            ]
        } else {
            // "number" / "default" — spec uses the same order.
            [
                PropertyKey::String(self.well_known.value_of),
                PropertyKey::String(self.well_known.to_string_method),
            ]
        };
        for key in method_keys {
            let method = match self.lookup_property(obj_id, key)? {
                Some(PropertyResult::Data(v)) => v,
                Some(PropertyResult::Getter(g)) => self.call(g, val, &[])?,
                None => continue,
            };
            let JsValue::Object(method_id) = method else {
                continue;
            };
            if !self.get_object(method_id).kind.is_callable() {
                continue;
            }
            let result = self.call_value(method, val, &[])?;
            if !matches!(result, JsValue::Object(_)) {
                return Ok(result);
            }
        }
        Err(VmError::type_error(
            "Cannot convert object to primitive value",
        ))
    }

    /// The `+` operator (ECMA-262 §13.8). Handles both addition and string
    /// concatenation, calling `ToPrimitive` which may invoke `@@toPrimitive`.
    pub(crate) fn op_add(&mut self, lhs: JsValue, rhs: JsValue) -> Result<JsValue, VmError> {
        let lhs = self.to_primitive(lhs, "default")?;
        let rhs = self.to_primitive(rhs, "default")?;
        // If either operand is a string, concatenate.
        if matches!(lhs, JsValue::String(_)) || matches!(rhs, JsValue::String(_)) {
            let ls = to_string(self, lhs)?;
            let rs = to_string(self, rhs)?;
            let left = self.strings.get(ls);
            let right = self.strings.get(rs);
            let mut concat: Vec<u16> = Vec::with_capacity(left.len() + right.len());
            concat.extend_from_slice(left);
            concat.extend_from_slice(right);
            let id = self.strings.intern_utf16(&concat);
            return Ok(JsValue::String(id));
        }
        // BigInt + BigInt → BigInt addition.
        if let (JsValue::BigInt(ai), JsValue::BigInt(bi)) = (lhs, rhs) {
            let result = self.bigints.get(ai) + self.bigints.get(bi);
            let id = self.bigints.alloc(result);
            return Ok(JsValue::BigInt(id));
        }
        // Mixed BigInt + Number → TypeError (to_number will throw for BigInt).
        let a = to_number(self, lhs)?;
        let b = to_number(self, rhs)?;
        Ok(JsValue::Number(a + b))
    }
}

// ---------------------------------------------------------------------------
// Operator helpers
// ---------------------------------------------------------------------------

impl VmInner {
    pub(crate) fn binary_numeric(&mut self, op: NumericBinaryOp) -> Result<(), VmError> {
        let b = self.pop()?;
        let a = self.pop()?;
        let r = op_numeric_binary(self, a, b, op)?;
        self.stack.push(r);
        Ok(())
    }

    pub(crate) fn binary_bitwise(&mut self, op: BitwiseOp) -> Result<(), VmError> {
        let b = self.pop()?;
        let a = self.pop()?;
        let r = op_bitwise(self, a, b, op)?;
        self.stack.push(r);
        Ok(())
    }

    pub(crate) fn relational_op(&mut self, swap: bool, eq: bool) -> Result<(), VmError> {
        let b = self.pop()?;
        let a = self.pop()?;
        let result = if eq {
            // x <= y  ===  !(y < x)
            // x >= y  ===  !(x < y)  (with swap)
            let (lhs, rhs) = if swap { (a, b) } else { (b, a) };
            match abstract_relational(self, lhs, rhs, swap)? {
                Some(false) => true,        // !(y < x) → <=
                Some(true) | None => false, // y < x, or NaN
            }
        } else {
            // x < y  or  x > y (with swap)
            let (lhs, rhs) = if swap { (b, a) } else { (a, b) };
            abstract_relational(self, lhs, rhs, !swap)?.unwrap_or(false)
        };
        self.stack.push(JsValue::Boolean(result));
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Property key conversion
// ---------------------------------------------------------------------------

impl VmInner {
    /// Convert a `JsValue` to a `PropertyKey`, preserving symbols (ECMA-262 ToPropertyKey, §7.1.21).
    pub(crate) fn make_property_key(&mut self, key: JsValue) -> Result<PropertyKey, VmError> {
        match key {
            JsValue::Symbol(sid) => Ok(PropertyKey::Symbol(sid)),
            other => Ok(PropertyKey::String(to_string(self, other)?)),
        }
    }

    /// ECMA-262 §7.1.21 ToPropertyKey: ToPrimitive with hint string (step 1),
    /// then a Symbol is the key itself (step 2) and anything else its
    /// ToString (step 3).  ToPrimitive can run script, so the caller keeps
    /// `value` rooted.
    #[allow(clippy::wrong_self_convention)] // matches the abstract operation name
    pub(crate) fn to_property_key(&mut self, value: JsValue) -> Result<PropertyKey, VmError> {
        let primitive = self.to_primitive(value, "string")?;
        self.make_property_key(primitive)
    }
}

// ---------------------------------------------------------------------------
// Exception handling & frame management
// ---------------------------------------------------------------------------

impl VmInner {
    /// Try to handle an exception by finding a handler in the current or parent frames.
    /// Returns `true` if a handler was found and ip was redirected, `false` if unhandled.
    pub(crate) fn handle_exception(
        &mut self,
        thrown_value: JsValue,
        entry_frame_depth: usize,
    ) -> bool {
        self.current_exception = thrown_value;

        // Search from the current frame outward.
        loop {
            if self.frames.is_empty() {
                return false;
            }
            let frame_idx = self.frames.len() - 1;

            // Check if this frame has a handler.
            if let Some(handler) = self.frames[frame_idx].exception_handlers.pop() {
                // Unwind stack to the handler's recorded depth.
                self.stack.truncate(handler.stack_depth);

                // Jump to catch block if present, otherwise finally.
                if let Some(ip) = handler.catch_ip {
                    self.frames[frame_idx].ip = ip as usize;
                } else if let Some(ip) = handler.finally_ip {
                    self.frames[frame_idx].ip = ip as usize;
                } else {
                    // Neither catch nor finally — shouldn't happen but continue unwinding.
                    continue;
                }
                return true;
            }

            // No handler in this frame — pop it and try the parent.
            if frame_idx <= entry_frame_depth {
                return false;
            }
            let frame = self.frames.pop().unwrap();
            self.close_upvalues(&frame.local_upvalue_ids);
            self.stack.truncate(frame.cleanup_base);
        }
    }

    /// Execute `Op::EndFinally`: consult `pending_completion` on the
    /// current frame and resume the completion that entered the finally
    /// (routing to an outer finally, returning, or re-throwing).
    /// Returns an [`EndFinallyAction`] describing how the dispatch loop
    /// should react — the loop's own control-flow statements
    /// (`continue` / `return`) stay local to dispatch.
    pub(crate) fn op_end_finally(
        &mut self,
        frame_idx: usize,
        entry_frame_depth: usize,
    ) -> EndFinallyAction {
        let pending = self
            .frames
            .last_mut()
            .expect("op_end_finally runs inside an active frame")
            .pending_completion
            .take();
        match pending.as_deref().copied() {
            None | Some(super::value::FrameCompletion::Normal(_)) => EndFinallyAction::Continue,
            Some(super::value::FrameCompletion::Return(v)) => {
                // Walk outer handlers for another finally.  If found,
                // route there; the resumed EndFinally at that finally's
                // tail will take over propagation.
                if let Some(target_ip) =
                    self.route_to_next_finally(super::value::FrameCompletion::Return(v))
                {
                    self.frames
                        .last_mut()
                        .expect("op_end_finally runs inside an active frame")
                        .ip = target_ip;
                    return EndFinallyAction::Jumped;
                }
                // No more finallies — perform the return.
                if frame_idx == entry_frame_depth {
                    self.pop_frame();
                    EndFinallyAction::EntryReturn(v)
                } else {
                    self.complete_inline_frame(v);
                    EndFinallyAction::Continue
                }
            }
            Some(super::value::FrameCompletion::Throw(e)) => {
                // Re-raise.  handle_exception handles cross-frame routing
                // (intermediate finallies + entry frame boundary).  If no
                // handler, propagate as VmError.
                if self.handle_exception(e, entry_frame_depth) {
                    return EndFinallyAction::Jumped;
                }
                while self.frames.len() > entry_frame_depth + 1 {
                    let frame = self.frames.pop().unwrap();
                    self.close_upvalues(&frame.local_upvalue_ids);
                    self.stack.truncate(frame.cleanup_base);
                }
                EndFinallyAction::ThrowUncaught(e)
            }
        }
    }

    /// Route a pending abrupt completion (from [`super::value::FrameCompletion`])
    /// to the next outer finally block on the current frame, if any.
    ///
    /// Pops handlers that cannot host the completion (catch-only handlers,
    /// skipped for Return completions per §13.15 since `.return(v)` must
    /// bypass `catch`), truncates the stack, and writes `pending_completion`
    /// on the frame so the reached finally's trailing `Op::EndFinally` will
    /// resume propagation.  Returns the bytecode offset to jump to, or
    /// `None` if no outer finally exists in the current frame.
    ///
    /// Invariant: `finally_ip == Some(_)` in a handler whose try
    /// statement has a finally clause — the compiler emits a valid
    /// `finally_ip` for every such handler (including the
    /// try/finally-without-catch layout).  `None` means the original
    /// bytecode encoded `u32::MAX` for the no-slot sentinel.
    pub(super) fn route_to_next_finally(
        &mut self,
        completion: super::value::FrameCompletion,
    ) -> Option<usize> {
        let frame = self
            .frames
            .last_mut()
            .expect("route_to_next_finally runs inside an active frame");
        while let Some(handler) = frame.exception_handlers.pop() {
            if let Some(ip) = handler.finally_ip {
                let target_ip = ip as usize;
                let stack_depth = handler.stack_depth;
                frame.pending_completion = Some(Box::new(completion));
                self.stack.truncate(stack_depth);
                return Some(target_ip);
            }
            // Catch-only handler: skip for abrupt completions that bypass
            // catch (Return).  Throw is routed by `handle_exception`, not
            // this function, so we'd only get here with Return in practice
            // — still skip uniformly for clarity.
        }
        None
    }

    pub(crate) fn pop_frame(&mut self) {
        if let Some(frame) = self.frames.pop() {
            self.close_upvalues(&frame.local_upvalue_ids);
            self.stack.truncate(frame.cleanup_base);
        }
    }

    /// Unwind the VM to a saved depth, `frames_len` frames and
    /// `stack_len` stack slots: pop every frame above `frames_len`, top
    /// down, closing its upvalues while the stack slots they read still
    /// exist, then truncate the stack.  Top down, so a closure escaped
    /// from frame N that captures frame N-1's local still observes the
    /// snapshot taken at frame N-1's close.  Closing after the truncate would
    /// read past the end (an `Open { frame_base, slot }` indexes the
    /// stack absolutely).  Every unwind to a saved depth uses it:
    /// `with_call_mode`'s exit and the panic branch of the GC-root guards
    /// `VmStackScope` / `VmTempRoot`
    /// (`#11-vm-stack-guard-panic-unwind-order`).  The per-frame pops
    /// (`pop_frame` and the dispatcher's throw cleanup, which repeats its
    /// three steps inline) keep the same close-before-truncate order frame
    /// by frame.
    pub(crate) fn unwind_to(&mut self, frames_len: usize, stack_len: usize) {
        while self.frames.len() > frames_len {
            let frame = self
                .frames
                .pop()
                .expect("frames.len() > frames_len per loop guard");
            self.close_upvalues(&frame.local_upvalue_ids);
        }
        self.stack.truncate(stack_len);
    }

    /// Close each `Open` upvalue in `upvalue_ids` with its stack slot's
    /// current value.
    ///
    /// Never panics while a panic is unwinding: the `VmStackScope` /
    /// `VmTempRoot` panic branch calls it (through [`Self::unwind_to`])
    /// from `Drop`, where a second panic aborts the process.  An unknown
    /// upvalue or a slot past the end of the stack is a corrupted frame:
    /// outside unwinding it panics (in every build), and while unwinding
    /// the upvalue is skipped or closed with `undefined` rather than left
    /// `Open` past the end.
    pub(crate) fn close_upvalues(&mut self, upvalue_ids: &[super::value::UpvalueId]) {
        for &uv_id in upvalue_ids {
            let Some(upvalue) = self.upvalues.get(uv_id.0 as usize) else {
                assert!(
                    std::thread::panicking(),
                    "close_upvalues: unknown {uv_id:?}"
                );
                continue;
            };
            if let UpvalueState::Open { frame_base, slot } = upvalue.state {
                let idx = frame_base + slot as usize;
                assert!(
                    idx < self.stack.len() || std::thread::panicking(),
                    "close_upvalues: slot {idx} past the stack end {}",
                    self.stack.len(),
                );
                let val = self.stack.get(idx).copied().unwrap_or(JsValue::Undefined);
                self.upvalues[uv_id.0 as usize].state = UpvalueState::Closed(val);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Upvalue read/write
// ---------------------------------------------------------------------------

impl VmInner {
    pub(crate) fn read_upvalue(&self, uv_id: super::value::UpvalueId) -> JsValue {
        match self.upvalues[uv_id.0 as usize].state {
            UpvalueState::Open { frame_base, slot } => self.stack[frame_base + slot as usize],
            UpvalueState::Closed(val) => val,
        }
    }

    pub(crate) fn write_upvalue(&mut self, uv_id: super::value::UpvalueId, val: JsValue) {
        match self.upvalues[uv_id.0 as usize].state {
            UpvalueState::Open { frame_base, slot } => {
                self.stack[frame_base + slot as usize] = val;
            }
            UpvalueState::Closed(ref mut v) => {
                *v = val;
            }
        }
    }
}

// Property access methods live in ops_property.rs.

// ---------------------------------------------------------------------------
// Iterator helper
// ---------------------------------------------------------------------------

impl VmInner {
    /// ECMA-262 §7.4.3 GetIteratorFromMethod and §7.4.2 GetIteratorDirect.
    /// Keep the iterator alive during Get and both values until the drain ends.
    pub(crate) fn root_iterator(
        &mut self,
        iterator: JsValue,
    ) -> Result<(super::temp_root::VmStackScope<'_>, JsValue), VmError> {
        let JsValue::Object(id) = iterator else {
            return Err(VmError::type_error("iterator value is not an object"));
        };
        let mut frame = self.push_stack_scope();
        frame.stack.push(iterator);
        let key = PropertyKey::String(frame.well_known.next);
        let next = frame.get_property_value(id, key)?;
        frame.stack.push(next);
        Ok((frame, next))
    }

    /// ECMA-262 §7.4.10 IteratorStepValue with a captured `[[NextMethod]]`.
    pub(crate) fn iter_next_with_method(
        &mut self,
        iter_val: JsValue,
        next_fn: JsValue,
    ) -> Result<Option<JsValue>, VmError> {
        let result = self.call_value(next_fn, iter_val, &[])?;
        let JsValue::Object(result_id) = result else {
            return Err(VmError::type_error("iterator.next() must return an object"));
        };
        // Either getter may run JS and trigger collection.
        let mut frame = self.push_stack_scope();
        frame.stack.push(result);
        let done_key = PropertyKey::String(frame.well_known.done);
        let done = frame.get_property_value(result_id, done_key)?;
        if to_boolean(&frame, done) {
            return Ok(None);
        }
        let value_key = PropertyKey::String(frame.well_known.value);
        let value = frame.get_property_value(result_id, value_key)?;
        Ok(Some(value))
    }
}

// ---------------------------------------------------------------------------
// Function calls & closures
// ---------------------------------------------------------------------------

impl VmInner {
    pub(crate) fn call_value(
        &mut self,
        callee: JsValue,
        this: JsValue,
        args: &[JsValue],
    ) -> Result<JsValue, VmError> {
        match callee {
            JsValue::Object(id) => self.call(id, this, args),
            _ => Err(VmError::type_error("not a function")),
        }
    }

    /// `new` constructor call. For JS constructors, pushes a frame inline
    /// with `new_instance` set. See `complete_inline_frame` for the VM-defined
    /// return fallback and its derived constructor conformance defect (R-JS-2).
    /// For native constructors, calls synchronously.
    pub(crate) fn do_new(&mut self, argc: usize) -> Result<(), VmError> {
        let args_start = self.stack.len() - argc;
        let constructor = self.stack[args_start - 1];

        // EvaluateNew (ECMA-262 §13.3.5.1.1) step 5: IsConstructor,
        // after step 4's argument evaluation (the arguments are already
        // on the stack) and before any allocation, splice or frame
        // push.  The admission owns every refusal — a non-Object, a JS
        // function MakeConstructor never applied to, a non-constructor
        // native — and unwraps a bound chain (Bound Function Exotic
        // Objects `[[Construct]]`, §10.4.1.2): `bound_this` is ignored
        // and the bound arguments of every link in the chain, outermost
        // last, are returned for the splice below.  Shared with
        // `construct_synchronous`, so `new BoundCtor()` and `super()`
        // over a bound constructor resolve identically.
        let (ctor_id, prepended) = self.admit_construct(
            constructor,
            super::construct_admission::ConstructEntry::New,
            argc,
        )?;
        let prepended_len = prepended.len();
        if !prepended.is_empty() {
            // Replace the constructor slot with the unwrapped target and
            // splice prepended args in front of the call args in one memmove.
            self.stack[args_start - 1] = JsValue::Object(ctor_id);
            self.stack.splice(args_start..args_start, prepended);
        }
        let argc = argc + prepended_len;
        let args_start = self.stack.len() - argc;

        // Admitted: a JS function with `[[Construct]]`, or a
        // constructable native (`None` here).
        let js_callee = self.extract_js_callee(ctor_id);

        // Look up constructor.prototype for the new instance's [[Prototype]].
        let proto_key = PropertyKey::String(self.well_known.prototype);
        let proto_id = match get_property(self, ctor_id, proto_key) {
            Some(PropertyResult::Data(JsValue::Object(id))) => Some(id),
            _ => None,
        };

        // GC safety: suppress GC during alloc_object. The instance is rooted
        // via CallFrame.new_instance (JS) or this_env (JS) / Rust local (native)
        // immediately after allocation.
        let saved_gc = self.gc_enabled;
        self.gc_enabled = false;
        let instance = self.alloc_object(super::value::Object {
            kind: ObjectKind::Ordinary,
            storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: proto_id,
            extensible: true,
        });
        self.gc_enabled = saved_gc;

        if let Some(callee) = js_callee {
            // JS-ctor entry: `new.target` is the constructor reaching
            // this frame (\[C11\] [[Construct]] step 4) — `do_new` may
            // have already remapped it once if the entry constructor
            // was a BoundFunction chain (ECMA-262 §10.4.1.2 step 5).
            // `super()` inside the user ctor body propagates this
            // unchanged.
            // Construct mode (`CallMode::Construct { new_target: ctor_id }`),
            // so the class-ctor-call-mode guard in `push_js_call_frame`
            // never fires — the `?` is for signature compatibility.
            self.push_js_call_frame(
                callee,
                super::frame::FrameThisEnv::bound(JsValue::Object(instance)),
                argc,
                1,
                Some(instance),
                super::value::CallMode::Construct {
                    new_target: ctor_id,
                },
            )?;
            Ok(())
        } else {
            // Native constructor: route through
            // `Vm::call_construct_native` so the `Some(ctor_id)`
            // entry is the stack top during the native body's
            // execution (D-17b §7 single SoT). Using plain
            // `Vm::call` here would push a `None` for call-mode
            // boundary on top of any outer construct context AND
            // would mask the new_target we just established — the
            // native body's `is_construct()` / `new_target()` reads
            // would then misreport.
            let ctor_args: Vec<JsValue> = self.stack[args_start..].to_vec();
            self.stack.truncate(args_start - 1);
            let result =
                self.call_construct_native(ctor_id, JsValue::Object(instance), &ctor_args, ctor_id);
            let result = result?;
            let final_val = if matches!(result, JsValue::Object(_)) {
                result
            } else {
                JsValue::Object(instance)
            };
            self.stack.push(final_val);
            Ok(())
        }
    }

    pub(crate) fn create_closure(
        &mut self,
        parent_func_id: FuncId,
        const_idx: u32,
    ) -> Result<(), VmError> {
        // Get the CompiledFunction from the parent's constant pool.
        let constant = self.compiled_functions[parent_func_id.0 as usize]
            .constants
            .get(const_idx as usize)
            .ok_or_else(|| VmError::internal("closure constant out of bounds"))?;

        let Constant::RegisteredFunction(func_id) = *constant else {
            return Err(VmError::internal(
                "expected a registered function constant for Closure",
            ));
        };

        let compiled = self.get_compiled(func_id);
        let upvalue_descs = compiled.upvalues.clone();
        let is_arrow = compiled.is_arrow;
        let generator = compiled.is_generator && !compiled.is_async;
        let is_class_ctor = compiled.is_class_ctor;
        let observes_this_environment = compiled.observes_this_environment;
        let name = compiled.name.clone();

        // Build upvalue IDs from descriptors.
        let frame = self.frames.last().unwrap();
        let frame_base = frame.base;
        let parent_upvalues = frame.upvalue_ids.clone();

        let mut upvalue_ids = Vec::with_capacity(upvalue_descs.len());
        for desc in &upvalue_descs {
            let uv_id = if desc.is_local {
                // Capture from parent's locals.  Closures over one binding
                // share its cell (ECMA-262 §9.1: a closure keeps the
                // environment record, not a copy).  Where a slot holds more
                // than one, every closure still gets its own cell: in a loop
                // body (`#11-vm-per-iteration-loop-environment`), and for a
                // parameter that the body declares again
                // (`#11-vm-parameter-environment-instantiation`).
                let slot = usize::from(desc.index);
                let frame = self.frames.last().unwrap();
                let shared = frame.shared_upvalues.get(slot).copied().flatten();
                shared.unwrap_or_else(|| {
                    let id = self.alloc_upvalue(Upvalue {
                        state: UpvalueState::Open {
                            frame_base,
                            slot: desc.index,
                        },
                    });
                    let frame = self.frames.last_mut().unwrap();
                    // Track on the current frame so pop_frame can close it.
                    frame.local_upvalue_ids.push(id);
                    if desc.one_binding {
                        if frame.shared_upvalues.len() <= slot {
                            frame.shared_upvalues.resize(slot + 1, None);
                        }
                        frame.shared_upvalues[slot] = Some(id);
                    }
                    id
                })
            } else {
                // Capture from parent's upvalues.
                parent_upvalues[desc.index as usize]
            };
            upvalue_ids.push(uv_id);
        }

        let this_mode = if is_arrow {
            super::value::ThisMode::Lexical
        } else {
            super::value::ThisMode::Strict
        };

        // An arrow that observes the this-environment (the compiler's flag,
        // `false` for every non-arrow function) shares the enclosing
        // record (a function's, or the script / eval entry frame's): box it
        // now (or reuse the cell).  The cell is
        // held by the frame before the function object's allocation below.
        let this_env = if observes_this_environment {
            debug_assert!(
                is_arrow,
                "observes_this_environment on a non-arrow function"
            );
            Some(self.box_this_environment()?)
        } else {
            None
        };

        let name_id = name.map(|n| self.strings.intern(&n));

        let func_obj = self.alloc_object(super::value::Object {
            kind: ObjectKind::Function(super::value::FunctionObject {
                func_id,
                upvalue_ids: upvalue_ids.into(),
                this_mode,
                name: name_id,
                this_env,
                instance_elements: None,
            }),
            storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: self.function_prototype,
            extensible: true,
        });

        // Root the closure before allocating its prototype.
        self.stack.push(JsValue::Object(func_obj));
        if !is_arrow {
            self.install_closure_prototype(func_obj, generator, is_class_ctor);
        }
        Ok(())
    }

    // ECMA-262 §15.5.4. The per-function generator prototype inherits
    // %GeneratorPrototype% without an ordinary constructor backlink.
    fn install_closure_prototype(
        &mut self,
        func_obj: super::value::ObjectId,
        generator: bool,
        is_class_ctor: bool,
    ) {
        let obj_proto = if generator {
            self.generator_prototype
        } else {
            self.object_prototype
        };
        let proto_obj = self.alloc_object(super::value::Object {
            kind: ObjectKind::Ordinary,
            storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        if !generator {
            let ctor_key = PropertyKey::String(self.well_known.constructor);
            self.define_shaped_property(
                proto_obj,
                ctor_key,
                PropertyValue::Data(JsValue::Object(func_obj)),
                super::shape::PropertyAttrs::METHOD,
            );
        }
        // Set .prototype on the function object: non-enumerable,
        // non-configurable, and writable except for a class (ECMA-262
        // §10.2.5 MakeConstructor; §15.7.14 passes `writablePrototype`
        // false).
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            func_obj,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_obj)),
            if is_class_ctor {
                super::shape::PropertyAttrs::BUILTIN
            } else {
                super::shape::PropertyAttrs::WRITABLE_HIDDEN
            },
        );
    }
}
