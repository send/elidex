//! ECMA-262 §§7.4.4, 14.7.5.7 and 27.1.5. The compiler emits Await
//! explicitly so the frame owns every live operand across a suspension.
use super::coerce::{to_boolean, to_object};
use super::dispatch_iter::CloseCompletion;
use super::natives_promise::{create_promise, settle_promise};
use super::natives_promise_reaction::then_impl_internal;
use super::natives_promise_resolve::promise_resolve;
use super::shape::ROOT_SHAPE;
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    ReactionTarget, VmError,
};
use super::VmInner;
use crate::bytecode::opcode::Op;

impl VmInner {
    /// §7.4.4. GetMethod uses the original receiver even for primitives.
    fn acquire_async_iterator(&mut self, input: JsValue) -> Result<ObjectId, VmError> {
        let mut scope = self.push_stack_scope();
        scope.stack.push(input);
        let id = to_object(&mut scope, input)?;
        scope.stack.push(JsValue::Object(id));
        let symbols = [
            scope.well_known_symbols.async_iterator,
            scope.well_known_symbols.iterator,
        ];
        for symbol in symbols {
            let Some(prop) = scope.lookup_property(id, PropertyKey::Symbol(symbol))? else {
                continue;
            };
            let method = scope.resolve_property(prop, input)?;
            if method.is_nullish() {
                continue;
            }
            scope.stack.push(method);
            let iterator = scope.call_value(method, input, &[])?;
            let record = scope.new_iterator_record(iterator)?;
            if symbol == scope.well_known_symbols.async_iterator {
                return Ok(record);
            }
            scope.stack.push(JsValue::Object(record));
            let prototype = scope.async_from_sync_prototype;
            let adapter = scope.alloc_object(Object {
                kind: ObjectKind::AsyncFromSync { record },
                storage: PropertyStorage::shaped(ROOT_SHAPE),
                prototype,
                extensible: true,
            });
            return scope.new_iterator_record(JsValue::Object(adapter));
        }
        Err(VmError::type_error("value is not async iterable"))
    }

    pub(super) fn async_iterator_op(&mut self, op: Op) -> Result<(), VmError> {
        let input = self.pop()?;
        match op {
            Op::GetAsyncIterator => {
                let record = self.acquire_async_iterator(input)?;
                self.stack.push(JsValue::Object(record));
            }
            Op::AsyncIteratorNext => {
                let (iterator, next, _) = self.record_parts(input)?;
                let result = self.call_value(next, iterator, &[])?;
                self.stack.push(result);
            }
            Op::UnpackAsyncStep => {
                let (done, value) = self.read_iterator_result(input, false)?;
                if !done {
                    self.stack.push(value);
                }
                self.stack.push(JsValue::Boolean(done));
            }
            Op::AsyncIteratorReturn => {
                let (iterator, _, _) = self.record_parts(input)?;
                let result =
                    self.call_iterator_method(iterator, self.well_known.return_str, &[])?;
                if let Some(value) = result {
                    self.stack.push(value);
                }
                self.stack.push(JsValue::Boolean(result.is_some()));
            }
            Op::CheckIteratorReturn => {
                if !matches!(input, JsValue::Object(_)) {
                    return Err(VmError::type_error(
                        "iterator.return() must return an object",
                    ));
                }
            }
            _ => unreachable!("async iterator opcode"),
        }
        Ok(())
    }

    /// §27.1.5.4 reads value even on exhaustion. §14.7.5.7 stops at done.
    fn read_iterator_result(
        &mut self,
        result: JsValue,
        read_on_done: bool,
    ) -> Result<(bool, JsValue), VmError> {
        let JsValue::Object(id) = result else {
            return Err(VmError::type_error("iterator result must be an object"));
        };
        let mut scope = self.push_stack_scope();
        scope.stack.push(result);
        let done_key = PropertyKey::String(scope.well_known.done);
        let done = scope.get_property_value(id, done_key)?;
        let done = to_boolean(&scope, done);
        let value = if read_on_done || !done {
            let key = PropertyKey::String(scope.well_known.value);
            scope.get_property_value(id, key)?
        } else {
            JsValue::Undefined
        };
        Ok((done, value))
    }

    fn adapter_reaction(&mut self, kind: ObjectKind) -> ObjectId {
        self.alloc_object(Object {
            kind,
            storage: PropertyStorage::shaped(ROOT_SHAPE),
            prototype: self.function_prototype,
            extensible: true,
        })
    }

    /// §27.1.5.2.1–3. Native calls keep GC disabled while the capability
    /// and its closures are being constructed.
    fn adapter_call(
        &mut self,
        this: JsValue,
        args: &[JsValue],
        method: AdapterMethod,
        capability: ObjectId,
    ) -> Result<(), VmError> {
        let JsValue::Object(id) = this else {
            return Err(VmError::type_error("invalid async adapter"));
        };
        let ObjectKind::AsyncFromSync { record } = self.get_object(id).kind else {
            return Err(VmError::type_error("invalid async adapter"));
        };
        let (iterator, next, _) = self.record_parts(JsValue::Object(record))?;
        let args = &args[..args.len().min(1)];
        let result = match method {
            AdapterMethod::Next => self.call_value(next, iterator, args)?,
            AdapterMethod::Return => {
                let Some(result) =
                    self.call_iterator_method(iterator, self.well_known.return_str, args)?
                else {
                    let value = args.first().copied().unwrap_or(JsValue::Undefined);
                    let done = self.create_iter_result(value, true);
                    settle_promise(self, capability, false, JsValue::Object(done))?;
                    return Ok(());
                };
                result
            }
            AdapterMethod::Throw => {
                let Some(result) =
                    self.call_iterator_method(iterator, self.well_known.throw_str, args)?
                else {
                    self.iter_close(iterator, CloseCompletion::NonThrow)?;
                    return Err(VmError::type_error("iterator has no throw method"));
                };
                result
            }
        };
        // §27.1.5.4 steps 2–8 run synchronously. Only the reactions
        // repackage a fulfillment or close after a rejected value.
        let (done, value) = self.read_iterator_result(result, true)?;
        let close = !done && !matches!(method, AdapterMethod::Return);
        let mut scope = self.push_stack_scope();
        scope.stack.push(iterator);
        let promise = match promise_resolve(&mut scope, value) {
            Ok(id) => id,
            Err(error) if close => return Err(scope.close_on_throw(iterator, error)),
            Err(error) => return Err(error),
        };
        scope.stack.push(JsValue::Object(promise));
        let unwrap = scope.adapter_reaction(ObjectKind::AsyncUnwrap { done });
        scope.stack.push(JsValue::Object(unwrap));
        let reject =
            close.then(|| scope.adapter_reaction(ObjectKind::AsyncRejectClose { iterator }));
        then_impl_internal(
            &mut scope,
            promise,
            Some(unwrap),
            reject,
            ReactionTarget::Capability(capability),
        )
    }
}

#[derive(Clone, Copy)]
enum AdapterMethod {
    Next,
    Return,
    Throw,
}

fn adapter(
    vm: &mut VmInner,
    this: JsValue,
    args: &[JsValue],
    method: AdapterMethod,
) -> Result<JsValue, VmError> {
    let capability = create_promise(vm);
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(capability));
    let vm = &mut *scope;
    if let Err(error) = vm.adapter_call(this, args, method, capability) {
        if error.is_resource_limit() {
            return Err(error);
        }
        let reason = vm.vm_error_to_thrown(&error);
        settle_promise(vm, capability, true, reason)?;
    }
    Ok(JsValue::Object(capability))
}

pub(super) fn adapter_next(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    adapter(ctx.vm, this, args, AdapterMethod::Next)
}

pub(super) fn adapter_return(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    adapter(ctx.vm, this, args, AdapterMethod::Return)
}

pub(super) fn adapter_throw(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    adapter(ctx.vm, this, args, AdapterMethod::Throw)
}
