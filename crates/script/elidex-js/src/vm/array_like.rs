//! ECMA-262 §23.1.3. Array methods read live properties, even
//! when the length was captured before a callback mutated the receiver.

use super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};
use super::{coerce, natives_array, natives_array_hof, VmInner};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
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
    Flat,
    FlatMap,
    Entries,
    Keys,
    Values,
    ToString,
    ToLocaleString,
}

type Output = Result<JsValue, VmError>;

fn arg(args: &[JsValue], i: usize) -> JsValue {
    args.get(i).copied().unwrap_or(JsValue::Undefined)
}

// All indices are safe integers. Keep them independent of pointer width.
#[allow(clippy::cast_precision_loss)]
pub(super) fn number(i: u64) -> JsValue {
    JsValue::Number(i as f64)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn nonnegative(n: f64) -> u64 {
    n.clamp(0.0, 9_007_199_254_740_991.0) as u64
}

/// §7.3.18 LengthOfArrayLike. Use exotic Get, including dataset.length.
pub(super) fn length(vm: &mut VmInner, id: ObjectId) -> Result<u64, VmError> {
    let v = vm.get_element(JsValue::Object(id), JsValue::String(vm.well_known.length))?;
    let mut roots = vm.push_stack_scope();
    roots.stack.push(v);
    Ok(nonnegative(coerce::to_integer_or_infinity(
        coerce::to_number(&mut roots, v)?,
    )))
}

fn boxed(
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

// §23.1.3.1. The unclamped relative index may be outside either end.
#[allow(clippy::cast_precision_loss)]
pub(super) fn at(ctx: &mut NativeContext<'_>, this: JsValue, args: &[JsValue]) -> Output {
    boxed(ctx, this, |ctx, id| {
        let len = length(ctx.vm, id)? as f64;
        let n = coerce::to_integer_or_infinity(ctx.to_number(arg(args, 0))?);
        let k = if n < 0.0 { len + n } else { n };
        if k < 0.0 || k >= len {
            return Ok(JsValue::Undefined);
        }
        ctx.vm.get_element(JsValue::Object(id), JsValue::Number(k))
    })
}

/// §10.4.2.3 default Array result. The fresh result cannot escape until
/// return. Populate own slots directly, bypassing inherited setters.
fn result_array(ctx: &mut NativeContext<'_>, len: u64) -> Output {
    // ArrayCreate (§10.4.2.2) checks logical length. append() checks
    // the dense storage budget only after reading each source property.
    if len > u64::from(u32::MAX) {
        return Err(VmError::range_error("Invalid array length"));
    }
    let result = natives_array::create_array(ctx, Vec::new());
    ctx.vm.stack.push(result);
    Ok(result)
}

fn append(ctx: &mut NativeContext<'_>, result: JsValue, item: JsValue) -> Result<(), VmError> {
    natives_array::native_array_push(ctx, result, &[item])?;
    Ok(())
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

/// A contiguous run from the next index in traversal order. A hole may
/// invoke inherited code, so never carry a run across a property lookup.
/// The returned slice is always in storage order, even for lastIndexOf.
fn dense_run(kind: &ObjectKind, range: std::ops::Range<u64>, reverse: bool) -> &[JsValue] {
    let ObjectKind::Array { elements, .. } = kind else {
        return &[];
    };
    let start = usize::try_from(range.start).unwrap_or(usize::MAX);
    let end = usize::try_from(range.end).unwrap_or(usize::MAX);
    // A coercion or getter can shrink the source after length was read.
    let end = if reverse {
        end
    } else {
        end.min(elements.len())
    };
    let Some(slice) = elements.get(start..end) else {
        return &[];
    };
    if reverse {
        let first = slice
            .iter()
            .rposition(|v| v.is_empty())
            .map_or(0, |i| i + 1);
        &slice[first..]
    } else {
        let count = slice
            .iter()
            .position(|v| v.is_empty())
            .unwrap_or(slice.len());
        &slice[..count]
    }
}

fn copy(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    mut range: std::ops::Range<u64>,
    out: JsValue,
) -> Result<(), VmError> {
    let JsValue::Object(dest) = out else {
        unreachable!()
    };
    while !range.is_empty() {
        // The result is fresh and rooted. Only a Rust Vec may allocate
        // while the two objects are borrowed, never the VM or user code.
        let [source, result] = ctx
            .vm
            .objects
            .get_disjoint_mut([id.0 as usize, dest.0 as usize])
            .expect("source and fresh result are distinct");
        let run = dense_run(
            &source.as_ref().expect("rooted source").kind,
            range.clone(),
            false,
        );
        if !run.is_empty() {
            let ObjectKind::Array { elements, .. } =
                &mut result.as_mut().expect("rooted result").kind
            else {
                unreachable!()
            };
            natives_array::check_len(elements.len() + run.len())?;
            elements.reserve(run.len());
            elements.extend_from_slice(run);
            range.start += run.len() as u64;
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
        let run = dense_run(&ctx.get_object(id).kind, range.clone(), reverse);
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
        Method::FindIndex => JsValue::Number(-1.0),
        _ => JsValue::Undefined,
    };
    let reduce = matches!(method, Method::Reduce | Method::ReduceRight);
    let find = matches!(method, Method::Find | Method::FindIndex);
    let mut accumulator = args.get(1).copied();
    let slot = ctx.vm.stack.len();
    ctx.vm.stack.extend([extra, JsValue::Undefined]);
    for offset in 0..len {
        let i = if method == Method::ReduceRight {
            len - 1 - offset
        } else {
            offset
        };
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
            Method::Find if ctx.to_boolean(mapped) => return Ok(value),
            Method::FindIndex if ctx.to_boolean(mapped) => return Ok(key),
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

fn append_units(out: &mut Vec<u16>, part: &[u16]) -> Result<(), VmError> {
    if part.len() > super::ops::STRING_LEN_LIMIT - out.len() {
        return Err(VmError::range_error("Invalid string length"));
    }
    out.extend_from_slice(part);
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
