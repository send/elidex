//! ECMA-262 §23.1.3. Array methods read live properties, even
//! when the length was captured before a callback mutated the receiver.

use super::natives_string::append_units;
use super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::{coerce, natives_array, natives_array_hof, VmInner};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Push,
    Pop,
    Shift,
    Unshift,
    Reverse,
    Splice,
    Fill,
    CopyWithin,
    Slice,
    Concat,
    Join,
    IndexOf,
    LastIndexOf,
    Includes,
    ForEach,
    Map,
    Filter,
    Every,
    Some,
    Reduce,
    ReduceRight,
    Find,
    FindIndex,
    FindLast,
    FindLastIndex,
    ToReversed,
    ToSpliced,
    With,
    Flat,
    FlatMap,
    Entries,
    Keys,
    Values,
    ToString,
    ToLocaleString,
}

type Output = Result<JsValue, VmError>;

pub(super) fn arg(args: &[JsValue], i: usize) -> JsValue {
    args.get(i).copied().unwrap_or(JsValue::Undefined)
}

// All indices are safe integers. Keep them independent of pointer width.
#[allow(clippy::cast_precision_loss)]
pub(super) fn number(i: u64) -> JsValue {
    JsValue::Number(i as f64)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn nonnegative(n: f64) -> u64 {
    n.clamp(0.0, 9_007_199_254_740_991.0) as u64
}

/// §7.3.18 LengthOfArrayLike. Use exotic Get, including dataset.length.
pub(super) fn length(vm: &mut VmInner, id: ObjectId) -> Result<u64, VmError> {
    // Array length is an own data property and never invokes script.
    if let Some(len) = vm.get_object(id).kind.array_len() {
        return Ok(len as u64);
    }
    let v = vm.get_element(JsValue::Object(id), JsValue::String(vm.well_known.length))?;
    let mut roots = vm.push_stack_scope();
    roots.stack.push(v);
    Ok(nonnegative(coerce::to_integer_or_infinity(
        coerce::to_number(&mut roots, v)?,
    )))
}

pub(super) fn boxed(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    body: impl FnOnce(&mut NativeContext<'_>, ObjectId) -> Output,
) -> Output {
    let id = coerce::to_object(ctx.vm, this)?;
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(JsValue::Object(id));
    body(&mut NativeContext::new_call(&mut roots), id)
}

pub(super) fn dispatch(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    method: Method,
) -> Output {
    if method == Method::Push {
        if let JsValue::Object(id) = this {
            if let Some(length) = ctx.vm.push_packed(id, args)? {
                return Ok(number(u64::from(length)));
            }
        }
    }
    boxed(ctx, this, |ctx, id| {
        ctx.vm.stack.extend_from_slice(args);
        match method {
            Method::ToString => {
                return natives_array::native_array_to_string(ctx, JsValue::Object(id), args)
            }
            Method::Concat => return concat(ctx, id, args),
            Method::Entries | Method::Keys | Method::Values => {
                let kind = match method {
                    Method::Entries => 2,
                    Method::Keys => 1,
                    _ => 0,
                };
                return Ok(natives_array_hof::array_iterator(ctx, id, kind));
            }
            _ => {}
        }
        let len = length(ctx.vm, id)?;
        match method {
            Method::Push
            | Method::Pop
            | Method::Shift
            | Method::Unshift
            | Method::Reverse
            | Method::Splice
            | Method::ToSpliced
            | Method::Fill
            | Method::CopyWithin => super::array_mutation::apply(ctx, id, len, args, method),
            Method::ToReversed => {
                let out = result_array(ctx, len)?;
                copy_values(ctx, id, (0..len).rev(), out)?;
                Ok(out)
            }
            Method::With => {
                let index = absolute_index(ctx, arg(args, 0), len)?
                    .ok_or_else(|| VmError::range_error("Invalid array index"))?;
                copy_replacing(ctx, id, len, index..index + 1, &[arg(args, 1)])
            }
            Method::Slice => slice(ctx, id, len, args),
            Method::Join | Method::ToLocaleString => {
                join(ctx, id, len, args, method == Method::ToLocaleString)
            }
            Method::IndexOf | Method::LastIndexOf | Method::Includes => {
                search(ctx, id, len, args, method)
            }
            Method::Flat => {
                let depth = match arg(args, 0) {
                    JsValue::Undefined => 1,
                    v => {
                        let n = coerce::to_integer_or_infinity(ctx.to_number(v)?);
                        if n == f64::INFINITY {
                            u64::MAX
                        } else {
                            nonnegative(n)
                        }
                    }
                };
                let result = result_array(ctx, 0)?;
                flatten(ctx, id, len, depth, result)?;
                Ok(result)
            }
            _ => callback(ctx, id, len, args, method),
        }
    })
}

// §23.1.3.1 and §23.1.3.39. An out-of-bounds index yields undefined
// for at and a RangeError for with. Neither clamps it to an endpoint.
#[allow(clippy::cast_precision_loss)]
fn absolute_index(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
    len: u64,
) -> Result<Option<u64>, VmError> {
    let len = len as f64;
    let n = coerce::to_integer_or_infinity(ctx.to_number(value)?);
    let k = if n < 0.0 { len + n } else { n };
    Ok((0.0..len).contains(&k).then(|| nonnegative(k)))
}

pub(super) fn at(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Output {
    boxed(ctx, this, |ctx, id| {
        let len = length(ctx.vm, id)?;
        let Some(k) = absolute_index(ctx, arg(args, 0), len)? else {
            return Ok(JsValue::Undefined);
        };
        ctx.vm.get_element(JsValue::Object(id), number(k))
    })
}

// §23.1.3.33, .35 and .39 perform Get even for a missing property.
// Each hole therefore produces an own value in the new array.
fn copy_values(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    indices: impl Iterator<Item = u64>,
    out: JsValue,
) -> Result<(), VmError> {
    for i in indices {
        let value = ctx.vm.get_element(JsValue::Object(id), number(i))?;
        append(ctx, out, value)?;
    }
    Ok(())
}

// §23.1.3.35 and .39. Neither operation observes a skipped getter.
pub(super) fn copy_replacing(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    skip: std::ops::Range<u64>,
    items: &[JsValue],
) -> Output {
    let out = result_array(ctx, len - (skip.end - skip.start) + items.len() as u64)?;
    copy_values(ctx, id, 0..skip.start, out)?;
    for &item in items {
        append(ctx, out, item)?;
    }
    copy_values(ctx, id, skip.end..len, out)?;
    Ok(out)
}

/// §10.4.2.3 default Array result. The fresh result cannot escape until
/// return. Populate own slots directly, bypassing inherited setters.
pub(super) fn result_array(ctx: &mut NativeContext<'_>, len: u64) -> Output {
    // ArrayCreate (§10.4.2.2) checks logical length. append() checks
    // the dense storage budget only after reading each source property.
    if len > u64::from(u32::MAX) {
        return Err(VmError::range_error("Invalid array length"));
    }
    let result = natives_array::create_array(ctx, Vec::new());
    ctx.vm.stack.push(result);
    Ok(result)
}

pub(super) fn append(
    ctx: &mut NativeContext<'_>,
    result: JsValue,
    item: JsValue,
) -> Result<(), VmError> {
    let JsValue::Object(id) = result else {
        unreachable!()
    };
    let i = natives_array::array_len(ctx, id)?;
    ctx.vm.write_array_index(id, i, item)
}

#[allow(clippy::cast_precision_loss)]
fn slice(ctx: &mut NativeContext<'_>, id: ObjectId, len: u64, args: &[JsValue]) -> Output {
    let start = nonnegative(coerce::relative_index_f64(
        ctx.to_number(arg(args, 0))?,
        len as f64,
    ));
    let end = match arg(args, 1) {
        JsValue::Undefined => len,
        v => nonnegative(coerce::relative_index_f64(ctx.to_number(v)?, len as f64)),
    };
    let out = result_array(ctx, end.saturating_sub(start))?;
    copy(ctx, id, start..end, out)?;
    Ok(out)
}

pub(super) fn copy(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    mut range: std::ops::Range<u64>,
    out: JsValue,
) -> Result<(), VmError> {
    let JsValue::Object(dest) = out else {
        unreachable!()
    };
    while !range.is_empty() {
        let copied = ctx.vm.append_dense_run(id, dest, range.clone())?;
        if copied != 0 {
            range.start += copied as u64;
            continue;
        }
        let item = ctx
            .vm
            .get_present_index(id, number(range.start))?
            .unwrap_or(JsValue::Empty);
        append(ctx, out, item)?;
        range.start += 1;
    }
    Ok(())
}

fn concat(ctx: &mut NativeContext<'_>, id: ObjectId, args: &[JsValue]) -> Output {
    let out = result_array(ctx, 0)?;
    for item in std::iter::once(JsValue::Object(id)).chain(args.iter().copied()) {
        if let JsValue::Object(source) = item {
            let key = JsValue::Symbol(ctx.vm.well_known_symbols.is_concat_spreadable);
            let flag = ctx.vm.get_element(item, key)?;
            let spread = if matches!(flag, JsValue::Undefined) {
                matches!(ctx.get_object(source).kind, ObjectKind::Array { .. })
            } else {
                ctx.to_boolean(flag)
            };
            if spread {
                let len = length(ctx.vm, source)?;
                if length_of_result(ctx, out) + len > 9_007_199_254_740_991 {
                    return Err(VmError::type_error("Invalid concatenated length"));
                }
                copy(ctx, source, 0..len, out)?;
                continue;
            }
        }
        append(ctx, out, item)?;
    }
    Ok(out)
}

fn length_of_result(ctx: &NativeContext<'_>, out: JsValue) -> u64 {
    let JsValue::Object(id) = out else {
        unreachable!()
    };
    natives_array::array_len(ctx, id).expect("fresh array") as u64
}

#[allow(clippy::cast_precision_loss)]
fn search(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    method: Method,
) -> Output {
    let includes = method == Method::Includes;
    let reverse = method == Method::LastIndexOf;
    let miss = if includes {
        JsValue::Boolean(false)
    } else {
        JsValue::Number(-1.0)
    };
    if len == 0 {
        return Ok(miss);
    }
    let target = arg(args, 0);
    let from = if reverse && args.len() < 2 {
        f64::INFINITY
    } else {
        coerce::to_integer_or_infinity(ctx.to_number(arg(args, 1))?)
    };
    let start = if from < 0.0 { len as f64 + from } else { from };
    if reverse && start < 0.0 {
        return Ok(miss);
    }
    let first = nonnegative(start);
    let mut range = if reverse {
        0..len.min(first + 1)
    } else {
        first..len
    };
    let matches = |vm: &VmInner, value: JsValue| {
        coerce::strict_eq(vm, value, target)
            || (includes
                && matches!((value, target), (JsValue::Number(x), JsValue::Number(y)) if x.is_nan() && y.is_nan()))
    };
    while !range.is_empty() {
        let run = super::array_length::dense_run(&ctx.get_object(id).kind, range.clone(), reverse);
        let found = if run.is_empty() {
            let index = if reverse {
                range.next_back()
            } else {
                range.next()
            }
            .expect("nonempty range");
            let value = match ctx.vm.get_present_index(id, number(index))? {
                Some(value) => value,
                None if includes => JsValue::Undefined,
                None => continue,
            };
            matches(ctx.vm, value).then_some(index)
        } else if reverse {
            range.end -= run.len() as u64;
            run.iter()
                .rposition(|&v| matches(ctx.vm, v))
                .map(|i| range.end + i as u64)
        } else {
            let start = range.start;
            range.start += run.len() as u64;
            run.iter()
                .position(|&v| matches(ctx.vm, v))
                .map(|i| start + i as u64)
        };
        if let Some(index) = found {
            return Ok(if includes {
                JsValue::Boolean(true)
            } else {
                number(index)
            });
        }
    }
    Ok(miss)
}

fn callback(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    method: Method,
) -> Output {
    let JsValue::Object(cb) = arg(args, 0) else {
        return Err(VmError::type_error("callback is not callable"));
    };
    if !ctx.get_object(cb).kind.is_callable() {
        return Err(VmError::type_error("callback is not callable"));
    }
    let this = JsValue::Object(id);
    let extra = arg(args, 1);
    let result = match method {
        Method::Map => result_array(ctx, len)?,
        Method::Filter | Method::FlatMap => result_array(ctx, 0)?,
        Method::Every => JsValue::Boolean(true),
        Method::Some => JsValue::Boolean(false),
        Method::FindIndex | Method::FindLastIndex => JsValue::Number(-1.0),
        _ => JsValue::Undefined,
    };
    let reduce = matches!(method, Method::Reduce | Method::ReduceRight);
    // §23.1.3.12.1 FindViaPredicate visits holes in either direction.
    let find = matches!(
        method,
        Method::Find | Method::FindIndex | Method::FindLast | Method::FindLastIndex
    );
    let descending = matches!(
        method,
        Method::ReduceRight | Method::FindLast | Method::FindLastIndex
    );
    let mut accumulator = args.get(1).copied();
    let slot = ctx.vm.stack.len();
    ctx.vm.stack.extend([extra, JsValue::Undefined]);
    for offset in 0..len {
        let i = if descending { len - 1 - offset } else { offset };
        let key = number(i);
        let value = if find {
            ctx.vm.get_element(this, key)?
        } else if let Some(item) = ctx.vm.get_present_index(id, key)? {
            item
        } else {
            if method == Method::Map {
                append(ctx, result, JsValue::Empty)?;
            }
            continue;
        };
        ctx.vm.stack[slot + 1] = value;
        if reduce {
            let next = if let Some(prev) = accumulator {
                ctx.call_function(cb, JsValue::Undefined, &[prev, value, key, this])?
            } else {
                value
            };
            ctx.vm.stack[slot] = next;
            accumulator = Some(next);
            continue;
        }
        let mapped = ctx.call_function(cb, extra, &[value, key, this])?;
        match method {
            Method::Map => append(ctx, result, mapped)?,
            Method::FlatMap => {
                ctx.vm.stack[slot + 1] = mapped;
                if let Some(child) = as_array(ctx, mapped) {
                    let size = length(ctx.vm, child)?;
                    flatten(ctx, child, size, 0, result)?;
                } else {
                    append(ctx, result, mapped)?;
                }
            }
            Method::Filter if ctx.to_boolean(mapped) => append(ctx, result, value)?,
            Method::Every if !ctx.to_boolean(mapped) => return Ok(JsValue::Boolean(false)),
            Method::Some if ctx.to_boolean(mapped) => return Ok(JsValue::Boolean(true)),
            Method::Find | Method::FindLast if ctx.to_boolean(mapped) => return Ok(value),
            Method::FindIndex | Method::FindLastIndex if ctx.to_boolean(mapped) => return Ok(key),
            _ => {}
        }
    }
    if reduce {
        return accumulator
            .ok_or_else(|| VmError::type_error("Reduce of empty array with no initial value"));
    }
    Ok(result)
}

fn as_array(ctx: &NativeContext<'_>, value: JsValue) -> Option<ObjectId> {
    match value {
        JsValue::Object(id) if matches!(ctx.get_object(id).kind, ObjectKind::Array { .. }) => {
            Some(id)
        }
        _ => None,
    }
}

/// §23.1.3.13.1 FlattenIntoArray. Keep a VM root for each active source,
/// without recursing on the Rust stack or retaining completed branches.
fn flatten(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    depth: u64,
    out: JsValue,
) -> Result<(), VmError> {
    let mut sources = vec![(id, 0..len, depth)];
    let frame_limit = super::ops::DENSE_ARRAY_LEN_LIMIT
        / (std::mem::size_of_val(&sources[0]) + std::mem::size_of::<JsValue>());
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.push(JsValue::Object(id));
    let mut sub = NativeContext::new_call(&mut roots);
    while let Some((source, indices, remaining)) = sources.last_mut() {
        let Some(i) = indices.next() else {
            sources.pop();
            sub.vm.stack.pop();
            continue;
        };
        let Some(value) = sub.vm.get_present_index(*source, number(i))? else {
            continue;
        };
        if *remaining > 0 {
            if let Some(child) = as_array(&sub, value) {
                // §23.1.3.13.1 step 4.c.v: another visit may observe a
                // different getter result, including at infinite depth.
                let next = if *remaining == u64::MAX {
                    u64::MAX
                } else {
                    *remaining - 1
                };
                // Budget one byte of traversal scratch per permitted dense
                // element (128 MiB), including a root for each active source.
                if sources.len() >= frame_limit {
                    return Err(VmError::range_error("Maximum flattening depth exceeded"));
                }
                sub.vm.stack.push(value);
                let size = length(sub.vm, child)?;
                sources.push((child, 0..size, next));
                continue;
            }
        }
        append(&mut sub, out, value)?;
    }
    Ok(())
}

fn join(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    len: u64,
    args: &[JsValue],
    locale: bool,
) -> Output {
    let sep = if locale || matches!(arg(args, 0), JsValue::Undefined) {
        vec![u16::from(b',')]
    } else {
        let sid = ctx.to_string_val(args[0])?;
        ctx.get_u16(sid).to_vec()
    };
    let mut units = Vec::new();
    let slot = ctx.vm.stack.len();
    ctx.vm.stack.push(JsValue::Undefined);
    for i in 0..len {
        if i > 0 {
            append_units(&mut units, &sep)?;
        }
        let item = ctx.vm.get_element(JsValue::Object(id), number(i))?;
        if item.is_nullish() {
            continue;
        }
        ctx.vm.stack[slot] = item;
        let sid = if locale {
            natives_array::locale_string(ctx, item, &[arg(args, 0), arg(args, 1)])?
        } else {
            ctx.to_string_val(item)?
        };
        append_units(&mut units, ctx.get_u16(sid))?;
    }
    Ok(JsValue::String(ctx.intern_utf16(&units)))
}
