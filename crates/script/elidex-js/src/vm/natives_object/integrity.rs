//! Object integrity methods — freeze, seal, preventExtensions and the
//! corresponding query predicates (isFrozen, isSealed, isExtensible).

use super::super::object_kind::ElementIntegrity;
#[cfg(feature = "engine")]
use super::super::value::ObjectKind;
use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};

fn prevent_extensions(ctx: &mut NativeContext<'_>, id: ObjectId) -> Result<(), VmError> {
    // HTML §7.2.3.4. A WindowProxy refuses [[PreventExtensions]].
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(id).is_some() {
        return Err(VmError::type_error(
            "Cannot prevent extensions on WindowProxy",
        ));
    }
    let obj = ctx.get_object_mut(id);
    // Web IDL §3.9.5: a legacy platform object's `[[PreventExtensions]]`
    // must return false, including declarations with no supported indices.
    // Other indexed and named getters are tracked by
    // `#11-legacy-platform-object-extensibility`.
    #[cfg(feature = "engine")]
    if matches!(
        obj.kind,
        ObjectKind::CSSStyleDeclaration { .. } | ObjectKind::CSSRuleStyleDeclaration { .. }
    ) {
        return Err(VmError::type_error(
            "Cannot prevent extensions on this object",
        ));
    }
    obj.extensible = false;
    Ok(())
}

/// Collect keys and attributes after preventing extensions.
/// Shared by `freeze` and `seal`.
fn collect_keys(
    ctx: &mut NativeContext<'_>,
    obj_id: ObjectId,
    integrity: ElementIntegrity,
) -> Vec<(PropertyKey, super::super::shape::PropertyAttrs)> {
    ctx.get_object_mut(obj_id)
        .kind
        .restrict_array_elements(integrity);
    ctx.get_object(obj_id)
        .storage
        .iter_keys(&ctx.vm.shapes)
        .collect()
}

/// `Object.freeze(obj)` — ECMA-262 §20.1.2.6
pub(in super::super) fn native_object_freeze(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(obj_id) = obj_val else {
        return Ok(obj_val);
    };
    prevent_extensions(ctx, obj_id)?;
    if ctx.vm.array_length_descriptor(obj_id).is_some() {
        ctx.vm.array_set_length(
            obj_id,
            super::super::array_length::LengthWrite::Define {
                value: None,
                writable: Some(false),
                invalid_attrs: false,
            },
        )?;
    }
    for (key, attrs) in collect_keys(ctx, obj_id, ElementIntegrity::Frozen) {
        let new_attrs = super::super::shape::PropertyAttrs {
            writable: false,
            configurable: false,
            enumerable: attrs.enumerable,
            is_accessor: attrs.is_accessor,
        };
        if new_attrs != attrs {
            ctx.vm.reconfigure_property(obj_id, key, new_attrs, None);
        }
    }
    Ok(obj_val)
}

/// `Object.seal(obj)` — ECMA-262 §20.1.2.22
pub(in super::super) fn native_object_seal(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(obj_id) = obj_val else {
        return Ok(obj_val);
    };
    prevent_extensions(ctx, obj_id)?;
    for (key, attrs) in collect_keys(ctx, obj_id, ElementIntegrity::Sealed) {
        if attrs.configurable {
            let new_attrs = super::super::shape::PropertyAttrs {
                configurable: false,
                ..attrs
            };
            ctx.vm.reconfigure_property(obj_id, key, new_attrs, None);
        }
    }
    Ok(obj_val)
}

/// `Object.preventExtensions(obj)` — ECMA-262 §20.1.2.20
pub(in super::super) fn native_object_prevent_extensions(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    if let JsValue::Object(obj_id) = obj_val {
        prevent_extensions(ctx, obj_id)?;
    }
    Ok(obj_val)
}

/// `Object.isFrozen(obj)` — ECMA-262 §20.1.2.17
pub(in super::super) fn native_object_is_frozen(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(obj_id) = obj_val else {
        return Ok(JsValue::Boolean(true));
    };
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        return Ok(JsValue::Boolean(false));
    }
    let obj = ctx.get_object(obj_id);
    if obj.extensible
        || ctx
            .vm
            .array_length_descriptor(obj_id)
            .is_some_and(|(_, w)| w)
    {
        return Ok(JsValue::Boolean(false));
    }
    if !obj.kind.frozen_elements() && obj.kind.dense_indices().next().is_some() {
        return Ok(JsValue::Boolean(false));
    }
    // All named properties must be non-writable + non-configurable.
    // An empty non-extensible object is vacuously frozen per spec.
    let frozen = obj
        .storage
        .iter_keys(&ctx.vm.shapes)
        .all(|(_, attrs)| !attrs.configurable && (attrs.is_accessor || !attrs.writable));
    Ok(JsValue::Boolean(frozen))
}

/// `Object.isSealed(obj)` — ECMA-262 §20.1.2.18
pub(in super::super) fn native_object_is_sealed(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(obj_id) = obj_val else {
        return Ok(JsValue::Boolean(true));
    };
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        return Ok(JsValue::Boolean(false));
    }
    let obj = ctx.get_object(obj_id);
    if obj.extensible {
        return Ok(JsValue::Boolean(false));
    }
    if obj.kind.has_configurable_elements() {
        return Ok(JsValue::Boolean(false));
    }
    let sealed = obj
        .storage
        .iter_keys(&ctx.vm.shapes)
        .all(|(_, attrs)| !attrs.configurable);
    Ok(JsValue::Boolean(sealed))
}

/// `Object.isExtensible(obj)` — ECMA-262 §20.1.2.16
pub(in super::super) fn native_object_is_extensible(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(obj_id) = obj_val else {
        return Ok(JsValue::Boolean(false));
    };
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        return Ok(JsValue::Boolean(true));
    }
    Ok(JsValue::Boolean(ctx.get_object(obj_id).extensible))
}
