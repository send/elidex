//! `DOMStringList` interface (HTML §2.6.5).
//!
//! The associated list never changes, so the object holds it
//! ([`ObjectKind::DOMStringList`]). Indexed properties are in `legacy_own`.

#![cfg(feature = "engine")]

use super::super::coerce::{f64_to_uint32, to_number, to_string};
use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    native_illegal_constructor_unreachable, CallShape, JsValue, NativeContext, Object, ObjectId,
    ObjectKind, PropertyStorage, StringId, VmError,
};
use super::super::{NativeFn, VmInner};
use super::events::install_ctor;

impl VmInner {
    /// A new `DOMStringList` whose associated list is `strings`.
    pub(super) fn create_dom_string_list(&mut self, strings: Box<[StringId]>) -> ObjectId {
        self.alloc_object(Object {
            kind: ObjectKind::DOMStringList(strings),
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.dom_string_list_prototype,
            extensible: true,
        })
    }

    /// Install `DOMStringList` and its prototype, which chains to `Object.prototype`.
    pub(in crate::vm) fn register_dom_string_list_global(&mut self) {
        let proto = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: self.object_prototype,
            extensible: true,
        });
        self.dom_string_list_prototype = Some(proto);
        self.install_accessor_pair(
            proto,
            self.well_known.length,
            native_length as NativeFn,
            None,
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );
        for (name, method) in [
            (self.well_known.item, native_item as NativeFn),
            (self.well_known.contains, native_contains),
        ] {
            self.install_native_method(proto, name, method, PropertyAttrs::METHOD);
        }
        self.install_indexed_list_iterator(proto);
        install_ctor(
            self,
            proto,
            "DOMStringList",
            native_illegal_constructor_unreachable,
            self.well_known.dom_string_list_global,
            CallShape::IllegalConstructor,
        );
    }
}

/// The associated list of `this`.
fn strings_of<'a>(
    ctx: &'a NativeContext<'_>,
    this: JsValue,
    member: &str,
) -> Result<&'a [StringId], VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::DOMStringList(strings) = &ctx.vm.get_object(id).kind {
            return Ok(strings);
        }
    }
    Err(VmError::type_error(format!(
        "DOMStringList.prototype.{member} called on non-DOMStringList"
    )))
}

/// The one argument of `method`, which Web IDL requires.
fn required(args: &[JsValue], method: &str) -> Result<JsValue, VmError> {
    args.first().copied().ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on 'DOMStringList': 1 argument required, but only 0 present."
        ))
    })
}

fn native_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    #[allow(clippy::cast_precision_loss)]
    let length = strings_of(ctx, this, "length")?.len() as f64;
    Ok(JsValue::Number(length))
}

fn native_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    strings_of(ctx, this, "item")?;
    let index = f64_to_uint32(to_number(ctx.vm, required(args, "item")?)?);
    let string = strings_of(ctx, this, "item")?.get(index as usize);
    Ok(string.map_or(JsValue::Null, |&string| JsValue::String(string)))
}

fn native_contains(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    strings_of(ctx, this, "contains")?;
    let string = to_string(ctx.vm, required(args, "contains")?)?;
    let found = strings_of(ctx, this, "contains")?.contains(&string);
    Ok(JsValue::Boolean(found))
}
