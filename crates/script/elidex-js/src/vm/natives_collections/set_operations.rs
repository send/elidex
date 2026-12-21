//! ECMA-262 §24.2.4. Set operations on a Set and a set-like object.
use super::super::coerce;
use super::{receiver, Brand, JsValue, PropertyKey, VmError, VmInner};

struct SetRecord {
    size: f64,
    has: JsValue,
    keys: JsValue,
}

// ECMA-262 §24.2.1.2 GetSetRecord. Keep both methods rooted in the
// caller's scope even when the next getter removes the previous method.
fn get_set_record(vm: &mut VmInner, other: JsValue) -> Result<SetRecord, VmError> {
    let JsValue::Object(id) = other else {
        return Err(VmError::type_error("Expected a set-like object"));
    };
    let raw = vm.get_property_value(id, PropertyKey::String(vm.well_known.size))?;
    vm.stack.push(raw);
    let number = coerce::to_number(vm, raw)?;
    if number.is_nan() {
        return Err(VmError::type_error("Set-like size is NaN"));
    }
    let size = coerce::to_integer_or_infinity(number);
    if size < 0.0 {
        return Err(VmError::range_error("Negative set-like size"));
    }
    let method = |vm: &mut VmInner, key| {
        let value = vm.get_property_value(id, PropertyKey::String(key))?;
        if !matches!(value, JsValue::Object(obj) if vm.get_object(obj).kind.is_callable()) {
            return Err(VmError::type_error("Expected a callable set-like method"));
        }
        vm.stack.push(value);
        Ok(value)
    };
    let has = method(vm, vm.well_known.has)?;
    let keys = method(vm, vm.well_known.keys)?;
    Ok(SetRecord { size, has, keys })
}

fn copy_entries(vm: &mut VmInner, this: JsValue, result: JsValue) -> Result<(), VmError> {
    let mut cursor = 0;
    while let Some((key, _)) = receiver::<false>(vm, this)?.advance(&mut cursor) {
        vm.insert_keyed_entry(result, key, None)?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    Difference,
    Intersection,
    SymmetricDifference,
    Union,
}

impl Operation {
    pub(super) fn apply(
        self,
        vm: &mut VmInner,
        this: JsValue,
        other: JsValue,
    ) -> Result<JsValue, VmError> {
        receiver::<false>(vm, this)?;
        let mut frame = vm.push_stack_scope();
        frame.stack.extend([this, other]);
        let record = get_set_record(&mut frame, other)?;
        let proto = frame.set_prototype;
        let result = JsValue::Object(frame.alloc_keyed_collection(Brand::Set, proto));
        frame.stack.push(result);

        // §24.2.4.5 copies before either observable call. §24.2.4.9
        // instead follows receiver mutations during calls to has.
        if self == Self::Difference {
            copy_entries(&mut frame, this, result)?;
        }
        #[allow(clippy::cast_precision_loss)] // Collection limit is below 2^53.
        let size = receiver::<false>(&mut frame, this)?.len() as f64;
        if matches!(self, Self::Difference | Self::Intersection) && size <= record.size {
            let source = if self == Self::Difference {
                result
            } else {
                this
            };
            let mut cursor = 0;
            while let Some((key, _)) = receiver::<false>(&mut frame, source)?.advance(&mut cursor) {
                let mut step = frame.push_stack_scope();
                step.stack.push(key);
                let found = step.call_value(record.has, other, &[key])?;
                if coerce::to_boolean(&step, found) {
                    if self == Self::Difference {
                        receiver::<false>(&mut step, result)?.delete(key);
                    } else {
                        step.insert_keyed_entry(result, key, None)?;
                    }
                }
            }
            return Ok(result);
        }

        let iter = frame.call_value(record.keys, other, &[])?;
        let (mut roots, next) = frame.root_iterator(iter)?;
        // §§24.2.4.15–16 copy after GetIteratorFromMethod captures next.
        if matches!(self, Self::SymmetricDifference | Self::Union) {
            copy_entries(&mut roots, this, result)?;
        }
        while let Some(key) = roots.iter_next_with_method(iter, next)? {
            let insert = match self {
                Self::Difference => false,
                Self::Intersection => {
                    if !receiver::<false>(&mut roots, this)?.has(key) {
                        continue;
                    }
                    true
                }
                Self::SymmetricDifference => !receiver::<false>(&mut roots, this)?.has(key),
                Self::Union => true,
            };
            if insert {
                roots.insert_keyed_entry(result, key, None)?;
            } else {
                receiver::<false>(&mut roots, result)?.delete(key);
            }
        }
        Ok(result)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Predicate {
    DisjointFrom,
    SubsetOf,
    SupersetOf,
}

impl Predicate {
    /// ECMA-262 §§24.2.4.10–12. A subset probes other.has, a superset
    /// consumes other.keys, and disjointness iterates the smaller side.
    pub(super) fn apply(
        self,
        vm: &mut VmInner,
        this: JsValue,
        other: JsValue,
    ) -> Result<JsValue, VmError> {
        receiver::<false>(vm, this)?;
        let mut frame = vm.push_stack_scope();
        frame.stack.extend([this, other]);
        let record = get_set_record(&mut frame, other)?;
        #[allow(clippy::cast_precision_loss)] // Collection limit is below 2^53.
        let size = receiver::<false>(&mut frame, this)?.len() as f64;
        let probe_other = match self {
            Self::SubsetOf if size > record.size => return Ok(JsValue::Boolean(false)),
            Self::SupersetOf if size < record.size => return Ok(JsValue::Boolean(false)),
            Self::SubsetOf => true,
            Self::SupersetOf => false,
            Self::DisjointFrom => size <= record.size,
        };
        let expect_member = self != Self::DisjointFrom;
        if probe_other {
            // Re-read the live sequence after each call, including appended entries.
            let mut cursor = 0;
            while let Some((key, _)) = receiver::<false>(&mut frame, this)?.advance(&mut cursor) {
                let mut step = frame.push_stack_scope();
                step.stack.push(key);
                let found = step.call_value(record.has, other, &[key])?;
                if coerce::to_boolean(&step, found) != expect_member {
                    return Ok(JsValue::Boolean(false));
                }
            }
        } else {
            let iter = frame.call_value(record.keys, other, &[])?;
            let (mut roots, next) = frame.root_iterator(iter)?;
            while let Some(key) = roots.iter_next_with_method(iter, next)? {
                if receiver::<false>(&mut roots, this)?.has(key) != expect_member {
                    // §7.4.11 NormalCompletion: a return error replaces false.
                    roots
                        .iter_close(iter, super::super::dispatch_iter::CloseCompletion::NonThrow)?;
                    return Ok(JsValue::Boolean(false));
                }
            }
        }
        Ok(JsValue::Boolean(true))
    }
}
