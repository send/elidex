//! Object descriptor methods — defineProperty, getOwnPropertyDescriptor,
//! getOwnPropertyNames, getOwnPropertySymbols.

use super::super::coerce_format::parse_array_index_u32;
use super::super::natives_array::create_array;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, Property, PropertyKey, PropertyStorage, VmError,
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

#[allow(clippy::too_many_lines)]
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
    let key = match prop_val {
        JsValue::Symbol(sid) => PropertyKey::Symbol(sid),
        other => PropertyKey::String(ctx.to_string_val(other)?),
    };

    // Extract descriptor fields.
    let (new_prop, existing) = if let JsValue::Object(desc_id) = desc_val {
        let get_key = PropertyKey::String(ctx.vm.well_known.get);
        let set_key = PropertyKey::String(ctx.vm.well_known.set);
        let value_key = PropertyKey::String(ctx.vm.well_known.value);
        let enumerable_key = PropertyKey::String(ctx.vm.well_known.enumerable);
        let configurable_key = PropertyKey::String(ctx.vm.well_known.configurable);
        let writable_key = PropertyKey::String(ctx.vm.well_known.writable);

        // §6.2.6.5 ToPropertyDescriptor: HasProperty + Get per field in
        // spec order (enumerable, configurable, value, writable, get, set).
        // No up-front snapshot — each Get sees the current state, including
        // mutations from earlier getters and inherited fields.
        let has_enumerable = ctx.try_get_property_value(desc_id, enumerable_key)?;
        ctx.vm.stack.extend(has_enumerable);
        let has_configurable = ctx.try_get_property_value(desc_id, configurable_key)?;
        ctx.vm.stack.extend(has_configurable);
        let has_value = ctx.try_get_property_value(desc_id, value_key)?;
        ctx.vm.stack.extend(has_value);
        let has_writable = ctx.try_get_property_value(desc_id, writable_key)?;
        ctx.vm.stack.extend(has_writable);
        let has_get = ctx
            .try_get_property_value(desc_id, get_key)?
            .map(|v| validate_accessor(ctx, v, "get"))
            .transpose()?;
        if let Some(Some(getter)) = has_get {
            ctx.vm.stack.push(JsValue::Object(getter));
        }
        let has_set = ctx
            .try_get_property_value(desc_id, set_key)?
            .map(|v| validate_accessor(ctx, v, "set"))
            .transpose()?;
        // ToBoolean coercion for boolean descriptor fields (§6.2.6.5 steps 4, 6 and 10).
        let enumerable = has_enumerable.map(|v| super::super::coerce::to_boolean(ctx.vm, v));
        let configurable = has_configurable.map(|v| super::super::coerce::to_boolean(ctx.vm, v));

        let has_accessor = has_get.is_some() || has_set.is_some();
        let has_data = has_value.is_some() || has_writable.is_some();

        // §6.2.6.5 step 15: mixing accessor and data fields is a TypeError.
        if has_accessor && has_data {
            return Err(VmError::type_error(
                "Invalid property descriptor. Cannot both specify accessors and a value or writable attribute",
            ));
        }

        // Web IDL §3.9.3 step 2. Test the original descriptor before
        // filling defaults. A generic descriptor has no data field.
        #[cfg(feature = "engine")]
        if matches!(ctx.get_object(obj_id).kind, ObjectKind::DOMStringMap { .. }) {
            if let PropertyKey::String(sid) = key {
                if !has_data {
                    return Err(VmError::type_error(
                        "DOMStringMap requires a data descriptor",
                    ));
                }
                if let Some(result) = super::super::host::dataset::try_set(
                    ctx.vm,
                    obj_id,
                    JsValue::String(sid),
                    has_value.unwrap_or(JsValue::Undefined),
                ) {
                    result?;
                    return Ok(obj_val);
                }
            }
        }
        if ctx.vm.is_array_length(obj_id, key) {
            let writable = has_writable.map(|v| super::super::coerce::to_boolean(ctx.vm, v));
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
        let new_prop = if has_accessor
            || (!has_data && existing.is_some_and(|p| p.attrs().is_accessor))
        {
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
            let writable = has_writable.map_or_else(
                || existing.is_some_and(|p| p.writable),
                |v| super::super::coerce::to_boolean(ctx.vm, v),
            );
            Property {
                slot: super::super::value::PropertyValue::Data(value),
                writable,
                enumerable: enumerable.unwrap_or_else(|| existing.is_some_and(|p| p.enumerable)),
                configurable: configurable
                    .unwrap_or_else(|| existing.is_some_and(|p| p.configurable)),
            }
        };
        (new_prop, existing)
    } else {
        return Err(VmError::type_error(
            "Property description must be an object",
        ));
    };

    #[cfg(feature = "engine")]
    super::super::host::css_style_declaration::check_index_definition(ctx.vm, obj_id, key)?;

    #[cfg(feature = "engine")]
    ctx.vm.check_window_write(obj_id)?;
    // §10.1.6.3: Validate attribute changes against existing non-configurable property.
    if let Some(existing) = existing {
        if !existing.configurable {
            // Cannot change configurable from false to true.
            if new_prop.configurable {
                return Err(VmError::type_error(
                    "Cannot redefine property: configurable is false",
                ));
            }
            // Cannot change enumerable on non-configurable property.
            if new_prop.enumerable != existing.enumerable {
                return Err(VmError::type_error(
                    "Cannot redefine property: cannot change enumerable",
                ));
            }
            // Cannot change from data to accessor or vice versa.
            let existing_is_accessor = matches!(
                existing.slot,
                super::super::value::PropertyValue::Accessor { .. }
            );
            let new_is_accessor = matches!(
                new_prop.slot,
                super::super::value::PropertyValue::Accessor { .. }
            );
            if existing_is_accessor != new_is_accessor {
                return Err(VmError::type_error(
                    "Cannot redefine property: cannot convert between data and accessor",
                ));
            }
            match (existing.slot, new_prop.slot) {
                // Non-configurable data: cannot change writable false→true
                // or value if non-writable.
                (
                    super::super::value::PropertyValue::Data(existing_val),
                    super::super::value::PropertyValue::Data(new_val),
                ) => {
                    if !existing.writable && new_prop.writable {
                        return Err(VmError::type_error(
                            "Cannot redefine property: cannot make non-writable property writable",
                        ));
                    }
                    if !existing.writable && !super::super::value::same_value(existing_val, new_val)
                    {
                        return Err(VmError::type_error(
                            "Cannot redefine property: cannot change value of non-writable, non-configurable property",
                        ));
                    }
                }
                // Non-configurable accessor: cannot change getter or setter
                // unless SameValue (§10.1.6.3 step 5.d).
                (
                    super::super::value::PropertyValue::Accessor {
                        getter: eg,
                        setter: es,
                    },
                    super::super::value::PropertyValue::Accessor {
                        getter: ng,
                        setter: ns,
                    },
                ) => {
                    let obj_or_undef = |o: Option<super::super::value::ObjectId>| {
                        o.map_or(JsValue::Undefined, JsValue::Object)
                    };
                    if !super::super::value::same_value(obj_or_undef(eg), obj_or_undef(ng)) {
                        return Err(VmError::type_error(
                            "Cannot redefine property: cannot change getter of non-configurable accessor",
                        ));
                    }
                    if !super::super::value::same_value(obj_or_undef(es), obj_or_undef(ns)) {
                        return Err(VmError::type_error(
                            "Cannot redefine property: cannot change setter of non-configurable accessor",
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    // ECMA-262 §10.4.2.1: a new indexed descriptor extends length.
    if let (Some(len), PropertyKey::String(s)) = (ctx.get_object(obj_id).kind.array_len(), key) {
        if let Some(i) = super::super::ops::parse_array_index_u16(ctx.vm.strings.get(s)) {
            if i >= len {
                if !ctx.get_object(obj_id).extensible {
                    return Err(VmError::type_error("Cannot extend array"));
                }
                ctx.vm.array_set_length(
                    obj_id,
                    super::super::array_length::LengthWrite::Resize(i + 1),
                )?;
            }
        }
    }
    // Write the property using shape transitions (preserves IC caching).
    let new_attrs = new_prop.attrs();
    let existing_info = {
        let obj = ctx.vm.objects[obj_id.0 as usize].as_ref().unwrap();
        obj.storage.get(key, &ctx.vm.shapes).map(|(_, attrs)| attrs)
    };
    if let Some(existing_attrs) = existing_info {
        if existing_attrs == new_attrs {
            // Attrs unchanged — just write the slot value.
            let obj = ctx.vm.objects[obj_id.0 as usize].as_mut().unwrap();
            if let Some((slot, _)) = obj.storage.get_mut(key, &ctx.vm.shapes) {
                *slot = new_prop.slot;
            }
        } else {
            // Attrs changed — reconfigure transition + slot write.
            ctx.vm
                .reconfigure_property(obj_id, key, new_attrs, Some(new_prop.slot));
        }
    } else {
        // Promoting an existing dense slot is allowed. Reject new properties if non-extensible (§10.1.6.3 step 2.a).
        if !ctx.get_object(obj_id).extensible && existing.is_none() {
            return Err(VmError::type_error(
                "Cannot define property on a non-extensible object",
            ));
        }
        ctx.vm
            .define_shaped_property(obj_id, key, new_prop.slot, new_attrs);
    }
    // Sync globals HashMap: data properties are cached for GetGlobal fast path;
    // accessor properties remove any stale data entry so GetGlobal falls back
    // to the global object.
    if obj_id == ctx.vm.global_object {
        if let PropertyKey::String(sid) = key {
            match new_prop.slot {
                super::super::value::PropertyValue::Data(v) => {
                    ctx.vm.globals.insert(sid, v);
                }
                super::super::value::PropertyValue::Accessor { .. } => {
                    ctx.vm.globals.remove(&sid);
                }
            }
        }
    }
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
    // DOMStringMap (HTMLElement.dataset) named-property exotic
    // [[GetOwnProperty]] — supported names ARE own properties at
    // the WebIDL level (writable, enumerable, configurable), so
    // `Object.getOwnPropertyDescriptor(dataset, 'fooBar')` must
    // return a real data descriptor when `data-foo-bar` is set.
    // Without this branch, we'd return `undefined` (sealed wrapper
    // has no entries in `storage`), which breaks Reflect-style
    // introspection and structuredClone-of-descriptors.
    #[cfg(feature = "engine")]
    if matches!(ctx.get_object(obj_id).kind, ObjectKind::DOMStringMap { .. }) {
        if let Some(result) = super::super::host::dataset::try_get(ctx.vm, obj_id, prop) {
            let value = result?;
            return Ok(JsValue::Object(build_data_descriptor(
                ctx, value, true, true, true,
            )));
        }
    }
    // Storage named-property exotic [[GetOwnProperty]] — supported
    // names are own properties (writable/enumerable/configurable per
    // WebIDL §3.10) so `Object.getOwnPropertyDescriptor(localStorage,
    // 'k')` reflects the stored entry.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    if matches!(ctx.get_object(obj_id).kind, ObjectKind::Storage { .. }) {
        if let Some(result) = super::super::host::storage::try_get(ctx.vm, obj_id, prop) {
            let value = result?;
            return Ok(JsValue::Object(build_data_descriptor(
                ctx, value, true, true, true,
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
    let Some(prop) = super::super::array_index::own_property(ctx.vm, obj_id, key) else {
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
    #[cfg(feature = "engine")]
    if ctx.vm.remote_window(obj_id).is_some() {
        let keys = ctx
            .vm
            .window_keys()
            .into_iter()
            .filter_map(|k| match k {
                PropertyKey::String(id) => Some(JsValue::String(id)),
                PropertyKey::Symbol(_) => None,
            })
            .collect();
        return Ok(create_array(ctx, keys));
    }
    // §10.1.11.1 OrdinaryOwnPropertyKeys: array element indices (ascending),
    // then named property indices (ascending), then other string keys
    // (insertion order). Non-string keys (symbols) are excluded.
    let elem_indices: Vec<usize> = ctx.get_object(obj_id).kind.dense_indices().collect();
    // Collect named properties, partitioning numeric-index keys from others.
    let obj = ctx.get_object(obj_id);
    let mut index_keys: Vec<(u32, super::super::value::StringId)> = Vec::new();
    let mut other_keys: Vec<super::super::value::StringId> = Vec::new();
    if matches!(obj.kind, ObjectKind::Array { .. }) {
        other_keys.push(ctx.vm.well_known.length);
    }
    for (k, _) in obj.storage.iter_keys(&ctx.vm.shapes) {
        if let PropertyKey::String(sid) = k {
            let units = ctx.vm.strings.get(sid);
            if let Some(idx) = parse_array_index_u32(units) {
                index_keys.push((idx, sid));
            } else {
                other_keys.push(sid);
            }
        }
    }
    index_keys.sort_by_key(|(idx, _)| *idx);

    let mut names = Vec::new();
    // 1. Array element indices (ascending).
    for i in elem_indices {
        let sid = ctx.vm.strings.intern(&i.to_string());
        names.push(JsValue::String(sid));
    }
    // 2. Named numeric-index keys (ascending).
    for (_, sid) in index_keys {
        names.push(JsValue::String(sid));
    }
    // 3. Other string keys (insertion order).
    for sid in other_keys {
        names.push(JsValue::String(sid));
    }
    Ok(create_array(ctx, names))
}
