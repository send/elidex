//! Shape-transition and property-operation helpers for [`VmInner`].
//!
//! Split out of `vm/mod.rs` to keep that file under the
//! project's 1000-line convention.  All APIs remain `pub(crate)` —
//! call sites are unaffected by the move.

use std::collections::HashMap;

use super::value::{self, JsValue, NativeContext, Object, ObjectId, ObjectKind, StringId, VmError};
use super::{coerce, frame, shape, VmInner};
use crate::bytecode::compiled::{CompiledFunction, Constant, FunctionName};
use value::{FuncId, NativeFunction, UpvalueId};

impl VmInner {
    // -- Shape helpers --------------------------------------------------------

    /// Add-transition: add a new property to a Shape, returning the child ShapeId.
    /// Reuses an existing transition if the same (key, attrs) was added before.
    pub(crate) fn shape_add_transition(
        &mut self,
        parent: shape::ShapeId,
        key: value::PropertyKey,
        attrs: shape::PropertyAttrs,
    ) -> shape::ShapeId {
        let tk = shape::TransitionKey::Add(key, attrs);
        if let Some(&child) = self.shapes[parent as usize].transitions.get(&tk) {
            return child;
        }
        let parent_shape = &self.shapes[parent as usize];
        debug_assert!(
            !parent_shape.property_map.contains_key(&key),
            "shape_add_transition called for existing key; use shape_reconfigure_transition instead"
        );
        let mut property_map = parent_shape.property_map.clone();
        let slot_index = u16::try_from(parent_shape.property_count())
            .expect("slot checked before transition or fixed event layout");
        property_map.insert(key, slot_index);
        let mut ordered_entries = parent_shape.ordered_entries.clone();
        ordered_entries.push((key, attrs));
        let child_id = self.shapes.len() as shape::ShapeId;
        self.shapes.push(shape::Shape {
            has_index:parent_shape.has_index || matches!(key,value::PropertyKey::String(s) if super::coerce_format::parse_array_index_u32(self.strings.get(s)).is_some()),
            transitions: HashMap::new(),
            property_map,
            ordered_entries,
        });
        self.shapes[parent as usize]
            .transitions
            .insert(tk, child_id);
        child_id
    }

    /// Reconfigure-transition: change the attributes of an existing property.
    /// Slot index is unchanged; only attrs in ordered_entries are updated.
    pub(crate) fn shape_reconfigure_transition(
        &mut self,
        parent: shape::ShapeId,
        key: value::PropertyKey,
        attrs: shape::PropertyAttrs,
    ) -> shape::ShapeId {
        let tk = shape::TransitionKey::Reconfigure(key, attrs);
        if let Some(&child) = self.shapes[parent as usize].transitions.get(&tk) {
            return child;
        }
        let parent_shape = &self.shapes[parent as usize];
        debug_assert!(
            parent_shape.property_map.contains_key(&key),
            "shape_reconfigure_transition called for non-existent key"
        );
        let slot_index = parent_shape.property_map[&key];
        let property_map = parent_shape.property_map.clone();
        let mut ordered_entries = parent_shape.ordered_entries.clone();
        ordered_entries[slot_index as usize].1 = attrs;
        let child_id = self.shapes.len() as shape::ShapeId;
        self.shapes.push(shape::Shape {
            has_index:parent_shape.has_index || matches!(key,value::PropertyKey::String(s) if super::coerce_format::parse_array_index_u32(self.strings.get(s)).is_some()),
            transitions: HashMap::new(),
            property_map,
            ordered_entries,
        });
        self.shapes[parent as usize]
            .transitions
            .insert(tk, child_id);
        child_id
    }

    /// Creating a child copies the parent layout, even for attribute changes.
    /// Count each transition per receiver, including reuse of an existing child.
    /// The absolute slot bound applies even during intrinsic installation.
    fn begin_shape_transition(&mut self, obj_id: ObjectId) -> Option<shape::ShapeId> {
        let value::PropertyStorage::Shaped {
            shape,
            slots,
            transitions,
        } = &mut self.objects[obj_id.0 as usize].as_mut().unwrap().storage
        else {
            return None;
        };
        if slots.len() >= usize::from(u16::MAX) {
            return None;
        }
        if let Some(limit) = self.shape_transition_limit {
            if *transitions >= limit {
                return None;
            }
            *transitions += 1;
        }
        Some(*shape)
    }

    /// Reconfigure an existing property in either representation.
    /// Updates the shape via reconfigure transition and optionally writes a new slot value.
    pub(crate) fn reconfigure_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        new_attrs: shape::PropertyAttrs,
        new_value: Option<value::PropertyValue>,
    ) -> Result<(), VmError> {
        if let Some(old) = self.array_property(obj_id, key) {
            return self.define_own_property_or_throw(
                obj_id,
                key,
                value::Property::from_attrs(new_value.unwrap_or(old.slot), new_attrs),
            );
        }
        let Some(current_shape) = self.begin_shape_transition(obj_id) else {
            let prop = self
                .convert_to_dictionary(obj_id)
                .get_mut(key)
                .expect("reconfiguration requires an existing property");
            *prop = value::Property::from_attrs(new_value.unwrap_or(prop.slot), new_attrs);
            return Ok(());
        };
        let new_shape = self.shape_reconfigure_transition(current_shape, key, new_attrs);
        let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
        if let value::PropertyStorage::Shaped { shape, slots, .. } = &mut obj.storage {
            *shape = new_shape;
            if let Some(val) = new_value {
                let slot_idx = self.shapes[new_shape as usize].property_map[&key];
                slots[slot_idx as usize] = val;
            }
        }
        Ok(())
    }

    /// Install a pre-built shape and its matching slot values on an
    /// object in a single operation — skipping the per-property
    /// transition walk.
    ///
    /// Used by hot paths where the final property layout is fixed at
    /// VM creation time (e.g. function objects). First
    /// allocate the object at `ROOT_SHAPE` with an empty slot vec,
    /// then call this API once with the precomputed terminal shape and
    /// the pre-assembled slot values.  Replaces ~N `define_shaped_property`
    /// calls with a single `PropertyStorage` replacement.
    ///
    /// `slots` is consumed by value and **moved** into the object
    /// (the caller's `Vec` becomes the object's slot storage
    /// directly) — no intermediate `collect()` allocates a second
    /// vector.
    ///
    /// # Panics
    ///
    /// Debug-only asserts the slot count matches the shape's property
    /// count; mismatch means the caller assembled the slot Vec in a
    /// different order than the shape was built with — a structural
    /// bug that would otherwise silently write values into the wrong
    /// JS-visible property names.
    ///
    /// Also panics if the object is in `Dictionary` storage mode —
    /// caller should only route objects that have never left
    /// `Shaped` storage.
    pub(crate) fn define_with_precomputed_shape(
        &mut self,
        obj_id: ObjectId,
        shape_id: shape::ShapeId,
        slots: Vec<value::PropertyValue>,
    ) {
        debug_assert!(
            !matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. })
                || (!self.shapes[shape_id as usize].has_index
                    && !self.shapes[shape_id as usize]
                        .has(value::PropertyKey::String(self.well_known.length)))
        );
        debug_assert_eq!(
            self.shapes[shape_id as usize].property_count(),
            slots.len(),
            "define_with_precomputed_shape: slot count ({}) does not match shape property count ({}) — caller built the slot Vec in a different order than the shape",
            slots.len(),
            self.shapes[shape_id as usize].property_count(),
        );
        let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
        match &mut obj.storage {
            value::PropertyStorage::Shaped {
                shape, slots: s, ..
            } => {
                *shape = shape_id;
                *s = slots;
            }
            value::PropertyStorage::Dictionary(_) => {
                panic!("define_with_precomputed_shape requires Shaped storage; got Dictionary");
            }
        }
    }

    /// Define a fresh property whose key may have come from script.
    #[inline]
    pub(super) fn try_define_shaped_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        slot: value::PropertyValue,
        attrs: shape::PropertyAttrs,
    ) -> Result<(), VmError> {
        if matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. })
            && (self.array_index_key(obj_id, key).is_some() || self.is_array_length(obj_id, key))
        {
            return self.define_own_property_or_throw(
                obj_id,
                key,
                value::Property::from_attrs(slot, attrs),
            );
        }
        self.insert_named_property(obj_id, key, slot, attrs);
        Ok(())
    }

    /// Fixed-name registration or a known non-array target.
    /// If the object is in Dictionary mode, pushes directly.
    #[inline]
    pub(crate) fn define_shaped_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        value: value::PropertyValue,
        attrs: shape::PropertyAttrs,
    ) {
        assert!(
            !matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. })
                || (self.array_index_key(obj_id, key).is_none()
                    && !self.is_array_length(obj_id, key)),
            "array descriptors require the fallible property entry"
        );
        self.insert_named_property(obj_id, key, value, attrs);
    }

    fn insert_named_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        value: value::PropertyValue,
        attrs: shape::PropertyAttrs,
    ) {
        // Descriptor validation and partial-field merging have completed.
        // Both dictionary and shaped storage now take sole ownership.
        if let Some(slot) = self.argument_slot_mut(obj_id, key) {
            *slot = JsValue::Empty;
        }
        let Some(current_shape) = self.begin_shape_transition(obj_id) else {
            self.convert_to_dictionary(obj_id)
                .insert(key, value::Property::from_attrs(value, attrs));
            return;
        };
        // Transition shape.
        let new_shape = self.shape_add_transition(current_shape, key, attrs);
        // Update object.
        let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
        if let value::PropertyStorage::Shaped { shape, slots, .. } = &mut obj.storage {
            *shape = new_shape;
            slots.push(value);
        }
    }

    /// DefinePropertyOrThrow (ECMA-262 §7.3.8) with a complete descriptor, over
    /// ValidateAndApplyPropertyDescriptor (§10.1.6.3): nothing is written when
    /// the definition is refused.  The messages are VM-defined.
    ///
    /// An array index at or past an array's length extends the length after insertion
    /// (§10.4.2.1).
    pub(crate) fn define_own_property_or_throw(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        new: value::Property,
    ) -> Result<(), VmError> {
        // Public fields on ordinary instances need no descriptor conversion.
        if !self.get_object(obj_id).kind.has_plain_own_properties()
            && self.define_exotic(obj_id, key, &new.into())?.or_throw()?
        {
            return Ok(());
        }
        self.define_regular_or_throw(obj_id, key, new)
    }

    /// Ordinary and Array definitions after the exotic descriptor checks.
    pub(super) fn define_regular_or_throw(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        new: value::Property,
    ) -> Result<(), VmError> {
        // §10.4.2.1 step 1: an array's `length` has its own definition.
        if self.is_array_length(obj_id, key) {
            let attrs = new.attrs();
            let value = match new.slot {
                value::PropertyValue::Data(value) => Some(value),
                value::PropertyValue::Accessor { .. } => None,
            };
            let write = super::array_length::LengthWrite::Define {
                value,
                writable: Some(new.writable),
                invalid_attrs: attrs.is_accessor || attrs.enumerable || attrs.configurable,
            };
            return self.array_set_length(obj_id, write);
        }
        let existing = if matches!(
            self.get_object(obj_id).kind,
            ObjectKind::Arguments { .. } | ObjectKind::Array { .. }
        ) {
            super::array_index::own_property(self, obj_id, key)
        } else {
            self.get_object(obj_id)
                .storage
                .get(key, &self.shapes)
                .map(|(slot, attrs)| value::Property::from_attrs(*slot, attrs))
        };
        if let Some(existing) = existing.filter(|existing| !existing.configurable) {
            if let Some(message) = refused_redefinition(&existing, &new) {
                return Err(VmError::type_error(message));
            }
        }

        // §10.1.6.3 step 2.a.  A dense element that is promoted to a stored
        // property is not new.
        if existing.is_none() && !self.get_object(obj_id).extensible {
            return Err(VmError::type_error(
                "Cannot define property on a non-extensible object",
            ));
        }
        self.write_own_property(obj_id, key, new)
    }

    /// Write a complete own property, new or in place of the one stored under
    /// `key`, without validating it: the last step of
    /// [`Self::define_own_property_or_throw`].
    pub(super) fn write_own_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        new: value::Property,
    ) -> Result<(), VmError> {
        if let Some(i) = self.array_index_key(obj_id, key) {
            return self.put_array_property(obj_id, i, new);
        }
        if self.is_array_length(obj_id, key) {
            return self.define_own_property_or_throw(obj_id, key, new);
        }
        // Shape transitions keep the inline caches.
        let new_attrs = new.attrs();
        let stored_attrs = self
            .get_object(obj_id)
            .storage
            .get(key, &self.shapes)
            .map(|(_, attrs)| attrs);
        match stored_attrs {
            Some(attrs) if attrs == new_attrs => {
                let object = self.objects[obj_id.0 as usize].as_mut().unwrap();
                if let Some((slot, _)) = object.storage.get_mut(key, &self.shapes) {
                    *slot = new.slot;
                }
            }
            Some(_) => self.reconfigure_property(obj_id, key, new_attrs, Some(new.slot))?,
            None => self.try_define_shaped_property(obj_id, key, new.slot, new_attrs)?,
        }
        Ok(())
    }

    /// Convert a Shaped object to Dictionary mode (on deletion or transition overflow).
    pub(crate) fn convert_to_dictionary(
        &mut self,
        obj_id: ObjectId,
    ) -> &mut value::PropertyDictionary {
        let storage = &mut self.objects[obj_id.0 as usize].as_mut().unwrap().storage;
        if let value::PropertyStorage::Shaped { shape, slots, .. } = storage {
            let entries = &self.shapes[*shape as usize].ordered_entries;
            debug_assert_eq!(entries.len(), slots.len());
            let dict = entries
                .iter()
                .zip(slots.iter())
                .map(|(&(key, attrs), &slot)| (key, value::Property::from_attrs(slot, attrs)))
                .collect();
            *storage = value::PropertyStorage::Dictionary(allocator_api2::boxed::Box::new(dict));
        }
        let value::PropertyStorage::Dictionary(dict) = storage else {
            unreachable!("converted above")
        };
        dict
    }

    // -- Compiled functions --------------------------------------------------

    /// Register a compiled function and every function nested in it, returning
    /// its `FuncId`.  Each function's code is registered once, here: evaluating
    /// a function expression makes a closure over the registered code and
    /// copies none of it.
    ///
    /// The inline caches live in the code, so closures of the same code share
    /// them.  Every cached fact is guarded by what it depends on (the
    /// receiver's layout, the prototype's identity and layout, the callee
    /// object's identity), never by which closure is running.
    pub(super) fn register_function(&mut self, func: CompiledFunction) -> FuncId {
        let first = self.compiled_functions.len();
        self.compiled_functions.push(func);
        let mut parent = first;
        while parent < self.compiled_functions.len() {
            let name = &mut self.compiled_functions[parent].name;
            if let FunctionName::Source(units) = name {
                *name = FunctionName::Interned(self.strings.intern_utf16(units));
            }
            for index in 0..self.compiled_functions[parent].constants.len() {
                let id = FuncId(self.compiled_functions.len() as u32);
                let constant = &mut self.compiled_functions[parent].constants[index];
                if !matches!(constant, Constant::Function(_)) {
                    continue;
                }
                if let Constant::Function(nested) =
                    std::mem::replace(constant, Constant::RegisteredFunction(id))
                {
                    self.compiled_functions.push(*nested);
                }
            }
            parent += 1;
        }
        FuncId(first as u32)
    }

    /// The `name` the function objects of `id` are created with, which the
    /// class call error shows too.
    #[inline]
    pub(crate) fn initial_function_name(&self, id: FuncId) -> StringId {
        match self.get_compiled(id).name {
            FunctionName::Interned(name) => name,
            FunctionName::Source(_) => unreachable!("register_function interns every name"),
        }
    }

    /// Get a reference to a compiled function.
    #[inline]
    pub(crate) fn get_compiled(&self, id: FuncId) -> &CompiledFunction {
        &self.compiled_functions[id.0 as usize]
    }

    // -- Upvalues ------------------------------------------------------------

    /// Allocate an upvalue, returning its `UpvalueId`.
    pub(crate) fn alloc_upvalue(&mut self, uv: frame::Upvalue) -> UpvalueId {
        if let Some(idx) = self.free_upvalues.pop() {
            self.upvalues[idx as usize] = uv;
            UpvalueId(idx)
        } else {
            let id = UpvalueId(self.upvalues.len() as u32);
            self.upvalues.push(uv);
            id
        }
    }

    // -- Native function helpers ---------------------------------------------

    /// Helper: create a [`CallShape::CallableOnly`](value::CallShape::CallableOnly) native function object —
    /// callable with `Foo(...)`, `new Foo(...)` throws "`{name}` is not a
    /// constructor", refused by `admit_construct`
    /// (`ConstructAdmission::CallableOnlyNative`); a built-in has
    /// `[[Construct]]` only if the spec says it is a constructor
    /// (ECMA-262 §10.3 Built-in Function Objects).  Used
    /// for ordinary built-in methods and pseudo-ctors like `Symbol` /
    /// `BigInt` whose spec mandates `[[Call]]`-only semantics.
    pub(crate) fn create_native_function(
        &mut self,
        name: &str,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        self.create_native_function_impl(name_id, func, super::value::CallShape::CallableOnly)
    }

    /// Helper: create a [`CallShape::Ordinary`](value::CallShape::Ordinary) native function object —
    /// accepts both `Foo(...)` and `new Foo(...)`.  ECMA-262 §10.3
    /// built-ins like `Array`, `Object`, `Error` and most legacy DOM
    /// pseudo-constructors land here.
    pub(crate) fn create_constructable_function(
        &mut self,
        name: &str,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        self.create_native_function_impl(name_id, func, super::value::CallShape::Ordinary)
    }

    /// Helper: create a [`CallShape::ConstructorOnly`](value::CallShape::ConstructorOnly) native function
    /// object — `new Foo(...)` accepted, bare `Foo(...)` throws the
    /// canonical WebIDL §3.7.1 step 1.2 TypeError at the dispatch site.
    /// Used by every WebIDL Interface-object ctor + the core-VM Promise
    /// ctor; replaces the historic per-ctor `if !ctx.is_construct() { ... }`
    /// entry guard.  Not engine-gated (sibling parity with
    /// [`Self::create_constructable_function`] / [`Self::create_native_function`])
    /// so the core-VM Promise install at `vm/globals_async.rs` can reach
    /// it without a non-`engine` build break.
    pub(crate) fn create_constructor_only_function(
        &mut self,
        name: &str,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        self.create_native_function_impl(name_id, func, super::value::CallShape::ConstructorOnly)
    }

    /// Web IDL §3.7.1 steps 1–3. The parent pair is already installed in
    /// this realm. Read its own data slot during initialization, before script.
    #[cfg(feature = "engine")]
    pub(in crate::vm) fn create_illegal_interface(
        &mut self,
        name: &str,
        parent_prototype: ObjectId,
    ) -> ObjectId {
        let Some(JsValue::Object(parent)) =
            self.own_data(parent_prototype, self.well_known.constructor)
        else {
            panic!("parent interface must be installed before {name}");
        };
        let name_id = self.strings.intern(name);
        let ctor = self.create_native_function_keyed(
            name_id,
            value::native_illegal_constructor_unreachable,
            value::CallShape::IllegalConstructor,
            None,
            Some(0),
        );
        self.get_object_mut(ctor).prototype = Some(parent);
        ctor
    }

    /// Create a constructor with an own length before its name (ECMA-262
    /// §10.3.4 CreateBuiltinFunction, steps 12–13).
    #[cfg(feature = "engine")]
    pub(in crate::vm) fn create_constructor_only_function_with_arity(
        &mut self,
        name: &str,
        func: super::NativeFn,
        arity: u8,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        self.create_native_function_keyed(
            name_id,
            func,
            super::value::CallShape::ConstructorOnly,
            None,
            Some(arity),
        )
    }

    /// Helper: create a [`CallShape::IllegalConstructor`](value::CallShape::IllegalConstructor) native function
    /// object — BOTH `new Foo(...)` and bare `Foo(...)` throw the
    /// canonical `"Failed to construct '{name}': Illegal constructor"`
    /// TypeError at the dispatch site (`admit_construct` / `call_dispatch`), per the WebIDL §3.7.1
    /// (Interface object) creation algorithm step 1.1 ("If I was not
    /// declared with a constructor operation, then throw a TypeError").  Used by every
    /// WebIDL Interface-object that is exposed for `instanceof` /
    /// prototype identity but declares no constructor operation
    /// (`Crypto`, `Selection`, `FileList`, …); replaces the historic
    /// per-ctor `Err(VmError::type_error("Illegal constructor"))` body
    /// throw.  The collapsed `func` body is `unreachable!` (the gate
    /// throws before the body runs — see `admit_construct` / `call_dispatch`).
    /// Compiled only under the `engine` feature: every caller is in `vm/host/`,
    /// so without it nothing reads this helper. (The sibling
    /// `create_constructor_only_function` has a core reader and stays ungated.)
    #[cfg(feature = "engine")]
    pub(crate) fn create_illegal_constructor_function(
        &mut self,
        name: &str,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        self.create_native_function_impl(name_id, func, super::value::CallShape::IllegalConstructor)
    }

    /// Helper: create a native function whose `name` is already interned
    /// (typically a [`super::well_known::WellKnownStrings`] field).  Saves
    /// the per-call `strings.intern(...)` round-trip plus the
    /// `strings.get_utf8(...)` allocation a caller would need to feed
    /// the `&str`-form sibling.  Used by the TypedArray + DataView
    /// install paths where every method name is pre-interned.
    pub(crate) fn create_native_function_with_sid(
        &mut self,
        name_id: StringId,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    ) -> ObjectId {
        self.create_native_function_impl(name_id, func, super::value::CallShape::CallableOnly)
    }

    /// Install a getter (and optional setter) as an accessor property
    /// keyed by a pre-interned `name_sid`.  The getter's `name` slot
    /// resolves to `"get {display}"` and the setter's to
    /// `"set {display}"`, where `display` is `name_sid`'s interned
    /// UTF-8 — per WebIDL §3.7.6 (WebIDL accessors) and ECMA-262 SetFunctionName (§10.2.9) (ES
    /// built-in accessors).  `attrs` selects between
    /// [`shape::PropertyAttrs::WEBIDL_RO_ACCESSOR`] (DOM / WebIDL
    /// surfaces, enumerable) and
    /// [`shape::PropertyAttrs::ES_BUILTIN_ACCESSOR`] (ES-spec built-ins
    /// such as `%TypedArray%.prototype.buffer`, non-enumerable).
    #[cfg(feature = "engine")]
    pub(crate) fn install_accessor_pair(
        &mut self,
        target: ObjectId,
        name_sid: StringId,
        getter: super::NativeFn,
        setter: Option<super::NativeFn>,
        attrs: shape::PropertyAttrs,
    ) {
        debug_assert!(
            attrs.is_accessor,
            "install_accessor_pair requires accessor-typed attrs \
             (is_accessor=true); a data-typed PropertyAttrs would put \
             the shape metadata out of sync with the slot's Accessor \
             value and break descriptor lookups",
        );
        let display = self.strings.get_utf8(name_sid);
        let getter_id = self.create_native_function(&format!("get {display}"), getter);
        // A lazily installed pair can collect while allocating its setter.
        let setter_id = setter.map(|f| {
            self.push_temp_root(JsValue::Object(getter_id))
                .create_native_function(&format!("set {display}"), f)
        });
        self.define_shaped_property(
            target,
            value::PropertyKey::String(name_sid),
            value::PropertyValue::Accessor {
                getter: Some(getter_id),
                setter: setter_id,
            },
            attrs,
        );
    }

    /// Create a native function whose [`NativeFunction::bound_key`] is
    /// `Some(key_sid)`, so the native call path stages `key_sid` into the VM
    /// for the duration of the call.  A single shared backend fn then recovers
    /// which property it serves via [`super::value::NativeContext::bound_key`],
    /// instead of one monomorphized fn per property.  WebIDL §3.7.6.
    #[cfg(feature = "engine")]
    pub(crate) fn create_native_function_bound(
        &mut self,
        name: &str,
        func: super::NativeFn,
        key_sid: StringId,
    ) -> ObjectId {
        let name_id = self.strings.intern(name);
        // WebIDL §3.7.6 attribute accessors are method-shaped: callable via
        // get/set, never `new`-able.  `CallableOnly` matches the historic
        // `false` constructable flag.
        self.create_native_function_keyed(
            name_id,
            func,
            super::value::CallShape::CallableOnly,
            Some(key_sid),
            None,
        )
    }

    /// Install a getter (and optional setter) accessor (keyed by `name_sid`)
    /// whose getter/setter share a single backend fn each, parametrized by
    /// `key_sid` via [`Self::create_native_function_bound`].  Mirrors
    /// [`Self::install_accessor_pair`] (`setter` is `Option` — a `None` setter
    /// keeps the read-only `[[Set]]` semantics, vs. a no-op setter which would
    /// suppress the strict-mode assignment TypeError) but threads the bound
    /// key, so an accessor *family* (e.g. event-handler IDL attributes)
    /// installs N real prototype accessors over one backend fn pair.
    /// WebIDL §3.7.6.
    #[cfg(feature = "engine")]
    pub(crate) fn install_bound_accessor_pair(
        &mut self,
        target: ObjectId,
        name_sid: StringId,
        getter: super::NativeFn,
        setter: Option<super::NativeFn>,
        key_sid: StringId,
        attrs: shape::PropertyAttrs,
    ) {
        debug_assert!(
            attrs.is_accessor,
            "install_bound_accessor_pair requires accessor-typed attrs",
        );
        let display = self.strings.get_utf8(name_sid);
        let getter_id =
            self.create_native_function_bound(&format!("get {display}"), getter, key_sid);
        let setter_id = setter.map(|f| {
            self.push_temp_root(JsValue::Object(getter_id))
                .create_native_function_bound(&format!("set {display}"), f, key_sid)
        });
        self.define_shaped_property(
            target,
            value::PropertyKey::String(name_sid),
            value::PropertyValue::Accessor {
                getter: Some(getter_id),
                setter: setter_id,
            },
            attrs,
        );
    }

    /// Install `func` as a method (data-property) keyed by
    /// `name_sid` and return the freshly-allocated function's
    /// `ObjectId`.  Routes the function-name allocation through
    /// [`Self::create_native_function_with_sid`] so the install path
    /// avoids the per-method `strings.get_utf8(...)` round-trip the
    /// `&str`-form sibling would require.  `attrs` is typically
    /// [`shape::PropertyAttrs::METHOD`] for prototype methods and
    /// constructor statics.  The returned id lets a caller alias the
    /// same function under a second key (e.g.
    /// `Headers.prototype[Symbol.iterator] === Headers.prototype.entries`).
    pub(crate) fn install_native_method(
        &mut self,
        target: ObjectId,
        name_sid: StringId,
        func: super::NativeFn,
        attrs: shape::PropertyAttrs,
    ) -> ObjectId {
        debug_assert!(
            !attrs.is_accessor,
            "install_native_method requires data-typed attrs \
             (is_accessor=false); an accessor-typed PropertyAttrs \
             would put the shape metadata out of sync with the \
             slot's Data value and break descriptor lookups",
        );
        let fn_id = self.create_native_function_with_sid(name_sid, func);
        self.define_shaped_property(
            target,
            value::PropertyKey::String(name_sid),
            value::PropertyValue::Data(JsValue::Object(fn_id)),
            attrs,
        );
        fn_id
    }

    fn create_native_function_impl(
        &mut self,
        name_id: StringId,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
        shape: super::value::CallShape,
    ) -> ObjectId {
        self.create_native_function_keyed(name_id, func, shape, None, None)
    }

    /// §10.3.4, §10.2.10. Opt in when the caller knows the builtin arity.
    pub(super) fn create_native_with_arity(
        &mut self,
        name: &str,
        func: super::NativeFn,
        arity: u8,
    ) -> ObjectId {
        let id = self.create_native_function(name, func);
        self.define_shaped_property(
            id,
            value::PropertyKey::String(self.well_known.length),
            value::PropertyValue::Data(JsValue::Number(f64::from(arity))),
            shape::PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: true,
                is_accessor: false,
            },
        );
        id
    }

    /// Core native-function allocator; `bound_key` carries the per-accessor
    /// key for the engine-only `Self::install_bound_accessor_pair`; `None` for
    /// ordinary natives.  WebIDL §3.7.6.
    fn create_native_function_keyed(
        &mut self,
        name_id: StringId,
        func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
        shape: super::value::CallShape,
        bound_key: Option<StringId>,
        arity: Option<u8>,
    ) -> ObjectId {
        let obj = self.alloc_object(Object {
            kind: ObjectKind::NativeFunction(NativeFunction {
                name: name_id,
                func,
                shape,
                bound_key,
                #[cfg(feature = "engine")]
                realm_object: None,
            }),
            storage: value::PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.function_prototype,
            extensible: true,
        });
        if let Some(length) = arity {
            self.define_shaped_property(
                obj,
                value::PropertyKey::String(self.well_known.length),
                value::PropertyValue::Data(JsValue::Number(f64::from(length))),
                shape::PropertyAttrs::READONLY_CONFIGURABLE,
            );
        }
        // §20.2.4.2: `name` is a non-enumerable, non-writable, configurable
        // data property on every built-in function.
        let name_key = value::PropertyKey::String(self.well_known.name);
        self.define_shaped_property(
            obj,
            name_key,
            value::PropertyValue::Data(JsValue::String(name_id)),
            shape::PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: true,
                is_accessor: false,
            },
        );
        obj
    }

    /// ECMA-262 §7.3.5 CreateDataProperty for array indices and named properties.
    /// The requested descriptor is always configurable, enumerable and
    /// writable. An existing accessor is replaced without calling its setter.
    pub(crate) fn create_data_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        val: JsValue,
    ) -> Result<bool, VmError> {
        use super::exotic_define::Definition;
        match self.define_exotic(obj_id, key, &value::Property::data(val).into())? {
            Definition::Accepted => return Ok(true),
            Definition::Refused(_) => return Ok(false),
            Definition::Ordinary => {}
        }
        if self.is_array_length(obj_id, key) {
            return Ok(false);
        }
        if let Some(i) = self.array_index_key(obj_id, key) {
            return self.create_array_index(obj_id, i, val);
        }
        // ValidateAndApplyPropertyDescriptor (§10.1.6.3 steps 2.a and 5.a).
        let obj = self.get_object(obj_id);
        let allowed = obj
            .storage
            .get(key, &self.shapes)
            .map_or(obj.extensible, |(_, attrs)| attrs.configurable);
        if !allowed {
            return Ok(false);
        }
        self.upsert_data_property(obj_id, key, val, shape::PropertyAttrs::DATA)?;
        Ok(true)
    }

    /// Update an existing data property or define a new one.
    #[inline]
    pub(crate) fn upsert_data_property(
        &mut self,
        obj_id: ObjectId,
        key: value::PropertyKey,
        val: JsValue,
        attrs: shape::PropertyAttrs,
    ) -> Result<(), VmError> {
        if matches!(self.get_object(obj_id).kind, ObjectKind::Array { .. }) {
            return self.define_own_property_or_throw(
                obj_id,
                key,
                value::Property::from_attrs(value::PropertyValue::Data(val), attrs),
            );
        }
        let existing_attrs = {
            let shapes = &self.shapes;
            let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
            obj.storage.get(key, shapes).map(|(_, a)| a)
        };
        match existing_attrs {
            Some(current_attrs) if current_attrs == attrs => {
                // Same attrs — just update the slot value.
                let shapes = &self.shapes;
                let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
                if let Some((slot, _)) = obj.storage.get_mut(key, shapes) {
                    *slot = value::PropertyValue::Data(val);
                }
            }
            Some(_) => {
                self.reconfigure_property(
                    obj_id,
                    key,
                    attrs,
                    Some(value::PropertyValue::Data(val)),
                )?;
            }
            None => {
                // Non-extensible objects cannot gain new properties.
                if !self.get_object(obj_id).extensible {
                    return Ok(());
                }
                self.try_define_shaped_property(
                    obj_id,
                    key,
                    value::PropertyValue::Data(val),
                    attrs,
                )?;
            }
        }
        Ok(())
    }

    /// The call of a getter (ECMA-262 §10.1.8.1 step 7). The global object's
    /// getters of realm objects run no page code and cannot fail for that
    /// receiver, so their answer is read without building the call.
    #[inline]
    pub(super) fn call_getter(
        &mut self,
        getter: ObjectId,
        this: JsValue,
    ) -> Result<JsValue, VmError> {
        #[cfg(feature = "engine")]
        if this == JsValue::Object(self.global_object) {
            if let ObjectKind::NativeFunction(native) = &self.get_object(getter).kind {
                if let Some(which) = native.realm_object {
                    return Ok(self.realm_object(which));
                }
            }
        }
        self.call(getter, this, &[])
    }

    /// Resolve a `PropertyValue` slot to a `JsValue`, invoking the getter
    /// if the slot is an accessor.
    pub(crate) fn resolve_slot(
        &mut self,
        slot: value::PropertyValue,
        this: JsValue,
    ) -> Result<JsValue, VmError> {
        match slot {
            value::PropertyValue::Data(v) => Ok(v),
            value::PropertyValue::Accessor {
                getter: Some(g), ..
            } => self.call_getter(g, this),
            value::PropertyValue::Accessor { getter: None, .. } => Ok(JsValue::Undefined),
        }
    }

    /// Perform a fresh `Get` (§7.3.2) on an object by `PropertyKey`.
    pub(crate) fn get_property_value(
        &mut self,
        obj_id: value::ObjectId,
        key: value::PropertyKey,
    ) -> Result<JsValue, VmError> {
        let result = self.lookup_property(obj_id, key)?;
        match result {
            Some(coerce::PropertyResult::Data(v)) => Ok(v),
            Some(coerce::PropertyResult::Getter(g)) => self.call_getter(g, JsValue::Object(obj_id)),
            None => Ok(JsValue::Undefined),
        }
    }
}

/// Why ValidateAndApplyPropertyDescriptor (ECMA-262 §10.1.6.3 step 5) refuses to
/// replace the non-configurable `existing` by `new`, or `None` if it does not.
fn refused_redefinition(existing: &value::Property, new: &value::Property) -> Option<&'static str> {
    use value::{same_value, PropertyValue::Accessor, PropertyValue::Data};
    if new.configurable {
        return Some("Cannot redefine property: configurable is false");
    }
    if new.enumerable != existing.enumerable {
        return Some("Cannot redefine property: cannot change enumerable");
    }
    let or_undefined = |id: Option<ObjectId>| id.map_or(JsValue::Undefined, JsValue::Object);
    match (existing.slot, new.slot) {
        (Data(_), Accessor { .. }) | (Accessor { .. }, Data(_)) => {
            Some("Cannot redefine property: cannot convert between data and accessor")
        }
        (Data(_), Data(_)) if existing.writable => None,
        (Data(_), Data(_)) if new.writable => {
            Some("Cannot redefine property: cannot make non-writable property writable")
        }
        (Data(old), Data(new)) => (!same_value(old, new)).then_some(
            "Cannot redefine property: cannot change value of non-writable, non-configurable property",
        ),
        (
            Accessor {
                getter: stored_get,
                setter: stored_set,
            },
            Accessor { getter, setter },
        ) => {
            if !same_value(or_undefined(stored_get), or_undefined(getter)) {
                Some("Cannot redefine property: cannot change getter of non-configurable accessor")
            } else if !same_value(or_undefined(stored_set), or_undefined(setter)) {
                Some("Cannot redefine property: cannot change setter of non-configurable accessor")
            } else {
                None
            }
        }
    }
}
