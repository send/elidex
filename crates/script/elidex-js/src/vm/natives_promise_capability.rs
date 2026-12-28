//! Promise capabilities for public constructors and reactions (ECMA-262 §27.5.1.5).
use super::construct_admission::{is_constructor, species_constructor, ConstructEntry};
use super::natives_promise::{
    create_promise, reject_capability, reject_with_error, settle_promise_gated,
};
use super::shape::{self, PropertyAttrs};
use super::value::{
    CallMode, JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, ReactionTarget, VmError,
};
use super::VmInner;

pub(super) fn species(vm: &mut VmInner, src: ObjectId) -> Result<ObjectId, VmError> {
    if let Some(id) = super::natives_promise_resolve::intrinsic_species(vm, src) {
        return Ok(id);
    }
    Ok(species_constructor(vm, src)?
        .unwrap_or_else(|| vm.promise_constructor.expect("realm Promise")))
}

/// The executor may escape even a failed Construct. Its pair belongs to
/// the callable, not the native stack. Validate only after Construct returns.
pub(super) fn capability(
    vm: &mut VmInner,
    ctor: ObjectId,
) -> Result<(ObjectId, ReactionTarget), VmError> {
    if Some(ctor) == vm.promise_constructor {
        let id = create_promise(vm);
        return Ok((id, ReactionTarget::Capability(id)));
    }
    if !is_constructor(vm, ctor) {
        return Err(VmError::type_error("Expected a Promise constructor"));
    }
    let mut roots = vm.push_stack_scope();
    roots.stack.push(JsValue::Object(ctor));
    let vm = &mut *roots;
    let exec = vm.alloc_object(Object {
        kind: ObjectKind::PromiseExecutor([JsValue::Undefined; 2]),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.function_prototype,
        extensible: true,
    });
    vm.stack.push(JsValue::Object(exec));
    define_callback(vm, exec, 2.0);
    let obj = vm.construct_synchronous(
        JsValue::Object(ctor),
        ConstructEntry::New,
        JsValue::Undefined,
        &[JsValue::Object(exec)],
        CallMode::Construct { new_target: ctor },
        None,
    )?;
    vm.stack.push(obj);
    let JsValue::Object(result) = obj else {
        return Err(VmError::type_error("Expected an object from Construct"));
    };
    let ObjectKind::PromiseExecutor(pair) = vm.get_object(exec).kind else {
        unreachable!()
    };
    let callback = |v| match v {
        JsValue::Object(id) if vm.get_object(id).kind.is_callable() => Ok(id),
        _ => Err(VmError::type_error(
            "Expected a callable Promise capability function",
        )),
    };
    let resolve = callback(pair[0])?;
    let reject = callback(pair[1])?;
    let record = vm.alloc_object(Object {
        kind: ObjectKind::PromiseCapability {
            result,
            resolve,
            reject,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: None,
        extensible: false,
    });
    Ok((result, ReactionTarget::Custom(record)))
}

pub(super) fn static_call(
    vm: &mut VmInner,
    ctor: ObjectId,
    rejected: bool,
    value: JsValue,
) -> Result<ObjectId, VmError> {
    let (result, target) = capability(vm, ctor)?;
    match target {
        ReactionTarget::Capability(id) => {
            let _ = settle_promise_gated(vm, id, rejected, value);
        }
        ReactionTarget::Custom(record) => {
            let ObjectKind::PromiseCapability {
                resolve, reject, ..
            } = vm.get_object(record).kind
            else {
                unreachable!()
            };
            let mut roots = vm.push_stack_scope();
            roots.stack.push(JsValue::Object(record));
            roots.call(
                if rejected { reject } else { resolve },
                JsValue::Undefined,
                &[value],
            )?;
        }
        ReactionTarget::Internal(_) => unreachable!(),
    }
    Ok(result)
}

/// Built-in Promise functions have an empty name and a configurable length.
pub(super) fn define_callback(vm: &mut VmInner, id: ObjectId, length: f64) {
    let empty = vm.well_known.empty;
    for (name, value) in [
        (vm.well_known.name, JsValue::String(empty)),
        (vm.well_known.length, JsValue::Number(length)),
    ] {
        vm.define_shaped_property(
            id,
            PropertyKey::String(name),
            PropertyValue::Data(value),
            PropertyAttrs {
                writable: false,
                ..PropertyAttrs::METHOD
            },
        );
    }
}

/// ECMA-262 §27.5.4.8. The callback precedes constructor validation.
/// Normal completion uses PromiseResolve, including the identity check.
pub(super) fn native_promise_try(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(ctor) = this else {
        return Err(VmError::type_error(
            "Promise.try requires an object receiver",
        ));
    };
    let callback = args.first().copied().unwrap_or(JsValue::Undefined);
    match ctx.vm.call_value(
        callback,
        JsValue::Undefined,
        args.get(1..).unwrap_or_default(),
    ) {
        Ok(value) => super::natives_promise_resolve::resolve_with(ctx.vm, ctor, value),
        Err(error) => {
            let mut roots = ctx.vm.push_stack_scope();
            roots.stack.push(error.thrown_value());
            let (result, target) = capability(&mut roots, ctor)?;
            roots.stack.push(JsValue::Object(result));
            match target {
                ReactionTarget::Capability(id) => {
                    let _ = reject_with_error(&mut roots, id, &error);
                }
                ReactionTarget::Custom(record) => {
                    roots.stack.push(JsValue::Object(record));
                    let ObjectKind::PromiseCapability { reject, .. } =
                        roots.get_object(record).kind
                    else {
                        unreachable!()
                    };
                    reject_capability(&mut roots, reject, &error)?;
                }
                ReactionTarget::Internal(_) => unreachable!(),
            }
            Ok(result)
        }
    }
    .map(JsValue::Object)
}

/// ECMA-262 §27.5.4.9. Expose the exact functions supplied to the executor.
pub(super) fn native_promise_with_resolvers(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(ctor) = this else {
        return Err(VmError::type_error("Expected a Promise constructor"));
    };
    let (promise, target) = capability(ctx.vm, ctor)?;
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(JsValue::Object(promise));
    let (resolve, reject) = match target {
        ReactionTarget::Capability(id) => {
            super::natives_promise::create_resolver_pair(&mut roots, id)
        }
        ReactionTarget::Custom(record) => {
            let ObjectKind::PromiseCapability {
                resolve, reject, ..
            } = roots.get_object(record).kind
            else {
                unreachable!()
            };
            (resolve, reject)
        }
        ReactionTarget::Internal(_) => unreachable!(),
    };
    roots
        .stack
        .extend([JsValue::Object(resolve), JsValue::Object(reject)]);
    let result = roots.create_object_with_methods(&[]);
    for (name, id) in [
        ("promise", promise),
        ("resolve", resolve),
        ("reject", reject),
    ] {
        let key = PropertyKey::String(roots.strings.intern(name));
        roots.define_shaped_property(
            result,
            key,
            PropertyValue::Data(JsValue::Object(id)),
            PropertyAttrs::DATA,
        );
    }
    Ok(JsValue::Object(result))
}
