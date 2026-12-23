//! ECMA-262 §27.5.5.3 Promise.prototype.finally.
use super::natives_promise::then_impl;
use super::natives_promise_capability::{define_callback, species};
use super::natives_promise_resolve::resolve_with;
use super::object_kind::FinallyAction;
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::{shape, VmInner};

fn handler(vm: &mut VmInner, action: FinallyAction, is_reject: bool, exposed: bool) -> ObjectId {
    let id = vm.alloc_object(Object {
        kind: ObjectKind::PromiseFinallyStep { action, is_reject },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.function_prototype,
        extensible: true,
    });
    // Only an overridden then can observe these functions.
    if exposed {
        define_callback(
            vm,
            id,
            if matches!(action, FinallyAction::Restore(_)) {
                0.0
            } else {
                1.0
            },
        );
    }
    id
}

/// Steps 6.a and 6.c. The second Invoke passes a single argument.
pub(super) fn run_finally_step(
    vm: &mut VmInner,
    action: FinallyAction,
    is_reject: bool,
    value: JsValue,
) -> Result<JsValue, VmError> {
    let (callback, constructor) = match action {
        FinallyAction::Cleanup {
            callback,
            constructor,
        } => (callback, constructor),
        FinallyAction::Restore(original) => {
            return if is_reject {
                Err(VmError::throw(original))
            } else {
                Ok(original)
            }
        }
    };
    let result = vm.call(callback, JsValue::Undefined, &[])?;
    let p = resolve_with(vm, constructor, result)?;
    let mut roots = vm.push_stack_scope();
    let receiver = JsValue::Object(p);
    roots.stack.push(receiver);
    let key = roots.well_known.window_then;
    let then = roots.get_property_val(receiver, key)?;
    roots.stack.push(then);
    let native = Some(then) == roots.promise_then.map(JsValue::Object)
        && matches!(roots.get_object(p).kind, ObjectKind::Promise(_));
    let thunk = handler(
        &mut roots,
        FinallyAction::Restore(value),
        is_reject,
        !native,
    );
    if native {
        return then_impl(&mut roots, p, Some(thunk), None);
    }
    roots.call_value(then, receiver, &[JsValue::Object(thunk)])
}

/// Steps 1–7. SpeciesConstructor precedes Invoke, even for a non-callable.
pub(super) fn native_promise_prototype_finally(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(src) = this else {
        return Err(VmError::type_error(
            "Promise.prototype.finally called on non-object",
        ));
    };
    let mut roots = ctx.vm.push_stack_scope();
    let constructor = species(&mut roots, src)?;
    roots.stack.push(JsValue::Object(constructor));
    let callback = args.first().copied().unwrap_or(JsValue::Undefined);
    let key = roots.well_known.window_then;
    let then = roots.get_property_val(this, key)?;
    let id = match callback {
        JsValue::Object(id) if roots.get_object(id).kind.is_callable() => id,
        _ => return roots.call_value(then, this, &[callback, callback]),
    };
    roots.stack.push(then);
    let native = Some(then) == roots.promise_then.map(JsValue::Object)
        && matches!(roots.get_object(src).kind, ObjectKind::Promise(_));
    let action = FinallyAction::Cleanup {
        callback: id,
        constructor,
    };
    let f = handler(&mut roots, action, false, !native);
    roots.stack.push(JsValue::Object(f));
    let r = handler(&mut roots, action, true, !native);
    if native {
        return then_impl(&mut roots, src, Some(f), Some(r));
    }
    roots.call_value(then, this, &[JsValue::Object(f), JsValue::Object(r)])
}
