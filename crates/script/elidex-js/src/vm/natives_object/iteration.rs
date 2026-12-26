//! Object iteration / transfer methods — keys, values, entries, assign,
//! fromEntries.

use super::super::array_index::OwnSnapshot;
use super::super::coerce_format::collect_own_keys_es_order;
use super::super::natives_array::create_array;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use super::to_object_arg;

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
    enumerable_values(ctx.vm, obj_id, false)
}

/// ECMA-262 §7.3.23 EnumerableOwnProperties, value and key+value cases.
fn enumerable_values(
    vm: &mut super::super::VmInner,
    id: super::super::value::ObjectId,
    pairs: bool,
) -> Result<JsValue, VmError> {
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(id));
    let start = scope.stack.len();
    let mut keys = OwnSnapshot::capture(&mut scope, id)?;
    while let Some((key, value)) = keys.next_value(&mut scope, true)? {
        let item = if pairs {
            let PropertyKey::String(sid) = key.materialize(&mut scope) else {
                unreachable!()
            };
            JsValue::Object(scope.create_array_object(vec![JsValue::String(sid), value]))
        } else {
            value
        };
        scope.stack.push(item);
    }
    let items = scope.stack.split_off(start);
    Ok(JsValue::Object(scope.create_array_object(items)))
}

pub(in super::super) fn native_object_assign(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let target_id = to_object_arg(ctx, args)?;
    let target = JsValue::Object(target_id);
    // A boxed target must survive re-entrant source getters and target setters.
    let mut vm = ctx.vm.push_stack_scope();
    vm.stack.push(target);
    for &source in args.iter().skip(1) {
        if source.is_nullish() {
            continue;
        }
        // §20.1.2.1 step 3.a.i. Keep a boxed source live across target setters.
        let mut vm = vm.push_stack_scope();
        let src_id = super::super::coerce::to_object(&mut vm, source)?;
        vm.stack.push(JsValue::Object(src_id));
        // ECMA-262 §20.1.2.1. A target setter can change later source descriptors.
        let mut keys = OwnSnapshot::capture(&mut vm, src_id)?;
        while let Some((key, value)) = keys.next_value(&mut vm, false)? {
            let js_key = key.as_value(&mut vm, target_id);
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
    enumerable_values(ctx.vm, obj_id, true)
}

/// `Object.fromEntries(iterable)` — ECMA-262 §20.1.2.7
pub(in super::super) fn native_object_from_entries(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let iterable = args.first().copied().unwrap_or(JsValue::Undefined);
    if iterable.is_nullish() {
        return Err(VmError::type_error(
            "Object.fromEntries requires an iterable",
        ));
    }
    let obj_id = ctx.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: ctx.vm.object_prototype,
        extensible: true,
    });
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend([iterable, JsValue::Object(obj_id)]);
    roots.add_entries_from_iterable(iterable, |vm, key, value| {
        let pk = vm.to_property_key(key)?;
        vm.upsert_data_property(obj_id, pk, value, super::super::shape::PropertyAttrs::DATA)?;
        Ok(())
    })?;
    Ok(JsValue::Object(obj_id))
}
