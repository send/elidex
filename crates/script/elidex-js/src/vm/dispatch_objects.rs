//! Object and array creation opcode handlers extracted from the main dispatch loop.

use super::coerce;
use super::ops::parse_array_index_u16;
use super::value::{JsValue, ObjectKind, PropertyKey, PropertyValue, VmError};
use super::VmInner;

impl VmInner {
    /// `CreateObject` — allocate an ordinary object with `Object.prototype`.
    pub(crate) fn op_create_object(&mut self) {
        let proto = self.object_prototype;
        let id = self.alloc_object(super::value::Object {
            kind: ObjectKind::Ordinary,
            storage: super::value::PropertyStorage::shaped(super::shape::ROOT_SHAPE),
            prototype: proto,
            extensible: true,
        });
        self.stack.push(JsValue::Object(id));
    }

    /// `DefineProperty` — define a named data property on the object at TOS.
    pub(crate) fn op_define_property(
        &mut self,
        name_id: super::value::StringId,
    ) -> Result<(), VmError> {
        let pk = PropertyKey::String(name_id);
        let val = self.pop()?;
        let obj_val = self.peek()?;
        if let JsValue::Object(id) = obj_val {
            // A field initializer can receive an Array returned by super().
            // CreateDataProperty cannot replace its non-configurable length.
            if self.is_array_length(id, pk) {
                return Err(VmError::type_error("Cannot redefine array length"));
            }
            // Sync global object writes to the globals HashMap.
            if id == self.global_object {
                self.globals.insert(name_id, val);
            }
            self.upsert_data_property(id, pk, val, super::shape::PropertyAttrs::DATA);
        }
        Ok(())
    }

    /// `DefineComputedProperty` — define a computed-key data property.
    pub(crate) fn op_define_computed_property(
        &mut self,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let val = self.pop()?;
        let key = self.pop()?;
        let obj_val = self.peek()?;
        if let JsValue::Object(id) = obj_val {
            match self.make_property_key(key) {
                Ok(pk) => {
                    if self.is_array_length(id, pk) {
                        self.throw_error(
                            VmError::type_error("Cannot redefine array length"),
                            entry_frame_depth,
                        )?;
                        return Ok(());
                    }
                    // Sync global object writes to globals HashMap.
                    if id == self.global_object {
                        if let PropertyKey::String(sid) = pk {
                            self.globals.insert(sid, val);
                        }
                    }
                    self.upsert_data_property(id, pk, val, super::shape::PropertyAttrs::DATA);
                }
                Err(e) => {
                    self.throw_error(e, entry_frame_depth)?;
                }
            }
        }
        Ok(())
    }

    /// `DefineComputedMethod` — like `DefineComputedProperty` but
    /// non-enumerable: ECMA-262 §15.4.5 MethodDefinitionEvaluation defines the
    /// method with its `enumerable` argument, and §15.7.13 ClassElementEvaluation
    /// passes `false` for `ClassElement : MethodDefinition` /
    /// `static MethodDefinition`.  (`compiler/expr_class.rs` is this opcode's
    /// only producer, so every instance is a class element.)
    pub(crate) fn op_define_computed_method(
        &mut self,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let val = self.pop()?;
        let key = self.pop()?;
        let obj_val = self.peek()?;
        if let JsValue::Object(id) = obj_val {
            match self.make_property_key(key) {
                Ok(pk) => {
                    if id == self.global_object {
                        if let PropertyKey::String(sid) = pk {
                            self.globals.insert(sid, val);
                        }
                    }
                    self.upsert_data_property(id, pk, val, super::shape::PropertyAttrs::METHOD);
                }
                Err(e) => {
                    self.throw_error(e, entry_frame_depth)?;
                }
            }
        }
        Ok(())
    }

    /// `CreateArray` — allocate an array with `Array.prototype`.
    pub(crate) fn op_create_array(&mut self) {
        let id = self.create_array_object(Vec::new());
        self.stack.push(JsValue::Object(id));
    }

    /// `ArrayPush` — push a value onto the array at TOS.
    pub(crate) fn op_array_push(&mut self) -> Result<(), VmError> {
        let val = self.pop()?;
        let arr_val = self.peek()?;
        if let JsValue::Object(id) = arr_val {
            if let ObjectKind::Array { elements, .. } = &self.get_object(id).kind {
                self.write_array_index(id, elements.len(), val)?;
            }
        }
        Ok(())
    }

    /// `ArrayHole` — push a sparse hole (`Empty`) onto the array at TOS (elision).
    pub(crate) fn op_array_hole(&mut self) -> Result<(), VmError> {
        let arr_val = self.peek()?;
        if let JsValue::Object(id) = arr_val {
            if let ObjectKind::Array { elements, .. } = &self.get_object(id).kind {
                self.write_array_index(id, elements.len(), JsValue::Empty)?;
            }
        }
        Ok(())
    }

    /// §7.1.21 ToPropertyKey. Keep the operand rooted during user code.
    pub(super) fn op_to_property_key(&mut self) -> Result<(), VmError> {
        let key = self.peek()?;
        let result = self
            .to_primitive(key, "string")
            .and_then(|v| self.make_property_key(v));
        self.pop()?;
        self.stack.push(match result? {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        });
        Ok(())
    }

    /// `SpreadObject` — copy all enumerable own properties from source to target.
    /// Accessor properties invoke their getter via Get (ECMA-262 §7.3.25
    /// `CopyDataProperties` step 4.c.ii.1).
    pub(crate) fn op_spread_object(&mut self, count: u16) -> Result<(), VmError> {
        let mut excluded = std::collections::HashSet::new();
        for _ in 0..count {
            excluded.insert(match self.pop()? {
                JsValue::String(s) => PropertyKey::String(s),
                JsValue::Symbol(s) => PropertyKey::Symbol(s),
                _ => return Err(VmError::internal("invalid rest exclusion key")),
            });
        }
        let source = self.pop()?;
        let obj_val = self.peek()?;
        if let (JsValue::Object(src_id), JsValue::Object(dst_id)) = (source, obj_val) {
            let is_global = dst_id == self.global_object;
            // ECMA-262 §7.3.25 CopyDataProperties. Source was popped above.
            let mut scope = self.push_stack_scope();
            scope.stack.push(source);
            let mut keys = super::array_index::OwnSnapshot::new(&scope, src_id);
            let excluded = (!excluded.is_empty()).then_some(&excluded);
            while let Some((key, value)) = keys.next_value_excluding(&mut scope, false, excluded)? {
                let key = key.materialize(&mut scope);
                if is_global {
                    if let PropertyKey::String(sid) = key {
                        scope.globals.insert(sid, value);
                    }
                }
                scope.upsert_data_property(dst_id, key, value, super::shape::PropertyAttrs::DATA);
            }
        }
        Ok(())
    }

    /// `DefineMethod` — define a named non-enumerable method (class method).
    pub(crate) fn op_define_method(
        &mut self,
        name_id: super::value::StringId,
    ) -> Result<(), VmError> {
        let val = self.pop()?;
        let obj_val = self.peek()?;
        if let JsValue::Object(id) = obj_val {
            let key = PropertyKey::String(name_id);
            self.upsert_data_property(id, key, val, super::shape::PropertyAttrs::METHOD);
        }
        Ok(())
    }

    /// Define a getter or setter accessor on the object at TOS (named key, `DefineGetter`/`DefineSetter`).
    pub(crate) fn op_define_accessor(
        &mut self,
        name_id: super::value::StringId,
        is_getter: bool,
        enumerable: bool,
    ) -> Result<(), VmError> {
        let closure = self.pop()?;
        let obj_val = self.peek()?;
        if let (JsValue::Object(obj_id), JsValue::Object(fn_id)) = (obj_val, closure) {
            self.define_accessor_impl(
                obj_id,
                PropertyKey::String(name_id),
                fn_id,
                is_getter,
                enumerable,
            )?;
        }
        Ok(())
    }

    /// Define a computed-key getter or setter accessor (object or class,
    /// ECMA-262 §15.4.5 MethodDefinitionEvaluation `get` / `set` productions).
    /// Stack: `[object key closure]` → `[object]`.
    pub(crate) fn op_define_computed_accessor(
        &mut self,
        is_getter: bool,
        enumerable: bool,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let closure = self.pop()?;
        let key_val = self.pop()?;
        let obj_val = self.peek()?;
        if let (JsValue::Object(obj_id), JsValue::Object(fn_id)) = (obj_val, closure) {
            // Keep both operands alive while ToPropertyKey runs user code.
            let key = {
                let mut roots = self.push_stack_scope();
                roots.stack.extend([key_val, closure]);
                roots
                    .to_primitive(key_val, "string")
                    .and_then(|v| roots.make_property_key(v))
            };
            match key {
                Ok(pk) => self.define_accessor_impl(obj_id, pk, fn_id, is_getter, enumerable)?,
                Err(e) => self.throw_error(e, entry_frame_depth)?,
            }
        }
        Ok(())
    }

    // §10.2.9 SetFunctionName. Preserve UTF-16 code units in property names
    // and distinguish an absent Symbol description from an empty one.
    fn set_accessor_name(&mut self, id: super::value::ObjectId, key: PropertyKey, getter: bool) {
        let prefix = if getter { "get " } else { "set " };
        let mut name: Vec<u16> = prefix.encode_utf16().collect();
        match key {
            PropertyKey::String(s) => name.extend_from_slice(self.strings.get(s)),
            PropertyKey::Symbol(s) => {
                if let Some(desc) = self.symbols[s.0 as usize].description {
                    name.push(u16::from(b'['));
                    name.extend_from_slice(self.strings.get(desc));
                    name.push(u16::from(b']'));
                }
            }
        }
        let name = self.strings.intern_utf16(&name);
        if let ObjectKind::Function(f) = &mut self.get_object_mut(id).kind {
            f.name = Some(name);
        }
        self.define_shaped_property(
            id,
            PropertyKey::String(self.well_known.name),
            PropertyValue::Data(JsValue::String(name)),
            super::shape::PropertyAttrs {
                configurable: true,
                ..super::shape::PropertyAttrs::BUILTIN
            },
        );
    }

    /// Shared implementation for `DefineGetter`/`DefineSetter`/`DefineComputedGetter`/`DefineComputedSetter`.
    fn define_accessor_impl(
        &mut self,
        obj_id: super::value::ObjectId,
        pk: PropertyKey,
        fn_id: super::value::ObjectId,
        is_getter: bool,
        enumerable: bool,
    ) -> Result<(), VmError> {
        enum AccessorAction {
            Updated,
            ReconfigureData,
            New,
        }
        self.set_accessor_name(fn_id, pk, is_getter);
        let (init_get, init_set) = if is_getter {
            (Some(fn_id), None)
        } else {
            (None, Some(fn_id))
        };
        let accessor_attrs = super::shape::PropertyAttrs {
            writable: false,
            enumerable,
            configurable: true,
            is_accessor: true,
        };
        let action = {
            let shapes = &self.shapes;
            let obj = self.objects[obj_id.0 as usize].as_mut().unwrap();
            if let Some((slot, attrs)) = obj.storage.get_mut(pk, shapes) {
                if attrs.is_accessor {
                    if let PropertyValue::Accessor { getter, setter } = slot {
                        if is_getter {
                            *getter = Some(fn_id);
                        } else {
                            *setter = Some(fn_id);
                        }
                    }
                    AccessorAction::Updated
                } else {
                    AccessorAction::ReconfigureData
                }
            } else {
                AccessorAction::New
            }
        };
        match action {
            AccessorAction::Updated => {
                let needs_reconfigure = {
                    let shapes = &self.shapes;
                    let obj = self.objects[obj_id.0 as usize].as_ref().unwrap();
                    if let Some((_, attrs)) = obj.storage.get(pk, shapes) {
                        attrs.enumerable != enumerable
                    } else {
                        false
                    }
                };
                if needs_reconfigure {
                    self.reconfigure_property(obj_id, pk, accessor_attrs, None);
                }
            }
            AccessorAction::ReconfigureData => {
                let accessor_slot = PropertyValue::Accessor {
                    getter: init_get,
                    setter: init_set,
                };
                self.reconfigure_property(obj_id, pk, accessor_attrs, Some(accessor_slot));
            }
            AccessorAction::New => {
                if !self.get_object(obj_id).extensible {
                    return Err(VmError::type_error(
                        "Cannot define property on a non-extensible object",
                    ));
                }
                self.define_shaped_property(
                    obj_id,
                    pk,
                    PropertyValue::Accessor {
                        getter: init_get,
                        setter: init_set,
                    },
                    accessor_attrs,
                );
            }
        }
        Ok(())
    }

    /// `instanceof` operator — ECMA-262 §13.10.1 Runtime Semantics: Evaluation,
    /// via §13.10.2 `InstanceofOperator`.  (§12.10 is Automatic Semicolon Insertion.)
    pub(crate) fn op_instanceof(&mut self, lhs: JsValue, rhs: JsValue) -> Result<bool, VmError> {
        let JsValue::Object(rhs_id) = rhs else {
            return Err(VmError::type_error(
                "Right-hand side of 'instanceof' is not an object",
            ));
        };

        // Step 2: Check rhs[@@hasInstance]
        let has_instance_key = PropertyKey::Symbol(self.well_known_symbols.has_instance);
        if let Some(has_instance_result) = coerce::get_property(self, rhs_id, has_instance_key) {
            let has_instance_fn = self.resolve_property(has_instance_result, rhs)?;
            let result = self.call_value(has_instance_fn, rhs, &[lhs])?;
            return Ok(coerce::to_boolean(self, result));
        }

        // OrdinaryHasInstance: walk lhs's prototype chain looking for rhs.prototype
        let JsValue::Object(obj_id) = lhs else {
            return Ok(false);
        };
        let proto_key = PropertyKey::String(self.well_known.prototype);
        let ctor_proto = coerce::get_property(self, rhs_id, proto_key);
        if let Some(coerce::PropertyResult::Data(JsValue::Object(target_proto))) = ctor_proto {
            let mut current = self.get_object(obj_id).prototype;
            for _ in 0..10_000 {
                let Some(proto_id) = current else { break };
                if proto_id == target_proto {
                    return Ok(true);
                }
                current = self.get_object(proto_id).prototype;
            }
        }
        Ok(false)
    }

    /// `in` operator (§13.10.1).
    pub(crate) fn op_in(&mut self, lhs: JsValue, rhs: JsValue) -> Result<bool, VmError> {
        let JsValue::Object(obj_id) = rhs else {
            return Err(VmError::type_error(
                "Cannot use 'in' operator to search for property in non-object",
            ));
        };
        // DOMStringMap (HTMLElement.dataset) named-property exotic
        // [[HasProperty]] — `'fooBar' in el.dataset` must check the
        // supported-name set (data-* attributes), not the ordinary
        // own + prototype walk (the wrapper is sealed and inherits
        // no own members).  Symbol keys fall through to ordinary so
        // `Symbol.iterator in dataset` resolves via Object.prototype.
        #[cfg(feature = "engine")]
        if matches!(
            self.get_object(obj_id).kind,
            ObjectKind::DOMStringMap { .. }
        ) {
            if let Some(result) = super::host::dataset::try_has(self, obj_id, lhs) {
                return result;
            }
        }
        // Storage (`localStorage` / `sessionStorage`) named-property
        // exotic [[HasProperty]] — `'k' in localStorage` checks the
        // stored-name set.  Built-in method names (`getItem` /
        // `length` / …) take precedence via prototype-chain
        // shadowing per `host::storage::key_on_prototype_chain`.
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        if matches!(self.get_object(obj_id).kind, ObjectKind::Storage { .. }) {
            if let Some(result) = super::host::storage::try_has(self, obj_id, lhs) {
                return result;
            }
        }
        let pk = self.make_property_key(lhs)?;
        let obj = self.get_object(obj_id);
        Ok(match (&obj.kind, &pk) {
            (ObjectKind::Array { ref elements, .. }, PropertyKey::String(key_id)) => {
                let key_units = self.strings.get(*key_id);
                if let Some(idx) = parse_array_index_u16(key_units) {
                    if idx < elements.len() && !elements[idx].is_empty() {
                        true
                    } else {
                        // Index beyond elements or hole — fall back to property storage.
                        coerce::get_property(self, obj_id, pk).is_some()
                    }
                } else {
                    coerce::get_property(self, obj_id, pk).is_some()
                }
            }
            _ => coerce::get_property(self, obj_id, pk).is_some(),
        })
    }
}
