//! PromiseResolve and the static Promise.resolve entry (§27.5.4.7).

use super::natives_promise::{create_promise, settle_promise_gated};
use super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    VmError,
};
use super::{shape, VmInner};

/// `Promise.resolve` (ECMA-262 §27.5.4.7).
pub(super) fn native_promise_resolve(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(constructor) = this else {
        return Err(VmError::type_error(
            "Promise.resolve requires an object receiver",
        ));
    };
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
    resolve_with(ctx.vm, constructor, value).map(JsValue::Object)
}

/// ECMA-262 §27.5.4.7.1 with the intrinsic %Promise% for Await and async iteration.
pub(super) fn promise_resolve(vm: &mut VmInner, value: JsValue) -> Result<ObjectId, VmError> {
    let ctor = vm.promise_constructor.expect("realm Promise");
    if let JsValue::Object(id) = value {
        if plain_promise_has_constructor(vm, id, ctor) {
            return Ok(id);
        }
    }
    resolve_with(vm, ctor, value)
}

// Guard the empty instance and direct prototype shape, then read the live
// slot: assignment can change the constructor without a shape transition.
// Accessors, shadowing and dictionaries all go through the ordinary Get.
fn plain_promise_has_constructor(vm: &VmInner, id: ObjectId, ctor: ObjectId) -> bool {
    let object = vm.get_object(id);
    let (Some(proto), Some((expected, slot))) = (vm.promise_prototype, vm.promise_constructor_slot)
    else {
        return false;
    };
    if !matches!(object.kind, ObjectKind::Promise(_))
        || object.storage.shape_id() != Some(shape::ROOT_SHAPE)
        || object.prototype != Some(proto)
    {
        return false;
    }
    let PropertyStorage::Shaped { shape, slots, .. } = &vm.get_object(proto).storage else {
        return false;
    };
    *shape == expected
        && matches!(slots[usize::from(slot)], PropertyValue::Data(JsValue::Object(actual)) if actual == ctor)
}

fn resolve_with(
    vm: &mut VmInner,
    constructor: ObjectId,
    value: JsValue,
) -> Result<ObjectId, VmError> {
    let mut scope = vm.push_stack_scope();
    scope.stack.push(value);
    let vm = &mut *scope;
    if let JsValue::Object(id) = value {
        if matches!(vm.get_object(id).kind, ObjectKind::Promise(_)) {
            let key = PropertyKey::String(vm.well_known.constructor);
            if vm.get_property_value(id, key)? == JsValue::Object(constructor) {
                return Ok(id);
            }
        }
    }
    // Generic NewPromiseCapability(C) follows in #11-vm-p4-9da-promise-resolution-surface.
    let id = create_promise(vm);
    let _ = settle_promise_gated(vm, id, false, value);
    Ok(id)
}
