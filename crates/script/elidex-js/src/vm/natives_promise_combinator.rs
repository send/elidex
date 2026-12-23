//! Promise constructor combinators (ECMA-262 §27.5.4) and `Promise.prototype.finally` (§27.5.5.3).
//!
//! Core state machine (settle / then / drain / queueMicrotask) lives in
//! `natives_promise`; this file owns the aggregator-style combinators
//! which share an ObjectKind-variant-based closure pattern.

use super::natives_promise::{create_promise, create_resolver_pair, settle_promise, then_impl};
use super::natives_promise_reaction::then_impl_internal;
use super::shape::{self, PropertyAttrs};
use super::value::{
    CombinatorKind, JsValue, NativeContext, Object, ObjectId, ObjectKind, PromiseCombinatorState,
    PromiseCombinatorStep, PropertyKey, PropertyStorage, PropertyValue, ReactionOwner,
    ReactionTarget, VmError,
};
use super::VmInner;

// ---------------------------------------------------------------------------
// Combinators: Promise.all / allSettled / race / any + prototype.finally
// ---------------------------------------------------------------------------

/// ECMA-262 §§27.5.4.1.2, 27.5.4.2.1 and 27.5.4.3.1. One count
/// belongs to the iterator until exhaustion, even for a synchronous then.
fn alloc_combinator_state(vm: &mut VmInner, kind: CombinatorKind, result: ObjectId) -> ObjectId {
    vm.alloc_object(Object {
        kind: ObjectKind::PromiseCombinatorState(PromiseCombinatorState {
            kind,
            result,
            values: Vec::new(),
            remaining: 1,
            settled: false,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: None,
        extensible: false,
    })
}

/// The iteration scope roots the state during allocation.
#[inline]
fn alloc_step(vm: &mut VmInner, step: PromiseCombinatorStep) -> ObjectId {
    let proto = vm.function_prototype;
    vm.alloc_object(Object {
        kind: ObjectKind::PromiseCombinatorStep(step),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    })
}

/// Invoke a combinator step on `value`.  Mutates the shared state, and
/// settles the result promise once the last step has run.
pub(super) fn step_combinator(
    vm: &mut VmInner,
    step: PromiseCombinatorStep,
    value: JsValue,
) -> Result<JsValue, VmError> {
    use PromiseCombinatorStep as Step;

    let (state_id, index) = match step {
        Step::AllFulfill { state, index }
        | Step::AllSettledFulfill { state, index }
        | Step::AllSettledReject { state, index }
        | Step::AnyReject { state, index } => (state, index as usize),
    };
    let ObjectKind::PromiseCombinatorState(state) = &mut vm.get_object_mut(state_id).kind else {
        unreachable!()
    };
    if state.settled {
        return Ok(JsValue::Undefined);
    }
    // A custom then can call either callback repeatedly. An unfilled
    // slot is the shared alreadyCalled flag, including for undefined.
    if !state.values[index].is_empty() {
        return Ok(JsValue::Undefined);
    }
    if matches!(
        step,
        Step::AllSettledFulfill { .. } | Step::AllSettledReject { .. }
    ) {
        let entry = make_settled_entry(vm, matches!(step, Step::AllSettledFulfill { .. }), value);
        let ObjectKind::PromiseCombinatorState(state) = &mut vm.get_object_mut(state_id).kind
        else {
            unreachable!()
        };
        state.values[index] = entry;
    } else {
        state.values[index] = value;
    }
    finish_one(vm, state_id);
    Ok(JsValue::Undefined)
}

/// Shared completion for both an element and iterator exhaustion.
#[inline]
fn finish_one(vm: &mut VmInner, id: ObjectId) {
    let ObjectKind::PromiseCombinatorState(state) = &mut vm.get_object_mut(id).kind else {
        unreachable!()
    };
    state.remaining -= 1;
    // PerformPromiseRace (§27.5.4.5.1) returns the pending capability at
    // exhaustion. Only its resolving functions can choose a winner.
    if state.remaining != 0 || state.settled || state.kind == CombinatorKind::Race {
        return;
    }
    state.settled = true;
    let result = state.result;
    let reject = state.kind == CombinatorKind::Any;
    let values = std::mem::take(&mut state.values);
    let output = if reject {
        build_aggregate_error(vm, values)
    } else {
        JsValue::Object(vm.create_array_object(values))
    };
    let _ = settle_promise(vm, result, reject, output);
}

/// Build a `{status: ..., value|reason: ...}` result object used by
/// `Promise.allSettled`.
fn make_settled_entry(vm: &mut VmInner, fulfilled: bool, value: JsValue) -> JsValue {
    let obj = vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.object_prototype,
        extensible: true,
    });
    let (status_sid, payload_sid) = if fulfilled {
        (vm.well_known.fulfilled, vm.well_known.value)
    } else {
        (vm.well_known.rejected, vm.well_known.reason)
    };
    vm.define_shaped_property(
        obj,
        PropertyKey::String(vm.well_known.status),
        PropertyValue::Data(JsValue::String(status_sid)),
        PropertyAttrs::DATA,
    );
    vm.define_shaped_property(
        obj,
        PropertyKey::String(payload_sid),
        PropertyValue::Data(value),
        PropertyAttrs::DATA,
    );
    JsValue::Object(obj)
}

/// Build an `AggregateError` for `Promise.any` when every input rejects.
/// Uses the spec-correct prototype chain (AggregateError.prototype →
/// Error.prototype → Object.prototype) so `instanceof Error` and
/// `instanceof AggregateError` both hold.  The shape kind remains
/// `Ordinary` (mirroring what `new AggregateError(…)` produces via the
/// constructor path) — the "is an error" identity is carried by the
/// prototype chain, not by `ObjectKind::Error`.
fn build_aggregate_error(vm: &mut VmInner, errors: Vec<JsValue>) -> JsValue {
    let obj = vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.aggregate_error_prototype.or(vm.error_prototype),
        extensible: true,
    });
    // Root `obj` on the VM stack while subsequent allocations run —
    // `create_array_object` below can trip GC if the threshold has
    // been bumping over recent allocations (e.g. after Promise.any over
    // many rejected inputs), and `obj` is otherwise only held in this
    // Rust local.
    vm.stack.push(JsValue::Object(obj));
    // Both zero-count branches of PerformPromiseAny (§27.5.4.3.1) create an
    // AggregateError and define its own `errors`. Its `name` is inherited.
    // The VM adds an own `name` here; NativeError E2 owns the correction
    // (`#11-vm-native-error-prototypes`).
    let name_val = JsValue::String(vm.well_known.aggregate_error);
    vm.define_shaped_property(
        obj,
        PropertyKey::String(vm.well_known.name),
        PropertyValue::Data(name_val),
        PropertyAttrs::METHOD,
    );
    // The diagnostic text is VM-defined.
    let message_val = JsValue::String(vm.strings.intern("All promises were rejected"));
    vm.define_shaped_property(
        obj,
        PropertyKey::String(vm.well_known.message),
        PropertyValue::Data(message_val),
        PropertyAttrs::METHOD,
    );
    let errors_arr = vm.create_array_object(errors);
    // PerformPromiseAny (ECMA-262 §27.5.4.3.1) defines an own, writable,
    // non-enumerable, configurable `errors` property when iterator exhaustion
    // or a rejection handler brings the remaining count to zero.
    vm.define_shaped_property(
        obj,
        PropertyKey::String(vm.well_known.errors),
        PropertyValue::Data(JsValue::Object(errors_arr)),
        PropertyAttrs::METHOD,
    );
    vm.stack.pop();
    JsValue::Object(obj)
}

/// ECMA-262 §27.5.4. Each combinator returns its promise even on an
/// abrupt iterator step. Closing on abrupt per-item work belongs to 9db.
fn run_combinator(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    kind: CombinatorKind,
) -> Result<JsValue, VmError> {
    let iterable = args.first().copied().unwrap_or(JsValue::Undefined);
    let result = create_promise(ctx.vm);
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(JsValue::Object(result));
    if let Err(error) = iterate(&mut roots, iterable, kind, result) {
        let reason = roots.vm_error_to_thrown(&error);
        settle_promise(&mut roots, result, true, reason)?;
    }
    Ok(JsValue::Object(result))
}

fn iterate(
    vm: &mut VmInner,
    iterable: JsValue,
    kind: CombinatorKind,
    result: ObjectId,
) -> Result<(), VmError> {
    use PromiseCombinatorStep as Step;
    let iterator = vm
        .resolve_iterator(iterable)?
        .ok_or_else(|| VmError::type_error("Promise combinator input is not iterable"))?;
    let (mut roots, next) = vm.root_iterator(iterator)?;
    let state = alloc_combinator_state(&mut roots, kind, result);
    roots.stack.push(JsValue::Object(state));
    let (resolve, reject) = create_resolver_pair(&mut roots, result);
    roots
        .stack
        .extend([JsValue::Object(resolve), JsValue::Object(reject)]);
    let mut index = 0u32;
    while let Some(item) = roots.iter_next_with_method(iterator, next)? {
        if index as usize >= super::ops::DENSE_ARRAY_LEN_LIMIT {
            return Err(roots.close_on_throw(
                iterator,
                VmError::range_error("iterable exceeds implementation limit"),
            ));
        }
        let (promise, then) =
            super::natives_promise_resolve::resolve_for_combinator(&mut roots, item)
                .map_err(|e| roots.close_on_throw(iterator, e))?;
        let start = roots.stack.len();
        roots.stack.push(JsValue::Object(promise));
        if let Some(method) = then {
            roots.stack.push(method);
        }
        let ObjectKind::PromiseCombinatorState(data) = &mut roots.get_object_mut(state).kind else {
            unreachable!()
        };
        if kind != CombinatorKind::Race {
            data.values.push(JsValue::Empty);
            data.remaining += 1;
        }
        let fulfill = match kind {
            CombinatorKind::All => alloc_step(&mut roots, Step::AllFulfill { state, index }),
            CombinatorKind::AllSettled => {
                alloc_step(&mut roots, Step::AllSettledFulfill { state, index })
            }
            CombinatorKind::Any | CombinatorKind::Race => resolve,
        };
        // Shared resolving functions are rooted for the entire loop.
        // Each fresh element step needs its own root until subscription.
        if fulfill != resolve {
            roots.stack.push(JsValue::Object(fulfill));
        }
        let reject_step = match kind {
            CombinatorKind::Any => alloc_step(&mut roots, Step::AnyReject { state, index }),
            CombinatorKind::AllSettled => {
                alloc_step(&mut roots, Step::AllSettledReject { state, index })
            }
            CombinatorKind::All | CombinatorKind::Race => reject,
        };

        if reject_step != reject {
            roots.stack.push(JsValue::Object(reject_step));
        }
        subscribe(&mut roots, promise, then, fulfill, reject_step, result)
            .map_err(|e| roots.close_on_throw(iterator, e))?;
        roots.stack.truncate(start);
        index += 1;
    }
    finish_one(&mut roots, state);
    Ok(())
}

/// Invoke nextPromise.then before advancing the iterator. Keep the
/// intrinsic subscription internal so failures still target the owner.
#[inline]
fn subscribe(
    vm: &mut VmInner,
    promise: ObjectId,
    then: Option<JsValue>,
    fulfill: ObjectId,
    reject: ObjectId,
    result: ObjectId,
) -> Result<(), VmError> {
    let internal = ReactionTarget::Internal(ReactionOwner::Promise(result));
    let Some(then) = then else {
        return then_impl_internal(vm, promise, Some(fulfill), Some(reject), internal);
    };
    if Some(then) != vm.promise_then.map(JsValue::Object) {
        vm.call_value(
            then,
            JsValue::Object(promise),
            &[JsValue::Object(fulfill), JsValue::Object(reject)],
        )?;
        return Ok(());
    }
    // The then lookup may itself have replaced @@species. Only the
    // intrinsic discarded child can use the internal owner directly.
    let ctor = super::natives_promise_capability::species(vm, promise)?;
    let target = if Some(ctor) == vm.promise_constructor {
        internal
    } else {
        super::natives_promise_capability::capability(vm, ctor, Some(result))?.1
    };
    then_impl_internal(vm, promise, Some(fulfill), Some(reject), target)
}

// ---------------------------------------------------------------------------
// finally
// ---------------------------------------------------------------------------

/// For a callable onFinally, Promise.prototype.finally (§27.5.5.3 step 6)
/// passes its normal return to PromiseResolve and invokes the resulting promise’s
/// `then`. The VM discards the return, so a returned rejected promise cannot
/// replace the original outcome. Receiver: VM P4 slice-plan row 9da
/// (`#11-vm-builtin-prototype-static-sweep`).
pub(super) fn run_finally_step(
    vm: &mut VmInner,
    on_finally: ObjectId,
    is_reject: bool,
    value: JsValue,
) -> Result<JsValue, VmError> {
    vm.call(on_finally, JsValue::Undefined, &[])?;
    if is_reject {
        // Re-throw so the promise reaction rejects the derived capability
        // with the original reason.
        Err(VmError::throw(value))
    } else {
        Ok(value)
    }
}

// ---------------------------------------------------------------------------
// Native entry points
// ---------------------------------------------------------------------------

/// `Promise.all(iterable)` — §27.5.4.1
pub(super) fn native_promise_all(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    run_combinator(ctx, args, CombinatorKind::All)
}

/// `Promise.allSettled(iterable)` — §27.5.4.2
pub(super) fn native_promise_all_settled(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    run_combinator(ctx, args, CombinatorKind::AllSettled)
}

/// `Promise.race(iterable)` — §27.5.4.5
pub(super) fn native_promise_race(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    run_combinator(ctx, args, CombinatorKind::Race)
}

/// `Promise.any(iterable)` — §27.5.4.3
pub(super) fn native_promise_any(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    run_combinator(ctx, args, CombinatorKind::Any)
}

/// `Promise.prototype.finally(onFinally)` — §27.5.5.3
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
    if !matches!(ctx.get_object(src).kind, ObjectKind::Promise(_)) {
        return Err(VmError::type_error(
            "Promise.prototype.finally called on non-Promise",
        ));
    }
    let on_finally = match args.first().copied() {
        Some(JsValue::Object(id)) if ctx.get_object(id).kind.is_callable() => Some(id),
        _ => None,
    };

    // Short-circuit: if onFinally isn't callable, finally is a pure
    // passthrough — `then(undefined, undefined)` already propagates in
    // then_impl.
    let Some(on_finally) = on_finally else {
        return then_impl(ctx.vm, src, None, None);
    };

    let proto = ctx.vm.function_prototype;
    let fulfill_step = ctx.vm.alloc_object(Object {
        kind: ObjectKind::PromiseFinallyStep {
            on_finally,
            is_reject: false,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    let reject_step = ctx.vm.alloc_object(Object {
        kind: ObjectKind::PromiseFinallyStep {
            on_finally,
            is_reject: true,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    then_impl(ctx.vm, src, Some(fulfill_step), Some(reject_step))
}
