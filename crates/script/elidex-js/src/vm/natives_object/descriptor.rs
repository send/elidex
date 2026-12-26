//! Object descriptor methods — defineProperty, defineProperties, getOwnPropertyDescriptor,
//! getOwnPropertyNames, getOwnPropertySymbols.

use super::super::array_index::{OwnKey, OwnSnapshot};
use super::super::exotic_define::Descriptor;
use super::super::natives_array::create_array;
use super::super::shape::PropertyAttrs;
use super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, Property, PropertyKey, PropertyValue, VmError,
};
use super::super::VmInner;
use super::to_object_arg;

/// ECMA-262 §6.2.6.5 steps 12.b and 14.b. Validate each accessor
/// immediately, before reading another potentially observable field.
fn validate_accessor(
    ctx: &NativeContext<'_>,
    value: JsValue,
    role: &str,
) -> Result<Option<super::super::value::ObjectId>, VmError> {
    match value {
        JsValue::Undefined => Ok(None),
        JsValue::Object(id) if ctx.get_object(id).kind.is_callable() => Ok(Some(id)),
        _ => Err(VmError::type_error(format!(
            "Property descriptor {role} must be a function or undefined"
        ))),
    }
}

pub(in super::super) fn native_object_define_property(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_val = args.first().copied().unwrap_or(JsValue::Undefined);
    let prop_val = args.get(1).copied().unwrap_or(JsValue::Undefined);
    let desc_val = args.get(2).copied().unwrap_or(JsValue::Undefined);

    let JsValue::Object(obj_id) = obj_val else {
        return Err(VmError::type_error(
            "Object.defineProperty called on non-object",
        ));
    };
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend([obj_val, prop_val, desc_val]);
    let ctx = &mut NativeContext::new_call(&mut roots);
    let key = ctx.vm.to_property_key(prop_val)?;
    let desc = to_property_descriptor(ctx, desc_val)?;
    define_property_or_throw(ctx, obj_id, key, &desc)
}

/// ECMA-262 §20.1.2.3 Object.defineProperties.
pub(in super::super) fn native_object_define_properties(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(&JsValue::Object(target)) = args.first() else {
        return Err(VmError::type_error(
            "Object.defineProperties called on non-object",
        ));
    };
    object_define_properties(
        ctx,
        target,
        args.get(1).copied().unwrap_or(JsValue::Undefined),
    )
}

/// §20.1.2.3.1 ObjectDefineProperties. Snapshot only the keys. Each
/// getter can delete a later key or change its enumerability.
pub(super) fn object_define_properties(
    ctx: &mut NativeContext<'_>,
    target: ObjectId,
    properties: JsValue,
) -> Result<JsValue, VmError> {
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend([JsValue::Object(target), properties]);
    let source = super::super::coerce::to_object(&mut roots, properties)?;
    roots.stack.push(JsValue::Object(source));
    let mut keys = OwnSnapshot::capture(&mut roots, source)?;
    let ctx = &mut NativeContext::new_call(&mut roots);
    let mut pending = Vec::new();
    while let Some((key, value)) = keys.next_value(ctx.vm, false)? {
        let key = key.materialize(ctx.vm);
        pending.push((key, to_property_descriptor(ctx, value)?));
    }
    // Only conversion is atomic. Earlier writes survive a failed definition.
    for (key, desc) in pending {
        define_property_or_throw(ctx, target, key, &desc)?;
    }
    Ok(JsValue::Object(target))
}

/// §6.2.6.5 ToPropertyDescriptor. The caller's stack scope keeps each
/// result alive through later getters and both passes of ObjectDefineProperties.
fn to_property_descriptor(
    ctx: &mut NativeContext<'_>,
    desc: JsValue,
) -> Result<Descriptor, VmError> {
    let JsValue::Object(id) = desc else {
        return Err(VmError::type_error(
            "Property description must be an object",
        ));
    };
    ctx.vm.stack.push(desc);
    let names = &ctx.vm.well_known;
    let [enumerable, configurable, value, writable, get, set] = [
        names.enumerable,
        names.configurable,
        names.value,
        names.writable,
        names.get,
        names.set,
    ]
    .map(PropertyKey::String);
    let enumerable = ctx
        .try_get_property_value(id, enumerable)?
        .map(|v| super::super::coerce::to_boolean(ctx.vm, v));
    let configurable = ctx
        .try_get_property_value(id, configurable)?
        .map(|v| super::super::coerce::to_boolean(ctx.vm, v));
    let value = ctx.try_get_property_value(id, value)?;
    ctx.vm.stack.extend(value);
    let writable = ctx
        .try_get_property_value(id, writable)?
        .map(|v| super::super::coerce::to_boolean(ctx.vm, v));
    let mut accessor = |key, role| {
        let field = ctx.try_get_property_value(id, key)?;
        ctx.vm.stack.extend(field);
        field.map(|v| validate_accessor(ctx, v, role)).transpose()
    };
    let get = accessor(get, "get")?;
    let set = accessor(set, "set")?;
    if (get.is_some() || set.is_some()) && (value.is_some() || writable.is_some()) {
        return Err(VmError::type_error(
            "Invalid property descriptor. Cannot both specify accessors and a value or writable attribute",
        ));
    }
    Ok(Descriptor {
        enumerable,
        configurable,
        value,
        writable,
        get,
        set,
    })
}

/// DefinePropertyOrThrow merges absent fields against the target at write time.
fn define_property_or_throw(
    ctx: &mut NativeContext<'_>,
    obj_id: ObjectId,
    key: PropertyKey,
    desc: &Descriptor,
) -> Result<JsValue, VmError> {
    let Descriptor {
        enumerable,
        configurable,
        value: has_value,
        writable,
        get: has_get,
        set: has_set,
    } = *desc;
    let obj_val = JsValue::Object(obj_id);
    let has_data = has_value.is_some() || writable.is_some();
    let has_accessor = has_get.is_some() || has_set.is_some();
    let new_prop = {
        if ctx.vm.define_exotic(obj_id, key, desc)?.or_throw()? {
            return Ok(obj_val);
        }
        if ctx.vm.is_array_length(obj_id, key) {
            ctx.vm.array_set_length(
                obj_id,
                super::super::array_length::LengthWrite::Define {
                    value: has_value,
                    writable,
                    invalid_attrs: has_accessor
                        || enumerable == Some(true)
                        || configurable == Some(true),
                },
            )?;
            return Ok(obj_val);
        }
        // Look up the existing property to merge partial descriptors.
        let existing = if matches!(
            ctx.get_object(obj_id).kind,
            ObjectKind::Arguments { .. } | ObjectKind::Array { .. }
        ) {
            super::super::array_index::own_property(ctx.vm, obj_id, key)
        } else {
            ctx.get_object(obj_id)
                .storage
                .get(key, &ctx.vm.shapes)
                .map(|(pv, attrs)| Property::from_attrs(*pv, attrs))
        };

        // A generic descriptor preserves the current kind (§10.1.6.3).
        if has_accessor || (!has_data && existing.is_some_and(|p| p.attrs().is_accessor)) {
            let getter = match has_get {
                Some(getter) => getter,
                None => existing.and_then(|p| match p.slot {
                    PropertyValue::Accessor { getter, .. } => getter,
                    PropertyValue::Data(_) => None,
                }),
            };
            let setter = match has_set {
                Some(setter) => setter,
                None => existing.and_then(|p| match p.slot {
                    PropertyValue::Accessor { setter, .. } => setter,
                    PropertyValue::Data(_) => None,
                }),
            };
            Property {
                slot: PropertyValue::Accessor { getter, setter },
                writable: false,
                enumerable: enumerable.unwrap_or_else(|| existing.is_some_and(|p| p.enumerable)),
                configurable: configurable
                    .unwrap_or_else(|| existing.is_some_and(|p| p.configurable)),
            }
        } else {
            let value = has_value
                .unwrap_or_else(|| existing.map_or(JsValue::Undefined, |p| p.data_value()));
            let writable = writable.unwrap_or_else(|| existing.is_some_and(|p| p.writable));
            Property {
                slot: PropertyValue::Data(value),
                writable,
                enumerable: enumerable.unwrap_or_else(|| existing.is_some_and(|p| p.enumerable)),
                configurable: configurable
                    .unwrap_or_else(|| existing.is_some_and(|p| p.configurable)),
            }
        }
    };
    ctx.vm.define_regular_or_throw(obj_id, key, new_prop)?;
    Ok(obj_val)
}

pub(in super::super) fn native_object_get_own_property_symbols(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        let keys = ctx
            .vm
            .window_keys()
            .into_iter()
            .filter_map(|k| match k {
                PropertyKey::Symbol(id) => Some(JsValue::Symbol(id)),
                PropertyKey::String(_) => None,
            })
            .collect();
        return Ok(create_array(ctx, keys));
    }
    let syms: Vec<JsValue> = ctx
        .get_object(obj_id)
        .storage
        .iter_keys(&ctx.vm.shapes)
        .filter_map(|(k, _)| {
            if let PropertyKey::Symbol(sid) = k {
                Some(JsValue::Symbol(sid))
            } else {
                None
            }
        })
        .collect();
    Ok(create_array(ctx, syms))
}

/// Restricted Window queries can throw even when a key is absent.
pub(super) fn own_property(
    vm: &mut VmInner,
    id: ObjectId,
    key: PropertyKey,
) -> Result<Option<Property>, VmError> {
    #[cfg(feature = "engine")]
    if let Some(value) = vm.window_property(id, key)? {
        return Ok(Some(Property {
            configurable: true,
            ..Property::builtin(value)
        }));
    }
    OwnKey::Named(key).current(vm, id)
}

/// ECMA-262 §§20.1.2.8, 20.1.2.14. ToObject precedes ToPropertyKey.
/// A primitive's wrapper must survive script run by the key conversion.
fn own_from_args(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<Option<Property>, VmError> {
    let id = to_object_arg(ctx, args)?;
    let mut vm = ctx.vm.push_stack_scope();
    vm.stack.push(JsValue::Object(id));
    let key = vm.to_property_key(args.get(1).copied().unwrap_or(JsValue::Undefined))?;
    own_property(&mut vm, id, key)
}

pub(in super::super) fn native_object_has_own(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(own_from_args(ctx, args)?.is_some()))
}

pub(in super::super) fn native_object_get_own_property_descriptor(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(
        own_from_args(ctx, args)?.map_or(JsValue::Undefined, |prop| {
            from_property_descriptor(ctx.vm, prop)
        }),
    )
}

/// ECMA-262 §20.1.2.9. Snapshot all keys, including symbols and
/// non-enumerable names, and read descriptors without invoking getters.
pub(in super::super) fn native_object_get_own_property_descriptors(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let source = to_object_arg(ctx, args)?;
    let mut vm = ctx.vm.push_stack_scope();
    vm.stack.push(JsValue::Object(source));
    let keys = OwnSnapshot::capture(&mut vm, source)?;
    let result = vm.create_object_with_methods(&[]);
    vm.stack.push(JsValue::Object(result));
    for key in keys.into_keys() {
        let key = key.materialize(&mut vm);
        if let Some(prop) = own_property(&mut vm, source, key)? {
            let descriptor = from_property_descriptor(&mut vm, prop);
            if !vm.create_data_property(result, key, descriptor)? {
                return Err(VmError::type_error("Cannot define descriptor property"));
            }
        }
    }
    Ok(JsValue::Object(result))
}

/// ECMA-262 FromPropertyDescriptor. A host value can be a freshly
/// allocated wrapper whose only reference is in this descriptor.
fn from_property_descriptor(vm: &mut VmInner, prop: Property) -> JsValue {
    let (first, second) = match prop.slot {
        PropertyValue::Data(value) => (
            (vm.well_known.value, value),
            (vm.well_known.writable, JsValue::Boolean(prop.writable)),
        ),
        PropertyValue::Accessor { getter, setter } => (
            (
                vm.well_known.get,
                getter.map_or(JsValue::Undefined, JsValue::Object),
            ),
            (
                vm.well_known.set,
                setter.map_or(JsValue::Undefined, JsValue::Object),
            ),
        ),
    };
    let mut vm = vm.push_stack_scope();
    vm.stack.extend([first.1, second.1]);
    let id = vm.create_object_with_methods(&[]);
    for (name, value) in [
        first,
        second,
        (vm.well_known.enumerable, JsValue::Boolean(prop.enumerable)),
        (
            vm.well_known.configurable,
            JsValue::Boolean(prop.configurable),
        ),
    ] {
        vm.define_shaped_property(
            id,
            PropertyKey::String(name),
            PropertyValue::Data(value),
            PropertyAttrs::DATA,
        );
    }
    JsValue::Object(id)
}

/// `Object.getOwnPropertyNames(obj)` — ECMA-262 §20.1.2.10
pub(in super::super) fn native_object_get_own_property_names(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    let keys = OwnSnapshot::capture(ctx.vm, obj_id)?;
    let names = keys
        .into_keys()
        .filter_map(|k| match k.materialize(ctx.vm) {
            PropertyKey::String(s) => Some(JsValue::String(s)),
            PropertyKey::Symbol(_) => None,
        })
        .collect();
    Ok(create_array(ctx, names))
}
