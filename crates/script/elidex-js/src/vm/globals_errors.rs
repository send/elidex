//! The error classes: one prototype and one constructor each (ECMA-262 §20.5;
//! WebAssembly JavaScript Interface §5.10).

use super::natives::{
    native_aggregate_error_constructor, native_error_constructor, native_error_is_error,
};
use super::property_lookup::data_without_getters_or_host;
use super::shape::{self, PropertyAttrs};
use super::value::{
    ErrorClass, JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
};
use super::{NativeFn, VmInner};

impl VmInner {
    /// `Error.isError` (ECMA-262 §20.5.2.1), on the Error constructor alone.
    fn install_error_is_error(&mut self, error_ctor: ObjectId) {
        let is_error = self.create_native_with_arity("isError", native_error_is_error, 1);
        let key = PropertyKey::String(self.strings.intern("isError"));
        self.define_shaped_property(
            error_ctor,
            key,
            PropertyValue::Data(JsValue::Object(is_error)),
            PropertyAttrs::METHOD,
        );
    }

    /// Make the prototype and the constructor of `class`, store the prototype,
    /// and give the constructor, which the caller publishes.
    ///
    /// `Error` comes first: the other prototypes inherit from %Error.prototype%
    /// (§20.5.6.3) and their constructors from %Error% (§20.5.6.2).
    ///
    /// # Panics
    ///
    /// Panics if `class` is not `Error` and `Error` is not installed.
    pub(super) fn install_error_class(
        &mut self,
        class: ErrorClass,
        steps: NativeFn,
        constructor_attrs: PropertyAttrs,
    ) -> ObjectId {
        let parent = match class {
            ErrorClass::Error => self.object_prototype,
            _ => self.error_prototype_of(ErrorClass::Error),
        };
        let prototype = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: parent,
            extensible: true,
        });
        self.error_prototypes[class as usize] = Some(prototype);

        let name = JsValue::String(self.strings.intern(class.name()));
        let message = JsValue::String(self.well_known.empty);
        for (key, value) in [
            (self.well_known.name, name),
            (self.well_known.message, message),
        ] {
            self.define_shaped_property(
                prototype,
                PropertyKey::String(key),
                PropertyValue::Data(value),
                PropertyAttrs::METHOD,
            );
        }

        let constructor = self.create_constructable_function(class.name(), steps);
        if class != ErrorClass::Error {
            // %Error% is the `constructor` of %Error.prototype%. Reading it
            // there is sound only because no script has run.
            let key = PropertyKey::String(self.well_known.constructor);
            let error = parent.and_then(|p| data_without_getters_or_host(self, p, key));
            let Some(JsValue::Object(error)) = error else {
                unreachable!("Error is the first class installed");
            };
            self.get_object_mut(constructor).prototype = Some(error);
        }
        self.define_shaped_property(
            constructor,
            PropertyKey::String(self.well_known.prototype),
            PropertyValue::Data(JsValue::Object(prototype)),
            PropertyAttrs::BUILTIN,
        );
        self.define_shaped_property(
            prototype,
            PropertyKey::String(self.well_known.constructor),
            PropertyValue::Data(JsValue::Object(constructor)),
            constructor_attrs,
        );
        constructor
    }

    /// Install the classes of ECMA-262 on the global object.
    pub(super) fn register_error_constructors(&mut self) {
        let classes: [(ErrorClass, NativeFn); 8] = [
            (
                ErrorClass::Error,
                native_error_constructor::<{ ErrorClass::Error as usize }>,
            ),
            (
                ErrorClass::EvalError,
                native_error_constructor::<{ ErrorClass::EvalError as usize }>,
            ),
            (
                ErrorClass::RangeError,
                native_error_constructor::<{ ErrorClass::RangeError as usize }>,
            ),
            (
                ErrorClass::ReferenceError,
                native_error_constructor::<{ ErrorClass::ReferenceError as usize }>,
            ),
            (
                ErrorClass::SyntaxError,
                native_error_constructor::<{ ErrorClass::SyntaxError as usize }>,
            ),
            (
                ErrorClass::TypeError,
                native_error_constructor::<{ ErrorClass::TypeError as usize }>,
            ),
            (
                ErrorClass::UriError,
                native_error_constructor::<{ ErrorClass::UriError as usize }>,
            ),
            (
                ErrorClass::AggregateError,
                native_aggregate_error_constructor,
            ),
        ];
        for (class, steps) in classes {
            let constructor = self.install_error_class(class, steps, PropertyAttrs::METHOD);
            if class == ErrorClass::Error {
                self.install_error_to_string();
                self.install_error_is_error(constructor);
            }
            let name = self.strings.intern(class.name());
            self.define_global_property(
                name,
                PropertyValue::Data(JsValue::Object(constructor)),
                PropertyAttrs::METHOD,
            );
        }
    }

    /// `Error.prototype.toString` (§20.5.3.4).
    fn install_error_to_string(&mut self) {
        let Some(prototype) = self.error_prototype_of(ErrorClass::Error) else {
            unreachable!("Error is installed");
        };
        let to_string =
            self.create_native_function("toString", super::natives::native_error_to_string);
        let key = PropertyKey::String(self.strings.intern("toString"));
        self.define_shaped_property(
            prototype,
            key,
            PropertyValue::Data(JsValue::Object(to_string)),
            PropertyAttrs::METHOD,
        );
    }
}

#[cfg(feature = "engine")]
pub(super) use elidex_serialized_value::ErrorName;

/// HTML §2.7.4 StructuredSerializeInternal step 18.2: a value that is not one of
/// the seven names, a value that is not a String included, gives "Error". The
/// value is compared, never converted.
#[cfg(feature = "engine")]
pub(super) fn serialized_error_name(vm: &VmInner, name: JsValue) -> ErrorName {
    let JsValue::String(sid) = name else {
        return ErrorName::Error;
    };
    match vm.strings.get_utf8(sid).as_str() {
        "EvalError" => ErrorName::EvalError,
        "RangeError" => ErrorName::RangeError,
        "ReferenceError" => ErrorName::ReferenceError,
        "SyntaxError" => ErrorName::SyntaxError,
        "TypeError" => ErrorName::TypeError,
        "URIError" => ErrorName::UriError,
        _ => ErrorName::Error,
    }
}

#[cfg(feature = "engine")]
impl VmInner {
    /// HTML §2.7.7 StructuredDeserialize steps 22.1-22.7: the prototype of the
    /// error deserialized under `name`.
    pub(super) fn error_intrinsic_prototype(&self, name: ErrorName) -> Option<ObjectId> {
        self.error_prototype_of(match name {
            ErrorName::Error => ErrorClass::Error,
            ErrorName::EvalError => ErrorClass::EvalError,
            ErrorName::RangeError => ErrorClass::RangeError,
            ErrorName::ReferenceError => ErrorClass::ReferenceError,
            ErrorName::SyntaxError => ErrorClass::SyntaxError,
            ErrorName::TypeError => ErrorClass::TypeError,
            ErrorName::UriError => ErrorClass::UriError,
        })
    }
}
