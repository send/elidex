//! Object iteration / transfer methods — keys, values, entries, assign,
//! fromEntries.

use super::super::coerce_format::{collect_own_keys_es_order, parse_array_index_u32};
use super::super::natives_array::create_array;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use super::{to_object_arg, to_property_key};

pub(in super::super) fn native_object_keys(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    let keys: Vec<JsValue> = collect_own_keys_es_order(ctx.vm, obj_id)?
        .into_iter()
        .map(JsValue::String)
        .collect();
    Ok(create_array(ctx, keys))
}

pub(in super::super) fn native_object_values(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    // §7.3.21 EnumerableOwnPropertyNames in ES key order, then Get per key.
    let keys = collect_own_keys_es_order(ctx.vm, obj_id)?;
    let mut values = Vec::with_capacity(keys.len());
    for sid in &keys {
        values.push(ctx.get_property_value(obj_id, PropertyKey::String(*sid))?);
    }
    Ok(create_array(ctx, values))
}

// Snapshot all own keys before invoking script. Dense and named array
// indices can overlap, and a later key can become enumerable during Set.
fn assign_source_keys(
    vm: &mut super::super::VmInner,
    src_id: super::super::value::ObjectId,
) -> Vec<PropertyKey> {
    let elem_indices: Vec<usize> = match &vm.get_object(src_id).kind {
        ObjectKind::Array { ref elements } => elements
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.is_empty())
            .map(|(i, _)| i)
            .collect(),
        _ => Vec::new(),
    };
    let mut idx_keys = Vec::with_capacity(elem_indices.len());
    for i in elem_indices {
        let sid = vm.strings.intern(&i.to_string());
        idx_keys.push((i, PropertyKey::String(sid)));
    }
    // Named properties: partition numeric-index vs other, sort indices.
    let obj = vm.get_object(src_id);
    let mut other_keys: Vec<PropertyKey> = Vec::new();
    let mut sym_keys: Vec<PropertyKey> = Vec::new();
    for (k, _) in obj.storage.iter_keys(&vm.shapes) {
        match k {
            PropertyKey::Symbol(_) => sym_keys.push(k),
            PropertyKey::String(sid) => {
                let units = vm.strings.get(sid);
                if let Some(idx) = parse_array_index_u32(units) {
                    idx_keys.push((idx as usize, k));
                } else {
                    other_keys.push(k);
                }
            }
        }
    }
    idx_keys.sort_unstable_by_key(|(idx, _)| *idx);
    idx_keys.dedup_by_key(|(idx, _)| *idx);
    let mut ks: Vec<_> = idx_keys.into_iter().map(|(_, k)| k).collect();
    ks.extend(other_keys);
    ks.extend(sym_keys);
    ks
}

pub(in super::super) fn native_object_assign(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target_id = to_object_arg(ctx, args)?;
    let target = JsValue::Object(target_id);
    let array_target = matches!(ctx.get_object(target_id).kind, ObjectKind::Array { .. });
    // A boxed target must survive re-entrant source getters and target setters.
    let mut vm = ctx.vm.push_stack_scope();
    vm.stack.push(target);
    for &source in args.iter().skip(1) {
        let JsValue::Object(src_id) = source else {
            continue;
        };
        // §20.1.2.1: OwnPropertyKeys in ES order, then Get per key.
        // Array element indices (ascending) come before named properties.
        for key in assign_source_keys(&mut vm, src_id) {
            // A preceding setter can delete a later source key or change
            // its enumerability. Snapshot keys, then recheck each descriptor.
            let src = vm.get_object(src_id);
            let descriptor = src.storage.get(key, &vm.shapes);
            // A redefined array index can still have a stale dense element.
            // Read the same descriptor that determined enumerability.
            let array_slot = descriptor
                .filter(|_| matches!(src.kind, ObjectKind::Array { .. }))
                .map(|(slot, _)| *slot);
            let enumerable = descriptor.map_or_else(
                || match (&src.kind, key) {
                    (ObjectKind::Array { elements }, PropertyKey::String(sid)) => {
                        parse_array_index_u32(vm.strings.get(sid))
                            .and_then(|i| elements.get(i as usize))
                            .is_some_and(|v| !v.is_empty())
                    }
                    _ => false,
                },
                |(_, attrs)| attrs.enumerable,
            );
            if !enumerable {
                continue;
            }
            if array_target {
                // Keep the existing Array transfer until dense and named
                // properties agree (#11-vm-array-index-property-single-store).
                let value = vm.get_property_value(src_id, key)?;
                let dst = vm.get_object(target_id);
                if !dst.extensible && !dst.storage.has(key, &vm.shapes) {
                    return Err(VmError::type_error(
                        "Cannot add property to a non-extensible object",
                    ));
                }
                if let PropertyKey::String(sid) = key {
                    if let Some(index) = parse_array_index_u32(vm.strings.get(sid)) {
                        vm.set_element(target, JsValue::Number(f64::from(index)), value)?;
                        continue;
                    }
                }
                vm.upsert_data_property(
                    target_id,
                    key,
                    value,
                    super::super::shape::PropertyAttrs::DATA,
                );
                continue;
            }
            let js_key = match key {
                PropertyKey::String(s) => JsValue::String(s),
                PropertyKey::Symbol(s) => JsValue::Symbol(s),
            };
            let value = if let Some(slot) = array_slot {
                vm.resolve_slot(slot, source)?
            } else {
                vm.get_element(source, js_key)?
            };
            // ECMA-262 §20.1.2.1 step 3.a.iii.2.b: Set with Throw=true.
            // Keep getter results live across conversions performed by Set.
            let mut scope = vm.push_stack_scope();
            scope.stack.push(value);
            scope.set_element(target, js_key, value)?;
        }
    }
    Ok(target)
}

/// `Object.entries(obj)` — ECMA-262 §20.1.2.5
pub(in super::super) fn native_object_entries(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let obj_id = to_object_arg(ctx, args)?;
    let keys = collect_own_keys_es_order(ctx.vm, obj_id)?;
    let mut entries = Vec::with_capacity(keys.len());
    for sid in &keys {
        let val = ctx.get_property_value(obj_id, PropertyKey::String(*sid))?;
        let pair = create_array(ctx, vec![JsValue::String(*sid), val]);
        entries.push(pair);
    }
    Ok(create_array(ctx, entries))
}

/// `Object.fromEntries(iterable)` — ECMA-262 §20.1.2.7
pub(in super::super) fn native_object_from_entries(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let iterable = args.first().copied().unwrap_or(JsValue::Undefined);
    let JsValue::Object(iter_id) = iterable else {
        return Err(VmError::type_error(
            "Object.fromEntries requires an iterable",
        ));
    };
    let obj_id = ctx.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: ctx.vm.object_prototype,
        extensible: true,
    });
    // Fast path: array of [key, value] pairs — index-based to avoid cloning.
    let len = match &ctx.get_object(iter_id).kind {
        ObjectKind::Array { elements } => Some(elements.len()),
        _ => None,
    };
    let Some(len) = len else {
        return Err(VmError::type_error(
            "Object.fromEntries requires an iterable",
        ));
    };
    for i in 0..len {
        let pair_val = {
            let elems = match &ctx.get_object(iter_id).kind {
                ObjectKind::Array { elements } => elements[i].or_undefined(),
                _ => JsValue::Undefined,
            };
            elems
        };
        let JsValue::Object(pair_id) = pair_val else {
            return Err(VmError::type_error(
                "Iterator value is not an entry-like object",
            ));
        };
        let pair_obj = ctx.get_object(pair_id);
        let (key_val, val_val) = match &pair_obj.kind {
            ObjectKind::Array { elements: elems } => (
                elems
                    .first()
                    .copied()
                    .unwrap_or(JsValue::Undefined)
                    .or_undefined(),
                elems
                    .get(1)
                    .copied()
                    .unwrap_or(JsValue::Undefined)
                    .or_undefined(),
            ),
            _ => {
                return Err(VmError::type_error(
                    "Iterator value is not an entry-like object",
                ))
            }
        };
        let pk = to_property_key(ctx, key_val)?;
        ctx.vm.upsert_data_property(
            obj_id,
            pk,
            val_val,
            super::super::shape::PropertyAttrs::DATA,
        );
    }
    Ok(JsValue::Object(obj_id))
}
