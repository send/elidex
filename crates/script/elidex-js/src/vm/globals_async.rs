//! Registration of coroutine-family globals (Promise, Generator).
//!
//! Each registers a prototype populated with native methods and (for
//! Promise) a constructable entry point.

use super::shape::PropertyAttrs;
use super::value::{JsValue, PropertyKey, PropertyValue};
use super::{NativeFn, VmInner};

impl VmInner {
    /// Promise constructor + prototype (ECMA-262 §27.5).
    ///
    /// Registers `Promise` as a constructable native function with static
    /// methods (`resolve`, `reject`, `all`, `allSettled`, `race`, `any`, `try`, `withResolvers`)
    /// and wires up `Promise.prototype.{then, catch, finally}`.  Promise
    /// instances are allocated with their prototype set by `do_new` via
    /// the `Promise.prototype` property lookup; the native constructor
    /// repurposes that pre-allocated Ordinary instance into
    /// `ObjectKind::Promise` in place.
    pub(super) fn register_promise_global(&mut self) {
        use super::natives_promise::{
            native_promise_constructor, native_promise_prototype_catch,
            native_promise_prototype_then,
        };
        use super::natives_promise_finally::native_promise_prototype_finally;
        // Promise.prototype with `.then` / `.catch` / `.finally`.
        let proto_id = self.create_object_with_methods(&[
            ("then", native_promise_prototype_then as NativeFn),
            ("catch", native_promise_prototype_catch),
        ]);
        let finally = self.create_native_with_arity("finally", native_promise_prototype_finally, 1);
        let finally_key = PropertyKey::String(self.strings.intern("finally"));
        self.define_shaped_property(
            proto_id,
            finally_key,
            PropertyValue::Data(JsValue::Object(finally)),
            PropertyAttrs::METHOD,
        );
        self.install_builtin_tag(proto_id, "Promise"); // ECMA-262 §27.5.5.5
        self.promise_prototype = Some(proto_id);

        // Promise constructor (`new`-only per ECMA-262 §27.5.3.1 step 1
        // — NewTarget undefined throws TypeError, enforced at dispatch
        // via `CallShape::ConstructorOnly`).
        let ctor_id = self.create_constructor_only_function("Promise", native_promise_constructor);
        self.promise_constructor = Some(ctor_id);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor_id,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );
        // Promise.prototype.constructor = Promise
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor_id)),
            PropertyAttrs::METHOD,
        );

        self.promise_constructor_slot =
            self.get_object(proto_id)
                .storage
                .shape_id()
                .and_then(|shape| {
                    self.shapes[shape as usize]
                        .lookup(ctor_key)
                        .map(|(slot, _)| (shape, slot))
                });

        let then_key = PropertyKey::String(self.well_known.window_then);
        let storage = &self.get_object(proto_id).storage;
        if let Some((PropertyValue::Data(JsValue::Object(id)), _)) =
            storage.get(then_key, &self.shapes)
        {
            self.promise_then = Some(*id);
        }
        self.promise_then_slot = self.promise_constructor_slot.and_then(|(shape, _)| {
            self.shapes[shape as usize]
                .lookup(then_key)
                .map(|(slot, _)| slot)
        });

        // ECMA-262 §27.5.4.10. The inherited getter returns its receiver.
        let getter = self.create_native_with_arity(
            "get [Symbol.species]",
            super::natives_collections::species,
            0,
        );
        self.promise_species = Some(getter);
        self.define_shaped_property(
            ctor_id,
            PropertyKey::Symbol(self.well_known_symbols.species),
            PropertyValue::Accessor {
                getter: Some(getter),
                setter: None,
            },
            PropertyAttrs::ES_BUILTIN_ACCESSOR,
        );

        self.install_promise_statics(ctor_id);

        let species_key = PropertyKey::Symbol(self.well_known_symbols.species);
        self.promise_species_slot = self
            .get_object(ctor_id)
            .storage
            .shape_id()
            .and_then(|shape| {
                self.shapes[shape as usize]
                    .lookup(species_key)
                    .map(|(slot, _)| (shape, slot))
            });
        let name = self.strings.intern("Promise");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(ctor_id)),
            PropertyAttrs::METHOD,
        );
    }

    /// ECMA-262 §27.5.4. Install before recording the final species slot.
    fn install_promise_statics(&mut self, ctor_id: super::value::ObjectId) {
        use super::natives_promise::native_promise_reject;
        use super::natives_promise_combinator::{
            native_promise_all, native_promise_all_settled, native_promise_any, native_promise_race,
        };
        use super::natives_promise_resolve::native_promise_resolve;

        use super::natives_promise_capability::{
            native_promise_try, native_promise_with_resolvers,
        };
        for (name, func) in [
            ("resolve", native_promise_resolve as NativeFn),
            ("reject", native_promise_reject as NativeFn),
            ("all", native_promise_all),
            ("allSettled", native_promise_all_settled),
            ("race", native_promise_race),
            ("any", native_promise_any),
            ("try", native_promise_try),
            ("withResolvers", native_promise_with_resolvers),
        ] {
            let fn_id = match name {
                "try" => self.create_native_with_arity(name, func, 1),
                "withResolvers" => self.create_native_with_arity(name, func, 0),
                _ => self.create_native_function(name, func),
            };
            if name == "resolve" {
                self.promise_resolve = Some(fn_id);
            }
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                ctor_id,
                key,
                PropertyValue::Data(JsValue::Object(fn_id)),
                PropertyAttrs::METHOD,
            );
        }
    }

    /// ECMA-262 §27.1.4 and §27.1.5.2. Both prototypes are realm intrinsics.
    pub(super) fn register_async_iterators(&mut self) {
        use super::async_iter::{adapter_next, adapter_return, adapter_throw};
        let parent = self.create_object_with_methods(&[]);
        self.async_iterator_prototype = Some(parent);
        let identity = self.create_native_with_arity(
            "[Symbol.asyncIterator]",
            super::natives_symbol::native_iterator_self,
            0,
        );
        self.define_shaped_property(
            parent,
            PropertyKey::Symbol(self.well_known_symbols.async_iterator),
            PropertyValue::Data(JsValue::Object(identity)),
            PropertyAttrs::METHOD,
        );
        let adapter = self.create_object_with_methods(&[]);
        self.async_from_sync_prototype = Some(adapter);
        self.get_object_mut(adapter).prototype = Some(parent);
        for (name, func) in [
            ("next", adapter_next as NativeFn),
            ("return", adapter_return),
            ("throw", adapter_throw),
        ] {
            let id = self.create_native_with_arity(name, func, 1);
            let key = PropertyKey::String(self.strings.intern(name));
            self.define_shaped_property(
                adapter,
                key,
                PropertyValue::Data(JsValue::Object(id)),
                PropertyAttrs::METHOD,
            );
        }
    }

    /// ECMA-262 §27.8.1. %GeneratorPrototype% inherits @@iterator.
    pub(super) fn register_generator_prototype(&mut self) {
        use super::natives_generator::{
            native_generator_next, native_generator_return, native_generator_throw,
        };

        let proto_id = self.create_object_with_methods(&[
            ("next", native_generator_next as NativeFn),
            ("return", native_generator_return),
            ("throw", native_generator_throw),
        ]);
        self.get_object_mut(proto_id).prototype = self.iterator_prototype;
        self.install_builtin_tag(proto_id, "Generator"); // ECMA-262 §27.8.1.5
        self.generator_prototype = Some(proto_id);
    }
}
