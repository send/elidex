//! ECMA-262 §§24.1.1.1 and 24.2.2.1. Capture the adder before getting the iterator.
use super::super::value::VmErrorKind;
use super::{JsValue, ObjectId, PropertyKey, VmError, VmInner};

pub(super) fn populate<const MAP: bool>(
    vm: &mut VmInner,
    id: ObjectId,
    input: JsValue,
) -> Result<(), VmError> {
    let mut frame = vm.push_stack_scope();
    let target = JsValue::Object(id);
    frame.stack.extend([target, input]);
    let name = frame.strings.intern(if MAP { "set" } else { "add" });
    let adder = frame.get_property_value(id, PropertyKey::String(name))?;
    if !matches!(adder, JsValue::Object(method) if frame.get_object(method).kind.is_callable()) {
        return Err(VmError::type_error("Collection adder is not callable"));
    }
    frame.stack.push(adder);
    if MAP {
        frame.add_entries_from_iterable(target, input, adder)
    } else {
        drain(&mut frame, input, |vm, item| {
            vm.call_value(adder, target, &[item]).map(|_| ())
        })
    }
}

impl VmInner {
    /// §24.1.1.2 AddEntriesFromIterable. The caller roots target and adder.
    pub(in crate::vm) fn add_entries_from_iterable(
        &mut self,
        target: JsValue,
        input: JsValue,
        adder: JsValue,
    ) -> Result<(), VmError> {
        drain(self, input, |vm, item| {
            if !matches!(item, JsValue::Object(_)) {
                return Err(VmError::type_error("Iterator entry is not an object"));
            }
            let key = vm.get_element(item, JsValue::Number(0.0))?;
            vm.stack.push(key);
            let value = vm.get_element(item, JsValue::Number(1.0))?;
            vm.stack.push(value);
            vm.call_value(adder, target, &[key, value]).map(|_| ())
        })
    }
}

fn drain(
    vm: &mut VmInner,
    input: JsValue,
    mut consume: impl FnMut(&mut VmInner, JsValue) -> Result<(), VmError>,
) -> Result<(), VmError> {
    // §7.3.3 GetV keeps the original primitive as the getter and method receiver.
    let lookup = match input {
        JsValue::Object(id) => Some(id),
        JsValue::Number(_) => vm.number_prototype,
        JsValue::String(_) => vm.string_prototype,
        JsValue::Boolean(_) => vm.boolean_prototype,
        JsValue::BigInt(_) => vm.bigint_prototype,
        JsValue::Symbol(_) => vm.symbol_prototype,
        JsValue::Undefined | JsValue::Null | JsValue::Empty => None,
    };
    let method = vm.lookup_on_proto(
        lookup,
        PropertyKey::Symbol(vm.well_known_symbols.iterator),
        input,
    )?;
    let mut scope = vm.push_stack_scope();
    scope.stack.push(method);
    let iterator = scope.call_value(method, input, &[])?;
    let (mut frame, next) = scope.root_iterator(iterator)?;
    // IteratorStepValue failures propagate directly. Only the consumer closes.
    while let Some(item) = frame.iter_next_with_method(iterator, next)? {
        let mut step = frame.push_stack_scope();
        step.stack.push(item);
        if let Err(error) = consume(&mut step, item) {
            // §7.4.11 steps 5–6. Preserve the original throw through return's
            // getter and call, including when either raises a second exception.
            if let VmErrorKind::ThrowValue(v) = &error.kind {
                step.stack.push(*v);
            }
            let _ = step.iter_close(iterator);
            return Err(error);
        }
    }
    Ok(())
}
