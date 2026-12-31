//! Object integrity methods — freeze, seal, preventExtensions and the
//! corresponding query predicates (isFrozen, isSealed, isExtensible).

use super::super::array_index::OwnSnapshot;
use super::super::exotic_define::Descriptor;
use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
use super::super::value::{ObjectKind, Property, PropertyDictionary, PropertyStorage};
use super::descriptor::{define_property_or_throw, own_property};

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
    // A host kind is extensible always; a module namespace never is, and its
    // [[PreventExtensions]] returns true (ECMA-262 §10.4.6.4).
    if obj.extensible && obj.kind.has_virtual_names() {
        return Err(VmError::type_error(
            "Cannot prevent extensions on this object",
        ));
    }
    obj.extensible = false;
    Ok(())
}

/// ECMA-262 §7.3.15 SetIntegrityLevel for an object with virtual names, by
/// its own internal methods.
fn set_integrity_level(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    frozen: bool,
) -> Result<(), VmError> {
    prevent_extensions(ctx, id)?;
    for key in OwnSnapshot::capture(ctx.vm, id)?.into_keys() {
        let key = key.materialize(ctx.vm);
        let mut desc = Descriptor {
            enumerable: None,
            configurable: Some(false),
            value: None,
            writable: None,
            get: None,
            set: None,
        };
        // Step 5.b.ii.
        if frozen {
            let Some(current) = own_property(ctx.vm, id, key)? else {
                continue;
            };
            if !current.attrs().is_accessor {
                desc.writable = Some(false);
            }
        }
        define_property_or_throw(ctx, id, key, &desc)?;
    }
    Ok(())
}

/// ECMA-262 §7.3.16 TestIntegrityLevel for an object with virtual names.
fn test_integrity_level(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    frozen: bool,
) -> Result<bool, VmError> {
    if ctx.get_object(id).extensible {
        return Ok(false);
    }
    for key in OwnSnapshot::capture(ctx.vm, id)?.into_keys() {
        let key = key.materialize(ctx.vm);
        let Some(current) = own_property(ctx.vm, id, key)? else {
            continue;
        };
        if current.configurable || (frozen && !current.attrs().is_accessor && current.writable) {
            return Ok(false);
        }
    }
    Ok(true)
}

// ECMA-262 §7.3.15. Stage the named descriptors before the last
// fallible reservation. No script runs during the subsequent commit.
fn collect_keys(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    frozen: bool,
) -> Result<Vec<(PropertyKey, super::super::shape::PropertyAttrs)>, VmError> {
    if !matches!(ctx.get_object(id).kind, ObjectKind::Array { .. }) {
        prevent_extensions(ctx, id)?;
        return Ok(ctx
            .get_object(id)
            .storage
            .iter_keys(&ctx.vm.shapes)
            .collect());
    }
    let vm = &mut *ctx.vm;
    let obj = vm.objects[id.0 as usize].as_mut().unwrap();
    let count = obj.storage.iter_keys(&vm.shapes).count();
    let staged = if count == 0 {
        None
    } else {
        let mut dict = PropertyDictionary::reserved(count)?;
        for (key, slot, mut attrs) in obj.storage.iter_properties(&vm.shapes) {
            attrs.configurable = false;
            if frozen && !attrs.is_accessor {
                attrs.writable = false;
            }
            dict.insert(key, Property::from_attrs(*slot, attrs));
        }
        Some(dict)
    };
    let ObjectKind::Array { store } = &mut obj.kind else {
        unreachable!()
    };
    store.restrict(frozen, &mut vm.gc_bytes_since_last)?;
    if let Some(dict) = staged {
        obj.storage = PropertyStorage::Dictionary(dict);
    }
    obj.extensible = false;
    Ok(Vec::new())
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
    if ctx.get_object(obj_id).kind.has_virtual_names() {
        set_integrity_level(ctx, obj_id, true)?;
        return Ok(obj_val);
    }
    for (key, attrs) in collect_keys(ctx, obj_id, true)? {
        let new_attrs = super::super::shape::PropertyAttrs {
            writable: false,
            configurable: false,
            enumerable: attrs.enumerable,
            is_accessor: attrs.is_accessor,
        };
        if new_attrs != attrs {
            ctx.vm.reconfigure_property(obj_id, key, new_attrs, None)?;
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
    if ctx.get_object(obj_id).kind.has_virtual_names() {
        set_integrity_level(ctx, obj_id, false)?;
        return Ok(obj_val);
    }
    for (key, attrs) in collect_keys(ctx, obj_id, false)? {
        if attrs.configurable {
            let new_attrs = super::super::shape::PropertyAttrs {
                configurable: false,
                ..attrs
            };
            ctx.vm.reconfigure_property(obj_id, key, new_attrs, None)?;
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
    if ctx.get_object(obj_id).kind.has_virtual_names() {
        return Ok(JsValue::Boolean(test_integrity_level(ctx, obj_id, true)?));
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
    if obj.kind.unrestricted_indices(true) {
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
    if ctx.get_object(obj_id).kind.has_virtual_names() {
        return Ok(JsValue::Boolean(test_integrity_level(ctx, obj_id, false)?));
    }
    let obj = ctx.get_object(obj_id);
    if obj.extensible {
        return Ok(JsValue::Boolean(false));
    }
    if obj.kind.unrestricted_indices(false) {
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
