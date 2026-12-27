//! ECMA-262 fundamental-object registration: the prototype chain roots
//! (`Object.prototype`, `Function.prototype`, …), iterator prototypes, and the
//! `Object` / `Array` / `Math` / `JSON` globals.
//!
//! Split from `globals.rs` (pure move) to keep that file under the project's
//! 1000-line convention.

use super::array_like::{dispatch, Method};
use super::array_sort::native_array_sort;
use super::natives::{
    native_array_constructor, native_array_is_array, native_array_iterator_next,
    native_iterator_self, native_object_assign, native_object_constructor, native_object_create,
    native_object_define_properties, native_object_define_property, native_object_entries,
    native_object_freeze, native_object_from_entries, native_object_get_own_property_descriptor,
    native_object_get_own_property_descriptors, native_object_get_own_property_names,
    native_object_get_own_property_symbols, native_object_get_prototype_of, native_object_has_own,
    native_object_has_own_property, native_object_is, native_object_is_extensible,
    native_object_is_frozen, native_object_is_prototype_of, native_object_is_sealed,
    native_object_keys, native_object_prevent_extensions, native_object_property_is_enumerable,
    native_object_prototype_to_locale_string, native_object_prototype_to_string,
    native_object_seal, native_object_set_prototype_of, native_object_value_of,
    native_object_values, native_string_iterator_next,
};
use super::natives_array_hof::{native_array_from, native_array_of};
use super::natives_function::{
    native_function_apply, native_function_bind, native_function_call, native_function_to_string,
};
use super::natives_math::{
    native_math_abs, native_math_acos, native_math_asin, native_math_atan, native_math_atan2,
    native_math_cbrt, native_math_ceil, native_math_clz32, native_math_cos, native_math_exp,
    native_math_floor, native_math_fround, native_math_hypot, native_math_imul, native_math_log,
    native_math_log10, native_math_log2, native_math_max, native_math_min, native_math_pow,
    native_math_random, native_math_round, native_math_sign, native_math_sin, native_math_sqrt,
    native_math_tan, native_math_trunc,
};
use super::shape::{self, PropertyAttrs};
use super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    VmError,
};
use super::{NativeFn, VmInner};

/// §20.2.3 Function.prototype — accepts any arguments, returns undefined.
fn native_function_prototype_noop(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Undefined)
}

/// §20.2.1.1 Function ( ...paramArgs, bodyArg ): creating a function from
/// source text is not supported. Always throwing is a defect against that
/// section, owned by `#11-vm-function-constructor-global`. The arguments are
/// never converted, so no user code runs.
fn native_function_constructor(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Err(VmError::type_error(
        "Function: creating a function from source text is not supported yet",
    ))
}

impl VmInner {
    #[allow(clippy::too_many_lines)]
    pub(super) fn register_prototypes(&mut self) {
        // Object.prototype — root of the prototype chain.
        let obj_proto = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        self.object_prototype = Some(obj_proto);

        // Function.prototype — prototype for all function objects.
        // Must be registered before any native function is created so that
        // `create_native_function` can set the prototype automatically.
        // §20.2.3: Function.prototype is a callable function that accepts
        // any arguments and returns undefined.
        let fp_name = self.strings.intern("");
        let func_proto = self.alloc_object(Object {
            kind: ObjectKind::NativeFunction(super::NativeFunction {
                name: fp_name,
                func: native_function_prototype_noop,
                shape: super::value::CallShape::CallableOnly,
                bound_key: None,
                #[cfg(feature = "engine")]
                realm_object: None,
            }),
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(obj_proto),
            extensible: true,
        });
        self.function_prototype = Some(func_proto);

        // ECMA-262 §20.2.3.6: non-writable, non-enumerable, non-configurable.
        let has_instance = self.create_native_with_arity(
            "[Symbol.hasInstance]",
            super::dispatch_objects::native_function_has_instance,
            1,
        );
        self.function_has_instance = Some(has_instance);
        self.define_shaped_property(
            func_proto,
            PropertyKey::Symbol(self.well_known_symbols.has_instance),
            PropertyValue::Data(JsValue::Object(has_instance)),
            PropertyAttrs::BUILTIN,
        );

        // Function.prototype methods (ECMA-262 §20.2.3)
        let fp_methods: &[(&str, NativeFn)] = &[
            ("call", native_function_call),
            ("apply", native_function_apply),
            ("bind", native_function_bind),
            ("toString", native_function_to_string),
        ];
        for &(name, func) in fp_methods {
            let fn_id = self.create_native_function(name, func);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                func_proto,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }

        // Object.prototype methods (ECMA-262 §20.1.3)
        let op_methods: &[(&str, NativeFn)] = &[
            ("toString", native_object_prototype_to_string),
            ("toLocaleString", native_object_prototype_to_locale_string),
            ("hasOwnProperty", native_object_has_own_property),
            ("valueOf", native_object_value_of),
            ("isPrototypeOf", native_object_is_prototype_of),
            ("propertyIsEnumerable", native_object_property_is_enumerable),
        ];
        for &(name, func) in op_methods {
            let fn_id = self.create_native_function(name, func);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                obj_proto,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }

        // Set the global object's prototype now that Object.prototype exists.
        self.get_object_mut(self.global_object).prototype = Some(obj_proto);

        // Array.prototype — inherits from Object.prototype.
        let arr_proto = self.alloc_object(Object {
            kind: ObjectKind::array(Vec::new()),
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(obj_proto),
            extensible: true,
        });
        self.array_prototype = Some(arr_proto);

        macro_rules! method {
            ($method:ident) => {
                |ctx, this, args| dispatch(ctx, this, args, Method::$method)
            };
        }
        // Array.prototype[Symbol.iterator] and values share one function.
        let iter_fn_id = self.create_native_function("[Symbol.iterator]", method!(Values));
        let sym_iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        self.define_shaped_property(
            arr_proto,
            sym_iter_key,
            PropertyValue::Data(JsValue::Object(iter_fn_id)),
            PropertyAttrs::METHOD,
        );
        // Array.prototype.values === Array.prototype[Symbol.iterator] per spec.
        let values_key = PropertyKey::String(self.strings.intern("values"));
        self.define_shaped_property(
            arr_proto,
            values_key,
            PropertyValue::Data(JsValue::Object(iter_fn_id)),
            PropertyAttrs::METHOD,
        );

        // Array.prototype methods (ECMA-262 §23.1.3)
        let methods: &[(&str, NativeFn)] = &[
            ("push", method!(Push)),
            ("pop", method!(Pop)),
            ("shift", method!(Shift)),
            ("unshift", method!(Unshift)),
            ("reverse", method!(Reverse)),
            ("sort", native_array_sort::<false>),
            ("splice", method!(Splice)),
            ("fill", method!(Fill)),
            ("copyWithin", method!(CopyWithin)),
            ("at", super::array_like::at),
            ("slice", method!(Slice)),
            ("concat", method!(Concat)),
            ("join", method!(Join)),
            ("indexOf", method!(IndexOf)),
            ("lastIndexOf", method!(LastIndexOf)),
            ("includes", method!(Includes)),
            ("forEach", method!(ForEach)),
            ("map", method!(Map)),
            ("filter", method!(Filter)),
            ("every", method!(Every)),
            ("some", method!(Some)),
            ("reduce", method!(Reduce)),
            ("reduceRight", method!(ReduceRight)),
            ("find", method!(Find)),
            ("findIndex", method!(FindIndex)),
            ("flat", method!(Flat)),
            ("flatMap", method!(FlatMap)),
            ("entries", method!(Entries)),
            ("keys", method!(Keys)),
            ("toString", method!(ToString)),
            ("toLocaleString", method!(ToLocaleString)),
        ];
        let with_arity: &[(&str, NativeFn, u8)] = &[
            ("findLast", method!(FindLast), 1),
            ("findLastIndex", method!(FindLastIndex), 1),
            ("toReversed", method!(ToReversed), 0),
            ("toSorted", native_array_sort::<true>, 1),
            ("toSpliced", method!(ToSpliced), 2),
            ("with", method!(With), 2),
        ];
        for &(name, func) in methods {
            let sid = self.strings.intern(name);
            self.install_native_method(arr_proto, sid, func, PropertyAttrs::METHOD);
        }
        for &(name, func, arity) in with_arity {
            let fn_id = self.create_native_with_arity(name, func, arity);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                arr_proto,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }

        // §23.1.3.41. The list has a null prototype and excludes "with".
        let list = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        for name in [
            "at",
            "copyWithin",
            "entries",
            "fill",
            "find",
            "findIndex",
            "findLast",
            "findLastIndex",
            "flat",
            "flatMap",
            "includes",
            "keys",
            "toReversed",
            "toSorted",
            "toSpliced",
            "values",
        ] {
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                list,
                key,
                PropertyValue::Data(JsValue::Boolean(true)),
                PropertyAttrs::DATA,
            );
        }
        self.define_shaped_property(
            arr_proto,
            PropertyKey::Symbol(self.well_known_symbols.unscopables),
            PropertyValue::Data(JsValue::Object(list)),
            PropertyAttrs::READONLY_CONFIGURABLE,
        );
    }

    pub(super) fn register_iterator_prototypes(&mut self) {
        let next_key = PropertyKey::String(self.well_known.next);
        let sym_iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);

        // ECMA-262 §27.1.3.3.18. Install the shared self-returning @@iterator.
        let parent = self.create_object_with_methods(&[]);
        let identity = self.create_native_function("[Symbol.iterator]", native_iterator_self);
        self.define_shaped_property(
            parent,
            sym_iter_key,
            PropertyValue::Data(JsValue::Object(identity)),
            PropertyAttrs::METHOD,
        );
        self.iterator_prototype = Some(parent);
        let mut concrete = |next: super::NativeFn| {
            let proto = self.alloc_object(Object {
                kind: ObjectKind::Ordinary,
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: Some(parent),
                extensible: true,
            });
            let method = self.create_native_function("next", next);
            self.define_shaped_property(
                proto,
                next_key,
                PropertyValue::Data(JsValue::Object(method)),
                PropertyAttrs::METHOD,
            );
            proto
        };
        let array = concrete(native_array_iterator_next);
        let string = concrete(native_string_iterator_next);
        let regexp = concrete(super::natives_regexp::iteration::next);
        self.install_builtin_tag(regexp, "RegExp String Iterator");
        self.regexp_iterator_prototype = Some(regexp);
        self.install_builtin_tag(array, "Array Iterator"); // ECMA-262 §23.1.5.2.2
        self.array_iterator_prototype = Some(array);
        self.install_builtin_tag(string, "String Iterator"); // ECMA-262 §22.1.5.1.2
        self.string_iterator_prototype = Some(string);
    }

    pub(super) fn register_object_global(&mut self) {
        // §20.1.1 The Object Constructor — a constructable function so both
        // `Object(x)` (call form, §20.1.1.1) and `new Object(x)` / subclass `new`
        // (construct form) work, wired to %Object.prototype% like every sibling
        // constructor. (The historic namespace-object shape — `ObjectKind::Ordinary`
        // via `create_object_with_methods` — left `Object` non-callable and
        // `Object.prototype`/`Object.prototype.constructor` unreachable.)
        let ctor_id = self.create_constructable_function("Object", native_object_constructor);
        // Record the intrinsic id so `native_object_constructor` can distinguish a
        // direct `new Object()` (NewTarget === %Object%) from a subclass `new`.
        self.object_constructor = Some(ctor_id);
        // §20.1.2 static methods.
        self.install_methods(
            ctor_id,
            &[
                ("keys", native_object_keys),
                ("values", native_object_values),
                ("entries", native_object_entries),
                ("assign", native_object_assign),
                ("create", native_object_create),
                ("defineProperty", native_object_define_property),
                ("is", native_object_is),
                ("getPrototypeOf", native_object_get_prototype_of),
                ("setPrototypeOf", native_object_set_prototype_of),
                (
                    "getOwnPropertyDescriptor",
                    native_object_get_own_property_descriptor,
                ),
                ("getOwnPropertyNames", native_object_get_own_property_names),
                (
                    "getOwnPropertySymbols",
                    native_object_get_own_property_symbols,
                ),
                ("freeze", native_object_freeze),
                ("seal", native_object_seal),
                ("isFrozen", native_object_is_frozen),
                ("isSealed", native_object_is_sealed),
                ("preventExtensions", native_object_prevent_extensions),
                ("isExtensible", native_object_is_extensible),
                ("fromEntries", native_object_from_entries),
            ],
        );
        for (name, function, length) in [
            (
                "defineProperties",
                native_object_define_properties as NativeFn,
                2,
            ),
            (
                "getOwnPropertyDescriptors",
                native_object_get_own_property_descriptors,
                1,
            ),
            ("hasOwn", native_object_has_own, 2),
        ] {
            let method = self.create_native_with_arity(name, function, length);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                ctor_id,
                key,
                PropertyValue::Data(JsValue::Object(method)),
                PropertyAttrs::METHOD,
            );
        }
        self.install_group_by(ctor_id, super::natives_collections::object_group_by);
        // §20.1.2.21 `Object.prototype` (BUILTIN) + §20.1.3.1
        // `Object.prototype.constructor` (METHOD) + the `Object` global binding,
        // via the shared sibling helper. %Object.prototype% is created by
        // `register_prototypes` (called by `register_globals` in `globals.rs` before this).
        let obj_proto = self.object_prototype.expect(
            "object_prototype is populated by register_prototypes before register_object_global",
        );
        self.wire_constructor_global("Object", ctor_id, obj_proto);
        // `Object.name` = "Object" comes free from `create_native_function_keyed`.
        // `Object.length` is intentionally NOT installed: no built-in ctor in elidex
        // installs `.length` (a uniform gap — a per-ctor `.length` pass is a
        // separate concern, recorded as a finding in #474's plan-memo
        // `docs/plans/2026-07-vm-object-constructor-repair.md` §7),
        // so adding it only to `Object` would be a strangler.
    }

    /// §20.2.1, §20.2.2: the `Function` constructor, linked with
    /// %Function.prototype%.
    pub(super) fn register_function_global(&mut self) {
        let ctor_id = self.create_constructable_function("Function", native_function_constructor);
        // §20.2.2: `length` is 1.
        self.define_shaped_property(
            ctor_id,
            PropertyKey::String(self.well_known.length),
            PropertyValue::Data(JsValue::Number(1.0)),
            PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: true,
                is_accessor: false,
            },
        );
        let function_proto = self.function_prototype.expect(
            "function_prototype is populated by register_prototypes before register_function_global",
        );
        // §20.2.2.1 `Function.prototype`, §20.2.3.4
        // `Function.prototype.constructor` and the global binding.
        self.wire_constructor_global("Function", ctor_id, function_proto);
    }

    pub(super) fn register_array_global(&mut self) {
        // Array is a callable constructor with static methods (isArray).
        let ctor_id = self.create_constructable_function("Array", native_array_constructor);
        // Attach Array.prototype
        let proto_key = PropertyKey::String(self.well_known.prototype);
        if let Some(arr_proto) = self.array_prototype {
            self.define_shaped_property(
                ctor_id,
                proto_key,
                PropertyValue::Data(JsValue::Object(arr_proto)),
                PropertyAttrs::BUILTIN,
            );
        }
        // Attach static methods: Array.isArray, Array.from, Array.of
        for (method_name, func) in [
            ("isArray", native_array_is_array as NativeFn),
            ("from", native_array_from as NativeFn),
            ("of", native_array_of as NativeFn),
        ] {
            let fn_id = self.create_native_function(method_name, func);
            let key = PropertyKey::String(self.strings.intern(method_name));
            self.define_shaped_property(
                ctor_id,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }
        // Array.prototype.constructor = Array
        if let Some(arr_proto) = self.array_prototype {
            let ctor_key = PropertyKey::String(self.well_known.constructor);
            self.define_shaped_property(
                arr_proto,
                ctor_key,
                PropertyValue::Data(JsValue::Object(ctor_id)),
                PropertyAttrs::METHOD,
            );
        }
        let name = self.strings.intern("Array");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(ctor_id)),
            PropertyAttrs::METHOD,
        );
    }

    pub(in crate::vm) fn install_builtin_tag(
        &mut self,
        target: super::value::ObjectId,
        name: &str,
    ) {
        let tag = self.strings.intern(name);
        self.define_shaped_property(
            target,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
    }

    pub(super) fn register_math_global(&mut self) {
        let obj_id = self.create_object_with_methods(&[
            ("abs", native_math_abs),
            ("ceil", native_math_ceil),
            ("floor", native_math_floor),
            ("round", native_math_round),
            ("max", native_math_max),
            ("min", native_math_min),
            ("random", native_math_random),
            ("sqrt", native_math_sqrt),
            ("pow", native_math_pow),
            ("log", native_math_log),
            ("trunc", native_math_trunc),
            ("sign", native_math_sign),
            ("sin", native_math_sin),
            ("cos", native_math_cos),
            ("tan", native_math_tan),
            ("asin", native_math_asin),
            ("acos", native_math_acos),
            ("atan", native_math_atan),
            ("atan2", native_math_atan2),
            ("log2", native_math_log2),
            ("log10", native_math_log10),
            ("exp", native_math_exp),
            ("cbrt", native_math_cbrt),
            ("hypot", native_math_hypot),
            ("clz32", native_math_clz32),
            ("imul", native_math_imul),
            ("fround", native_math_fround),
        ]);
        for &(name, func) in super::natives_math::UNARY_MATH_METHODS {
            let id = self.create_native_with_arity(name, func, 1);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }
        // Math constants
        let consts: &[(&str, f64)] = &[
            ("PI", std::f64::consts::PI),
            ("E", std::f64::consts::E),
            ("LN2", std::f64::consts::LN_2),
            ("LN10", std::f64::consts::LN_10),
            ("LOG2E", std::f64::consts::LOG2_E),
            ("LOG10E", std::f64::consts::LOG10_E),
            ("SQRT2", std::f64::consts::SQRT_2),
            ("SQRT1_2", std::f64::consts::FRAC_1_SQRT_2),
        ];
        for &(name, value) in consts {
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                obj_id,
                key,
                PropertyValue::Data(JsValue::Number(value)),
                PropertyAttrs::BUILTIN,
            );
        }
        self.install_builtin_tag(obj_id, "Math"); // ECMA-262 §21.3.1.9
        let name = self.strings.intern("Math");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(obj_id)),
            PropertyAttrs::METHOD,
        );
    }

    pub(super) fn register_json_global(&mut self) {
        let obj_id = self.create_object_with_methods(&[
            ("stringify", super::natives_json::native_json_stringify),
            ("parse", super::natives_json::native_json_parse),
        ]);
        self.install_builtin_tag(obj_id, "JSON"); // ECMA-262 §25.5.5
        let name = self.strings.intern("JSON");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(obj_id)),
            PropertyAttrs::METHOD,
        );
    }
}
