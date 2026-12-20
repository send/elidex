//! Inline cache fast paths for property access and call dispatch.
//!
//! Extracted from `dispatch.rs` to keep the main dispatch loop concise.
//! Each method encapsulates the IC hit/miss logic for a single opcode.

use super::frame::{FrameThisEnv, ThisEnvId};
use super::value::{FuncId, JsCalleeInfo, JsValue, ObjectKind, VmError};
use super::VmInner;

impl VmInner {
    /// GetProp with IC. Attempts the IC fast path for object receivers, falls
    /// back to the slow path on miss, and handles non-object receivers
    /// (primitives with prototype lookup).
    pub(super) fn ic_get_prop(
        &mut self,
        func_id: FuncId,
        name_idx: u16,
        ic_idx: usize,
        obj_val: JsValue,
    ) -> Result<JsValue, VmError> {
        if let JsValue::Object(obj_id) = obj_val {
            // A data-* attribute can shadow a prototype slot without
            // changing the shape of either the dataset or its prototype.
            #[cfg(feature = "engine")]
            if matches!(
                self.get_object(obj_id).kind,
                ObjectKind::DOMStringMap { .. }
            ) {
                let name = self.constant_to_string_id(func_id, name_idx)?;
                return self.get_property_val(obj_val, name);
            }
            // A plain object with the same shape and prototype can have
            // populated a prototype IC for this array's own length.
            if matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. }) {
                let name = self.constant_to_string_id(func_id, name_idx)?;
                if name == self.well_known.length {
                    return self.get_property_val(obj_val, name);
                }
            }
            // IC fast path: object receiver + Shaped storage + shape guard
            let ic_hit = {
                let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
                if let super::value::PropertyStorage::Shaped { shape, .. } = &obj.storage {
                    self.compiled_functions[func_id.0 as usize]
                        .ic_slots
                        .get(ic_idx)
                        .and_then(|s| s.as_ref())
                        .filter(|ic| ic.receiver_shape == *shape)
                        .map(|ic| (ic.slot, ic.holder))
                } else {
                    None
                }
            };

            if let Some((slot, holder)) = ic_hit {
                let val = match &holder {
                    super::ic::ICHolder::Own => {
                        let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
                        if let super::value::PropertyStorage::Shaped { slots, .. } = &obj.storage {
                            match slots[slot as usize] {
                                super::value::PropertyValue::Data(v) => v,
                                super::value::PropertyValue::Accessor {
                                    getter: Some(g), ..
                                } => self.call(g, obj_val, &[])?,
                                super::value::PropertyValue::Accessor { .. } => JsValue::Undefined,
                            }
                        } else {
                            unreachable!()
                        }
                    }
                    super::ic::ICHolder::Proto {
                        proto_shape,
                        proto_slot,
                        proto_id,
                    } => {
                        // Prototype pointer + shape double guard
                        let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
                        let proto_ok = obj.prototype == Some(*proto_id);
                        if proto_ok {
                            let proto_obj = self.objects[proto_id.0 as usize].as_ref().unwrap();
                            if let super::value::PropertyStorage::Shaped {
                                shape: ps, slots, ..
                            } = &proto_obj.storage
                            {
                                if *ps == *proto_shape {
                                    match slots[*proto_slot as usize] {
                                        super::value::PropertyValue::Data(v) => v,
                                        super::value::PropertyValue::Accessor {
                                            getter: Some(g),
                                            ..
                                        } => self.call(g, obj_val, &[])?,
                                        super::value::PropertyValue::Accessor { .. } => {
                                            JsValue::Undefined
                                        }
                                    }
                                } else {
                                    // Proto shape mismatch -> slow path
                                    let name_id = self.constant_to_string_id(func_id, name_idx)?;
                                    self.get_prop_slow(obj_val, obj_id, name_id, func_id, ic_idx)?
                                }
                            } else {
                                let name_id = self.constant_to_string_id(func_id, name_idx)?;
                                self.get_prop_slow(obj_val, obj_id, name_id, func_id, ic_idx)?
                            }
                        } else {
                            let name_id = self.constant_to_string_id(func_id, name_idx)?;
                            self.get_prop_slow(obj_val, obj_id, name_id, func_id, ic_idx)?
                        }
                    }
                };
                return Ok(val);
            }

            // IC miss -> slow path + IC update
            let name_id = self.constant_to_string_id(func_id, name_idx)?;
            let val = self.get_prop_slow(obj_val, obj_id, name_id, func_id, ic_idx)?;
            return Ok(val);
        }

        // Non-object receiver -> existing slow path
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.get_property_val(obj_val, name_id)
    }

    /// SetProp with IC. Returns the value that was set (to push on stack).
    pub(super) fn ic_set_prop(
        &mut self,
        func_id: FuncId,
        name_idx: u16,
        ic_idx: usize,
        obj_val: JsValue,
        val: JsValue,
    ) -> Result<JsValue, VmError> {
        if let JsValue::Object(obj_id) = obj_val {
            // IC fast path: own writable data property on Shaped object
            let ic_hit = {
                let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
                if let super::value::PropertyStorage::Shaped { shape, .. } = &obj.storage {
                    self.compiled_functions[func_id.0 as usize]
                        .ic_slots
                        .get(ic_idx)
                        .and_then(|s| s.as_ref())
                        .filter(|ic| {
                            ic.receiver_shape == *shape
                                && matches!(ic.holder, super::ic::ICHolder::Own)
                        })
                        .map(|ic| ic.slot)
                } else {
                    None
                }
            };

            if let Some(slot) = ic_hit {
                // Verify writable + data at the cached slot
                let shapes = &self.shapes;
                let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
                if let super::value::PropertyStorage::Shaped { shape, slots, .. } = &mut obj.storage
                {
                    let entry = &shapes[*shape as usize].ordered_entries[slot as usize];
                    if entry.1.writable && !entry.1.is_accessor {
                        slots[slot as usize] = super::value::PropertyValue::Data(val);
                        // Sync global object
                        if obj_id == self.global_object {
                            let name_id = self.constant_to_string_id(func_id, name_idx)?;
                            self.globals.insert(name_id, val);
                        }
                        return Ok(val);
                    }
                }
            }

            // IC miss -> slow path + IC update
            let name_id = self.constant_to_string_id(func_id, name_idx)?;
            self.set_prop_slow(obj_val, obj_id, name_id, val, func_id, ic_idx)?;
            return Ok(val);
        }

        // Non-object receiver -> existing slow path
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.set_property_val(obj_val, name_id, val)?;
        Ok(val)
    }

    /// Extract JS function info from a callee object.
    /// Returns `Some(JsCalleeInfo)` for JS functions, `None` for native/other.
    pub(super) fn extract_js_callee(
        &self,
        callee_id: super::value::ObjectId,
    ) -> Option<JsCalleeInfo> {
        let obj = self.get_object(callee_id);
        if let ObjectKind::Function(fo) = &obj.kind {
            Some(JsCalleeInfo {
                func_id: fo.func_id,
                upvalue_ids: fo.upvalue_ids.clone(),
                this_mode: fo.this_mode,
                this_env: fo.this_env,
                callee_obj_id: callee_id,
            })
        } else {
            None
        }
    }

    /// The callee frame's this-environment (OrdinaryCallBindThis): a
    /// lexical (arrow) callee reaches its closure's record (step 2 returns
    /// without binding: the arrow's own Function Environment Record is
    /// `lexical`, which GetThisEnvironment skips, so the VM allocates no
    /// record for it — VM-defined representation); a strict
    /// callee binds the caller-provided receiver verbatim (step 5: in strict
    /// code `thisArg` is used as is, no ToObject).
    #[inline]
    pub(super) fn this_env_for_call(
        this_mode: super::value::ThisMode,
        receiver: JsValue,
        this_env: Option<ThisEnvId>,
    ) -> FrameThisEnv {
        match this_mode {
            super::value::ThisMode::Lexical => FrameThisEnv::lexical(this_env),
            super::value::ThisMode::Strict => FrameThisEnv::bound(receiver),
        }
    }

    /// Replace the internal dense array with the ordinary argument slots.
    /// The array stays rooted while reserving capacity. Borrowing its storage
    /// across the transfer excludes any VM allocation or JS re-entry.
    pub(super) fn lay_out_call_args(&mut self) -> Result<usize, VmError> {
        let JsValue::Object(id) = self.peek()? else {
            return Err(VmError::internal("expected packed arguments"));
        };
        let Some(ObjectKind::Array { elements, .. }) = self
            .objects
            .get(id.0 as usize)
            .and_then(Option::as_ref)
            .map(|object| &object.kind)
        else {
            return Err(VmError::internal("expected argument array"));
        };
        let count = super::ops::checked_arg_count(0, elements.len())?;
        self.stack
            .try_reserve(count)
            .map_err(|_| VmError::range_error("Argument stack full"))?;
        self.stack.pop();
        self.stack
            .extend(elements.iter().copied().map(JsValue::or_undefined));
        Ok(count)
    }

    /// Try the call IC fast path. Returns `Some(JsCalleeInfo)` on hit.
    fn try_call_ic(
        &self,
        caller_func_id: FuncId,
        call_ic_idx: Option<usize>,
        callee_id: super::value::ObjectId,
    ) -> Option<JsCalleeInfo> {
        let ic = self.compiled_functions[caller_func_id.0 as usize]
            .call_ic_slots
            .get(call_ic_idx?)?
            .as_ref()
            .filter(|ic| ic.callee == callee_id)?;
        Some(JsCalleeInfo {
            func_id: ic.func_id,
            upvalue_ids: ic.upvalue_ids.clone(),
            this_mode: ic.this_mode,
            this_env: ic.this_env,
            callee_obj_id: callee_id,
        })
    }

    /// Call with IC. For JS callees, pushes a frame inline (single dispatcher).
    /// For native callees, calls synchronously via `self.call()`.
    pub(super) fn ic_call(
        &mut self,
        caller_func_id: FuncId,
        argc: usize,
        call_ic_idx: Option<usize>,
    ) -> Result<(), VmError> {
        let args_start = self.stack.len() - argc;
        let callee_val = self.stack[args_start - 1];

        let JsValue::Object(callee_id) = callee_val else {
            return Err(VmError::type_error("not a function"));
        };

        // IC hit: skip object-table lookup entirely.
        if let Some(callee) = self.try_call_ic(caller_func_id, call_ic_idx, callee_id) {
            let this =
                Self::this_env_for_call(callee.this_mode, JsValue::Undefined, callee.this_env);
            self.push_js_call_frame(callee, this, argc, 1, None, super::value::CallMode::Call)?;
            return Ok(());
        }

        // IC miss: extract callee info from object.
        if let Some(callee) = self.extract_js_callee(callee_id) {
            let this =
                Self::this_env_for_call(callee.this_mode, JsValue::Undefined, callee.this_env);
            self.populate_call_ic(caller_func_id, call_ic_idx, callee_val);
            self.push_js_call_frame(callee, this, argc, 1, None, super::value::CallMode::Call)?;
            return Ok(());
        }

        // Native function or non-callable: delegate to call() (synchronous).
        let call_args: Vec<JsValue> = self.stack[args_start..].to_vec();
        self.stack.truncate(args_start - 1);
        let result = self.call(callee_id, JsValue::Undefined, &call_args)?;
        self.stack.push(result);
        self.populate_call_ic(caller_func_id, call_ic_idx, callee_val);
        Ok(())
    }

    /// CallMethod with IC. For JS callees, pushes a frame inline.
    pub(super) fn ic_call_method(
        &mut self,
        caller_func_id: FuncId,
        argc: usize,
        call_ic_idx: Option<usize>,
    ) -> Result<(), VmError> {
        // Stack: [receiver, callee, arg0..argN]
        let args_start = self.stack.len() - argc;
        let callee = self.stack[args_start - 1];
        let receiver = self.stack[args_start - 2];

        let JsValue::Object(callee_id) = callee else {
            return Err(VmError::type_error("not a function"));
        };

        // IC hit: skip object-table lookup entirely.
        if let Some(callee_info) = self.try_call_ic(caller_func_id, call_ic_idx, callee_id) {
            let this =
                Self::this_env_for_call(callee_info.this_mode, receiver, callee_info.this_env);
            self.push_js_call_frame(
                callee_info,
                this,
                argc,
                2,
                None,
                super::value::CallMode::Call,
            )?;
            return Ok(());
        }

        // IC miss: extract callee info from object.
        if let Some(callee_info) = self.extract_js_callee(callee_id) {
            let this =
                Self::this_env_for_call(callee_info.this_mode, receiver, callee_info.this_env);
            self.populate_call_ic(caller_func_id, call_ic_idx, callee);
            self.push_js_call_frame(
                callee_info,
                this,
                argc,
                2,
                None,
                super::value::CallMode::Call,
            )?;
            return Ok(());
        }

        // Native function or non-callable: delegate to call() (synchronous).
        let call_args: Vec<JsValue> = self.stack[args_start..].to_vec();
        self.stack.truncate(args_start - 2);
        let result = self.call(callee_id, receiver, &call_args)?;
        self.stack.push(result);
        self.populate_call_ic(caller_func_id, call_ic_idx, callee);
        Ok(())
    }

    /// Populate a call IC slot after a successful slow-path call.
    fn populate_call_ic(
        &mut self,
        func_id: FuncId,
        call_ic_idx: Option<usize>,
        callee_val: JsValue,
    ) {
        let Some(call_ic_idx) = call_ic_idx else {
            return;
        };
        if let JsValue::Object(callee_id) = callee_val {
            if let Some(ic) = self.collect_call_ic(callee_id) {
                if let Some(slot) = self.compiled_functions[func_id.0 as usize]
                    .call_ic_slots
                    .get_mut(call_ic_idx)
                {
                    *slot = Some(ic);
                }
            }
        }
    }
}
