//! Per-primitive prototype + constructor registrations.
//!
//! Extracted from `vm/globals.rs` to keep that file under the
//! 1000-line convention.  Covers `String` / `Number` / `Boolean` /
//! `RegExp` / `Symbol` / `BigInt` prototypes and globals, plus the
//! `console` namespace.  `Object.prototype` / `Array.prototype` /
//! `Function.prototype` live in `globals_fundamentals.rs` and the Error
//! constructor family in `globals_errors.rs`; the former bootstrap the
//! prototype chain itself (Object.prototype must exist before any other
//! prototype's `create_object_with_methods` call).

use super::natives::{
    native_console_error, native_console_log, native_console_warn, native_string_char_at,
    native_string_char_code_at, native_string_ends_with, native_string_includes,
    native_string_index_of, native_string_iterator, native_string_match, native_string_replace,
    native_string_search, native_string_slice, native_string_split, native_string_starts_with,
    native_string_substring, native_string_to_lower_case, native_string_to_upper_case,
    native_string_trim, native_symbol_constructor, native_symbol_for, native_symbol_key_for,
    native_symbol_prototype_to_primitive, native_symbol_prototype_to_string,
    native_symbol_prototype_value_of,
};
use super::natives_boolean::{native_boolean_to_string, native_boolean_value_of};
use super::natives_number::{
    native_number_is_finite, native_number_is_integer, native_number_is_nan,
    native_number_is_safe_integer, native_number_to_exponential, native_number_to_fixed,
    native_number_to_precision, native_number_to_string, native_number_value_of,
};
use super::natives_regexp::{native_regexp_exec, native_regexp_test, native_regexp_to_string};
use super::natives_string::native_string_value_of;
use super::natives_string_ext::{
    native_string_code_point_at, native_string_concat, native_string_from_char_code,
    native_string_from_code_point, native_string_last_index_of, native_string_pad_end,
    native_string_pad_start, native_string_repeat, native_string_replace_all,
    native_string_trim_end, native_string_trim_start,
};
use super::shape::{self, PropertyAttrs};
use super::value::{JsValue, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue};
use super::{NativeFn, VmInner};

impl VmInner {
    pub(super) fn register_string_prototype(&mut self) {
        let proto_id = self.create_object_with_methods(&[
            ("charAt", native_string_char_at),
            ("charCodeAt", native_string_char_code_at),
            ("codePointAt", native_string_code_point_at),
            ("indexOf", native_string_index_of),
            ("lastIndexOf", native_string_last_index_of),
            ("includes", native_string_includes),
            ("slice", native_string_slice),
            ("substring", native_string_substring),
            ("toLowerCase", native_string_to_lower_case),
            ("toUpperCase", native_string_to_upper_case),
            ("trim", native_string_trim),
            ("trimStart", native_string_trim_start),
            ("trimEnd", native_string_trim_end),
            ("repeat", native_string_repeat),
            ("padStart", native_string_pad_start),
            ("padEnd", native_string_pad_end),
            ("concat", native_string_concat),
            ("replaceAll", native_string_replace_all),
            ("startsWith", native_string_starts_with),
            ("endsWith", native_string_ends_with),
            ("replace", native_string_replace),
            ("match", native_string_match),
            ("search", native_string_search),
            ("valueOf", native_string_value_of),
            // toString and valueOf both call ThisStringValue (§§22.1.3.29, 22.1.3.35).
            // Register each method with its own name and the shared Rust callback.
            ("toString", native_string_value_of),
        ]);
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        self.install_legacy_string_methods(proto_id);

        for (name, method, arity) in [
            (
                "matchAll",
                super::natives_regexp::protocol::native_string_match_all as NativeFn,
                1,
            ),
            ("split", native_string_split, 2),
        ] {
            let id = self.create_native_with_arity(name, method, arity);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                proto_id,
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }

        // String.prototype[Symbol.iterator] = native_string_iterator
        let iter_fn_id = self.create_native_function("[Symbol.iterator]", native_string_iterator);
        let sym_iter_key = PropertyKey::Symbol(self.well_known_symbols.iterator);
        self.define_shaped_property(
            proto_id,
            sym_iter_key,
            PropertyValue::Data(JsValue::Object(iter_fn_id)),
            PropertyAttrs::METHOD,
        );
        self.string_prototype = Some(proto_id);

        // String constructor — constructable NativeFunction so `new String()` works.
        let ctor_id = self.create_constructable_function(
            "String",
            super::natives_string::native_string_constructor,
        );
        self.wire_constructor_global("String", ctor_id, proto_id);
        for (target, name, func, arity) in [
            (
                proto_id,
                "at",
                super::natives_string::native_string_at as NativeFn,
                1,
            ),
            (
                proto_id,
                "isWellFormed",
                super::natives_string::native_string_is_well_formed,
                0,
            ),
            (
                proto_id,
                "toWellFormed",
                super::natives_string::native_string_to_well_formed,
                0,
            ),
            (ctor_id, "raw", super::natives_string::native_string_raw, 1),
        ] {
            let id = self.create_native_with_arity(name, func, arity);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                target,
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }

        // String.fromCharCode / String.fromCodePoint — static methods on constructor
        let from_char_code_fn =
            self.create_native_function("fromCharCode", native_string_from_char_code);
        let key = PropertyKey::String(self.strings.intern("fromCharCode"));
        self.define_shaped_property(
            ctor_id,
            key,
            PropertyValue::Data(JsValue::Object(from_char_code_fn)),
            PropertyAttrs::METHOD,
        );
        let from_code_point_fn =
            self.create_native_function("fromCodePoint", native_string_from_code_point);
        let key = PropertyKey::String(self.strings.intern("fromCodePoint"));
        self.define_shaped_property(
            ctor_id,
            key,
            PropertyValue::Data(JsValue::Object(from_code_point_fn)),
            PropertyAttrs::METHOD,
        );
    }

    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    fn install_legacy_string_methods(&mut self, proto_id: super::value::ObjectId) {
        use elidex_plugin::EsSpecLevel;
        if self
            .spec_level_policy
            .installs_es(EsSpecLevel::LegacySemantics)
        {
            let id = self.create_native_with_arity(
                "substr",
                super::natives_string_ext::native_string_substr,
                2,
            );
            let key = PropertyKey::String(self.strings.intern("substr"));
            self.define_shaped_property(
                proto_id,
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }
        if self.spec_level_policy.installs_es(EsSpecLevel::AnnexB) {
            // ECMA-262 B.2.2.14–15 require the original function objects.
            for (alias, name) in [("trimLeft", "trimStart"), ("trimRight", "trimEnd")] {
                let key = PropertyKey::String(self.strings.intern(name));
                let (value, attrs) = self
                    .get_object(proto_id)
                    .storage
                    .get(key, &self.shapes)
                    .expect("trim method installed above");
                let value = *value;
                let key = PropertyKey::String(self.strings.intern(alias));
                self.define_shaped_property(proto_id, key, value, attrs);
            }
        }
    }

    pub(super) fn register_number_prototype(&mut self) {
        let proto_id = self.create_object_with_methods(&[
            ("toString", native_number_to_string),
            ("valueOf", native_number_value_of),
            ("toFixed", native_number_to_fixed),
            ("toExponential", native_number_to_exponential),
            ("toPrecision", native_number_to_precision),
        ]);
        self.number_prototype = Some(proto_id);

        // Number constructor — a constructable NativeFunction so both `Number(x)`
        // (§21.1.1.1 call form) and `new Number(x)` (construct form) work.
        let ctor_id = self.create_constructable_function(
            "Number",
            super::natives_number::native_number_constructor,
        );
        self.wire_constructor_global("Number", ctor_id, proto_id);

        // ECMA-262 §21.1.2.12–13: copy the original functions before user code runs.
        for name in ["parseFloat", "parseInt"] {
            let key = self.strings.intern(name);
            let value = self
                .own_global_data(key)
                .expect("parser installed before Number");
            self.define_shaped_property(
                ctor_id,
                PropertyKey::String(key),
                PropertyValue::Data(value),
                PropertyAttrs::METHOD,
            );
        }

        // Static methods
        let statics: &[(&str, NativeFn)] = &[
            ("isFinite", native_number_is_finite),
            ("isInteger", native_number_is_integer),
            ("isNaN", native_number_is_nan),
            ("isSafeInteger", native_number_is_safe_integer),
        ];
        for &(name, func) in statics {
            let fn_id = self.create_native_function(name, func);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                ctor_id,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }

        // Constants
        let consts: &[(&str, f64)] = &[
            ("POSITIVE_INFINITY", f64::INFINITY),
            ("NEGATIVE_INFINITY", f64::NEG_INFINITY),
            ("MAX_SAFE_INTEGER", 9_007_199_254_740_991.0),
            ("MIN_SAFE_INTEGER", -9_007_199_254_740_991.0),
            ("MAX_VALUE", f64::MAX),
            ("MIN_VALUE", f64::MIN_POSITIVE),
            ("EPSILON", f64::EPSILON),
        ];
        for &(name, value) in consts {
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                ctor_id,
                key,
                PropertyValue::Data(JsValue::Number(value)),
                PropertyAttrs::BUILTIN,
            );
        }

        // Number.NaN
        let nan_key = PropertyKey::String(self.strings.intern("NaN"));
        self.define_shaped_property(
            ctor_id,
            nan_key,
            PropertyValue::Data(JsValue::Number(f64::NAN)),
            PropertyAttrs::BUILTIN,
        );
    }

    pub(super) fn register_boolean_prototype(&mut self) {
        let proto_id = self.create_object_with_methods(&[
            ("toString", native_boolean_to_string),
            ("valueOf", native_boolean_value_of),
        ]);
        self.boolean_prototype = Some(proto_id);

        // Boolean constructor — a constructable NativeFunction so both `Boolean(x)`
        // (§20.3.1.1 call form) and `new Boolean(x)` (construct form) work.
        let ctor_id = self.create_constructable_function(
            "Boolean",
            super::natives_boolean::native_boolean_constructor,
        );
        self.wire_constructor_global("Boolean", ctor_id, proto_id);
    }

    pub(super) fn register_regexp_prototype(&mut self) {
        let proto_id = self.create_object_with_methods(&[
            ("test", native_regexp_test),
            ("toString", native_regexp_to_string),
        ]);
        let exec = self.create_native_with_arity("exec", native_regexp_exec, 1);
        self.regexp_exec = Some(exec);
        self.define_shaped_property(
            proto_id,
            PropertyKey::String(self.well_known.exec),
            PropertyValue::Data(JsValue::Object(exec)),
            PropertyAttrs::METHOD,
        );
        let symbols = &self.well_known_symbols;
        let methods = [
            (
                symbols.r#match,
                "[Symbol.match]",
                super::natives_regexp::protocol::match_method as NativeFn,
                1,
            ),
            (
                symbols.search,
                "[Symbol.search]",
                super::natives_regexp::protocol::search_method,
                1,
            ),
            (
                symbols.replace,
                "[Symbol.replace]",
                super::string_replace::regexp::replace,
                2,
            ),
            (
                symbols.match_all,
                "[Symbol.matchAll]",
                super::natives_regexp::iteration::match_all,
                1,
            ),
            (
                symbols.split,
                "[Symbol.split]",
                super::natives_regexp::iteration::split,
                2,
            ),
        ];
        for (i, (symbol, name, function, arity)) in methods.into_iter().enumerate() {
            let id = self.create_native_with_arity(name, function, arity);
            self.regexp_protocols[i] = Some(id);
            self.define_shaped_property(
                proto_id,
                PropertyKey::Symbol(symbol),
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }
        self.install_regexp_constructor(proto_id);
        self.install_regexp_accessors(proto_id);
        self.regexp_prototype = Some(proto_id);
        self.regexp_initial_shape = self.get_object(proto_id).storage.shape_id();
    }

    pub(super) fn register_symbol_prototype(&mut self) {
        // §20.4.3.3 `toString` and §20.4.3.4 `valueOf` are ordinary string-keyed
        // methods; both unwrap `[[SymbolData]]`. `valueOf` in particular must
        // exist so a boxed Symbol coerces per spec (throw), not via
        // `Object.prototype.valueOf` (Codex R9).
        let proto_id = self.create_object_with_methods(&[
            ("toString", native_symbol_prototype_to_string),
            ("valueOf", native_symbol_prototype_value_of),
        ]);
        let getter =
            self.create_native_with_arity("get description", super::natives_symbol::description, 0);
        let key = PropertyKey::String(self.strings.intern("description"));
        self.define_shaped_property(
            proto_id,
            key,
            PropertyValue::Accessor {
                getter: Some(getter),
                setter: None,
            },
            PropertyAttrs::ES_BUILTIN_ACCESSOR,
        );
        // §20.4.3.5 `Symbol.prototype [ %Symbol.toPrimitive% ]` — `{ ¬W, ¬E, C }`,
        // a symbol-keyed property, so it is defined explicitly (as for Date).
        let to_prim_fn = self
            .create_native_function("[Symbol.toPrimitive]", native_symbol_prototype_to_primitive);
        let to_prim_key = PropertyKey::Symbol(self.well_known_symbols.to_primitive);
        self.define_shaped_property(
            proto_id,
            to_prim_key,
            PropertyValue::Data(JsValue::Object(to_prim_fn)),
            PropertyAttrs {
                writable: false,
                enumerable: false,
                configurable: true,
                is_accessor: false,
            },
        );
        self.install_builtin_tag(proto_id, "Symbol"); // ECMA-262 §20.4.3.6
        self.symbol_prototype = Some(proto_id);
    }

    pub(super) fn register_symbol_global(&mut self) {
        // The VM installs Symbol with CallShape::CallableOnly.
        // Register it as a native function, then attach static methods and
        // well-known symbol properties.
        let sym_fn_id = self.create_native_function("Symbol", native_symbol_constructor);
        let name_id = self.strings.intern("Symbol");
        self.define_global_property(
            name_id,
            PropertyValue::Data(JsValue::Object(sym_fn_id)),
            PropertyAttrs::METHOD,
        );

        // Symbol.for
        let for_fn = self.create_native_function("for", native_symbol_for);
        let for_key = PropertyKey::String(self.strings.intern("for"));
        self.define_shaped_property(
            sym_fn_id,
            for_key,
            PropertyValue::Data(JsValue::Object(for_fn)),
            PropertyAttrs::METHOD,
        );

        // Symbol.keyFor
        let key_for_fn = self.create_native_function("keyFor", native_symbol_key_for);
        let key_for_key = PropertyKey::String(self.strings.intern("keyFor"));
        self.define_shaped_property(
            sym_fn_id,
            key_for_key,
            PropertyValue::Data(JsValue::Object(key_for_fn)),
            PropertyAttrs::METHOD,
        );

        // Well-known symbols as properties
        let wk = &self.well_known_symbols;
        let well_known_props = [
            ("iterator", wk.iterator),
            ("asyncIterator", wk.async_iterator),
            ("hasInstance", wk.has_instance),
            ("toPrimitive", wk.to_primitive),
            ("toStringTag", wk.to_string_tag),
            ("species", wk.species),
            ("isConcatSpreadable", wk.is_concat_spreadable),
            ("replace", wk.replace),
            ("match", wk.r#match),
            ("search", wk.search),
            ("matchAll", wk.match_all),
            ("split", wk.split),
            ("unscopables", wk.unscopables), // ECMA-262 §20.4.2.18
        ];
        for (prop_name, sid) in well_known_props {
            let key = PropertyKey::String(self.strings.intern(prop_name));
            self.define_shaped_property(
                sym_fn_id,
                key,
                PropertyValue::Data(JsValue::Symbol(sid)),
                PropertyAttrs::BUILTIN,
            );
        }

        // Symbol.prototype (non-enumerable, non-configurable, non-writable per spec)
        if let Some(proto_id) = self.symbol_prototype {
            let proto_key = PropertyKey::String(self.well_known.prototype);
            self.define_shaped_property(
                sym_fn_id,
                proto_key,
                PropertyValue::Data(JsValue::Object(proto_id)),
                PropertyAttrs::BUILTIN,
            );

            // Symbol.prototype.constructor = Symbol
            let ctor_key = PropertyKey::String(self.well_known.constructor);
            self.define_shaped_property(
                proto_id,
                ctor_key,
                PropertyValue::Data(JsValue::Object(sym_fn_id)),
                PropertyAttrs::METHOD,
            );
        }
    }

    pub(super) fn register_bigint_global(&mut self) {
        use super::natives_bigint::{
            native_bigint_as_int_n, native_bigint_as_uint_n, native_bigint_constructor,
            native_bigint_to_string, native_bigint_value_of,
        };

        // The VM installs BigInt with CallShape::CallableOnly.
        let bigint_fn = self.create_native_function("BigInt", native_bigint_constructor);

        // Static methods: BigInt.asIntN, BigInt.asUintN
        for (name, func) in [
            ("asIntN", native_bigint_as_int_n as NativeFn),
            ("asUintN", native_bigint_as_uint_n as NativeFn),
        ] {
            let method_fn = self.create_native_function(name, func);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                bigint_fn,
                key,
                PropertyValue::Data(JsValue::Object(method_fn)),
                PropertyAttrs::METHOD,
            );
        }

        // BigInt.prototype
        let proto_id = self.create_object_with_methods(&[
            ("toString", native_bigint_to_string),
            ("valueOf", native_bigint_value_of),
            ("toLocaleString", native_bigint_to_string),
        ]);
        self.install_builtin_tag(proto_id, "BigInt"); // ECMA-262 §21.2.3.5
        self.bigint_prototype = Some(proto_id);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            bigint_fn,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );

        // BigInt.prototype.constructor = BigInt
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(bigint_fn)),
            PropertyAttrs::METHOD,
        );

        let bigint_name = self.strings.intern("BigInt");
        self.define_global_property(
            bigint_name,
            PropertyValue::Data(JsValue::Object(bigint_fn)),
            PropertyAttrs::METHOD,
        );
    }

    pub(super) fn register_console(&mut self) {
        use super::natives::{native_console_debug, native_console_info, native_console_trace};
        // Namespace object; omit Object.prototype so console behaves like a
        // direct-property host object with only its own methods, matching
        // most engines' layout more closely.
        let console_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: None,
            extensible: true,
        });
        // WHATWG Console §2.  Signature parity with `log` — variadic,
        // returns undefined.  Output routes through `eprintln!` for now;
        // the shell will swap in `host.session().log(level, ...)` later.
        let methods: &[(&str, NativeFn)] = &[
            ("log", native_console_log),
            ("error", native_console_error),
            ("warn", native_console_warn),
            ("info", native_console_info),
            ("debug", native_console_debug),
            ("trace", native_console_trace),
        ];
        for &(name, func) in methods {
            let fn_id = self.create_native_function(name, func);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                console_id,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }

        let console_name = self.strings.intern("console");
        self.define_global_property(
            console_name,
            PropertyValue::Data(JsValue::Object(console_id)),
            PropertyAttrs::METHOD,
        );
    }
}
