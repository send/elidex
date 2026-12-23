//! Object descriptor methods — defineProperty, defineProperties, getOwnPropertyDescriptor,
//! getOwnPropertyNames, getOwnPropertySymbols.

use super::super::natives_array::create_array;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, Property, PropertyKey, PropertyStorage,
    VmError,
};
use super::{to_object_arg, to_property_key};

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
    let key = to_property_key(ctx, prop_val)?;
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
    let mut keys = super::super::array_index::OwnSnapshot::capture(&mut roots, source)?;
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

/// Absent fields are distinct from explicit undefined, including accessors.
#[allow(clippy::option_option)]
struct Descriptor {
    enumerable: Option<bool>,
    configurable: Option<bool>,
    value: Option<JsValue>,
    writable: Option<bool>,
    get: Option<Option<ObjectId>>,
    set: Option<Option<ObjectId>>,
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
        // Test the original descriptor before filling defaults (Web IDL §3.9.3).
        #[cfg(feature = "engine")]
        if super::super::host::legacy_own::supports(&ctx.get_object(obj_id).kind)
            && super::super::host::legacy_own::try_define(
                ctx.vm,
                obj_id,
                key,
                has_data.then_some(has_value.unwrap_or(JsValue::Undefined)),
            )?
        {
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
                    super::super::value::PropertyValue::Accessor { getter, .. } => getter,
                    super::super::value::PropertyValue::Data(_) => None,
                }),
            };
            let setter = match has_set {
                Some(setter) => setter,
                None => existing.and_then(|p| match p.slot {
                    super::super::value::PropertyValue::Accessor { setter, .. } => setter,
                    super::super::value::PropertyValue::Data(_) => None,
                }),
            };
            Property {
                slot: super::super::value::PropertyValue::Accessor { getter, setter },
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
                slot: super::super::value::PropertyValue::Data(value),
                writable,
                enumerable: enumerable.unwrap_or_else(|| existing.is_some_and(|p| p.enumerable)),
                configurable: configurable
                    .unwrap_or_else(|| existing.is_some_and(|p| p.configurable)),
            }
        }
    };
    ctx.vm.define_own_property_or_throw(obj_id, key, new_prop)?;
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

/// Build a plain `{value, writable, enumerable, configurable}`
/// descriptor object for a data property — shared between the
/// ordinary `[[GetOwnProperty]]` path below and the WebIDL named-
/// property exotic branches (currently DOMStringMap supported
/// names; other exotics can route through this helper as they
/// land).
fn build_data_descriptor(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
    writable: bool,
    enumerable: bool,
    configurable: bool,
) -> super::super::value::ObjectId {
    let desc_id = ctx.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: ctx.vm.object_prototype,
        extensible: true,
    });
    let value_key = PropertyKey::String(ctx.vm.well_known.value);
    let writable_key = PropertyKey::String(ctx.vm.well_known.writable);
    let enumerable_key = PropertyKey::String(ctx.vm.well_known.enumerable);
    let configurable_key = PropertyKey::String(ctx.vm.well_known.configurable);
    ctx.vm.define_shaped_property(
        desc_id,
        value_key,
        super::super::value::PropertyValue::Data(value),
        super::super::shape::PropertyAttrs::DATA,
    );
    ctx.vm.define_shaped_property(
        desc_id,
        writable_key,
        super::super::value::PropertyValue::Data(JsValue::Boolean(writable)),
        super::super::shape::PropertyAttrs::DATA,
    );
    ctx.vm.define_shaped_property(
        desc_id,
        enumerable_key,
        super::super::value::PropertyValue::Data(JsValue::Boolean(enumerable)),
        super::super::shape::PropertyAttrs::DATA,
    );
    ctx.vm.define_shaped_property(
        desc_id,
        configurable_key,
        super::super::value::PropertyValue::Data(JsValue::Boolean(configurable)),
        super::super::shape::PropertyAttrs::DATA,
    );
    desc_id
}

/// `Object.getOwnPropertyDescriptor(obj, prop)` — ECMA-262 §20.1.2.8
pub(in super::super) fn native_object_get_own_property_descriptor(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    let prop = args.get(1).copied().unwrap_or(JsValue::Undefined);
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        let key = ctx.vm.make_property_key(prop)?;
        if let Some(value) = ctx.vm.window_property(obj_id, key)? {
            return Ok(JsValue::Object(build_data_descriptor(
                ctx, value, false, false, true,
            )));
        }
    }
    let key = to_property_key(ctx, prop)?;
    if key == PropertyKey::String(ctx.vm.well_known.length) {
        if let Some((value, writable)) = ctx.vm.array_length_descriptor(obj_id) {
            return Ok(JsValue::Object(build_data_descriptor(
                ctx, value, writable, false, false,
            )));
        }
    }
    let Some(prop) = super::super::array_index::OwnKey::Named(key).current(ctx.vm, obj_id)? else {
        return Ok(JsValue::Undefined);
    };
    // Build the descriptor object.
    let slot = prop.slot;
    let attrs = prop.attrs();
    let desc_id = ctx.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: ctx.vm.object_prototype,
        extensible: true,
    });
    let configurable_key = PropertyKey::String(ctx.vm.well_known.configurable);
    let enumerable_key = PropertyKey::String(ctx.vm.well_known.enumerable);
    match slot {
        super::super::value::PropertyValue::Data(v) => {
            let value_key = PropertyKey::String(ctx.vm.well_known.value);
            let writable_key = PropertyKey::String(ctx.vm.well_known.writable);
            ctx.vm.define_shaped_property(
                desc_id,
                value_key,
                super::super::value::PropertyValue::Data(v),
                super::super::shape::PropertyAttrs::DATA,
            );
            ctx.vm.define_shaped_property(
                desc_id,
                writable_key,
                super::super::value::PropertyValue::Data(JsValue::Boolean(attrs.writable)),
                super::super::shape::PropertyAttrs::DATA,
            );
        }
        super::super::value::PropertyValue::Accessor { getter, setter } => {
            let get_key = PropertyKey::String(ctx.vm.well_known.get);
            let set_key = PropertyKey::String(ctx.vm.well_known.set);
            let get_val = getter.map_or(JsValue::Undefined, JsValue::Object);
            let set_val = setter.map_or(JsValue::Undefined, JsValue::Object);
            ctx.vm.define_shaped_property(
                desc_id,
                get_key,
                super::super::value::PropertyValue::Data(get_val),
                super::super::shape::PropertyAttrs::DATA,
            );
            ctx.vm.define_shaped_property(
                desc_id,
                set_key,
                super::super::value::PropertyValue::Data(set_val),
                super::super::shape::PropertyAttrs::DATA,
            );
        }
    }
    ctx.vm.define_shaped_property(
        desc_id,
        enumerable_key,
        super::super::value::PropertyValue::Data(JsValue::Boolean(attrs.enumerable)),
        super::super::shape::PropertyAttrs::DATA,
    );
    ctx.vm.define_shaped_property(
        desc_id,
        configurable_key,
        super::super::value::PropertyValue::Data(JsValue::Boolean(attrs.configurable)),
        super::super::shape::PropertyAttrs::DATA,
    );
    Ok(JsValue::Object(desc_id))
}

/// `Object.getOwnPropertyNames(obj)` — ECMA-262 §20.1.2.10
pub(in super::super) fn native_object_get_own_property_names(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    let keys = super::super::array_index::OwnSnapshot::capture(ctx.vm, obj_id)?;
    let names = keys
        .into_keys()
        .filter_map(|k| match k.materialize(ctx.vm) {
            PropertyKey::String(s) => Some(JsValue::String(s)),
            PropertyKey::Symbol(_) => None,
        })
        .collect();
    Ok(create_array(ctx, names))
}
