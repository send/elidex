//! ECMA-262 §23.1.3.30 Array.prototype.sort and §23.1.3.30.1
//! SortIndexedProperties. Comparisons may throw or mutate the receiver.
use super::array_like::{append, boxed, length, number, result_array};
use super::array_mutation::{delete_index_or_throw, set_index, try_dense_mutation};
use super::value::{JsValue, NativeContext, ObjectId, VmError};

// Every pass doubles the run size. Take the left value on ties, including
// NaN. Even an inconsistent comparator consumes one element per comparison.
fn stable_merge_sort<T: Copy>(
    values: &mut [T],
    mut greater: impl FnMut(T, T) -> Result<bool, VmError>,
) -> Result<(), VmError> {
    let mut scratch = Vec::new();
    let mut width = 1;
    while width < values.len() {
        for run in values.chunks_mut(2 * width) {
            if run.len() <= width {
                break;
            }
            let (left, right) = run.split_at(width);
            let (mut i, mut j) = (0, 0);
            scratch.clear();
            while i < left.len() && j < right.len() {
                if greater(left[i], right[j])? {
                    scratch.push(right[j]);
                    j += 1;
                } else {
                    scratch.push(left[i]);
                    i += 1;
                }
            }
            scratch.extend_from_slice(&left[i..]);
            scratch.extend_from_slice(&right[j..]);
            run.copy_from_slice(&scratch);
        }
        width *= 2;
    }
    Ok(())
}

// The Array and TypedArray callback branches both call with undefined
// this and use ToNumber on the result. The caller owns the snapshot roots.
pub(super) fn sort_by_callback(
    ctx: &mut NativeContext<'_>,
    values: &mut [JsValue],
    callback: ObjectId,
) -> Result<(), VmError> {
    stable_merge_sort(values, |a, b| {
        let result = ctx.call_function(callback, JsValue::Undefined, &[a, b])?;
        let mut scope = ctx.vm.push_stack_scope();
        scope.stack.push(result);
        Ok(super::coerce::to_number(&mut scope, result)? > 0.0)
    })
}

// §23.1.3.30.2 CompareArrayElements. Object conversion runs script
// each time. Symbol conversion throws only if a comparison reaches it.
fn sort_by_string(ctx: &mut NativeContext<'_>, values: &mut [JsValue]) -> Result<(), VmError> {
    if values.len() < 2 {
        return Ok(());
    }
    // With no observable or throwing conversions we can use the standard
    // stable sort, which also takes advantage of already ordered runs.
    if !values
        .iter()
        .any(|v| matches!(v, JsValue::Object(_) | JsValue::Symbol(_)))
    {
        let mut keyed = Vec::with_capacity(values.len());
        for &v in values.iter() {
            keyed.push((ctx.to_string_val(v)?, v));
        }
        keyed.sort_by(|a, b| ctx.get_u16(a.0).cmp(ctx.get_u16(b.0)));
        for (dst, (_, v)) in values.iter_mut().zip(keyed) {
            *dst = v;
        }
        return Ok(());
    }
    let mut keyed = Vec::with_capacity(values.len());
    for &v in values.iter() {
        let key = match v {
            JsValue::Object(_) | JsValue::Symbol(_) => None,
            _ => Some(ctx.to_string_val(v)?),
        };
        keyed.push((v, key));
    }
    stable_merge_sort(&mut keyed, |(a, x), (b, y)| {
        let x = match x {
            Some(k) => k,
            None => ctx.to_string_val(a)?,
        };
        let y = match y {
            Some(k) => k,
            None => ctx.to_string_val(b)?,
        };
        Ok(ctx.get_u16(x) > ctx.get_u16(y))
    })?;
    for (dst, (v, _)) in values.iter_mut().zip(keyed) {
        *dst = v;
    }
    Ok(())
}

pub(super) fn native_array_sort<const COPY: bool>(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let comparator = match args.first().copied().unwrap_or(JsValue::Undefined) {
        JsValue::Undefined => None,
        JsValue::Object(id) if ctx.get_object(id).kind.is_callable() => Some(id),
        _ => return Err(VmError::type_error("compareFn is not a function")),
    };
    boxed(ctx, this, |ctx, id| {
        ctx.vm.stack.extend_from_slice(args);
        let len = length(ctx.vm, id)?;
        // §23.1.3.34. ArrayCreate precedes the first indexed Get.
        let out = if COPY {
            Some(result_array(ctx, len)?)
        } else {
            None
        };
        let mut values = Vec::new();
        let mut undefined = 0_u64;
        // A later getter can remove a previously collected value. Keep
        // the entire snapshot alive through the final observable Set.
        for i in 0..len {
            let item = if COPY {
                Some(ctx.vm.get_element(JsValue::Object(id), number(i))?)
            } else {
                ctx.vm.get_present_index(id, number(i))?
            };
            match item {
                None => {}
                Some(JsValue::Undefined) => undefined += 1,
                Some(v) => {
                    ctx.vm.stack.push(v);
                    values.push(v);
                }
            }
        }
        if let Some(callback) = comparator {
            sort_by_callback(ctx, &mut values, callback)?;
        } else {
            sort_by_string(ctx, &mut values)?;
        }
        if let Some(out) = out {
            for v in values {
                append(ctx, out, v)?;
            }
            for _ in 0..undefined {
                append(ctx, out, JsValue::Undefined)?;
            }
            return Ok(out);
        }
        let present = values.len() as u64;
        // Calls above may change the length or install an indexed setter.
        if present + undefined == len
            && try_dense_mutation(ctx.vm, id, len, 0..len, |a| {
                let (defined, rest) = a.split_at_mut(values.len());
                defined.copy_from_slice(&values);
                rest.fill(JsValue::Undefined);
            })
        {
            return Ok(JsValue::Object(id));
        }
        for (i, v) in values.into_iter().enumerate() {
            set_index(ctx.vm, id, i as u64, v)?;
        }
        for i in present..present + undefined {
            set_index(ctx.vm, id, i, JsValue::Undefined)?;
        }
        for i in present + undefined..len {
            delete_index_or_throw(ctx.vm, id, i)?;
        }
        Ok(JsValue::Object(id))
    })
}
