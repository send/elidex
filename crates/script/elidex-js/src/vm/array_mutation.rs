//! ECMA-262 §23.1.3. Capture length once, then perform each observable
//! property operation on the live receiver, including the final length Set.
use super::array_like::{arg, copy, copy_replacing, nonnegative, number, result_array, Method};
use super::value::{JsValue, NativeContext, ObjectId, VmError};
use super::{coerce, VmInner};

type Output = Result<JsValue, VmError>;
const MAX_LENGTH: u64 = 9_007_199_254_740_991;

fn relative(ctx: &mut NativeContext<'_>, v: JsValue, len: u64) -> Result<u64, VmError> {
    #[allow(clippy::cast_precision_loss)]
    Ok(nonnegative(coerce::relative_index_f64(
        ctx.to_number(v)?,
        len as f64,
    )))
}

fn total(len: u64, items: &[JsValue]) -> Result<u64, VmError> {
    let n = len + items.len() as u64;
    if n > MAX_LENGTH {
        return Err(VmError::type_error(
            "Array-like length exceeds the safe integer limit",
        ));
    }
    Ok(n)
}

// The caller roots the receiver. A getter result may have no other owner
// while a setter executes, even if it originally came from this same object.
pub(super) fn set_index(vm: &mut VmInner, id: ObjectId, i: u64, v: JsValue) -> Result<(), VmError> {
    let mut roots = vm.push_stack_scope();
    roots.stack.push(v);
    roots.set_element(JsValue::Object(id), number(i), v)
}

pub(super) fn delete_index_or_throw(vm: &mut VmInner, id: ObjectId, i: u64) -> Result<(), VmError> {
    let deleted = if let Some(ok) = vm.try_delete_array_slot(id, i) {
        ok
    } else {
        let key = vm.make_property_key(number(i))?;
        vm.try_delete_property(id, key)?
    };
    if !deleted {
        return Err(VmError::type_error("Cannot delete indexed property"));
    }
    Ok(())
}

fn store(vm: &mut VmInner, id: ObjectId, i: u64, value: Option<JsValue>) -> Result<(), VmError> {
    match value {
        Some(v) => set_index(vm, id, i, v),
        None => delete_index_or_throw(vm, id, i),
    }
}

// §23.1.3.4, .27, .31, .37. Splice and unshift also move in the
// specified direction when the ranges do not overlap.
fn move_indices(
    vm: &mut VmInner,
    id: ObjectId,
    len: u64,
    from: u64,
    to: u64,
    mut count: u64,
    backwards: bool,
) -> Result<(), VmError> {
    if count == 0 {
        return Ok(());
    }
    // Rightward moves can grow the array. Perform those Sets
    // observably, then recheck the whole remaining range, including any
    // intervening holes, before copying. No slice spans the setter.
    let expected = len.max(to + count);
    while backwards && to + count > len {
        count -= 1;
        let v = vm.get_present_index(id, number(from + count))?;
        store(vm, id, to + count, v)?;
        if count == 0 {
            return Ok(());
        }
    }
    let base = from.min(to);
    let range = base..from.max(to) + count;
    if let (Ok(src), Ok(dst), Ok(n)) = (
        usize::try_from(from - base),
        usize::try_from(to - base),
        usize::try_from(count),
    ) {
        if try_dense_mutation(vm, id, expected, range, |a| {
            a.copy_within(src..src + n, dst);
        }) {
            return Ok(());
        }
    }

    for k in 0..count {
        let offset = if backwards { count - 1 - k } else { k };
        let value = vm.get_present_index(id, number(from + offset))?;
        store(vm, id, to + offset, value)?;
    }
    Ok(())
}

fn set_length(vm: &mut VmInner, id: ObjectId, len: u64) -> Result<(), VmError> {
    if vm.array_length_descriptor(id).is_some() {
        let n = usize::try_from(len).map_err(|_| VmError::range_error("Invalid array length"))?;
        return vm.array_set_length(id, super::array_length::LengthWrite::Resize(n));
    }
    vm.set_element(
        JsValue::Object(id),
        JsValue::String(vm.well_known.length),
        number(len),
    )
}

fn place(
    vm: &mut VmInner,
    id: ObjectId,
    start: u64,
    items: &[JsValue],
    new_len: u64,
) -> Result<(), VmError> {
    for (i, &v) in items.iter().enumerate() {
        set_index(vm, id, start + i as u64, v)?;
    }
    set_length(vm, id, new_len)
}

fn take_end(vm: &mut VmInner, id: ObjectId, len: u64, shift: bool) -> Output {
    let Some(last) = len.checked_sub(1) else {
        set_length(vm, id, 0)?;
        return Ok(JsValue::Undefined);
    };
    let mut value = JsValue::Undefined;
    let start = if shift { 0 } else { last };
    if try_dense_mutation(vm, id, len, start..len, |slots| {
        value = slots[0];
        slots.copy_within(1.., 0);
    }) {
        delete_index_or_throw(vm, id, last)?;
        set_length(vm, id, last)?;
        return Ok(value);
    }
    let value = vm.get_element(JsValue::Object(id), number(start))?;
    vm.stack.push(value);
    if shift {
        move_indices(vm, id, len, 1, 0, last, false)?;
    }
    delete_index_or_throw(vm, id, last)?;
    set_length(vm, id, last)?;
    Ok(value)
}

pub(super) fn try_dense_mutation(
    vm: &mut VmInner,
    id: ObjectId,
    len: u64,
    range: std::ops::Range<u64>,
    op: impl FnOnce(&mut [JsValue]),
) -> bool {
    vm.get_object(id).extensible && vm.with_dense_range(id, len, range, op)
}

fn reverse(vm: &mut VmInner, id: ObjectId, len: u64) -> Result<(), VmError> {
    if try_dense_mutation(vm, id, len, 0..len, <[JsValue]>::reverse) {
        return Ok(());
    }
    for lower in 0..len / 2 {
        let upper = len - lower - 1;
        let mut roots = vm.push_stack_scope();
        let lo = roots.get_present_index(id, number(lower))?;
        roots.stack.extend(lo);
        let hi = roots.get_present_index(id, number(upper))?;
        roots.stack.extend(hi);
        // When only the upper property exists, Set precedes Delete.
        // With only the lower property, Delete precedes Set.
        if lo.is_some() || hi.is_some() {
            store(&mut roots, id, lower, hi)?;
            store(&mut roots, id, upper, lo)?;
        }
    }
    Ok(())
}

fn splice(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    method: Method,
) -> Output {
    let start = relative(ctx, arg(args, 0), len)?;
    let count = match args.len() {
        0 => 0,
        1 => len - start,
        _ => nonnegative(coerce::to_integer_or_infinity(ctx.to_number(args[1])?)).min(len - start),
    };
    let items = args.get(2..).unwrap_or_default();
    let new_len = total(len - count, items)?;
    if method == Method::ToSpliced {
        return copy_replacing(ctx, id, len, start..start + count, items);
    }
    let out = result_array(ctx, count)?;
    copy(ctx, id, start..start + count, out)?;
    if new_len != len {
        move_indices(
            ctx.vm,
            id,
            len,
            start + count,
            start + items.len() as u64,
            len - start - count,
            new_len > len,
        )?;
        for i in (new_len..len).rev() {
            delete_index_or_throw(ctx.vm, id, i)?;
        }
    }
    place(ctx.vm, id, start, items, new_len)?;
    Ok(out)
}

fn fill_or_copy(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    fill: bool,
) -> Result<(), VmError> {
    let first = arg(args, 0);
    let to = if fill { 0 } else { relative(ctx, first, len)? };
    let from = relative(ctx, arg(args, 1), len)?;
    let end = match arg(args, 2) {
        JsValue::Undefined => len,
        v => relative(ctx, v, len)?,
    };
    if end <= from {
        return Ok(());
    }
    if fill {
        if !try_dense_mutation(ctx.vm, id, len, from..end, |a| a.fill(first)) {
            for i in from..end {
                set_index(ctx.vm, id, i, first)?;
            }
        }
    } else {
        let count = (end - from).min(len - to);
        move_indices(
            ctx.vm,
            id,
            len,
            from,
            to,
            count,
            from < to && to < from + count,
        )?;
    }
    Ok(())
}

pub(super) fn apply(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    method: Method,
) -> Output {
    match method {
        Method::Pop | Method::Shift => return take_end(ctx.vm, id, len, method == Method::Shift),
        Method::Push | Method::Unshift => {
            let n = total(len, args)?;
            let front = method == Method::Unshift;
            if front && !args.is_empty() {
                move_indices(ctx.vm, id, len, 0, args.len() as u64, len, true)?;
            }
            place(ctx.vm, id, if front { 0 } else { len }, args, n)?;
            return Ok(number(n));
        }
        Method::Reverse => reverse(ctx.vm, id, len)?,
        Method::Splice | Method::ToSpliced => return splice(ctx, id, len, args, method),
        Method::Fill | Method::CopyWithin => {
            fill_or_copy(ctx, id, len, args, method == Method::Fill)?;
        }
        _ => unreachable!(),
    }
    Ok(JsValue::Object(id))
}
