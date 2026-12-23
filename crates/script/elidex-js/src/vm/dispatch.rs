//! Main bytecode dispatch loop.
//!
//! Contains `Vm::run()` — the core opcode-dispatch loop. Bytecode reading
//! helpers, constant loading, and jump support live in `dispatch_helpers.rs`.

use crate::bytecode::opcode::Op;

use super::coerce::{abstract_eq, strict_eq, to_boolean, to_number, typeof_str};
use super::coerce_ops::{op_bitnot, op_neg, op_not, op_pos, op_void, BitwiseOp, NumericBinaryOp};
use super::dispatch_iter::{CloseCompletion, DelegateStep};
use super::frame::{FrameKind, HandlerEntry};
use super::ops::{parse_array_index_u16, try_as_array_index};
use super::value::{
    FrameCompletion, GeneratorStatus, JsValue, ObjectId, ObjectKind, PropertyKey, VmError,
};
use super::VmInner;

/// ECMA-262 §13.5.1.2 Runtime Semantics: Evaluation, `UnaryExpression : delete
/// UnaryExpression` step 4.f: strict-mode TypeError message when `[[Delete]]`
/// returns `false`.
const NON_CONFIGURABLE_DELETE_MSG: &str = "Cannot delete property: property is not configurable";

/// ECMA-262 §13.5.1.2 `UnaryExpression : delete UnaryExpression` step 4.c
/// `? ToObject(ref.[[Base]])`.  Null/undefined throw TypeError (via ToObject);
/// other primitives are boxed to their wrapper so their `[[Delete]]` applies to
/// the (temporary) wrapper.
fn resolve_delete_base(vm: &mut VmInner, obj: JsValue) -> Result<super::value::ObjectId, VmError> {
    match obj {
        JsValue::Object(id) => Ok(id),
        _ => super::coerce::to_object(vm, obj),
    }
}

// ---------------------------------------------------------------------------
// Main dispatch loop
// ---------------------------------------------------------------------------

impl VmInner {
    /// Execute bytecode until the current call frame returns.
    pub(crate) fn run(&mut self) -> Result<JsValue, VmError> {
        self.run_with_delegate(None)
    }

    /// Only a frame paused at YieldStar supplies a completion. Its first
    /// instruction consumes it, so a nested call has its own independent input.
    #[allow(clippy::too_many_lines)] // single dispatch loop
    pub(super) fn run_with_delegate(
        &mut self,
        mut received: Option<FrameCompletion>,
    ) -> Result<JsValue, VmError> {
        let entry_frame_depth = self.frames.len() - 1;

        loop {
            let frame_idx = self.frames.len() - 1;
            let func_id = self.frames[frame_idx].func_id;
            let ip = self.frames[frame_idx].ip;

            let bytecode = &self.compiled_functions[func_id.0 as usize].bytecode;
            if ip >= bytecode.len() {
                // Fell off the end → implicit ReturnUndefined.
                if frame_idx == entry_frame_depth {
                    let completion = match self.frames[frame_idx].kind {
                        // ECMA-262 §16.1.6 ScriptEvaluation step 13.a + 13.b.i +
                        // 17 / §19.2.1.1 PerformEval step 29.a + 30.a + 33 —
                        // script/eval bodies surface the last
                        // ExpressionStatement value captured by the entry-
                        // gated `Op::PopCompletion` arm (13.b.i / 30.a are the
                        // empty→`undefined` normalization).
                        FrameKind::Eval => {
                            let v = self.completion_value;
                            self.completion_value = JsValue::Undefined;
                            v
                        }
                        // ECMA-262 §10.2.1.4 OrdinaryCallEvaluateBody +
                        // §15.2.3 step 4 — function bodies implicit-return
                        // `ReturnCompletion(undefined)`.
                        FrameKind::Function => JsValue::Undefined,
                    };
                    return self.finish_frame(completion);
                }
                self.complete_inline_frame(JsValue::Undefined, entry_frame_depth)?;
                continue;
            }

            let op_byte = bytecode[ip];
            let op = Op::from_byte(op_byte).ok_or_else(|| {
                VmError::internal(format!("invalid opcode: {op_byte:#x} at ip={ip}"))
            })?;
            self.frames[frame_idx].ip = ip + 1;

            match op {
                // ── Stack manipulation ──────────────────────────────
                Op::PushUndefined => self.stack.push(JsValue::Undefined),
                Op::PushNull => self.stack.push(JsValue::Null),
                Op::PushTrue => self.stack.push(JsValue::Boolean(true)),
                Op::PushFalse => self.stack.push(JsValue::Boolean(false)),
                Op::PushI8 => {
                    let val = self.read_i8_op();
                    self.stack.push(JsValue::Number(f64::from(val)));
                }
                Op::PushConst => {
                    let idx = self.read_u32_op();
                    // B-1 (P0a-1 §5.2): an error is thrown where the
                    // literal is evaluated (ECMA-262 §17 paragraph 1).  Before
                    // PR-1 the only error reaching this site is the lazy-regexp
                    // deviation `#11-vm-regexp-syntax-error-surface` (a
                    // spec-valid literal never throws here).
                    match self.load_constant(func_id, idx) {
                        Ok(val) => self.stack.push(val),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::Dup => {
                    let val = self.peek()?;
                    self.stack.push(val);
                }
                Op::Pop => {
                    // A pure discard — see `Op::PopCompletion` for the recording
                    // variant.  Internal housekeeping must not write
                    // `completion_value`: it is not this stack slot's owner.
                    self.pop()?;
                }
                Op::PopCompletion => {
                    let val = self.pop()?;
                    // Capture the last ExpressionStatement value into
                    // `completion_value` only for script/`eval` bodies
                    // (ECMA-262 §16.1.6 step 13.a / §19.2.1.1 step 29.a).
                    if frame_idx == entry_frame_depth
                        && self.frames[frame_idx].kind == FrameKind::Eval
                    {
                        self.completion_value = val;
                    }
                }
                Op::Swap => {
                    let len = self.stack.len();
                    if len < 2 {
                        return Err(VmError::internal("stack underflow on Swap"));
                    }
                    self.stack.swap(len - 1, len - 2);
                }
                Op::PopUnder => {
                    // Body in `dispatch_helpers.rs` — see `op_pop_under`.
                    self.op_pop_under()?;
                }

                // ── Local access ────────────────────────────────────
                Op::GetLocal => {
                    let slot = self.read_u16_op() as usize;
                    let base = self.frames[frame_idx].base;
                    let val = self.stack[base + slot];
                    self.stack.push(val);
                }
                Op::SetLocal => {
                    let slot = self.read_u16_op() as usize;
                    let val = self.peek()?;
                    let base = self.frames[frame_idx].base;
                    self.stack[base + slot] = val;
                }
                Op::CheckTdz => {
                    let slot = self.read_u16_op() as usize;
                    if self.frames[frame_idx].is_in_tdz(slot) {
                        let err = VmError::reference_error(
                            "Cannot access variable before initialization",
                        );
                        self.throw_error(err, entry_frame_depth)?;
                    }
                }
                Op::InitLocal => {
                    let slot = self.read_u16_op() as usize;
                    self.frames[frame_idx].clear_tdz(slot);
                }
                Op::CloseLocal => {
                    let slot = self.read_u16_op() as usize;
                    self.close_local(frame_idx, slot);
                }
                Op::FreshLocal => {
                    let slot = self.read_u16_op() as usize;
                    self.close_local(frame_idx, slot);
                    self.frames[frame_idx].set_tdz(slot);
                }

                // ── Upvalue access ──────────────────────────────────
                Op::GetUpvalue => {
                    let idx = self.read_u16_op() as usize;
                    let uv_id = self.frames[frame_idx].upvalue_ids[idx];
                    let val = self.read_upvalue(uv_id);
                    self.stack.push(val);
                }
                Op::SetUpvalue => {
                    let idx = self.read_u16_op() as usize;
                    let val = self.peek()?;
                    let uv_id = self.frames[frame_idx].upvalue_ids[idx];
                    self.write_upvalue(uv_id, val);
                }

                // ── Global access ───────────────────────────────────
                Op::GetGlobal => {
                    let name_idx = self.read_u32_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    if let Some(val) = self.globals.get(&name_id).copied() {
                        self.stack.push(val);
                    } else {
                        // Fall back to the global object (supports accessor properties
                        // defined via Object.defineProperty(globalThis, ...)).
                        // Check property existence on the global object, then resolve.
                        let global_obj = self.global_object;
                        let pk = PropertyKey::String(name_id);
                        if let Some(result) = super::coerce::get_property(self, global_obj, pk) {
                            match self.resolve_property(result, JsValue::Object(global_obj)) {
                                Ok(val) => self.stack.push(val),
                                Err(e) => {
                                    self.throw_error(e, entry_frame_depth)?;
                                }
                            }
                        } else {
                            let name_str = self.strings.get_utf8(name_id);
                            let msg = format!("{name_str} is not defined");
                            let err = VmError::reference_error(&msg);
                            self.throw_error(err, entry_frame_depth)?;
                        }
                    }
                }
                Op::SetGlobal => {
                    let name_idx = self.read_u32_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    let val = self.peek()?;
                    // §8.1.1.2.5: assigning to an undeclared binding throws
                    // ReferenceError.
                    let exists_on_global = {
                        let pk = PropertyKey::String(name_id);
                        self.globals.contains_key(&name_id)
                            || super::coerce::get_property(self, self.global_object, pk).is_some()
                    };
                    if exists_on_global {
                        // Delegate to set_property_val, which invokes any
                        // accessor setter on globalThis and syncs the
                        // globals HashMap only on a DataWritten outcome.
                        let global_obj = self.global_object;
                        if let Err(e) =
                            self.set_property_val(JsValue::Object(global_obj), name_id, val)
                        {
                            self.throw_error(e, entry_frame_depth)?;
                        }
                    } else {
                        let name_str = self.strings.get_utf8(name_id);
                        let msg = format!("{name_str} is not defined");
                        let err = VmError::reference_error(&msg);
                        self.throw_error(err, entry_frame_depth)?;
                    }
                }

                // ── Arithmetic ──────────────────────────────────────
                Op::Add => {
                    let b = self.pop()?;
                    let a = self.pop()?;
                    match self.op_add(a, b) {
                        Ok(r) => self.stack.push(r),
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                        }
                    }
                }
                // Numeric binary ops share a common shape: pick the enum
                // variant, run the coerced binary op, propagate via throw
                // path on error.
                Op::Sub | Op::Mul | Op::Div | Op::Mod | Op::Exp => {
                    let numop = match op {
                        Op::Sub => NumericBinaryOp::Sub,
                        Op::Mul => NumericBinaryOp::Mul,
                        Op::Div => NumericBinaryOp::Div,
                        Op::Mod => NumericBinaryOp::Rem,
                        _ => NumericBinaryOp::Exp,
                    };
                    if let Err(e) = self.binary_numeric(numop) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Bitwise ─────────────────────────────────────────
                // Same shape as the numeric group — pick the enum variant,
                // run the coerced bitwise op, rethrow via the handler path.
                Op::BitAnd | Op::BitOr | Op::BitXor | Op::Shl | Op::Shr | Op::UShr => {
                    let bitop = match op {
                        Op::BitAnd => BitwiseOp::And,
                        Op::BitOr => BitwiseOp::Or,
                        Op::BitXor => BitwiseOp::Xor,
                        Op::Shl => BitwiseOp::Shl,
                        Op::Shr => BitwiseOp::Shr,
                        _ => BitwiseOp::UShr,
                    };
                    if let Err(e) = self.binary_bitwise(bitop) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Comparison ──────────────────────────────────────
                Op::Eq => {
                    let b = self.pop()?;
                    let a = self.pop()?;
                    match abstract_eq(self, a, b) {
                        Ok(r) => self.stack.push(JsValue::Boolean(r)),
                        Err(e) => {
                            let thrown = self.vm_error_to_thrown(&e);
                            if self.handle_exception(thrown, entry_frame_depth) {
                                continue;
                            }
                            return Err(e);
                        }
                    }
                }
                Op::NotEq => {
                    let b = self.pop()?;
                    let a = self.pop()?;
                    match abstract_eq(self, a, b) {
                        Ok(r) => self.stack.push(JsValue::Boolean(!r)),
                        Err(e) => {
                            let thrown = self.vm_error_to_thrown(&e);
                            if self.handle_exception(thrown, entry_frame_depth) {
                                continue;
                            }
                            return Err(e);
                        }
                    }
                }
                Op::StrictEq => {
                    let b = self.pop()?;
                    let a = self.pop()?;
                    self.stack.push(JsValue::Boolean(strict_eq(self, a, b)));
                }
                Op::StrictNotEq => {
                    let b = self.pop()?;
                    let a = self.pop()?;
                    self.stack.push(JsValue::Boolean(!strict_eq(self, a, b)));
                }
                Op::Lt => {
                    if let Err(e) = self.relational_op(false, false) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::LtEq => {
                    if let Err(e) = self.relational_op(false, true) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::Gt => {
                    if let Err(e) = self.relational_op(true, false) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::GtEq => {
                    if let Err(e) = self.relational_op(true, true) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                Op::Instanceof => {
                    let rhs = self.pop()?;
                    let lhs = self.pop()?;
                    match self.op_instanceof(lhs, rhs) {
                        Ok(result) => self.stack.push(JsValue::Boolean(result)),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::In => {
                    let rhs = self.pop()?;
                    let lhs = self.pop()?;
                    match self.op_in(lhs, rhs) {
                        Ok(result) => self.stack.push(JsValue::Boolean(result)),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }

                // ── Unary ───────────────────────────────────────────
                Op::Neg | Op::Pos | Op::IncrementNumeric | Op::DecrementNumeric => {
                    let a = self.pop()?;
                    let result = match op {
                        Op::Neg => op_neg(self, a),
                        Op::Pos => op_pos(self, a),
                        _ => self.update_numeric(a, op == Op::IncrementNumeric),
                    };
                    match result {
                        Ok(r) => self.stack.push(r),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::Not => {
                    let a = self.pop()?;
                    self.stack.push(op_not(self, a));
                }
                Op::BitNot => {
                    let a = self.pop()?;
                    match op_bitnot(self, a) {
                        Ok(r) => self.stack.push(r),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::TypeOf => {
                    let a = self.pop()?;
                    let s = typeof_str(self, a);
                    self.stack.push(JsValue::String(s));
                }
                Op::TypeOfGlobal => {
                    let name_idx = self.read_u32_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    let val = if let Some(&v) = self.globals.get(&name_id) {
                        v
                    } else {
                        // Fall back to global object (supports accessor properties).
                        let global_obj = self.global_object;
                        let pk = PropertyKey::String(name_id);
                        match super::coerce::get_property(self, global_obj, pk) {
                            Some(result) => {
                                match self.resolve_property(result, JsValue::Object(global_obj)) {
                                    Ok(v) => v,
                                    Err(e) => {
                                        self.throw_error(e, entry_frame_depth)?;
                                        continue;
                                    }
                                }
                            }
                            None => JsValue::Undefined,
                        }
                    };
                    let s = typeof_str(self, val);
                    self.stack.push(JsValue::String(s));
                }
                Op::Void => {
                    self.pop()?;
                    self.stack.push(op_void());
                }

                // ── Update operations ───────────────────────────────
                Op::IncLocal | Op::DecLocal => {
                    let slot = self.read_u16_op() as usize;
                    let prefix = self.read_u8_op() != 0;
                    let base = self.frames[frame_idx].base;
                    match to_number(self, self.stack[base + slot]) {
                        Ok(old) => {
                            let new = if op == Op::IncLocal {
                                old + 1.0
                            } else {
                                old - 1.0
                            };
                            self.stack[base + slot] = JsValue::Number(new);
                            let push_val = if prefix { new } else { old };
                            self.stack.push(JsValue::Number(push_val));
                        }
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::IncProp | Op::DecProp => {
                    let name_idx = self.read_u32_op();
                    let prefix = self.read_u8_op() != 0;
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    let obj_val = self.pop()?;
                    let old = match self.get_property_val(obj_val, name_id) {
                        Ok(v) => v,
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                            continue;
                        }
                    };
                    match to_number(self, old) {
                        Ok(old_num) => {
                            let new_num = if op == Op::IncProp {
                                old_num + 1.0
                            } else {
                                old_num - 1.0
                            };
                            if let JsValue::Object(id) = obj_val {
                                if let Err(e) = self.set_property_val(
                                    JsValue::Object(id),
                                    name_id,
                                    JsValue::Number(new_num),
                                ) {
                                    self.throw_error(e, entry_frame_depth)?;
                                    continue;
                                }
                            }
                            self.stack.push(JsValue::Number(if prefix {
                                new_num
                            } else {
                                old_num
                            }));
                        }
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::IncElem | Op::DecElem => {
                    // Body in `dispatch_helpers.rs` — see `op_inc_dec_elem`.
                    if let Err(e) = self.op_inc_dec_elem(op == Op::IncElem) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Control flow ────────────────────────────────────
                Op::Jump => {
                    let offset = self.read_u32_op().cast_signed();
                    self.jump_relative(offset);
                }
                Op::JumpIfFalse => {
                    let offset = self.read_u32_op().cast_signed();
                    let val = self.pop()?;
                    if !to_boolean(self, val) {
                        self.jump_relative(offset);
                    }
                }
                Op::JumpIfTrue => {
                    let offset = self.read_u32_op().cast_signed();
                    let val = self.pop()?;
                    if to_boolean(self, val) {
                        self.jump_relative(offset);
                    }
                }
                Op::JumpIfNullish => {
                    let offset = self.read_u32_op().cast_signed();
                    let val = self.peek()?;
                    if val.is_nullish() {
                        self.jump_relative(offset);
                    }
                }
                Op::JumpIfNotNullish => {
                    let offset = self.read_u32_op().cast_signed();
                    let val = self.peek()?;
                    if !val.is_nullish() {
                        self.jump_relative(offset);
                    }
                }

                // ── Return ──────────────────────────────────────────
                Op::Return => {
                    let val = self.pop()?;
                    if frame_idx == entry_frame_depth {
                        return self.finish_frame(val);
                    }
                    self.complete_inline_frame(val, entry_frame_depth)?;
                }
                Op::ReturnUndefined => {
                    // The compiler emits this op only where a body ends, so
                    // every statement has finished: the frame holds its
                    // locals and nothing else. A value above them was left by
                    // an expression or statement that is not balanced.
                    debug_assert_eq!(
                        self.stack.len() - self.frames[frame_idx].base,
                        self.compiled_functions[func_id.0 as usize].local_count as usize,
                        "operands left at the end of function {:?}",
                        self.compiled_functions[func_id.0 as usize].name,
                    );
                    if frame_idx == entry_frame_depth {
                        let return_val = match self.frames[frame_idx].kind {
                            // ECMA-262 §16.1.6 ScriptEvaluation step 13.a +
                            // 13.b.i + 17 / §19.2.1.1 PerformEval step 29.a +
                            // 30.a + 33 — script/`eval` bodies surface the
                            // last ExpressionStatement value captured by
                            // the entry-gated `Op::PopCompletion` arm.
                            FrameKind::Eval => {
                                let v = self.completion_value;
                                self.completion_value = JsValue::Undefined;
                                v
                            }
                            // ECMA-262 §15.2.3 EvaluateFunctionBody step 4 —
                            // a function body implicit-returns
                            // `ReturnCompletion(undefined)`. For this result,
                            // §10.2.2 [[Construct]] returns thisArg for a base
                            // constructor (step 13) or reads the derived
                            // binding via ? GetThisBinding (steps 14–17).
                            FrameKind::Function => JsValue::Undefined,
                        };
                        return self.finish_frame(return_val);
                    }
                    self.complete_inline_frame(JsValue::Undefined, entry_frame_depth)?;
                }

                // ── Property access (Step 4 stubs) ──────────────────
                Op::GetProp => {
                    let name_idx = self.read_u32_op();
                    let ic_idx = self.read_u32_op() as usize;
                    let obj_val = self.pop()?;
                    match self.ic_get_prop(func_id, name_idx, ic_idx, obj_val) {
                        Ok(val) => self.stack.push(val),
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                        }
                    }
                }
                Op::SetProp => {
                    let name_idx = self.read_u32_op();
                    let ic_idx = self.read_u32_op() as usize;
                    let val = self.pop()?;
                    let obj_val = self.pop()?;
                    match self.ic_set_prop(func_id, name_idx, ic_idx, obj_val, val) {
                        Ok(v) => self.stack.push(v),
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                        }
                    }
                }
                Op::GetElem => {
                    let key = self.pop()?;
                    let obj = self.pop()?;
                    match self.get_element(obj, key) {
                        Ok(val) => self.stack.push(val),
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                        }
                    }
                }
                Op::GetElemRef => {
                    // Body in `dispatch_helpers.rs` — see `op_get_elem_ref`.
                    if let Err(e) = self.op_get_elem_ref() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::SetElem => {
                    let val = self.pop()?;
                    let key = self.pop()?;
                    let obj = self.pop()?;
                    if let Err(e) = self.set_element(obj, key, val) {
                        self.throw_error(e, entry_frame_depth)?;
                        continue;
                    }
                    self.stack.push(val);
                }
                Op::DeleteProp => {
                    let name_idx = self.read_u32_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    let pk = PropertyKey::String(name_id);
                    let obj_val = self.pop()?;
                    let id = match resolve_delete_base(self, obj_val) {
                        Ok(id) => id,
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                            continue;
                        }
                    };
                    match self.try_delete_property(id, pk) {
                        Ok(true) => self.stack.push(JsValue::Boolean(true)),
                        // §13.5.1.2 step 4.f: `delete` operator throws
                        // TypeError in strict mode when [[Delete]] returns
                        // false.  All code is strict, so we always throw.
                        Ok(false) => self.throw_error(
                            VmError::type_error(NON_CONFIGURABLE_DELETE_MSG),
                            entry_frame_depth,
                        )?,
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::DeleteElem => {
                    let key = self.pop()?;
                    let obj_val = self.pop()?;
                    let id = match resolve_delete_base(self, obj_val) {
                        Ok(id) => id,
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                            continue;
                        }
                    };
                    // Resolve array index from Number or String key.
                    let arr_idx = match key {
                        JsValue::Number(n) => try_as_array_index(n),
                        JsValue::String(sid) => parse_array_index_u16(self.strings.get(sid)),
                        _ => None,
                    };
                    // Fast path: array element present → set to Empty.
                    if let Some(allowed) =
                        arr_idx.and_then(|idx| self.delete_present_dense(id, idx))
                    {
                        if !allowed {
                            self.throw_error(
                                VmError::type_error(NON_CONFIGURABLE_DELETE_MSG),
                                entry_frame_depth,
                            )?;
                            continue;
                        }
                        self.stack.push(JsValue::Boolean(true));
                    } else {
                        match self
                            .make_property_key(key)
                            .and_then(|pk| self.try_delete_property(id, pk))
                        {
                            Ok(true) => self.stack.push(JsValue::Boolean(true)),
                            // §13.5.1.2 step 4.f: strict-mode throw when
                            // [[Delete]] returns false.
                            Ok(false) => self.throw_error(
                                VmError::type_error(NON_CONFIGURABLE_DELETE_MSG),
                                entry_frame_depth,
                            )?,
                            Err(e) => self.throw_error(e, entry_frame_depth)?,
                        }
                    }
                }

                // ── Object/Array creation ───────────────────────────
                Op::CreateObject => self.op_create_object(),
                Op::DefineProperty => {
                    let name_idx = self.read_u32_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    self.op_define_property(name_id)?;
                }
                Op::DefineComputedProperty => {
                    self.op_define_computed(super::shape::PropertyAttrs::DATA, entry_frame_depth)?;
                }
                Op::DefineComputedMethod => {
                    self.op_define_computed(
                        super::shape::PropertyAttrs::METHOD,
                        entry_frame_depth,
                    )?;
                }
                Op::CreateArray => self.op_create_array(),
                Op::ArrayPush => self.op_array_push()?,
                Op::ArrayHole => self.op_array_hole()?,
                Op::ArraySpread => {
                    if let Err(e) = self.op_array_spread() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::ToPropertyKey => {
                    if let Err(e) = self.op_to_property_key() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::SetFunctionName => {
                    if let Err(e) = self.op_set_function_name() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::SpreadObject => {
                    let excluded = self.read_u16_op();
                    if let Err(e) = self.op_spread_object(excluded) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Template ────────────────────────────────────────
                Op::TemplateConcat => {
                    let count = self.read_u32_op() as usize;
                    if let Err(e) = self.op_template_concat(count) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Function call ───────────────────────────────────
                Op::Call | Op::CallMethod => {
                    let argc = usize::from(self.read_u8_op());
                    let ic = Some(self.read_u32_op() as usize);
                    let result = if op == Op::Call {
                        self.ic_call(func_id, argc, ic)
                    } else {
                        self.ic_call_method(func_id, argc, ic)
                    };
                    if let Err(e) = result {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::CallSpread | Op::CallMethodSpread | Op::NewSpread | Op::SuperCallSpread => {
                    let argc = match self.lay_out_call_args() {
                        Ok(n) => n,
                        Err(e) => {
                            self.throw_error(e, entry_frame_depth)?;
                            continue;
                        }
                    };
                    let result = match op {
                        Op::CallSpread => self.ic_call(func_id, argc, None),
                        Op::CallMethodSpread => self.ic_call_method(func_id, argc, None),
                        Op::NewSpread => self.do_new(argc),
                        _ => self.op_super_call(argc),
                    };
                    if let Err(e) = result {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::New | Op::SuperCall => {
                    let argc = usize::from(self.read_u8_op());
                    let result = if op == Op::New {
                        self.do_new(argc)
                    } else {
                        self.op_super_call(argc)
                    };
                    if let Err(e) = result {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::PushThis => {
                    // ResolveThisBinding → GetThisBinding on the frame's
                    // record.  Outer `Err` (a VM invariant violation) is
                    // propagated, not made catchable; the inner one is the
                    // spec's throw.
                    match self.this_binding(&self.frames[frame_idx].this_env)? {
                        Ok(this) => self.stack.push(this),
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                Op::Closure => {
                    let const_idx = self.read_u32_op();
                    self.create_closure(func_id, const_idx)?;
                }

                // ── Exception handling ───────────────────────────────
                Op::PushExceptionHandler => {
                    use crate::bytecode::control::handler_pc;
                    let catch_ip = handler_pc(self.read_u32_op());
                    let finally_ip = handler_pc(self.read_u32_op());
                    let stack_depth = self.stack.len();
                    let frame = self.frames.last_mut().unwrap();
                    frame.exception_handlers.push(HandlerEntry::Protected {
                        catch_ip,
                        finally_ip,
                        stack_depth,
                    });
                }
                Op::PopExceptionHandler => {
                    let frame = self.frames.last_mut().unwrap();
                    frame.exception_handlers.pop();
                }
                Op::ThrowTypeError => {
                    // Body in `dispatch_helpers.rs` — see `op_throw_type_error`.
                    let err = self.op_throw_type_error(func_id);
                    self.throw_error(err, entry_frame_depth)?;
                }
                Op::Throw => {
                    let val = self.pop()?;
                    self.throw_value(val, entry_frame_depth)?;
                }
                Op::PushException => {
                    let exc = self.current_exception;
                    self.stack.push(exc);
                }
                Op::BeginFinally => {
                    self.frames[frame_idx]
                        .exception_handlers
                        .push(HandlerEntry::Finally(FrameCompletion::Normal(
                            JsValue::Undefined,
                        )));
                }
                Op::EndFinally => {
                    let Some(HandlerEntry::Finally(saved)) =
                        self.frames[frame_idx].exception_handlers.pop()
                    else {
                        return Err(VmError::internal("EndFinally without active finally"));
                    };
                    match saved {
                        FrameCompletion::Normal(_) => {}
                        FrameCompletion::Throw(e) => {
                            self.throw_value(e, entry_frame_depth)?;
                        }
                        FrameCompletion::Return(value) => {
                            if !self.route_abrupt(saved) {
                                if frame_idx == entry_frame_depth {
                                    return self.finish_frame(value);
                                }
                                self.complete_inline_frame(value, entry_frame_depth)?;
                            }
                        }
                    }
                }

                // ── Switch ──────────────────────────────────────────
                Op::SwitchJump => {
                    let _table_idx = self.read_u32_op();
                    // Will be fully implemented later.
                    self.pop()?;
                }

                // ── Accessor property definition ────────────────────
                Op::DefineGetter => {
                    let name_idx = self.read_u32_op();
                    let flags = self.read_u8_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    self.op_define_accessor(name_id, true, flags)?;
                }
                Op::DefineSetter => {
                    let name_idx = self.read_u32_op();
                    let flags = self.read_u8_op();
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    self.op_define_accessor(name_id, false, flags)?;
                }
                Op::DefineComputedGetter | Op::DefineComputedSetter => {
                    let enumerable = self.read_u8_op() & 1 != 0;
                    self.op_define_computed_accessor(
                        op == Op::DefineComputedGetter,
                        enumerable,
                        entry_frame_depth,
                    )?;
                }

                // ── Arguments object ────────────────────────────────
                Op::CreateArguments => {
                    let args = self.frames[frame_idx]
                        .actual_args
                        .take()
                        .unwrap_or_default();
                    let len = args.len();
                    // GC safety: args (taken from frame) are in a Rust-local Vec.
                    let saved_gc = self.gc_enabled;
                    self.gc_enabled = false;
                    let args_obj = self.alloc_object(super::value::Object {
                        kind: ObjectKind::Arguments { values: args },
                        storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
                        prototype: self.object_prototype,
                        extensible: true,
                    });
                    self.gc_enabled = saved_gc;
                    // Set the `length` property.
                    let length_key = PropertyKey::String(self.well_known.length);
                    #[allow(clippy::cast_precision_loss)]
                    // arguments.length is non-enumerable (§10.4.4.5).
                    self.define_shaped_property(
                        args_obj,
                        length_key,
                        super::value::PropertyValue::Data(JsValue::Number(len as f64)),
                        super::shape::PropertyAttrs::METHOD,
                    );
                    self.stack.push(JsValue::Object(args_obj));
                }

                // ── Stubs for remaining opcodes ─────────────────────
                Op::TaggedTemplate => {
                    let _count = self.read_u8_op();
                    // Simplified stub.
                    self.stack.push(JsValue::Undefined);
                }

                // ── Iteration ───────────────────────────────────────
                Op::GetIterator => {
                    if let Err(e) = self.op_get_iterator() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::YieldStar => {
                    let input = received
                        .take()
                        .unwrap_or(FrameCompletion::Normal(JsValue::Undefined));
                    match self.delegate_step(input) {
                        Ok(DelegateStep::Yield(result)) => {
                            // Re-enter this instruction with the same record.
                            self.frames[frame_idx].ip = ip;
                            super::natives_generator::op_yield_suspend(
                                self,
                                frame_idx,
                                JsValue::Object(result),
                                GeneratorStatus::SuspendedDelegate,
                            )?;
                            return Ok(JsValue::Undefined);
                        }
                        Ok(DelegateStep::Complete(value)) => {
                            self.pop()?;
                            self.stack.push(value);
                        }
                        Ok(DelegateStep::Return(value)) => {
                            if !self.route_abrupt(FrameCompletion::Return(value)) {
                                self.pop_frame();
                                return Ok(value);
                            }
                        }
                        Err(e) => self.throw_error(e, entry_frame_depth)?,
                    }
                }
                op @ (Op::GetAsyncIterator
                | Op::AsyncIteratorNext
                | Op::UnpackAsyncStep
                | Op::AsyncIteratorReturn
                | Op::CheckIteratorReturn) => {
                    if let Err(e) = self.async_iterator_op(op) {
                        // VM-defined guard for synchronous calls only. Once
                        // a reaction rejects with RangeError it is an ordinary
                        // JS rejection subject to §7.4.15 step 5.
                        if op == Op::AsyncIteratorReturn && e.is_resource_limit() {
                            return Err(e);
                        }
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::IteratorNext => {
                    if let Err(e) = self.op_iterator_next() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::IteratorRest => {
                    if let Err(e) = self.op_iterator_rest() {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::IteratorClose => {
                    if let Err(e) = self.op_iterator_close(CloseCompletion::NonThrow) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::IteratorCloseThrow => {
                    if let Err(e) = self.op_iterator_close(CloseCompletion::Throw) {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }
                Op::DestructureElem | Op::Debugger => {
                    // Destructuring stubs / no-op instructions.
                }
                Op::DefaultIfUndefined | Op::DestructureProp => {
                    self.read_u32_op();
                }
                Op::ObjectRest => {
                    self.read_u16_op();
                }

                // ── Class (Step 9 stubs) ────────────────────────────
                Op::CreateClass => {
                    self.read_u32_op();
                    self.pop()?; // super
                    self.stack.push(JsValue::Undefined);
                }
                Op::DefineMethod => {
                    let name_idx = self.read_u32_op();
                    let _flags = self.read_u8_op(); // flags byte (static|kind)
                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                    self.op_define_method(name_id)?;
                }
                Op::DefineField => {
                    // ECMA-262 §7.3.6 CreateDataPropertyOrThrow; the operands
                    // stay rooted until the property is defined.
                    self.op_define_computed(super::shape::PropertyAttrs::DATA, entry_frame_depth)?;
                }
                Op::SetInstanceElements => {
                    let key_count = usize::from(self.read_u16_op());
                    self.op_set_instance_elements(key_count)?;
                }
                // It only starts the call: an error here is a VM invariant
                // violation, propagated and not made catchable.
                Op::InitializeFields => self.op_initialize_fields()?,
                Op::SetPrototype => {
                    // `[child parent -- child]` — set child.[[Prototype]] = parent.
                    // parent must be Object or Null. Used by class-chain setup
                    // (\[C16\] constructorParent / protoParent wiring). Narrow
                    // fast path: `child` is always a freshly-allocated, extensible
                    // ctor or prototype object emitted within compile_class, so
                    // the OrdinarySetPrototypeOf non-extensible + cycle checks
                    // can't fire here by construction. User-facing
                    // `Object.setPrototypeOf` takes the full spec path via
                    // `native_object_set_prototype_of` (which performs both
                    // checks) — do NOT reuse this opcode for user-controlled
                    // receivers.
                    let parent = self.pop()?;
                    let child = self.peek()?;
                    let JsValue::Object(child_id) = child else {
                        let e = VmError::type_error("SetPrototype: receiver must be an object");
                        self.throw_error(e, entry_frame_depth)?;
                        continue;
                    };
                    let new_proto: Option<ObjectId> = match parent {
                        JsValue::Object(id) => Some(id),
                        JsValue::Null => None,
                        _ => {
                            // Spec-aligned class-heritage wording (ECMA-262
                            // §15.7.14 ClassDefinitionEvaluation step 8.h.ii
                            // throws TypeError when protoParent,
                            // `Get(superclass, "prototype")`, is neither an
                            // Object nor null). Mirrors
                            // V8 / SpiderMonkey error text for
                            // `class A extends 1 {}`.
                            let e = VmError::type_error(
                                "Class extends value is not a constructor or null",
                            );
                            self.throw_error(e, entry_frame_depth)?;
                            continue;
                        }
                    };
                    self.get_object_mut(child_id).prototype = new_proto;
                }
                Op::AssertConstructor => {
                    // `[value -- ]` ECMA-262 §15.7.14 step 8
                    // ClassDefinitionEvaluation: the heritage value
                    // must be either `null` (step 8.f — protoParent
                    // = null, ctorParent = %Function.prototype%)
                    // or a constructor (step 8.g throws). Other values
                    // (arrow functions, other primitives, ordinary objects)
                    // throw TypeError at class-definition time. VM defect (#11-vm-symbol-bigint-class-heritage):
                    // CallableOnly also rejects Symbol and BigInt as heritage.
                    // Emitted by `compile_class` for the Expr arm
                    // BEFORE the prototype splices; the splice phase
                    // then runtime-branches on Null so the null path
                    // matches `ClassHeritage::Null`.
                    let value = self.pop()?;
                    let ok = matches!(value, JsValue::Null)
                        || matches!(value, JsValue::Object(id) if super::construct_admission::is_constructor(self, id));
                    if !ok {
                        let e =
                            VmError::type_error("Class extends value is not a constructor or null");
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── For-in iteration ────────────────────────────────
                Op::ForInIterator | Op::ForInNext => {
                    let step = if op == Op::ForInIterator {
                        self.op_for_in_iterator()
                    } else {
                        self.op_for_in_next()
                    };
                    if let Err(e) = step {
                        self.throw_error(e, entry_frame_depth)?;
                    }
                }

                // ── Private (Step 9 stubs) ──────────────────────────
                Op::GetPrivate | Op::SetPrivate | Op::PrivateIn => {
                    self.read_u32_op();
                    // Simplified: leave as-is or push undefined.
                    if op == Op::GetPrivate {
                        self.pop()?;
                        self.stack.push(JsValue::Undefined);
                    } else if op == Op::SetPrivate {
                        // [obj val -- val]
                        let val = self.pop()?;
                        self.pop()?;
                        self.stack.push(val);
                    } else {
                        self.pop()?;
                        self.stack.push(JsValue::Boolean(false));
                    }
                }
                Op::GetSuperProp | Op::SetSuperProp | Op::GetSuperElem => {
                    if matches!(op, Op::GetSuperProp | Op::SetSuperProp) {
                        self.read_u32_op();
                    }
                    if op == Op::SetSuperProp {
                        let val = self.pop()?;
                        self.stack.push(val);
                    } else {
                        self.stack.push(JsValue::Undefined);
                    }
                }

                // ── Generator/Async ─────────────────────────────────
                Op::Yield | Op::Await => {
                    let value = self.pop()?;
                    if let Err(error) = super::natives_generator::op_yield_suspend(
                        self,
                        frame_idx,
                        value,
                        GeneratorStatus::SuspendedYield,
                    ) {
                        self.throw_error(error, entry_frame_depth)?;
                        continue;
                    }
                    if self.frames.len() <= entry_frame_depth {
                        // resume_generator takes `generator_yielded` out
                        // of the VM to decide yield vs return; the raw
                        // return value here is ignored by that path.
                        return Ok(JsValue::Undefined);
                    }
                    // Generator frame popped but we're below the entry
                    // frame — control resumes in the caller's frame on
                    // the next loop iteration.
                }
                // ── Misc stubs ──────────────────────────────────────
                Op::NewTarget => {
                    self.op_new_target();
                }
                Op::ImportMeta => {
                    self.stack.push(JsValue::Undefined);
                }
                Op::DynamicImport => {
                    self.pop()?;
                    self.stack.push(JsValue::Undefined);
                }
                Op::GetModuleVar => {
                    self.read_u16_op();
                    self.stack.push(JsValue::Undefined);
                }
                Op::Wide => {
                    return Err(VmError::internal("Wide prefix not yet supported"));
                }
            }
        }
    }

    /// ECMA-262 §10.2.2 steps 12–17. Both inline and reentrant runs
    /// must read the live receiver before dropping a constructor frame.
    fn finish_frame(&mut self, value: JsValue) -> Result<JsValue, VmError> {
        let frame = self.frames.last().unwrap();
        let result = if !frame.mode.is_construct() || matches!(value, JsValue::Object(_)) {
            Ok(value)
        } else if !self.get_compiled(frame.func_id).is_derived_ctor {
            Ok(frame.new_instance.map_or(value, JsValue::Object))
        } else if !matches!(value, JsValue::Undefined) {
            Err(VmError::type_error(
                "Derived constructor must return an object or undefined",
            ))
        } else {
            self.this_binding(&frame.this_env)?
        };
        self.pop_frame();
        result
    }

    fn complete_inline_frame(&mut self, value: JsValue, depth: usize) -> Result<(), VmError> {
        match self.finish_frame(value) {
            Ok(value) => self.stack.push(value),
            Err(error) => self.throw_error(error, depth)?,
        }
        Ok(())
    }

    // Helper methods live in dispatch_helpers.rs.
}
