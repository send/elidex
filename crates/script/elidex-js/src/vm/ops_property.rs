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

use super::ic::{ICHolder, LayoutId, PropertyIC};
use super::property_lookup::{
    find_inherited_property, FoundProperty, InheritedProperty, PropertyResult,
};
use super::value::{
    FuncId, JsValue, ObjectId, ObjectKind, PropertyKey, PropertyValue, StringId, VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Property access
// ---------------------------------------------------------------------------

impl ObjectKind {
    /// Whether an object of this kind answers for own names that are not in its
    /// `storage`, so that a property path asks `vm/virtual_own.rs`. What such a
    /// name gives can change without a shape transition.
    #[inline]
    pub(super) fn has_virtual_names(&self) -> bool {
        #[cfg(feature = "engine")]
        if super::host::legacy_own::supports(self) || matches!(self, Self::RestrictedWindow { .. })
        {
            return true;
        }
        matches!(self, Self::ModuleNamespace(_))
    }

    /// Whether an object of this kind answers for names outside its `storage`,
    /// so that a walk asks it. The kinds are `TypedArray`, whose numeric names
    /// are its own (ECMA-262 §10.4.5), and the kinds with virtual names.
    #[inline]
    pub(super) fn answers_names_outside_storage(&self) -> bool {
        #[cfg(feature = "engine")]
        if matches!(self, Self::TypedArray { .. }) {
            return true;
        }
        self.has_virtual_names()
    }

    /// Whether an object of this kind has exactly the own properties in its
    /// `storage`, with the ordinary internal methods (ECMA-262 §10.1), so that
    /// a fast path may use the storage directly. An error instance is an
    /// ordinary object (§20.5.4), and in the VM every `PlatformObject` has
    /// the ordinary internal methods. The membership is VM-defined: it lists the
    /// kinds whose fast paths have been checked, not every kind this is true
    /// of. `Array` keeps its own arm where a site has one.
    #[inline]
    pub(super) fn has_plain_own_properties(&self) -> bool {
        #[cfg(feature = "engine")]
        if matches!(self, Self::PlatformObject(_)) {
            return true;
        }
        matches!(self, Self::Ordinary | Self::Error)
    }
}

/// What a holder says of a name that is not in its storage.
#[cfg_attr(not(feature = "engine"), allow(dead_code))]
pub(super) enum HolderAnswer<T> {
    /// Not an own property: the prototype is asked next.
    Absent,
    /// An own property.
    Present(T),
    /// Not an own property, and no prototype is asked: an invalid numeric name
    /// of a `TypedArray` (ECMA-262 §10.4.5.3, §10.4.5.5).
    End,
}

/// OrdinaryGet and HasProperty examine each holder before moving to its
/// prototype. A virtual own property may shadow an inherited ordinary one, and
/// a `TypedArray` may end the search. `take` says what the caller wants of a
/// stored property, and `outside_storage` gives the same of another one.
pub(super) fn walk_property<V: std::ops::Deref<Target = VmInner>, T, E>(
    mut vm: V,
    id: ObjectId,
    key: PropertyKey,
    take: impl Fn(&PropertyValue) -> T,
    mut outside_storage: impl FnMut(&mut V, ObjectId) -> Result<HolderAnswer<T>, E>,
) -> Result<Option<FoundProperty<T>>, E> {
    let mut current = Some(id);
    for hops in 0..super::property_lookup::PROTO_CHAIN_LIMIT {
        let Some(holder) = current else { break };
        let Some(obj) = vm.objects[holder.0 as usize].as_ref() else {
            break;
        };
        let indexed = if matches!(obj.kind, ObjectKind::Array { .. }) {
            vm.array_property(holder, key)
        } else {
            None
        };
        let stored = match &indexed {
            Some(p) => Some((None, &p.slot)),
            None => obj
                .storage
                .find(key, &vm.shapes)
                .map(|(position, slot)| (Some(position), slot)),
        };
        if let Some((position, slot)) = stored {
            return Ok(Some(FoundProperty {
                result: take(slot),
                holder,
                hops,
                position,
            }));
        }
        current = obj.prototype;
        if obj.kind.answers_names_outside_storage() {
            match outside_storage(&mut vm, holder)? {
                HolderAnswer::Absent => {}
                HolderAnswer::Present(result) => {
                    return Ok(Some(FoundProperty {
                        result,
                        holder,
                        hops,
                        position: None,
                    }));
                }
                HolderAnswer::End => return Ok(None),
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
        Ok(self.locate_property(id, key)?.map(|found| found.result))
    }

    /// [`Self::lookup_property`] with the place of the property.
    pub(super) fn locate_property(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Result<Option<FoundProperty>, VmError> {
        walk_property(self, id, key, PropertyResult::of, |vm, holder| {
            vm.outside_storage(
                holder,
                key,
                |vm, index| {
                    vm.get_element(JsValue::Object(holder), index)
                        .map(PropertyResult::Data)
                },
                |vm| {
                    let value = super::virtual_own::get(vm, holder, key)?;
                    Ok(value.map(PropertyResult::Data))
                },
            )
        })
    }

    /// HasProperty (ECMA-262 §7.3.11) with the place of the property: the walk
    /// of [`Self::locate_property`] without the value. An element of a
    /// `TypedArray` is not read, and a binding of a module namespace may have
    /// no value yet (§10.4.6.7).
    pub(super) fn locate_present(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Result<Option<FoundProperty<()>>, VmError> {
        walk_property(
            self,
            id,
            key,
            |_| (),
            |vm, holder| {
                vm.outside_storage(
                    holder,
                    key,
                    |_, _| Ok(()),
                    |vm| Ok(super::virtual_own::has(vm, holder, key)?.then_some(())),
                )
            },
        )
    }

    /// HasProperty (ECMA-262 §7.3.11).
    pub(super) fn property_exists(
        &mut self,
        id: ObjectId,
        key: PropertyKey,
    ) -> Result<bool, VmError> {
        Ok(self.locate_present(id, key)?.is_some())
    }

    /// The answer of a holder for which
    /// [`ObjectKind::answers_names_outside_storage`] holds. `element` gives
    /// what the caller wants of a valid index, `virtual_own` of a virtual name.
    #[cfg_attr(not(feature = "engine"), allow(unused_variables))]
    fn outside_storage<T>(
        &mut self,
        holder: ObjectId,
        key: PropertyKey,
        element: impl FnOnce(&mut Self, JsValue) -> Result<T, VmError>,
        virtual_own: impl FnOnce(&mut Self) -> Result<Option<T>, VmError>,
    ) -> Result<HolderAnswer<T>, VmError> {
        #[cfg(feature = "engine")]
        if let Some(index) = self.typed_index(holder, key) {
            return match index {
                super::ops_element::TypedIndex::Valid(i) => {
                    element(self, JsValue::Number(f64::from(i))).map(HolderAnswer::Present)
                }
                super::ops_element::TypedIndex::Invalid => Ok(HolderAnswer::End),
            };
        }
        if !self.get_object(holder).kind.has_virtual_names() {
            return Ok(HolderAnswer::Absent);
        }
        Ok(virtual_own(self)?.map_or(HolderAnswer::Absent, HolderAnswer::Present))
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
            PropertyResult::Getter(g) => self.call_getter(g, receiver),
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
        // Before any prototype-chain walk.
        self.require_readable_base(obj, JsValue::String(key))?;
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

    /// Record in the inline cache where a lookup on `obj_id` found a property. A
    /// property further than the immediate prototype, outside the named storage
    /// or at a position that does not fit leaves the cache as it is.
    pub(super) fn fill_get_prop_ic<T>(
        &mut self,
        obj_id: ObjectId,
        found: &FoundProperty<T>,
        func_id: FuncId,
        ic_idx: usize,
    ) {
        let Some(Ok(slot)) = found.position.map(u16::try_from) else {
            return;
        };
        let holder = match found.hops {
            0 => ICHolder::Own,
            1 => ICHolder::Proto {
                proto_layout: self.layout_id(found.holder),
                proto_id: found.holder,
            },
            _ => return,
        };
        let ic = PropertyIC {
            receiver_layout: self.layout_id(obj_id),
            slot,
            holder,
        };
        if let Some(cache) = self.compiled_functions[func_id.0 as usize]
            .ic_slots
            .get_mut(ic_idx)
        {
            *cache = Some(ic);
        }
    }

    fn layout_id(&mut self, id: ObjectId) -> LayoutId {
        self.objects[id.0 as usize]
            .as_mut()
            .expect("a live object")
            .storage
            .layout_id(&mut self.next_dictionary_layout)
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
    fn collect_set_prop_ic(&self, obj_id: ObjectId, pk: PropertyKey) -> Option<PropertyIC> {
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
            Some(PropertyIC {
                receiver_layout: LayoutId::Shape(receiver_shape),
                slot,
                holder: ICHolder::Own,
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
        if let Some(result) = super::virtual_own::delete(self, id, pk)? {
            return Ok(result);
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
        Ok(true)
    }

    /// A property key as the text of an error message.
    fn key_message_text(&self, key: PropertyKey) -> String {
        match key {
            PropertyKey::String(id) => self.strings.get_utf8(id),
            PropertyKey::Symbol(_) => "[symbol]".to_string(),
        }
    }

    /// RequireObjectCoercible (ECMA-262 §7.2.1) of `base`, for a read of its
    /// property `key`.
    #[inline]
    pub(super) fn require_readable_base(
        &mut self,
        base: JsValue,
        key: JsValue,
    ) -> Result<(), VmError> {
        match base {
            JsValue::Null | JsValue::Undefined | JsValue::Empty => {
                Err(self.unreadable_base(base, key))
            }
            _ => Ok(()),
        }
    }

    /// The text is VM-defined and names the property. The conversion of a key
    /// that is an object would run script, so such a key is not named.
    #[cold]
    #[inline(never)]
    fn unreadable_base(&mut self, base: JsValue, key: JsValue) -> VmError {
        let base = match base {
            JsValue::Null => "null",
            _ => "undefined",
        };
        let named = match key {
            JsValue::Object(_) => None,
            primitive => self.to_property_key(primitive).ok(),
        };
        VmError::type_error(match named {
            Some(key) => {
                let name = self.key_message_text(key);
                format!("Cannot read property '{name}' of {base}")
            }
            None => format!("Cannot read a property of {base}"),
        })
    }

    /// The TypeError of a refused write to a read-only property. The text
    /// is VM-defined and names the property.
    pub(super) fn read_only_error(&self, key: PropertyKey) -> VmError {
        let name = self.key_message_text(key);
        VmError::type_error(format!("Cannot assign to read only property '{name}'"))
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
    ) -> Result<(), VmError> {
        self.ordinary_set_with_throw::<true>(id, pk, val, receiver)
    }

    fn ordinary_set_with_throw<const THROW: bool>(
        &mut self,
        id: ObjectId,
        pk: PropertyKey,
        val: JsValue,
        receiver: JsValue,
    ) -> Result<(), VmError> {
        enum OwnDesc {
            DataWritable,
            DataReadOnly,
            Setter(ObjectId),
            NoSetter,
        }

        if matches!(receiver, JsValue::Object(r) if r == id) {
            if let Some(slot) = self.argument_slot_mut(id, pk) {
                *slot = val;
                return Ok(());
            }
        }
        if self.string_own_key(id, pk) {
            return Err(self.read_only_error(pk));
        }
        if self.is_array_length(id, pk) && matches!(receiver, JsValue::Object(r) if r == id) {
            self.array_set_length(id, super::array_length::LengthWrite::Set(val))?;
            return Ok(());
        }
        // Unsupported indices can reach an inherited setter before
        // [[DefineOwnProperty]] is attempted on the receiver.
        {
            use super::virtual_own::{set, SetOutcome};
            let same_receiver = matches!(receiver, JsValue::Object(r) if r == id);
            match set(self, id, pk, val, same_receiver)? {
                SetOutcome::Ordinary => {}
                SetOutcome::Done => return Ok(()),
                SetOutcome::Refused if !THROW => return Ok(()),
                SetOutcome::Refused => return Err(self.read_only_error(pk)),
            }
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
                OwnDesc::DataReadOnly | OwnDesc::NoSetter if !THROW => Ok(()),
                OwnDesc::DataReadOnly => Err(self.read_only_error(pk)),
                OwnDesc::Setter(s) => {
                    self.call(s, receiver, &[val])?;
                    Ok(())
                }
                OwnDesc::NoSetter => {
                    let name = self.key_message_text(pk);
                    Err(VmError::type_error(format!(
                        "Cannot set property {name} which has only a getter"
                    )))
                }
            };
        }

        // Step 2: walk prototype chain.
        match find_inherited_property(self, id, pk)? {
            // §10.4.5.6 step 1.b.ii: a different receiver gets no own property.
            #[cfg(feature = "engine")]
            InheritedProperty::InvalidTypedIndex => Ok(()),
            InheritedProperty::Setter(setter_id) => {
                self.call(setter_id, receiver, &[val])?;
                Ok(())
            }
            InheritedProperty::WritableFalse | InheritedProperty::AccessorNoSetter if !THROW => {
                Ok(())
            }
            InheritedProperty::WritableFalse | InheritedProperty::AccessorNoSetter => Err(
                VmError::type_error("Cannot set property: inherited descriptor prevents it"),
            ),
            InheritedProperty::None => {
                if !THROW && !self.get_object(id).extensible {
                    return Ok(());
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
    ) -> Result<(), VmError> {
        let JsValue::Object(recv_id) = receiver else {
            return Err(VmError::type_error(
                "Cannot set property on non-object receiver",
            ));
        };
        if let Some(i) = self.array_index_key(recv_id, pk) {
            self.set_receiver_index(recv_id, i, val)?;
            return Ok(());
        }
        if self.is_array_length(recv_id, pk) {
            self.array_set_length(recv_id, super::array_length::LengthWrite::Set(val))?;
            return Ok(());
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
                return Ok(());
            }
        }
        if !self.get_object(recv_id).extensible {
            return Err(VmError::type_error(
                "Cannot add property to a non-extensible object",
            ));
        }
        let desc = super::value::Property::data(val).into();
        if super::virtual_own::define(self, recv_id, pk, &desc)?.or_throw()? {
            return Ok(());
        }
        self.try_define_shaped_property(
            recv_id,
            pk,
            PropertyValue::Data(val),
            super::shape::PropertyAttrs::DATA,
        )?;
        Ok(())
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
        // §10.4.5.6 step 1.b.i. Only this direct receiver converts the RHS.
        // Inherited invalid indices follow step 1.b.ii in ordinary_set.
        #[cfg(feature = "engine")]
        if let Some(result) = self.try_typed_array_element_set(target_id, JsValue::String(key), val)
        {
            return result;
        }
        // DOMStringMap (HTMLElement.dataset) named-property exotic
        // [[Set]] — `dataset.fooBar = x` writes the
        // `data-foo-bar` attribute via the `dataset.set` handler.
        #[cfg(feature = "engine")]
        if matches!(
            self.get_object(target_id).kind,
            ObjectKind::DOMStringMap { .. }
        ) {
            if let Some(result) = super::host::dataset::try_set(self, target_id, key, val) {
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
        self.ordinary_set_with_throw::<THROW>(target_id, pk, val, obj)
    }
}
