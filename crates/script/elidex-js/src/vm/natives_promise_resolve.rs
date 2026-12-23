//! PromiseResolve and the static Promise.resolve entry (§27.5.4.7).

use super::natives_promise_capability::static_call;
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
    if let Some((id, _)) = plain_promise(vm, value) {
        return Ok(id);
    }
    resolve_with(vm, vm.promise_constructor.expect("realm Promise"), value)
}

/// Resolve and read then together only when both reads are data accesses.
/// Otherwise perform each observable Get once with the promise rooted.
#[inline]
pub(super) fn resolve_for_combinator(
    vm: &mut VmInner,
    value: JsValue,
) -> Result<(ObjectId, Option<JsValue>), VmError> {
    if let Some((id, slots)) = plain_promise(vm, value) {
        if let Some(slot) = vm.promise_then_slot {
            if let PropertyValue::Data(then) = slots[usize::from(slot)] {
                // No script between these reads and registration. None
                // means the intrinsic subscription was proved directly.
                return Ok((id, original_species(vm, then).is_none().then_some(then)));
            }
        }
    }
    let promise = resolve_with(vm, vm.promise_constructor.expect("realm Promise"), value)?;
    let key = PropertyKey::String(vm.well_known.window_then);
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(promise));
    let then = scope.get_property_value(promise, key)?;
    Ok((promise, Some(then)))
}

// Read the live slots even under an unchanged shape. Assignment can
// replace either data value. Accessors and shadowing require ordinary Get.
#[inline]
fn plain_promise(vm: &VmInner, value: JsValue) -> Option<(ObjectId, &[PropertyValue])> {
    let JsValue::Object(id) = value else {
        return None;
    };
    let object = vm.get_object(id);
    let proto = vm.promise_prototype?;
    let (expected, slot) = vm.promise_constructor_slot?;
    if !matches!(object.kind, ObjectKind::Promise(_))
        || object.storage.shape_id() != Some(shape::ROOT_SHAPE)
        || object.prototype != Some(proto)
    {
        return None;
    }
    let PropertyStorage::Shaped { shape, slots, .. } = &vm.get_object(proto).storage else {
        return None;
    };
    if *shape == expected
        && matches!(slots[usize::from(slot)], PropertyValue::Data(JsValue::Object(actual)) if Some(actual)==vm.promise_constructor)
    {
        Some((id, slots))
    } else {
        None
    }
}

pub(super) fn resolve_with(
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
    static_call(vm, constructor, false, value)
}

/// Recheck all live slots after any observable then lookup.
#[inline]
pub(super) fn intrinsic_species(vm: &VmInner, src: ObjectId) -> Option<ObjectId> {
    let (_, slots) = plain_promise(vm, JsValue::Object(src))?;
    let PropertyValue::Data(then) = slots[usize::from(vm.promise_then_slot?)] else {
        return None;
    };
    original_species(vm, then)
}

#[inline]
fn original_species(vm: &VmInner, then: JsValue) -> Option<ObjectId> {
    if Some(then) != vm.promise_then.map(JsValue::Object) {
        return None;
    }
    let ctor = vm.promise_constructor?;
    let (expected, slot) = vm.promise_species_slot?;
    let PropertyStorage::Shaped { shape, slots, .. } = &vm.get_object(ctor).storage else {
        return None;
    };
    if *shape != expected {
        return None;
    }
    match slots[usize::from(slot)] {
        PropertyValue::Accessor {
            getter: Some(id), ..
        } if Some(id) == vm.promise_species => Some(ctor),
        _ => None,
    }
}
