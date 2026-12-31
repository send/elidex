//! Object and array opcode handlers extracted from the main dispatch loop.

use super::coerce;
use super::ops::{parse_array_index_u16, try_as_array_index};
use super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, PropertyValue, VmError,
};
use super::VmInner;

/// The SetFunctionName prefix of a `get` or `set` element (ECMA-262 §15.4.5
/// MethodDefinitionEvaluation).
fn accessor_prefix(is_getter: bool) -> &'static str {
    if is_getter {
        "get"
    } else {
        "set"
    }
}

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

/// ECMA-262 §20.2.3.6 starts directly at OrdinaryHasInstance.
pub(super) fn native_function_has_instance(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(target) = this else {
        return Ok(JsValue::Boolean(false));
    };
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
    ctx.vm
        .instance_of(value, target, false)
        .map(JsValue::Boolean)
}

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
            self.upsert_data_property(id, pk, val, super::shape::PropertyAttrs::DATA)?;
        }
        Ok(())
    }

    /// `DefineComputedProperty` (an object literal's, enumerable) and
    /// `DefineComputedMethod` (a class's: ECMA-262 §15.7.13
    /// ClassElementEvaluation passes `enumerable: false` to §15.4.5
    /// MethodDefinitionEvaluation).  Stack: `[object key value -- object]`.
    pub(crate) fn op_define_computed(
        &mut self,
        attrs: super::shape::PropertyAttrs,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let value = self.peek()?;
        let property = super::value::Property::from_attrs(PropertyValue::Data(value), attrs);
        self.define_under_key(entry_frame_depth, |_, _, _| property)
    }

    /// Define the property that `property` makes from the object and the key,
    /// with the operands `[object key operand -- object]`.  The operands stay
    /// on the stack until the property is defined, so they are rooted while the
    /// key's conversion runs script.  An error is thrown
    /// where the element is evaluated (ECMA-262 §17 paragraph 1).
    fn define_under_key(
        &mut self,
        entry_frame_depth: usize,
        property: impl FnOnce(&mut Self, super::value::ObjectId, PropertyKey) -> super::value::Property,
    ) -> Result<(), VmError> {
        let operands = self
            .stack
            .len()
            .checked_sub(2)
            .ok_or_else(|| VmError::internal("stack underflow on a computed definition"))?;
        let key = self.stack[operands];
        let defined = self.to_property_key(key).and_then(|key| {
            let Some(&JsValue::Object(object)) = operands.checked_sub(1).map(|at| &self.stack[at])
            else {
                return Err(VmError::internal("computed definition on a non-object"));
            };
            let property = property(self, object, key);
            self.define_own_property_or_throw(object, key, property)
        });
        self.stack.truncate(operands);
        match defined {
            Ok(()) => Ok(()),
            Err(e) => self.throw_error(e, entry_frame_depth),
        }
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
            if let Some(index) = self.get_object(id).kind.array_len() {
                self.write_array_index(id, index, val)?;
            }
        }
        Ok(())
    }

    /// `ArrayHole` — push a sparse hole (`Empty`) onto the array at TOS (elision).
    pub(crate) fn op_array_hole(&mut self) -> Result<(), VmError> {
        let arr_val = self.peek()?;
        if let JsValue::Object(id) = arr_val {
            if let Some(index) = self.get_object(id).kind.array_len() {
                self.write_array_index(id, index, JsValue::Empty)?;
            }
        }
        Ok(())
    }

    /// §7.1.21 ToPropertyKey. Keep the operand rooted during user code.
    pub(super) fn op_to_property_key(&mut self) -> Result<(), VmError> {
        let key = self.peek()?;
        let result = self.to_property_key(key);
        self.pop()?;
        self.stack.push(result?.into());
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
        // ECMA-262 §7.3.25 steps 1–3. Keep the primitive rooted during
        // boxing and the wrapper rooted while enumerating its own keys.
        if source.is_nullish() {
            return Ok(());
        }
        if let JsValue::Object(dst_id) = self.peek()? {
            let mut scope = self.push_stack_scope();
            scope.stack.push(source);
            let src_id = super::coerce::to_object(&mut scope, source)?;
            scope.stack.push(JsValue::Object(src_id));
            let mut keys = super::array_index::OwnSnapshot::capture(&mut scope, src_id)?;
            let excluded = (!excluded.is_empty()).then_some(&excluded);
            while let Some((key, value)) = keys.next_value_excluding(&mut scope, false, excluded)? {
                let key = key.materialize(&mut scope);
                scope.upsert_data_property(
                    dst_id,
                    key,
                    value,
                    super::shape::PropertyAttrs::DATA,
                )?;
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
            self.upsert_data_property(id, key, val, super::shape::PropertyAttrs::METHOD)?;
        }
        Ok(())
    }

    /// Define a getter or setter accessor on the object at TOS (named key, `DefineGetter`/`DefineSetter`).
    pub(crate) fn op_define_accessor(
        &mut self,
        name_id: super::value::StringId,
        is_getter: bool,
        flags: u8,
    ) -> Result<(), VmError> {
        let enumerable = flags & 1 != 0;
        let closure = self.pop()?;
        let obj_val = self.peek()?;
        if let (JsValue::Object(obj_id), JsValue::Object(fn_id)) = (obj_val, closure) {
            let key = PropertyKey::String(name_id);
            self.set_function_name(fn_id, key, Some(accessor_prefix(is_getter)));
            let property = self.with_accessor_half(obj_id, key, fn_id, is_getter, enumerable);
            self.define_own_property_or_throw(obj_id, key, property)?;
        }
        Ok(())
    }

    /// Define a computed-key getter or setter accessor (object or class,
    /// ECMA-262 §15.4.5 MethodDefinitionEvaluation `get` / `set` productions;
    /// §15.7.13 ClassElementEvaluation passes `enumerable: false`).
    /// Stack: `[object key closure]` → `[object]`.
    pub(crate) fn op_define_computed_accessor(
        &mut self,
        is_getter: bool,
        enumerable: bool,
        entry_frame_depth: usize,
    ) -> Result<(), VmError> {
        let JsValue::Object(function) = self.peek()? else {
            return Err(VmError::internal("accessor is not a function"));
        };
        self.define_under_key(entry_frame_depth, |vm, object, key| {
            vm.set_function_name(function, key, Some(accessor_prefix(is_getter)));
            vm.with_accessor_half(object, key, function, is_getter, enumerable)
        })
    }

    /// `SetFunctionName` — `[key fn -- key fn]`: name the anonymous function
    /// or class at TOS after the key beneath it (§8.4.5 NamedEvaluation).
    /// The key is a property key already (a computed key went through
    /// `ToPropertyKey` where its element was evaluated) or a numeric literal,
    /// so the conversion runs no script.
    pub(super) fn op_set_function_name(&mut self) -> Result<(), VmError> {
        let JsValue::Object(function) = self.peek()? else {
            return Err(VmError::internal("SetFunctionName on a non-object"));
        };
        let at = self
            .stack
            .len()
            .checked_sub(2)
            .ok_or_else(|| VmError::internal("stack underflow on SetFunctionName"))?;
        // The key of a private field is the name's cell, which is no property
        // key: the function is named by the description (§10.2.9 step 3).
        // This test is first, before `ToPropertyKey` would convert the cell.
        if let JsValue::Object(cell) = self.stack[at] {
            if let ObjectKind::PrivateName { description } = self.get_object(cell).kind {
                self.set_function_name(function, PropertyKey::String(description), None);
                return Ok(());
            }
        }
        let key = self.to_property_key(self.stack[at])?;
        self.set_function_name(function, key, None);
        Ok(())
    }

    /// ECMA-262 §10.2.9 SetFunctionName, `prefix` without its trailing space
    /// (step 5.a adds it).  The key is a property key: a private name reaches
    /// here as the string of its description (step 3).  Preserve UTF-16 code
    /// units in property names and distinguish an absent Symbol description
    /// from an empty one (step 2).  The function already has the `name` slot
    /// it was created with, so only its value is written; every caller names a
    /// function it has just created, before any script runs.
    fn set_function_name(
        &mut self,
        id: super::value::ObjectId,
        key: PropertyKey,
        prefix: Option<&str>,
    ) {
        let mut name: Vec<u16> = Vec::new();
        if let Some(prefix) = prefix {
            name.extend(prefix.encode_utf16());
            name.push(u16::from(b' '));
        }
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
        self.write_own_property(
            id,
            PropertyKey::String(self.well_known.name),
            super::value::Property::from_attrs(
                PropertyValue::Data(JsValue::String(name)),
                super::shape::PropertyAttrs::READONLY_CONFIGURABLE,
            ),
        )
        .expect("a function object takes every property write");
    }

    /// The accessor property that a `get` or `set` element defines: the other
    /// half stays what the object's own accessor under `key` has.
    fn with_accessor_half(
        &self,
        object: super::value::ObjectId,
        key: PropertyKey,
        function: super::value::ObjectId,
        is_getter: bool,
        enumerable: bool,
    ) -> super::value::Property {
        let (mut getter, mut setter) = match self
            .array_property(object, key)
            .map(|p| p.slot)
            .or_else(|| {
                self.get_object(object)
                    .storage
                    .get(key, &self.shapes)
                    .map(|(slot, _)| *slot)
            }) {
            Some(PropertyValue::Accessor { getter, setter }) => (getter, setter),
            _ => (None, None),
        };
        if is_getter {
            getter = Some(function);
        } else {
            setter = Some(function);
        }
        super::value::Property {
            slot: PropertyValue::Accessor { getter, setter },
            writable: false,
            enumerable,
            configurable: true,
        }
    }

    /// `instanceof` operator — ECMA-262 §13.10.1 Runtime Semantics: Evaluation,
    /// via §13.10.2 `InstanceofOperator`.  (§12.10 is Automatic Semicolon Insertion.)
    pub(crate) fn op_instanceof(&mut self, lhs: JsValue, rhs: JsValue) -> Result<bool, VmError> {
        let JsValue::Object(rhs_id) = rhs else {
            return Err(VmError::type_error(
                "Right-hand side of 'instanceof' is not an object",
            ));
        };

        self.instance_of(lhs, rhs_id, true)
    }

    /// ECMA-262 §13.10.2 and §7.3.21 are mutually tail-recursive for bound
    /// functions. Only a direct intrinsic call skips the initial GetMethod.
    fn instance_of(
        &mut self,
        lhs: JsValue,
        mut target: ObjectId,
        mut lookup_handler: bool,
    ) -> Result<bool, VmError> {
        for _ in 0..=super::MAX_BIND_CHAIN_DEPTH {
            if lookup_handler {
                let key = PropertyKey::Symbol(self.well_known_symbols.has_instance);
                let handler = self.instance_property(target, key, lhs)?;
                // §7.3.10 GetMethod and §13.10.2 steps 3–4. Inline only the
                // exact intrinsic, after observing any shadowing or getter.
                if handler.is_nullish() {
                    if !self.get_object(target).kind.is_callable() {
                        return Err(VmError::type_error(
                            "Right-hand side of 'instanceof' is not callable",
                        ));
                    }
                } else if !matches!(handler, JsValue::Object(id) if Some(id) == self.function_has_instance)
                {
                    let result = self.call_value(handler, JsValue::Object(target), &[lhs])?;
                    return Ok(coerce::to_boolean(self, result));
                }
            }

            // OrdinaryHasInstance steps 1–2. A bound target may itself have
            // a custom handler, even one that accepts a primitive value.
            let kind = &self.get_object(target).kind;
            if !kind.is_callable() {
                return Ok(false);
            }
            if let ObjectKind::BoundFunction { target: bound, .. } = kind {
                target = *bound;
                lookup_handler = true;
                continue;
            }
            let JsValue::Object(obj) = lhs else {
                return Ok(false);
            };
            let key = PropertyKey::String(self.well_known.prototype);
            let JsValue::Object(prototype) = self.instance_property(target, key, lhs)? else {
                return Err(VmError::type_error(
                    "Function has non-object prototype in instanceof check",
                ));
            };
            let mut current = self.get_object(obj).prototype;
            for _ in 0..super::property_lookup::PROTO_CHAIN_LIMIT {
                let Some(id) = current else { break };
                if id == prototype {
                    return Ok(true);
                }
                current = self.get_object(id).prototype;
            }
            return Ok(false);
        }
        Err(VmError::range_error("Maximum bind chain depth exceeded"))
    }

    /// The opcode popped both operands. Keep them live across a getter.
    fn instance_property(
        &mut self,
        target: ObjectId,
        key: PropertyKey,
        lhs: JsValue,
    ) -> Result<JsValue, VmError> {
        match self.lookup_property(target, key)? {
            None => Ok(JsValue::Undefined),
            Some(super::property_lookup::PropertyResult::Data(value)) => Ok(value),
            Some(getter) => {
                let mut roots = self.push_stack_scope();
                roots.stack.extend([lhs, JsValue::Object(target)]);
                roots.resolve_property(getter, JsValue::Object(target))
            }
        }
    }

    /// `in` operator (§13.10.1).
    pub(crate) fn op_in(&mut self, lhs: JsValue, rhs: JsValue) -> Result<bool, VmError> {
        let JsValue::Object(obj_id) = rhs else {
            return Err(VmError::type_error(
                "Cannot use 'in' operator to search for property in non-object",
            ));
        };
        let pk = self.to_property_key(lhs)?;
        // Storage (`localStorage` / `sessionStorage`) named-property
        // exotic [[HasProperty]] — `'k' in localStorage` checks the
        // stored-name set.  Built-in method names (`getItem` /
        // `length` / …) take precedence via prototype-chain
        // shadowing per `host::storage::key_on_prototype_chain`.
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        if matches!(self.get_object(obj_id).kind, ObjectKind::Storage { .. }) {
            if let Some(result) = super::host::storage::try_has(self, obj_id, pk.into()) {
                return result;
            }
        }
        if let Some(i) = self.array_index_key(obj_id, pk) {
            if self.get_object(obj_id).kind.has_dense_element(i) {
                return Ok(true);
            }
        }
        Ok(self.lookup_property(obj_id, pk)?.is_some())
    }

    /// `DeleteProp` — `delete obj.name`.
    pub(super) fn op_delete_prop(
        &mut self,
        obj_val: JsValue,
        name_id: super::value::StringId,
    ) -> Result<(), VmError> {
        let pk = PropertyKey::String(name_id);
        let id = resolve_delete_base(self, obj_val)?;
        self.finish_delete(id, pk)
    }

    /// `DeleteElem` — `delete obj[key]`.
    pub(super) fn op_delete_elem(&mut self, obj_val: JsValue, key: JsValue) -> Result<(), VmError> {
        if matches!(key, JsValue::Object(_)) {
            // §13.5.1.2 step 4.e deletes from the object of step 4.c.
            let mut scope = self.push_stack_scope();
            scope.stack.push(key);
            let id = resolve_delete_base(&mut scope, obj_val)?;
            scope.stack.push(JsValue::Object(id));
            let pk = scope.to_property_key(key)?;
            drop(scope);
            return self.finish_delete(id, pk);
        }
        let id = resolve_delete_base(self, obj_val)?;
        // Resolve array index from Number or String key.
        let arr_idx = match key {
            JsValue::Number(n) => try_as_array_index(n),
            JsValue::String(sid) => parse_array_index_u16(self.strings.get(sid)),
            _ => None,
        };
        // Fast path: array element present → set to Empty.
        if let Some(allowed) = arr_idx.and_then(|idx| self.delete_present_dense(id, idx)) {
            if !allowed {
                return Err(VmError::type_error(NON_CONFIGURABLE_DELETE_MSG));
            }
            self.stack.push(JsValue::Boolean(true));
            Ok(())
        } else {
            let pk = self.to_property_key(key)?;
            self.finish_delete(id, pk)
        }
    }

    /// The shared end of the two delete opcodes: `[[Delete]]`, then push `true`.
    fn finish_delete(&mut self, id: ObjectId, pk: PropertyKey) -> Result<(), VmError> {
        // §13.5.1.2 step 4.f: `delete` operator throws TypeError in strict
        // mode when [[Delete]] returns false.  Core runs all code with the
        // strict instructions, so this always throws.
        if !self.try_delete_property(id, pk)? {
            return Err(VmError::type_error(NON_CONFIGURABLE_DELETE_MSG));
        }
        self.stack.push(JsValue::Boolean(true));
        Ok(())
    }

    /// `CreateArguments` — build the `arguments` object of the current frame.
    pub(super) fn op_create_arguments(&mut self) {
        let frame_idx = self.frames.len() - 1;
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

    /// `SetPrototype` / `SetLiteralPrototype` (`literal`). `child` stays on the
    /// stack.
    pub(super) fn op_set_prototype(
        &mut self,
        child: JsValue,
        parent: JsValue,
        literal: bool,
    ) -> Result<(), VmError> {
        // Class setup and object initializers both have a fresh,
        // extensible receiver that cannot yet be in the parent
        // chain. Object.setPrototypeOf needs the full checks.
        let JsValue::Object(child_id) = child else {
            return Err(VmError::type_error(
                "SetPrototype: receiver must be an object",
            ));
        };
        let new_proto: Option<ObjectId> = match parent {
            JsValue::Object(id) => Some(id),
            JsValue::Null => None,
            // §13.2.5.6 step 7.b leaves the literal unchanged.
            _ if literal => return Ok(()),
            _ => {
                // Spec-aligned class-heritage wording (ECMA-262
                // §15.7.14 ClassDefinitionEvaluation step 8.h.ii
                // throws TypeError when protoParent,
                // `Get(superclass, "prototype")`, is neither an
                // Object nor null). The message text is
                // VM-defined.
                return Err(VmError::type_error(
                    "Class extends value is not a constructor or null",
                ));
            }
        };
        self.get_object_mut(child_id).prototype = new_proto;
        Ok(())
    }
}
