//! `DOMStringList` interface (HTML §2.6.5).
//!
//! The associated list never changes, so the object holds it
//! ([`ObjectKind::DOMStringList`]). Indexed properties are in `legacy_own`.

#![cfg(feature = "engine")]

use super::super::coerce::{to_string, to_uint32};
use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    native_illegal_constructor_unreachable, CallShape, JsValue, NativeContext, Object, ObjectId,
    ObjectKind, PropertyStorage, StringId, VmError,
};
use super::super::{NativeFn, VmInner};
use super::events::install_ctor;
use super::idl_coerce::require_arg;
use super::legacy_own::list_item;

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

/// The object `this` and its associated list.
fn strings_of<'a>(
    ctx: &'a NativeContext<'_>,
    this: JsValue,
    member: &str,
) -> Result<(ObjectId, &'a [StringId]), VmError> {
    if let JsValue::Object(id) = this {
        if let ObjectKind::DOMStringList(strings) = &ctx.vm.get_object(id).kind {
            return Ok((id, strings));
        }
    }
    Err(VmError::type_error(format!(
        "DOMStringList.prototype.{member} called on non-DOMStringList"
    )))
}

fn native_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    #[allow(clippy::cast_precision_loss)]
    let length = strings_of(ctx, this, "length")?.1.len() as f64;
    Ok(JsValue::Number(length))
}

fn native_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (id, _) = strings_of(ctx, this, "item")?;
    let index = require_arg(args, 0, "DOMStringList", "item", 1)?;
    let index = to_uint32(ctx.vm, index)?;
    Ok(list_item(ctx.vm, id, index).unwrap_or(JsValue::Null))
}

fn native_contains(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    strings_of(ctx, this, "contains")?;
    let string = to_string(
        ctx.vm,
        require_arg(args, 0, "DOMStringList", "contains", 1)?,
    )?;
    let found = strings_of(ctx, this, "contains")?.1.contains(&string);
    Ok(JsValue::Boolean(found))
}
