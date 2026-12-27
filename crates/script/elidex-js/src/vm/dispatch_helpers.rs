//! Bytecode reading helpers, constant loading, and jump support for the
//! dispatch loop. Extracted from `dispatch.rs` to keep that file focused
//! on the main opcode dispatch.

use num_bigint::BigInt;

use crate::bytecode::compiled::Constant;

use super::coerce::to_number;
use super::coerce_ops::to_numeric;
use super::global_env::GlobalReference;
use super::value::{FuncId, JsValue, StringId, VmError};
use super::VmInner;

/// The value of a BigInt literal, from the text the lexer keeps for a bytecode
/// constant: no `n`, no separators and no sign (unary `-` is an operator).
fn parse_bigint_literal(s: &str) -> Option<BigInt> {
    let (radix, digits) = match s.as_bytes() {
        [b'0', b'x' | b'X', ..] => (16, &s[2..]),
        [b'0', b'o' | b'O', ..] => (8, &s[2..]),
        [b'0', b'b' | b'B', ..] => (2, &s[2..]),
        _ => (10, s),
    };
    BigInt::parse_bytes(digits.as_bytes(), radix)
}

/// The operands of a write through a reference to a global identifier.
#[derive(Clone, Copy)]
pub(super) struct GlobalStore {
    pub(super) name_idx: u32,
    pub(super) ic_idx: usize,
    pub(super) reference: GlobalReference,
    pub(super) value: JsValue,
}

// ---------------------------------------------------------------------------
// Bytecode reading (free functions, used by methods below)
// ---------------------------------------------------------------------------

/// Read a u8 from bytecode at `ip`, advancing ip.
#[inline]
fn read_u8(bytecode: &[u8], ip: &mut usize) -> u8 {
    let val = bytecode[*ip];
    *ip += 1;
    val
}

/// Read a u16 (little-endian) from bytecode at `ip`, advancing ip.
#[inline]
fn read_u16(bytecode: &[u8], ip: &mut usize) -> u16 {
    let lo = u16::from(bytecode[*ip]);
    let hi = u16::from(bytecode[*ip + 1]);
    *ip += 2;
    lo | (hi << 8)
}

/// Read an i8 from bytecode at `ip`, advancing ip.
#[inline]
fn read_i8(bytecode: &[u8], ip: &mut usize) -> i8 {
    read_u8(bytecode, ip).cast_signed()
}

// ---------------------------------------------------------------------------
// Vm helper methods
// ---------------------------------------------------------------------------

impl VmInner {
    /// `Op::TemplateConcat`: pop `count` values from the stack, `ToString`
    /// each, concatenate their WTF-16 units, intern the result, and push
    /// the resulting `JsValue::String` back.  Extracted from the dispatch
    /// loop so the opcode arm stays compact.
    pub(crate) fn op_template_concat(&mut self, count: usize) -> Result<(), super::value::VmError> {
        let start = self.stack.len() - count;
        let parts: Vec<super::value::JsValue> = self.stack[start..].to_vec();
        self.stack.truncate(start);
        let mut result: Vec<u16> = Vec::new();
        for val in parts {
            let sid = super::coerce::to_string(self, val)?;
            result.extend_from_slice(self.strings.get(sid));
        }
        let id = self.strings.intern_utf16(&result);
        self.stack.push(super::value::JsValue::String(id));
        Ok(())
    }

    pub(crate) fn read_u8_op(&mut self) -> u8 {
        let frame = self.frames.last_mut().unwrap();
        let bc = &self.compiled_functions[frame.func_id.0 as usize].bytecode;
        read_u8(bc, &mut frame.ip)
    }

    pub(crate) fn read_i8_op(&mut self) -> i8 {
        let frame = self.frames.last_mut().unwrap();
        let bc = &self.compiled_functions[frame.func_id.0 as usize].bytecode;
        read_i8(bc, &mut frame.ip)
    }

    pub(crate) fn read_u16_op(&mut self) -> u16 {
        let frame = self.frames.last_mut().unwrap();
        let bc = &self.compiled_functions[frame.func_id.0 as usize].bytecode;
        read_u16(bc, &mut frame.ip)
    }

    pub(crate) fn read_u32_op(&mut self) -> u32 {
        let frame = self.frames.last_mut().unwrap();
        let bc = &self.compiled_functions[frame.func_id.0 as usize].bytecode;
        let word = crate::bytecode::control::word(bc, frame.ip);
        frame.ip += 4;
        word
    }

    pub(crate) fn jump_relative(&mut self, offset: i32) {
        let frame = self.frames.last_mut().unwrap();
        let end = u32::try_from(frame.ip).expect("compiled bytecode fits the PC range");
        let new_ip = crate::bytecode::control::destination(end, offset) as usize;
        let bytecode_len = self.compiled_functions[frame.func_id.0 as usize]
            .bytecode
            .len();
        debug_assert!(
            new_ip <= bytecode_len,
            "invalid jump: ip={}, offset={offset}, bytecode_len={bytecode_len}",
            frame.ip
        );
        frame.ip = new_ip;
    }

    pub(crate) fn load_constant(&mut self, func_id: FuncId, idx: u32) -> Result<JsValue, VmError> {
        let constant = self.compiled_functions[func_id.0 as usize]
            .constants
            .get(idx as usize)
            .ok_or_else(|| VmError::internal("constant index out of bounds"))?;
        match constant {
            Constant::Number(n) => Ok(JsValue::Number(*n)),
            Constant::Wtf16(v) => {
                let id = self.strings.intern_utf16(v);
                Ok(JsValue::String(id))
            }
            Constant::RegExp { pattern, flags } => {
                // VM-defined resource limits can throw here despite the infallible
                // RegExpCreate in §13.2.7.3 step 3. Syntax errors are also still
                // detected lazily instead of during §13.2.7.1 early errors.
                let pat_id = self.strings.intern(pattern);
                let flags_id = self.strings.intern(flags);
                let compiled = self.compile_regexp(
                    self.strings.get(pat_id), self.strings.get(flags_id),
                )?;
                Ok(self.new_regexp(pat_id, flags_id, compiled, self.regexp_prototype))
            }
            Constant::BigInt(ref s) => {
                let bi = parse_bigint_literal(s)
                    .ok_or_else(|| VmError::internal("invalid bigint constant"))?;
                let id = self.bigints.alloc(bi);
                Ok(JsValue::BigInt(id))
            }
            Constant::Function(_) // loaded via Closure opcode, not PushConst
            | Constant::RegisteredFunction(_)
            | Constant::TemplateObject { .. }
            | Constant::GlobalDeclarations(_) => Ok(JsValue::Undefined),
        }
    }

    pub(crate) fn constant_to_string_id(
        &mut self,
        func_id: FuncId,
        idx: u32,
    ) -> Result<StringId, VmError> {
        let constant = self.compiled_functions[func_id.0 as usize]
            .constants
            .get(idx as usize)
            .ok_or_else(|| VmError::internal("constant index out of bounds"))?;
        match constant {
            Constant::Wtf16(v) => {
                let id = self.strings.intern_utf16(v);
                Ok(id)
            }
            _ => Err(VmError::internal("expected string constant")),
        }
    }
}

// ── Opcode bodies added by this slice ────────────────────────────────
//
// Extracted rather than written inline: `dispatch.rs` is over the 1000-line
// threshold, so the umbrella's forward rule is to put an added arm's body in a
// `dispatch_*.rs` sibling and leave the dispatch loop a table.  The rule covers
// bodies that need only the VM and their own bytecode operands; `Op::PopCompletion`
// stays inline because it reads `frame_idx` / `entry_frame_depth` — loop state
// that is not the opcode's own — and threading both through a helper would trade
// one line of table for two of plumbing.
//
// **Error disposition** is keyed on what a body can return, which the signature
// fixes at compile time rather than leaving to whichever arm noticed:
//
// - `op_pop_under` can fail *only* by breaking a stack invariant, so its arm
//   propagates with `?` and leaves `run()` by the hard path — the same exit
//   `Op::Swap` has always taken inline for the identical condition.
// - `op_get_elem_ref` / `op_inc_dec_prop` / `op_inc_dec_elem` /
//   `op_throw_type_error` can also
//   raise a JS-level error, so their arms hand everything to `throw_error` and
//   handler search works normally.  That leaves their (unreachable-by-
//   construction) invariant guards catchable, which is what every pre-existing
//   `op_*` helper in this crate already does; unifying the two dispositions on
//   the error's *kind* engine-wide is `#11-vm-internal-error-hard-exit`.

impl VmInner {
    /// `Op::PopUnder` — `[a1 … an v -- v]`, discard `n` slots from beneath the
    /// top while keeping the top.
    ///
    /// Drops a member target's reference slots when a logical assignment
    /// short-circuits, in one instruction rather than an `n`-fold `Swap; Pop`
    /// dance. Like `Op::Pop`, and unlike `Op::PopCompletion`, it does not write
    /// `completion_value`: only an ExpressionStatement's value belongs there
    /// (ECMA-262 §14.5.1), and recording internal housekeeping there made
    /// `eval("if (globalThis.Math ||= 2) {}")` return the global object instead
    /// of `undefined`.
    pub(super) fn op_pop_under(&mut self) -> Result<(), VmError> {
        let count = self.read_u8_op() as usize;
        let len = self.stack.len();
        if len < count + 1 {
            return Err(VmError::internal("stack underflow on PopUnder"));
        }
        let top = self.stack[len - 1];
        self.stack.truncate(len - count - 1);
        self.stack.push(top);
        Ok(())
    }

    /// `Op::GetElemRef` — `[object key -- object key' value]`, load through a
    /// computed member reference while keeping the reference for a later store.
    ///
    /// The `[object key]` pair is read **in place** rather than popped and
    /// pushed back.  The stack effect alone does not force that — a
    /// pop-then-repush produces the identical `[object key -- object key' value]`
    /// — but the rooting does: key conversion runs
    /// user `toString` / `@@toPrimitive`, which can allocate enough to trigger a
    /// collection, and `gc/roots.rs` walks the VM stack but **not** Rust locals.
    /// A base popped into a local could therefore be collected mid-conversion,
    /// and this opcode hands that base straight to the following `Op::SetElem` —
    /// a store through a dangling `ObjectId`, into whatever object recycled the
    /// slot, or `get_object_mut`'s "object already freed" panic.  Leaving both
    /// slots on the stack makes that unrepresentable here.  Pinned by
    /// `get_elem_ref_keeps_temporary_base_rooted`.
    ///
    /// The reference is preserved for the same §13.15.2 reason the compiler
    /// emits this opcode at all: the LeftHandSideExpression is evaluated once
    /// and that one reference serves both `GetValue` and `PutValue`.
    ///
    /// `key'` is the **converted** key: §6.2.5.5 GetValue step 3.c.i writes
    /// `ToPropertyKey`'s result back into the Reference Record, so a later
    /// `PutValue` through the same reference does not re-run user
    /// `toString`/`@@toPrimitive`. Converting inside this opcode also keeps step
    /// 3.a ahead of step 3.c, so `null[k] += 1` is a `TypeError` even when
    /// `k.toString()` would also throw.
    pub(super) fn op_get_elem_ref(&mut self) -> Result<(), VmError> {
        let len = self.stack.len();
        if len < 2 {
            return Err(VmError::internal("stack underflow on GetElemRef"));
        }
        let obj = self.stack[len - 2];
        let key = self.stack[len - 1];
        match self.get_element_keeping_key(obj, key) {
            Ok((key, val)) => {
                // The base slot is already correct; overwrite only the key with
                // its converted form, then push the value.
                self.stack[len - 1] = key;
                self.stack.push(val);
                Ok(())
            }
            Err(e) => {
                // Consume the reference slots, as every other element opcode
                // does, before the caller unwinds.
                self.stack.truncate(len - 2);
                Err(e)
            }
        }
    }

    /// Read the operands of a write through a reference to a global name: the
    /// name and the cache slot from the bytecode, the reference and the value
    /// from the stack. The value stays on the stack, a root, while a setter
    /// runs.
    #[inline]
    pub(super) fn read_global_store(&mut self) -> Result<GlobalStore, VmError> {
        let name_idx = self.read_u32_op();
        let ic_idx = self.read_u32_op() as usize;
        let value = self.peek()?;
        let below = self.stack.len().checked_sub(2);
        let reference = below
            .and_then(|at| GlobalReference::from_stack_value(self.stack[at]))
            .ok_or_else(|| VmError::internal("no reference under the value"))?;
        Ok(GlobalStore {
            name_idx,
            ic_idx,
            reference,
            value,
        })
    }

    /// `Op::SetGlobalRef` — `[reference value -- value]`.
    #[inline]
    pub(super) fn set_global_ref(
        &mut self,
        func_id: FuncId,
        store: GlobalStore,
    ) -> Result<(), VmError> {
        let GlobalStore {
            name_idx,
            ic_idx,
            reference,
            value,
        } = store;
        self.ic_set_global_ref(func_id, name_idx, ic_idx, reference, value)?;
        self.pop()?;
        self.pop()?;
        self.stack.push(value);
        Ok(())
    }

    /// `Op::IncProp` / `Op::DecProp` — `[object -- numeric]`, plus the name and
    /// `prefix` operands read from the bytecode.
    ///
    /// GetValue, ToNumeric and the step, then PutValue (§13.4.2.1–§13.4.5.1).
    /// PutValue (§6.2.5.6 step 3) applies to a primitive base too, and is where
    /// its TypeError comes from.
    pub(super) fn op_inc_dec_prop(
        &mut self,
        func_id: FuncId,
        increment: bool,
    ) -> Result<(), VmError> {
        let name_idx = self.read_u32_op();
        let prefix = self.read_u8_op() != 0;
        let name = self.constant_to_string_id(func_id, name_idx)?;
        let obj = self.pop()?;
        let value = self.get_property_val(obj, name)?;
        let (old, new) = self.update_numeric(value, increment)?;
        self.set_property_val(obj, name, new)?;
        self.stack.push(if prefix { new } else { old });
        Ok(())
    }

    /// `Op::IncElem` / `Op::DecElem` — `[object key -- numeric]`, plus a `prefix`
    /// operand byte read from the bytecode.
    ///
    /// `o[k]++` evaluates its reference once (§13.4.2.1 step 1) and reuses it
    /// for GetValue (step 3) and PutValue (step 6), so the key is converted
    /// once — §6.2.5.5 step 3.c.i.  All four update productions this arm serves
    /// share that shape (§13.4.2.1/§13.4.3.1 postfix, §13.4.4.1/§13.4.5.1
    /// prefix).  Passing the raw key to both accessors ran a stateful
    /// `toString` twice, reading one property and writing another — the same
    /// defect `Op::GetElemRef` removes for compound assignment, fixed here by
    /// sharing its [`Self::get_element_keeping_key`].
    ///
    /// ⚠ Unlike `Op::GetElemRef` this arm **pops** its operands, so `obj` spends
    /// the key conversion and the `ToNumeric` of the old value in a Rust local
    /// that `gc/roots.rs` does not walk, and the `set_element` below writes
    /// through it.  That is merge-base behaviour, unchanged by this slice and
    /// shared with roughly twenty other arms; the boundary was drawn there
    /// deliberately, because five successive audits each declared a different
    /// per-site sweep complete and each was wrong.  Owned by
    /// `#11-vm-operand-rooting-by-construction`, whose deliverable is an
    /// invariant making an unrooted hold unrepresentable rather than a sixth
    /// sweep.
    pub(super) fn op_inc_dec_elem(&mut self, increment: bool) -> Result<(), VmError> {
        let prefix = self.read_u8_op() != 0;
        let raw_key = self.pop()?;
        let obj = self.pop()?;
        let (key, old) = self.get_element_keeping_key(obj, raw_key)?;
        let (old, new) = self.update_numeric(old, increment)?;
        self.set_element(obj, key, new)?;
        self.stack.push(if prefix { new } else { old });
        Ok(())
    }

    /// ToNumeric and the step of §13.4.2.1–§13.4.5.1.
    /// Returns the converted old value, which a postfix operator answers with,
    /// and the new one.
    pub(super) fn update_numeric(
        &mut self,
        value: JsValue,
        increment: bool,
    ) -> Result<(JsValue, JsValue), VmError> {
        let numeric = to_numeric(self, value)?;
        if let JsValue::BigInt(id) = numeric {
            let old = self.bigints.get(id);
            let new = if increment { old + 1_u8 } else { old - 1_u8 };
            return Ok((numeric, JsValue::BigInt(self.bigints.alloc(new))));
        }
        // A Number, which ToNumber returns as it is.
        let old = to_number(self, numeric)?;
        let new = if increment { old + 1.0 } else { old - 1.0 };
        Ok((JsValue::Number(old), JsValue::Number(new)))
    }

    /// Build a catchable TypeError only at the executed instruction.
    pub(super) fn op_throw_type_error(&mut self, func_id: FuncId) -> VmError {
        let idx = self.read_u32_op();
        match self.load_constant(func_id, idx) {
            Ok(JsValue::String(id)) => {
                VmError::type_error(String::from_utf16_lossy(self.strings.get(id)))
            }
            Ok(other) => VmError::type_error(format!("unsupported construct ({other:?})")),
            Err(e) => e,
        }
    }
}
