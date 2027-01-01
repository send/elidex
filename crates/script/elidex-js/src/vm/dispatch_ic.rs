//! Inline cache fast paths for property access and call dispatch.
//!
//! Extracted from `dispatch.rs` to keep the main dispatch loop concise.
//! Each method encapsulates the IC hit/miss logic for a single opcode.

use super::frame::{FrameThisEnv, ThisEnvId};
use super::global_env::{DeclarativeBinding, GlobalReference};
use super::ic::{ICHolder, LayoutId, PropertyIC};
use super::inner::live_place;
use super::property_lookup::FoundProperty;
use super::value::{
    FuncId, JsCalleeInfo, JsValue, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::VmInner;

impl VmInner {
    /// GetProp with IC. Attempts the IC fast path for object receivers, falls
    /// back to the slow path on miss, and handles non-object receivers
    /// (primitives with prototype lookup).
    pub(super) fn ic_get_prop(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
        obj_val: JsValue,
    ) -> Result<JsValue, VmError> {
        if let JsValue::Object(obj_id) = obj_val {
            // A data-* attribute can shadow a prototype slot without
            // changing the layout of either the dataset or its prototype.
            if self.get_object(obj_id).kind.has_virtual_names() {
                let name = self.constant_to_string_id(func_id, name_idx)?;
                return self.get_property_val(obj_val, name);
            }
            #[cfg(test)]
            {
                self.ic_get_prop_cache_paths += 1;
            }
            // The layout does not cover an array's own length and elements, and
            // a plain object with the same layout can have filled the cache.
            if matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. }) {
                let name = self.constant_to_string_id(func_id, name_idx)?;
                if let Some(own) = self.array_property(obj_id, PropertyKey::String(name)) {
                    return self.resolve_slot(own.slot, obj_val);
                }
            }
            if let Some(slot) = self.ic_hit(func_id, ic_idx, obj_id) {
                return self.resolve_slot(slot, obj_val);
            }
            let name_id = self.constant_to_string_id(func_id, name_idx)?;
            return match self.locate_property(obj_id, PropertyKey::String(name_id))? {
                // A plain receiver can share its layout and prototype with
                // a TypedArray. Never cache a prototype hit that would mask
                // the latter's integer-indexed [[Get]] (§10.4.5.5).
                #[cfg(feature = "engine")]
                Some(found) if found.hops == 1 && self.is_canonical_numeric_name(name_id) => {
                    self.resolve_property(found.result, obj_val)
                }
                Some(found) => self.ic_get_found(func_id, ic_idx, obj_id, &found),
                None => Ok(JsValue::Undefined),
            };
        }

        // Non-object receiver
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.get_property_val(obj_val, name_id)
    }

    /// GetGlobal with IC: a read of the declarative record, or of the global
    /// object, which has no virtual own names and is not an array. A name that
    /// an object on its prototype chain has outside its storage is not cached.
    pub(super) fn ic_get_global(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
    ) -> Result<JsValue, VmError> {
        let global = self.global_object;
        if let Some(binding) = self.ic_declarative(func_id, ic_idx) {
            if let Ok(value) = binding.get_value() {
                return Ok(value);
            }
        } else if let Some(slot) = self.ic_hit(func_id, ic_idx, global) {
            return self.resolve_slot(slot, JsValue::Object(global));
        }
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.get_global_binding(name_id, (func_id, ic_idx))
    }

    /// SetGlobal with IC: the hit is a write of an initialized mutable binding
    /// of the declarative record, or Set (ECMA-262 §7.3.4) of an own writable
    /// data property of the global object, an ordinary object for this. The
    /// slow path throws for a binding that takes no value.
    pub(super) fn ic_set_global(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
        value: JsValue,
    ) -> Result<(), VmError> {
        if let Some(binding) = self.ic_declarative(func_id, ic_idx) {
            if binding.set_mutable(value).is_ok() {
                return Ok(());
            }
        } else if let Some(stored) = self.ic_global_data(func_id, ic_idx) {
            *stored = value;
            return Ok(());
        }
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        let (reference, _) = self.resolve_global_binding(name_id)?;
        if let GlobalReference::Declarative(position) = reference {
            self.fill_declarative_ic(position, func_id, ic_idx);
        }
        self.set_global_binding(name_id, reference, value, (func_id, ic_idx))
    }

    /// ResolveGlobal with IC: the hit is a binding of the declarative record,
    /// or a property of the global object, own or inherited, that is where it
    /// was.
    pub(super) fn ic_resolve_global(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
    ) -> Result<GlobalReference, VmError> {
        if let Some(position) = self.ic_declarative_position(func_id, ic_idx) {
            return Ok(GlobalReference::Declarative(position));
        }
        let global = self.global_object;
        if self.ic_guard(func_id, ic_idx, global).is_some() {
            return Ok(GlobalReference::Object);
        }
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        let (reference, place) = self.resolve_global_binding(name_id)?;
        if let GlobalReference::Declarative(position) = reference {
            self.fill_declarative_ic(position, func_id, ic_idx);
        } else if let Some(place) = place {
            self.fill_get_prop_ic(global, &place, func_id, ic_idx);
        }
        Ok(reference)
    }

    /// The write through a reference that needs no lookup: to a mutable,
    /// initialized binding of the declarative record, or to the cached own
    /// writable data property of the global object. Answers whether it wrote.
    #[inline]
    pub(super) fn write_cached_global(
        &mut self,
        func_id: FuncId,
        ic_idx: usize,
        reference: GlobalReference,
        value: JsValue,
    ) -> bool {
        match reference {
            GlobalReference::Declarative(position) => {
                let binding = self.global_declarative.at_mut(position);
                binding.set_mutable(value).is_ok()
            }
            GlobalReference::Object => {
                if let Some(stored) = self.ic_global_data(func_id, ic_idx) {
                    *stored = value;
                    true
                } else {
                    false
                }
            }
            GlobalReference::Unresolvable => false,
        }
    }

    /// SetGlobalRef with IC. A reference to the declarative record names its
    /// binding and needs no cache. For a name that resolved in the object record
    /// the hit is a write of an own writable data property. The declarative
    /// record does not have the name then: a script that gives it one takes the
    /// layout number of the global object away, and no cache records the
    /// property after that. And the property is there, so the second
    /// HasProperty of §9.1.1.2.5 would answer true.
    pub(super) fn ic_set_global_ref(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
        reference: GlobalReference,
        value: JsValue,
    ) -> Result<(), VmError> {
        if self.write_cached_global(func_id, ic_idx, reference, value) {
            return Ok(());
        }
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.set_global_binding(name_id, reference, value, (func_id, ic_idx))
    }

    /// IncGlobal and DecGlobal with IC. ToNumeric of a Number runs no script, so
    /// one check of the guard serves the read and the write. For any other old
    /// value it can, and the slow path holds the reference across it.
    pub(super) fn ic_update_global(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
        ic_idx: usize,
        increment: bool,
        prefix: bool,
    ) -> Result<JsValue, VmError> {
        let step = |old: f64| if increment { old + 1.0 } else { old - 1.0 };
        let result = |old, new| Ok(JsValue::Number(if prefix { new } else { old }));
        if let Some(binding) = self.ic_declarative(func_id, ic_idx) {
            if let Some((old, new)) = binding.step_number(increment) {
                return result(old, new);
            }
        } else if let Some(stored) = self.ic_global_data(func_id, ic_idx) {
            if let JsValue::Number(old) = *stored {
                let new = step(old);
                *stored = JsValue::Number(new);
                return result(old, new);
            }
        }
        let name_id = self.constant_to_string_id(func_id, name_idx)?;
        self.update_global_binding(name_id, increment, prefix, (func_id, ic_idx))
    }

    /// The cached binding of the declarative record. The position needs no other
    /// guard: a script that gives the name to the declarative record cannot take
    /// it back. Whether the binding is initialized and mutable is for the caller.
    #[inline]
    fn ic_declarative(
        &mut self,
        func_id: FuncId,
        ic_idx: usize,
    ) -> Option<&mut DeclarativeBinding> {
        let position = self.ic_declarative_position(func_id, ic_idx)?;
        Some(self.global_declarative.at_mut(position))
    }

    /// The position that the cache holds, if it is one of the declarative
    /// record.
    #[inline]
    fn ic_declarative_position(&self, func_id: FuncId, ic_idx: usize) -> Option<usize> {
        let ic = self.compiled_functions[func_id.0 as usize]
            .ic_slots
            .get(ic_idx)?
            .as_ref()?;
        (ic.receiver_layout == LayoutId::Declarative).then(|| usize::from(ic.slot))
    }

    /// Record in the inline cache that the name is in the declarative record. A
    /// position that does not fit leaves the cache as it is.
    pub(super) fn fill_declarative_ic(&mut self, position: usize, func_id: FuncId, ic_idx: usize) {
        let Ok(slot) = u16::try_from(position) else {
            return;
        };
        let caches = &mut self.compiled_functions[func_id.0 as usize].ic_slots;
        if let Some(cache) = caches.get_mut(ic_idx) {
            *cache = Some(PropertyIC {
                receiver_layout: LayoutId::Declarative,
                slot,
                holder: ICHolder::Own,
            });
        }
    }

    /// The value of the cached property, if every guard holds and it is an own
    /// writable data property of the global object.
    #[inline]
    fn ic_global_data(&mut self, func_id: FuncId, ic_idx: usize) -> Option<&mut JsValue> {
        let global = self.global_object;
        let (ic, _) = self.ic_guard(func_id, ic_idx, global)?;
        let ICHolder::Own = ic.holder else {
            return None;
        };
        let position = ic.slot;
        let object = self.objects[global.0 as usize].as_mut()?;
        object.storage.writable_data_at(position, &self.shapes)
    }

    /// Finish a read that missed: fill the cache with the place the walk found,
    /// then answer with what the walk copied out. A getter runs last.
    pub(super) fn ic_get_found(
        &mut self,
        func_id: FuncId,
        ic_idx: usize,
        obj_id: ObjectId,
        found: &FoundProperty,
    ) -> Result<JsValue, VmError> {
        self.fill_get_prop_ic(obj_id, found, func_id, ic_idx);
        self.resolve_property(found.result, JsValue::Object(obj_id))
    }

    /// What the holder stores at the cached position, if every guard holds.
    #[inline]
    fn ic_hit(&self, func_id: FuncId, ic_idx: usize, obj_id: ObjectId) -> Option<PropertyValue> {
        let (ic, holder) = self.ic_guard(func_id, ic_idx, obj_id)?;
        Some(holder.value_at(ic.slot))
    }

    /// The cache and the storage its position is in, if every guard holds. The
    /// guards say where the property is, not what it is now.
    #[inline]
    pub(super) fn ic_guard(
        &self,
        func_id: FuncId,
        ic_idx: usize,
        obj_id: ObjectId,
    ) -> Option<(&PropertyIC, &PropertyStorage)> {
        let ic = self.compiled_functions[func_id.0 as usize]
            .ic_slots
            .get(ic_idx)?
            .as_ref()?;
        let obj = self.live_object(obj_id)?;
        if !obj.storage.has_layout(ic.receiver_layout) {
            return None;
        }
        let holder = match ic.holder {
            ICHolder::Own => &obj.storage,
            ICHolder::Proto {
                proto_layout,
                proto_id,
            } => {
                if obj.prototype != Some(proto_id) {
                    return None;
                }
                let proto = &self.live_object(proto_id)?.storage;
                if !proto.has_layout(proto_layout) {
                    return None;
                }
                proto
            }
        };
        Some((ic, holder))
    }

    /// SetProp with IC. Returns the value that was set (to push on stack).
    pub(super) fn ic_set_prop(
        &mut self,
        func_id: FuncId,
        name_idx: u32,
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
                            ic.receiver_layout == LayoutId::Shape(*shape)
                                && matches!(ic.holder, ICHolder::Own)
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
    /// record for it — VM-defined representation); every other
    /// callee binds the caller-provided receiver verbatim, which is step 5 for
    /// strict code (no ToObject).  Code that is not strict does the same, until
    /// `#11-vm-legacy-this-coercion`.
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
        let object = live_place(
            self.objects.get(id.0 as usize).and_then(Option::as_ref),
            #[cfg(test)]
            self.gc_every_allocation,
            #[cfg(test)]
            id,
        );
        let Some(elements) = object.and_then(|object| object.kind.packed_arguments()) else {
            return Err(VmError::internal("expected argument array"));
        };
        let count = super::ops::checked_arg_count(0, elements.len())?;
        self.stack
            .try_reserve(count)
            .map_err(|_| VmError::range_error("Argument stack full"))?;
        self.stack.pop();
        self.stack.extend(elements);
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
