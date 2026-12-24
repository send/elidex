//! Named-property access operations: get, set, delete, IC collection,
//! and the `ordinary_set` / `lookup_on_proto` primitives shared with
//! [`super::ops_element`] for `obj[key]` reads and writes.
//!
//! Extracted from `ops.rs` to keep that file focused on operator
//! helpers, exception handling, and function call mechanics.  Element
//! access (`get_element` / `set_element` plus the TypedArray
//! integer-indexed exotic dispatch and Array / Arguments dense
//! fast paths) was further split out into [`super::ops_element`]
//! during the 1000-line cleanup tranche 2.

use super::coerce::{find_inherited_property, InheritedProperty, PropertyResult};
use super::value::{
    FuncId, JsValue, ObjectId, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Property access
// ---------------------------------------------------------------------------

/// Whether `ordinary_set` wrote or created an own data property.
/// Used by `set_property_val` to decide whether to sync `globals`.
/// Note: setter calls are ES2020-successful but do NOT produce a
/// `DataWritten` result, because the setter controls its own writes.
pub(super) enum SetOutcome {
    DataWritten,
    NoDataWrite,
}

impl ObjectKind {
    /// Virtual names can change without a shape transition.
    #[inline]
    pub(super) fn has_virtual_names(&self) -> bool {
        #[cfg(feature = "engine")]
        {
            super::host::legacy_own::supports(self) || matches!(self, Self::RestrictedWindow { .. })
        }
        #[cfg(not(feature = "engine"))]
        {
            let _ = self;
            false
        }
    }
}

#[cfg(feature = "engine")]
#[cold]
#[inline(never)]
fn virtual_name(
    vm: &mut VmInner,
    holder: ObjectId,
    key: PropertyKey,
) -> Result<Option<JsValue>, VmError> {
    if let Some(value) = vm.window_property(holder, key)? {
        return Ok(Some(value));
    }
    let PropertyKey::String(sid) = key else {
        return Ok(None);
    };
    vm.try_host_property(holder, JsValue::String(sid))
        .transpose()
}

/// OrdinaryGet and HasProperty examine each holder before moving to its
/// prototype. A host descriptor may shadow an inherited ordinary property.
pub(super) fn walk_property<V: std::ops::Deref<Target = VmInner>, E>(
    mut vm: V,
    id: ObjectId,
    key: PropertyKey,
    mut host: impl FnMut(&mut V, ObjectId) -> Result<Option<JsValue>, E>,
) -> Result<Option<PropertyResult>, E> {
    let mut current = Some(id);
    for _ in 0..super::coerce::PROTO_CHAIN_LIMIT {
        let Some(holder) = current else { break };
        let Some(obj) = vm.objects[holder.0 as usize].as_ref() else {
            break;
        };
        let indexed = if matches!(obj.kind, ObjectKind::Array { .. }) {
            vm.array_property(holder, key)
        } else {
            None
        };
        if let Some(slot) = indexed
            .as_ref()
            .map(|p| &p.slot)
            .or_else(|| obj.storage.get(key, &vm.shapes).map(|(slot, _)| slot))
        {
            return Ok(Some(match slot {
                PropertyValue::Data(v) => PropertyResult::Data(*v),
                PropertyValue::Accessor {
                    getter: Some(g), ..
                } => PropertyResult::Getter(*g),
                PropertyValue::Accessor { getter: None, .. } => {
                    PropertyResult::Data(JsValue::Undefined)
                }
            }));
        }
        current = obj.prototype;
        if obj.kind.has_virtual_names() {
            if let Some(value) = host(&mut vm, holder)? {
                return Ok(Some(PropertyResult::Data(value)));
            }
        }
    }
    Ok(None)
}

impl VmInner {
    pub(super) fn lookup_property(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Result<Option<PropertyResult>, VmError> {
        #[cfg(feature = "engine")]
        {
            walk_property(self, id, key, |vm, holder| virtual_name(vm, holder, key))
        }
        #[cfg(not(feature = "engine"))]
        Ok(super::coerce::get_property(self, id, key))
    }

    // §10.4.3 String exotic objects expose non-writable, non-configurable indices.
    fn string_own_key(&self, id: ObjectId, key: PropertyKey) -> bool {
        let (ObjectKind::StringWrapper(s), PropertyKey::String(k)) =
            (&self.get_object(id).kind, key)
        else {
            return false;
        };
        k == self.well_known.length
            || super::ops::parse_array_index_u16(self.strings.get(k))
                .is_some_and(|i| i < self.strings.get(*s).len())
    }

    /// Resolve a `PropertyResult` to a `JsValue`, invoking the getter if needed.
    pub(crate) fn resolve_property(
        &mut self,
        result: PropertyResult,
        receiver: JsValue,
    ) -> Result<JsValue, VmError> {
        match result {
            PropertyResult::Data(v) => Ok(v),
            PropertyResult::Getter(g) => self.call(g, receiver, &[]),
        }
    }

    /// Look up `pk` on a prototype object and resolve (invoke getter if accessor).
    /// Returns `Undefined` if the prototype is `None` or the property is not found.
    pub(super) fn lookup_on_proto(
        &mut self,
        proto: Option<super::value::ObjectId>,
        pk: PropertyKey,
        receiver: JsValue,
    ) -> Result<JsValue, VmError> {
        if let Some(proto_id) = proto {
            match self.lookup_property(proto_id, pk)? {
                Some(result) => self.resolve_property(result, receiver),
                None => Ok(JsValue::Undefined),
            }
        } else {
            Ok(JsValue::Undefined)
        }
    }

    pub(crate) fn get_property_val(
        &mut self,
        obj: JsValue,
        key: StringId,
    ) -> Result<JsValue, VmError> {
        // §7.2.1 RequireObjectCoercible: property reads on null/undefined
        // must throw TypeError before any prototype-chain walk.
        super::coerce::require_object_coercible(obj)?;
        let pk = PropertyKey::String(key);
        match obj {
            JsValue::Object(id) => {
                // Dot and bracket reads share Web IDL named-property visibility.
                #[cfg(feature = "engine")]
                if matches!(
                    self.get_object(id).kind,
                    ObjectKind::DOMStringMap { .. }
                        | ObjectKind::NamedNodeMap
                        | ObjectKind::HtmlCollection
                        | ObjectKind::CSSStyleDeclaration { .. }
                        | ObjectKind::CSSRuleStyleDeclaration { .. }
                ) {
                    return self.get_element(obj, JsValue::String(key));
                }
                // Storage (localStorage / sessionStorage) named-
                // property exotic [[Get]] — `localStorage.k` reads
                // the stored value, falling through to prototype
                // for built-in method names.
                #[cfg(all(feature = "engine", feature = "compat-webapi"))]
                if matches!(self.get_object(id).kind, ObjectKind::Storage { .. }) {
                    if let Some(result) =
                        super::host::storage::try_get(self, id, JsValue::String(key))
                    {
                        return result;
                    }
                }
                if id == self.global_object {
                    if let Some(result) = self.lookup_property(id, pk)? {
                        return self.resolve_property(result, obj);
                    }
                    if let Some(&val) = self.globals.get(&key) {
                        return Ok(val);
                    }
                    return Ok(JsValue::Undefined);
                }
                match self.lookup_property(id, pk)? {
                    Some(result) => self.resolve_property(result, obj),
                    None => Ok(JsValue::Undefined),
                }
            }
            JsValue::String(sid) => {
                if key == self.well_known.length {
                    #[allow(clippy::cast_precision_loss)]
                    let len = self.strings.get(sid).len() as f64;
                    Ok(JsValue::Number(len))
                } else {
                    self.lookup_on_proto(self.string_prototype, pk, obj)
                }
            }
            // §6.2.5.5 GetValue step 3.d: the prototype lookup for a primitive
            // base passes `GetThisValue(refRecord)` (the original primitive) as
            // Receiver, independent of any boxing for own-property lookup.  An
            // invoked accessor therefore observes the raw primitive as `this`
            // per §10.1.8.1 OrdinaryGet step 7 (`Call(getter, receiver)`).
            JsValue::Symbol(_) => self.lookup_on_proto(self.symbol_prototype, pk, obj),
            JsValue::Number(_) => self.lookup_on_proto(self.number_prototype, pk, obj),
            JsValue::Boolean(_) => self.lookup_on_proto(self.boolean_prototype, pk, obj),
            JsValue::BigInt(_) => self.lookup_on_proto(self.bigint_prototype, pk, obj),
            _ => Ok(JsValue::Undefined),
        }
    }

    /// GetProp slow path: full property lookup (via `get_property_val`) + IC update.
    pub(crate) fn get_prop_slow(
        &mut self,
        obj_val: JsValue,
        obj_id: ObjectId,
        name_id: StringId,
        func_id: FuncId,
        ic_idx: usize,
    ) -> Result<JsValue, VmError> {
        // Collect IC info BEFORE the full lookup (which may trigger getters).
        let ic_info = self.collect_get_prop_ic(obj_id, PropertyKey::String(name_id));

        // Full property lookup including global object special path, prototype chain, etc.
        let val = self.get_property_val(obj_val, name_id)?;

        // Update IC
        if let Some(ic) = ic_info {
            if let Some(slot) = self.compiled_functions[func_id.0 as usize]
                .ic_slots
                .get_mut(ic_idx)
            {
                *slot = Some(ic);
            }
        }

        Ok(val)
    }

    /// Collect IC info for a GetProp operation without modifying state.
    fn collect_get_prop_ic(
        &self,
        obj_id: ObjectId,
        pk: PropertyKey,
    ) -> Option<super::ic::PropertyIC> {
        if self.is_array_length(obj_id, pk) || self.array_index_key(obj_id, pk).is_some() {
            return None;
        }
        let obj = self.objects[obj_id.0 as usize].as_ref()?;
        let receiver_shape = match &obj.storage {
            super::value::PropertyStorage::Shaped { shape, .. } => *shape,
            super::value::PropertyStorage::Dictionary(_) => return None,
        };

        // Check own property
        if let Some(slot) = self.shapes[receiver_shape as usize].property_map.get(&pk) {
            return Some(super::ic::PropertyIC {
                receiver_shape,
                slot: *slot,
                holder: super::ic::ICHolder::Own,
            });
        }

        // Check immediate prototype
        let proto_id = obj.prototype?;
        let proto_obj = self.objects[proto_id.0 as usize].as_ref()?;
        let proto_shape = match &proto_obj.storage {
            super::value::PropertyStorage::Shaped { shape, .. } => *shape,
            super::value::PropertyStorage::Dictionary(_) => return None,
        };
        let proto_slot = self.shapes[proto_shape as usize].property_map.get(&pk)?;
        Some(super::ic::PropertyIC {
            receiver_shape,
            slot: *proto_slot,
            holder: super::ic::ICHolder::Proto {
                proto_shape,
                proto_slot: *proto_slot,
                proto_id,
            },
        })
    }

    /// SetProp slow path: full property set + IC update (own property only).
    pub(crate) fn set_prop_slow(
        &mut self,
        obj_val: JsValue,
        obj_id: ObjectId,
        name_id: StringId,
        val: JsValue,
        func_id: FuncId,
        ic_idx: usize,
    ) -> Result<(), VmError> {
        // Collect IC info for own property before the set.
        let ic_info = self.collect_set_prop_ic(obj_id, PropertyKey::String(name_id));

        // Full set_property_val (handles prototype chain, strict mode, accessors, etc.)
        self.set_property_val(obj_val, name_id, val)?;

        // Update IC
        if let Some(ic) = ic_info {
            if let Some(slot) = self.compiled_functions[func_id.0 as usize]
                .ic_slots
                .get_mut(ic_idx)
            {
                *slot = Some(ic);
            }
        }

        Ok(())
    }

    /// Collect IC info for a SetProp operation.
    /// Only caches own writable data properties — SetProp never uses the
    /// `Proto` IC holder (writes don't walk the prototype chain for
    /// caching purposes).  GetProp does use `Proto` for inherited reads.
    fn collect_set_prop_ic(
        &self,
        obj_id: ObjectId,
        pk: PropertyKey,
    ) -> Option<super::ic::PropertyIC> {
        if self.is_array_length(obj_id, pk) || self.array_index_key(obj_id, pk).is_some() {
            return None;
        }
        let obj = self.objects[obj_id.0 as usize].as_ref()?;
        let receiver_shape = match &obj.storage {
            super::value::PropertyStorage::Shaped { shape, .. } => *shape,
            super::value::PropertyStorage::Dictionary(_) => return None,
        };
        let slot = *self.shapes[receiver_shape as usize].property_map.get(&pk)?;
        let attrs = self.shapes[receiver_shape as usize].ordered_entries[slot as usize].1;
        // Only cache writable data properties
        if attrs.writable && !attrs.is_accessor {
            Some(super::ic::PropertyIC {
                receiver_shape,
                slot,
                holder: super::ic::ICHolder::Own,
            })
        } else {
            None
        }
    }

    /// Collect Call IC info from a callee ObjectId.
    pub(crate) fn collect_call_ic(&self, callee_id: ObjectId) -> Option<super::ic::CallIC> {
        let obj = self.objects[callee_id.0 as usize].as_ref()?;
        if let ObjectKind::Function(fo) = &obj.kind {
            Some(super::ic::CallIC {
                callee: callee_id,
                func_id: fo.func_id,
                this_mode: fo.this_mode,
                upvalue_ids: fo.upvalue_ids.clone(),
                this_env: fo.this_env,
            })
        } else {
            None
        }
    }

    /// §10.1.10 `[[Delete]]` — delete a named property from an object.
    /// Returns `Ok(true)` if deleted or absent, `Ok(false)` if the property
    /// exists but is non-configurable.  Spec `[[Delete]]` never throws
    /// TypeError on non-configurable; the strict-mode throw is the `delete`
    /// operator's responsibility (§13.5.1.2), applied by the DeleteProp /
    /// DeleteElem opcodes.  Callers that implement spec abstract ops
    /// (e.g. `JSON.parse` reviver §25.5.2.4 step 7.c.i) must honor the
    /// `false` return rather than treating it as an error.
    pub(crate) fn try_delete_property(
        &mut self,
        id: ObjectId,
        pk: PropertyKey,
    ) -> Result<bool, VmError> {
        #[cfg(feature = "engine")]
        self.check_window_write(id)?;
        #[cfg(feature = "engine")]
        if let Some(result) = self.invalid_typed_index(id, pk) {
            return Ok(result);
        }
        // DOMStringMap (HTMLElement.dataset) named-property exotic
        // [[Delete]] — `delete dataset.fooBar` removes the backing
        // `data-foo-bar` attribute via the `dataset.delete` handler
        // (WHATWG HTML §3.2.6 named deleter).  String keys only;
        // Symbol keys fall through to the ordinary path.
        #[cfg(feature = "engine")]
        if matches!(
            self.get_object(id).kind,
            super::value::ObjectKind::DOMStringMap { .. }
        ) {
            if let PropertyKey::String(sid) = pk {
                let result = super::host::dataset::try_delete(self, id, JsValue::String(sid));
                if let Some(r) = result {
                    return r;
                }
            }
        }
        // CSSStyleProperties attributes live on the prototype (Web IDL
        // §3.7.6). Only indexed keys need special deletion behavior.
        #[cfg(feature = "engine")]
        if super::host::css_style_declaration::is_supported_index(self, id, pk)? {
            return Ok(false);
        }
        // Storage named-property exotic [[Delete]] — `delete
        // localStorage.k` removes the stored entry.  Built-in method
        // names fall through to the ordinary delete path (WebIDL §3.10
        // non-`[LegacyOverrideBuiltIns]`).
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        if matches!(
            self.get_object(id).kind,
            super::value::ObjectKind::Storage { .. }
        ) {
            if let PropertyKey::String(sid) = pk {
                let result = super::host::storage::try_delete(self, id, JsValue::String(sid));
                if let Some(r) = result {
                    return r;
                }
            }
        }
        if self.is_array_length(id, pk) || self.string_own_key(id, pk) {
            return Ok(false);
        }
        if let Some(i) = self.array_index_key(id, pk) {
            return Ok(self.delete_array_index(id, i));
        }
        if let Some(slot) = self.argument_slot_mut(id, pk) {
            *slot = JsValue::Empty;
            return Ok(true);
        }
        match self.get_object(id).storage.get(pk, &self.shapes) {
            None => return Ok(true),
            Some((_, attrs)) if !attrs.configurable => return Ok(false),
            Some(_) => {}
        }
        // Only convert to Dictionary when we're actually going to remove.
        self.convert_to_dictionary(id).remove(pk);
        if id == self.global_object {
            if let PropertyKey::String(sid) = pk {
                self.globals.remove(&sid);
            }
        }
        Ok(true)
    }

    /// §10.1.9.2 OrdinarySetWithOwnDescriptor: dispatch a set based on the own
    /// descriptor on the target, falling back to the prototype chain.  Writes
    /// funnel through `write_data_to_receiver`, which enforces §10.1.9.2
    /// step 2.b / 2.e (Receiver must be an Object).
    ///
    /// `id` is the target `O` (the lookup object, possibly a primitive
    /// wrapper from `ToObject`); `receiver` is the original base value flowing
    /// through PutValue.  For primitive receivers the two differ — data
    /// writes fail with TypeError in that case.
    pub(super) fn ordinary_set(
        &mut self,
        id: ObjectId,
        pk: PropertyKey,
        val: JsValue,
        receiver: JsValue,
    ) -> Result<SetOutcome, VmError> {
        self.ordinary_set_with_throw::<true>(id, pk, val, receiver)
    }

    fn ordinary_set_with_throw<const THROW: bool>(
        &mut self,
        id: ObjectId,
        pk: PropertyKey,
        val: JsValue,
        receiver: JsValue,
    ) -> Result<SetOutcome, VmError> {
        enum OwnDesc {
            DataWritable,
            DataReadOnly,
            Setter(ObjectId),
            NoSetter,
        }

        if matches!(receiver, JsValue::Object(r) if r == id) {
            if let Some(slot) = self.argument_slot_mut(id, pk) {
                *slot = val;
                return Ok(SetOutcome::DataWritten);
            }
        }
        if self.string_own_key(id, pk) {
            return Err(VmError::type_error("Cannot assign to read only property"));
        }
        if self.is_array_length(id, pk) && matches!(receiver, JsValue::Object(r) if r == id) {
            self.array_set_length(id, super::array_length::LengthWrite::Set(val))?;
            return Ok(SetOutcome::DataWritten);
        }
        // Unsupported indices can reach an inherited setter before
        // [[DefineOwnProperty]] is attempted on the receiver.
        #[cfg(feature = "engine")]
        if super::host::legacy_own::supports(&self.get_object(id).kind)
            && super::host::legacy_own::try_set_index(
                self,
                id,
                pk,
                val,
                matches!(receiver,JsValue::Object(r) if r==id),
            )?
        {
            return Ok(SetOutcome::DataWritten);
        }
        // Step 1: read own descriptor on target (no mutation yet).
        let own = {
            let obj_ref = self.objects[id.0 as usize].as_ref().unwrap();
            let indexed = self.array_property(id, pk);
            indexed
                .as_ref()
                .map(|p| (&p.slot, p.attrs()))
                .or_else(|| obj_ref.storage.get(pk, &self.shapes))
                .map(|(slot, attrs)| match slot {
                    PropertyValue::Data(_) if attrs.writable => OwnDesc::DataWritable,
                    PropertyValue::Data(_) => OwnDesc::DataReadOnly,
                    PropertyValue::Accessor {
                        setter: Some(s), ..
                    } => OwnDesc::Setter(*s),
                    PropertyValue::Accessor { setter: None, .. } => OwnDesc::NoSetter,
                })
        };

        if let Some(desc) = own {
            return match desc {
                OwnDesc::DataWritable => self.write_data_to_receiver(pk, val, receiver),
                OwnDesc::DataReadOnly | OwnDesc::NoSetter if !THROW => Ok(SetOutcome::NoDataWrite),
                OwnDesc::DataReadOnly => {
                    Err(VmError::type_error("Cannot assign to read only property"))
                }
                OwnDesc::Setter(s) => {
                    self.call(s, receiver, &[val])?;
                    Ok(SetOutcome::NoDataWrite)
                }
                OwnDesc::NoSetter => Err(VmError::type_error(
                    "Cannot set property which has only a getter",
                )),
            };
        }

        // Step 2: walk prototype chain.
        match find_inherited_property(self, id, pk)? {
            // §10.4.5.6 step 1.b.ii: a different receiver gets no own property.
            #[cfg(feature = "engine")]
            InheritedProperty::InvalidTypedIndex => Ok(SetOutcome::NoDataWrite),
            InheritedProperty::Setter(setter_id) => {
                self.call(setter_id, receiver, &[val])?;
                Ok(SetOutcome::NoDataWrite)
            }
            InheritedProperty::WritableFalse | InheritedProperty::AccessorNoSetter if !THROW => {
                Ok(SetOutcome::NoDataWrite)
            }
            InheritedProperty::WritableFalse | InheritedProperty::AccessorNoSetter => Err(
                VmError::type_error("Cannot set property: inherited descriptor prevents it"),
            ),
            InheritedProperty::None => {
                if !THROW && !self.get_object(id).extensible {
                    return Ok(SetOutcome::NoDataWrite);
                }
                // Step 3: nothing blocks — create an own data property on
                // Receiver (§10.1.9.2 step 2.e CreateDataProperty).
                self.write_data_to_receiver(pk, val, receiver)
            }
        }
    }

    /// Write `val` onto `receiver` as a data property (§10.1.9.2 step 2.b-e).
    /// Rejects non-Object receivers (covers the primitive-base case where
    /// PutValue routed `O := ToObject(primitive)` into `ordinary_set` while
    /// keeping `receiver` as the primitive).
    ///
    /// Updates an existing own data slot in place; otherwise creates a new
    /// own data property after checking the extensibility invariant.
    fn write_data_to_receiver(
        &mut self,
        pk: PropertyKey,
        val: JsValue,
        receiver: JsValue,
    ) -> Result<SetOutcome, VmError> {
        let JsValue::Object(recv_id) = receiver else {
            return Err(VmError::type_error(
                "Cannot set property on non-object receiver",
            ));
        };
        if let Some(i) = self.array_index_key(recv_id, pk) {
            self.set_receiver_index(recv_id, i, val)?;
            return Ok(SetOutcome::DataWritten);
        }
        if self.is_array_length(recv_id, pk) {
            self.array_set_length(recv_id, super::array_length::LengthWrite::Set(val))?;
            return Ok(SetOutcome::DataWritten);
        }
        // Fast path: existing own data slot → write in place.  (An accessor
        // slot on the receiver diverging from the target's data descriptor
        // is a Proxy/recursive-[[Set]] scenario not yet wired up; falling
        // through to create-own keeps behavior well-defined.)
        {
            let shapes = &self.shapes;
            let obj_ref = self.objects[recv_id.0 as usize].as_mut().unwrap();
            if let Some((PropertyValue::Data(v), _)) = obj_ref.storage.get_mut(pk, shapes) {
                *v = val;
                return Ok(SetOutcome::DataWritten);
            }
        }
        if !self.get_object(recv_id).extensible {
            return Err(VmError::type_error(
                "Cannot add property to a non-extensible object",
            ));
        }
        #[cfg(feature = "engine")]
        if super::host::legacy_own::supports(&self.get_object(recv_id).kind)
            && super::host::legacy_own::try_define(self, recv_id, pk, Some(val))?
        {
            return Ok(SetOutcome::DataWritten);
        }
        self.try_define_shaped_property(
            recv_id,
            pk,
            PropertyValue::Data(val),
            super::shape::PropertyAttrs::DATA,
        )?;
        Ok(SetOutcome::DataWritten)
    }

    pub(crate) fn set_property_val(
        &mut self,
        obj: JsValue,
        key: StringId,
        val: JsValue,
    ) -> Result<(), VmError> {
        self.set_named::<true>(obj, key, val)
    }

    /// ECMA-262 §7.3.4. A rejected assignment with Throw=false is
    /// silent, but an exception raised by a setter still propagates.
    pub(super) fn set_named<const THROW: bool>(
        &mut self,
        obj: JsValue,
        key: StringId,
        val: JsValue,
    ) -> Result<(), VmError> {
        // §7.2.1 RequireObjectCoercible: writes on null/undefined throw.
        super::coerce::require_object_coercible(obj)?;
        let pk = PropertyKey::String(key);
        // §6.2.5.6 PutValue step 3.a: `? ToObject(base)` for the lookup
        // target; the original base flows through as Receiver so
        // `ordinary_set` rejects data writes when Receiver is primitive.
        let target_id = match obj {
            JsValue::Object(id) => id,
            _ => super::coerce::to_object(self, obj)?,
        };
        #[cfg(feature = "engine")]
        self.check_window_write(target_id)?;
        // DOMStringMap (HTMLElement.dataset) named-property exotic
        // [[Set]] — `dataset.fooBar = x` writes the
        // `data-foo-bar` attribute via the `dataset.set` handler.
        #[cfg(feature = "engine")]
        if matches!(
            self.get_object(target_id).kind,
            ObjectKind::DOMStringMap { .. }
        ) {
            if let Some(result) =
                super::host::dataset::try_set(self, target_id, JsValue::String(key), val)
            {
                return result;
            }
        }
        // Storage named-property exotic [[Set]] — `localStorage.k =
        // v` writes via the storage backend; setItem path enforces
        // the 5 MiB origin quota.
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        if matches!(self.get_object(target_id).kind, ObjectKind::Storage { .. }) {
            if let Some(result) =
                super::host::storage::try_set(self, target_id, JsValue::String(key), val)
            {
                return result;
            }
        }
        let is_global = target_id == self.global_object;
        let outcome = self.ordinary_set_with_throw::<THROW>(target_id, pk, val, obj)?;
        // Sync the global variable table only when a data property was
        // actually written or created.  Accessor calls (setter / no-setter)
        // and non-writable rejections must NOT desynchronize the table.
        if is_global && matches!(outcome, SetOutcome::DataWritten) {
            self.globals.insert(key, val);
        }
        Ok(())
    }
}
