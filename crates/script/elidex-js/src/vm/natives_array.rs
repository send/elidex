//! Array mutators and conversion helpers (ECMA-262 §23.1).
//! Array.prototype reads share the algorithms in `array_like`.

use super::array_length::LengthWrite;
use super::coerce;
use super::ops::DENSE_ARRAY_LEN_LIMIT;
use super::value::{JsValue, NativeContext, ObjectId, ObjectKind, VmError};

/// Wrap a `usize` index as `JsValue::Number`, suppressing the precision-loss
/// lint in a single place instead of scattering `#[allow]` on every call site.
#[inline]
#[allow(clippy::cast_precision_loss)]
pub(super) fn index_to_number(i: usize) -> JsValue {
    JsValue::Number(i as f64)
}

// ---------------------------------------------------------------------------
// Helpers (pub(super) so natives_array_hof.rs can reuse)
// ---------------------------------------------------------------------------

/// Extract `ObjectId` from `this`. TypeError if not an object.
pub(super) fn this_object_id(this: JsValue) -> Result<ObjectId, VmError> {
    match this {
        JsValue::Object(id) => Ok(id),
        _ => Err(VmError::type_error(
            "Array.prototype method called on non-object",
        )),
    }
}

/// Get array elements length. TypeError for non-Array objects.
pub(super) fn array_len(ctx: &NativeContext<'_>, id: ObjectId) -> Result<usize, VmError> {
    match &ctx.get_object(id).kind {
        ObjectKind::Array { elements, .. } => Ok(elements.len()),
        _ => Err(VmError::type_error(
            "Array.prototype method called on non-array",
        )),
    }
}

/// Resolve a relative start index, applying ECMA-262 §7.1.5
/// `ToIntegerOrInfinity` and then clamping: negative wraps as
/// `max(len + val, 0)`, positive saturates as `min(val, len)`.
/// Thin usize-typed wrapper around
/// [`super::coerce::relative_index_f64`]; the clamp at the canonical
/// helper guarantees `0.0 <= clamped <= len_f`, so the final `as
/// usize` cast is exact.  The `±Infinity` branches are subsumed by
/// the clamp algebra rather than carried as explicit arms
/// (negative-infinity-plus-len saturates to zero and
/// positive-infinity caps at len).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub(super) fn resolve_index(n: f64, len: usize) -> usize {
    coerce::relative_index_f64(n, len as f64) as usize
}

/// Create a new Array object with given elements.
pub(super) fn create_array(ctx: &mut NativeContext<'_>, elements: Vec<JsValue>) -> JsValue {
    JsValue::Object(ctx.vm.create_array_object(elements))
}

/// Guard against exceeding the dense array limit.
pub(super) fn check_len(new_len: usize) -> Result<(), VmError> {
    if new_len >= DENSE_ARRAY_LEN_LIMIT {
        return Err(VmError::range_error("Invalid array length"));
    }
    Ok(())
}

/// Clone elements Vec from an Array object (needed before re-borrowing ctx).
fn clone_elements(ctx: &NativeContext<'_>, id: ObjectId) -> Vec<JsValue> {
    match &ctx.get_object(id).kind {
        ObjectKind::Array { elements, .. } => elements.clone(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Group 1: Mutators
// ---------------------------------------------------------------------------

fn require_mutable_elements(ctx: &NativeContext<'_>, id: ObjectId) -> Result<(), VmError> {
    if ctx.get_object(id).kind.frozen_elements() {
        return Err(VmError::type_error("Cannot modify frozen array elements"));
    }
    Ok(())
}

/// `Array.prototype.push(...items)` — append items, return new length.
pub(super) fn native_array_push(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let old = array_len(ctx, id)?;
    let new = old + args.len();
    if !ctx.get_object(id).extensible && new > old {
        return Err(VmError::type_error("Cannot extend array"));
    }
    ctx.vm.array_set_length(id, LengthWrite::Resize(new))?;
    let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind else {
        unreachable!()
    };
    elements[old..].copy_from_slice(args);
    Ok(index_to_number(new))
}

/// `Array.prototype.pop()` — remove and return last element.
pub(super) fn native_array_pop(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let len = array_len(ctx, id)?;
    let new = len.saturating_sub(1);
    let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind else {
        unreachable!()
    };
    let result = elements
        .get(new)
        .copied()
        .unwrap_or(JsValue::Undefined)
        .or_undefined();

    ctx.vm.array_set_length(id, LengthWrite::AfterDelete(new))?;
    Ok(result)
}

/// `Array.prototype.shift()` — remove and return first element.
pub(super) fn native_array_shift(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let len = array_len(ctx, id)?;
    require_mutable_elements(ctx, id)?;
    let new = len.saturating_sub(1);
    let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind else {
        unreachable!()
    };
    let result = elements
        .first()
        .copied()
        .unwrap_or(JsValue::Undefined)
        .or_undefined();
    if len > 0 {
        elements.copy_within(1.., 0);
    }
    ctx.vm.array_set_length(id, LengthWrite::AfterDelete(new))?;
    Ok(result)
}

/// `Array.prototype.unshift(...items)` — prepend items, return new length.
pub(super) fn native_array_unshift(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let old = array_len(ctx, id)?;
    let new = old + args.len();
    if !ctx.get_object(id).extensible && new > old {
        return Err(VmError::type_error("Cannot extend array"));
    }
    ctx.vm.array_set_length(id, LengthWrite::Resize(new))?;
    let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind else {
        unreachable!()
    };
    elements.copy_within(0..old, args.len());
    elements[..args.len()].copy_from_slice(args);
    Ok(index_to_number(new))
}

/// `Array.prototype.reverse()` — in-place reverse, return this.
pub(super) fn native_array_reverse(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    if array_len(ctx, id)? > 1 {
        require_mutable_elements(ctx, id)?;
    }
    let obj = ctx.get_object_mut(id);
    if let ObjectKind::Array { elements, .. } = &mut obj.kind {
        elements.reverse();
    }
    Ok(this)
}

/// `Array.prototype.sort(compareFn?)` — stable in-place sort, holes to end.
pub(super) fn native_array_sort(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    array_len(ctx, id)?;
    let cmp_fn = match args.first().copied() {
        Some(JsValue::Object(fn_id)) => Some(fn_id),
        Some(JsValue::Undefined) | None => None,
        Some(_) => return Err(VmError::type_error("compareFn is not a function")),
    };

    // §23.1.3.30: partition into (defined, undefined, holes). Sort only defined values.
    let elements = clone_elements(ctx, id);
    let hole_count = elements.iter().filter(|v| v.is_empty()).count();
    let undef_count = elements
        .iter()
        .filter(|v| matches!(v, JsValue::Undefined))
        .count();
    let mut defined: Vec<JsValue> = elements
        .into_iter()
        .filter(|v| !v.is_empty() && !matches!(v, JsValue::Undefined))
        .collect();

    // User code may truncate the array before the next comparison.
    let mut roots = ctx.vm.push_stack_scope();
    roots.stack.extend_from_slice(&defined);
    let ctx = &mut NativeContext::new_call(&mut roots);
    if let Some(fn_id) = cmp_fn {
        // Use simple insertion sort to handle errors from compareFn calls.
        let len = defined.len();
        for i in 1..len {
            let mut j = i;
            while j > 0 {
                let a = defined[j - 1];
                let b = defined[j];
                let result = ctx.call_function(fn_id, JsValue::Undefined, &[a, b])?;
                let cmp_val = ctx.to_number(result)?;
                let cmp = if cmp_val.is_nan() { 0.0 } else { cmp_val };
                if cmp > 0.0 {
                    defined.swap(j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
        }
    } else {
        let mut keyed: Vec<(super::value::StringId, JsValue)> = Vec::with_capacity(defined.len());
        for v in &defined {
            keyed.push((ctx.to_string_val(*v)?, *v));
        }
        keyed.sort_by(|a, b| ctx.get_u16(a.0).cmp(ctx.get_u16(b.0)));
        defined = keyed.into_iter().map(|(_, v)| v).collect();
    }

    // Append: sorted defined values, then undefineds, then holes.
    defined.resize(defined.len() + undef_count, JsValue::Undefined);
    // A comparator can resize the receiver. Only present sorted values
    // extend it, and new indices past the captured length survive.
    if !defined.is_empty() {
        require_mutable_elements(ctx, id)?;
    }
    if defined.len() > array_len(ctx, id)? {
        ctx.vm
            .array_set_length(id, LengthWrite::Resize(defined.len()))?;
    }
    if let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind {
        elements[..defined.len()].copy_from_slice(&defined);
        let end = (defined.len() + hole_count).min(elements.len());
        elements[defined.len()..end].fill(JsValue::Empty);
    }
    Ok(this)
}

/// `Array.prototype.splice(start, deleteCount, ...items)` — remove/insert.
pub(super) fn native_array_splice(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let len = array_len(ctx, id)?;

    let raw_start = ctx.to_number(args.first().copied().unwrap_or(JsValue::Undefined))?;
    let start = resolve_index(raw_start, len);

    let delete_count = if args.is_empty() {
        0
    } else if args.len() < 2 {
        len - start
    } else {
        let dc = ctx.to_number(args[1])?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let dc = if dc < 0.0 { 0 } else { dc as usize };
        dc.min(len - start)
    };

    let items = if args.len() > 2 { &args[2..] } else { &[] };
    let new_len = len - delete_count + items.len();
    require_mutable_elements(ctx, id)?;
    let current = array_len(ctx, id)?;
    if new_len > current {
        if !ctx.get_object(id).extensible {
            return Err(VmError::type_error("Cannot extend array"));
        }
        ctx.vm.array_set_length(id, LengthWrite::Resize(new_len))?;
    }
    let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind else {
        unreachable!()
    };
    let mut removed = vec![JsValue::Empty; delete_count];
    let end = (start + delete_count).min(current);
    if start < end {
        removed[..end - start].copy_from_slice(&elements[start..end]);
    }
    let tail_end = len.min(current);
    if end < tail_end {
        elements.copy_within(end..tail_end, start + items.len());
    }
    elements[start..start + items.len()].copy_from_slice(items);
    if new_len <= current {
        ctx.vm
            .array_set_length(id, LengthWrite::AfterDelete(new_len))?;
    }
    Ok(create_array(ctx, removed))
}

/// `Array.prototype.fill(value, start?, end?)` — fill range with value.
pub(super) fn native_array_fill(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let len = array_len(ctx, id)?;
    let value = args.first().copied().unwrap_or(JsValue::Undefined);

    let raw_start = ctx.to_number(args.get(1).copied().unwrap_or(JsValue::Number(0.0)))?;
    let start = resolve_index(raw_start, len);

    #[allow(clippy::cast_precision_loss)]
    let raw_end = if args.len() > 2 {
        ctx.to_number(args[2])?
    } else {
        len as f64
    };
    let end = resolve_index(raw_end, len);

    if start >= end {
        return Ok(this);
    }
    require_mutable_elements(ctx, id)?;
    if end > array_len(ctx, id)? {
        ctx.vm.array_set_length(id, LengthWrite::Resize(end))?;
    }
    let obj = ctx.get_object_mut(id);
    if let ObjectKind::Array { elements, .. } = &mut obj.kind {
        for elem in &mut elements[start..end] {
            *elem = value;
        }
    }
    Ok(this)
}

/// `Array.prototype.copyWithin(target, start, end?)` — copy range within array.
pub(super) fn native_array_copy_within(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = this_object_id(this)?;
    let len = array_len(ctx, id)?;

    let raw_target = ctx.to_number(args.first().copied().unwrap_or(JsValue::Number(0.0)))?;
    let target = resolve_index(raw_target, len);

    let raw_start = ctx.to_number(args.get(1).copied().unwrap_or(JsValue::Number(0.0)))?;
    let start = resolve_index(raw_start, len);

    #[allow(clippy::cast_precision_loss)]
    let raw_end = if args.len() > 2 {
        ctx.to_number(args[2])?
    } else {
        len as f64
    };
    let end = resolve_index(raw_end, len);

    if start >= end {
        return Ok(this);
    }

    require_mutable_elements(ctx, id)?;
    let count = (end - start).min(len - target);
    let current = array_len(ctx, id)?;
    let available = count.min(current.saturating_sub(start));
    if available > 0 && target + available > current {
        ctx.vm
            .array_set_length(id, LengthWrite::Resize(target + available))?;
    }
    if let ObjectKind::Array { elements, .. } = &mut ctx.get_object_mut(id).kind {
        if available > 0 {
            elements.copy_within(start..start + available, target);
        }
        let to = (target + count).min(elements.len());
        if target + available < to {
            elements[target + available..to].fill(JsValue::Empty);
        }
    }
    Ok(this)
}

// ---------------------------------------------------------------------------
// String conversion helpers
// ---------------------------------------------------------------------------

/// `Array.prototype.toString()` — §23.1.3.36: `Get(O, "join")`, call it
/// if callable, otherwise fall back to `Object.prototype.toString`.
/// Honors user-installed `.join` override (`arr.join = () => 'x'; '' + arr`
/// yields `'x'`).
pub(super) fn native_array_to_string(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let join_fn = ctx
        .vm
        .get_element(this, JsValue::String(ctx.vm.well_known.join))?;
    if let JsValue::Object(fn_id) = join_fn {
        if ctx.get_object(fn_id).kind.is_callable() {
            return ctx.call_function(fn_id, this, &[]);
        }
    }
    // §23.1.3.36 step 4: Non-callable join → delegate to
    // Object.prototype.toString, which yields kind-specific tags
    // (e.g. Array → "[object Array]") and honors @@toStringTag.
    super::natives_symbol::native_object_prototype_to_string(ctx, this, &[])
}

/// Invoke an element’s toLocaleString with the two ECMA-402 arguments.
pub(super) fn locale_string(
    ctx: &mut NativeContext<'_>,
    v: JsValue,
    invoke_args: &[JsValue],
) -> Result<super::value::StringId, VmError> {
    let to_locale_key = super::value::PropertyKey::String(ctx.vm.well_known.to_locale_string);
    let mut frame = ctx.vm.push_stack_scope();
    let wrapper_slot = frame.saved_len();
    frame.stack.push(JsValue::Undefined);
    let mut sub_ctx = NativeContext::new_call(&mut frame);

    let (obj_id, receiver) = match v {
        JsValue::Object(obj_id) => (obj_id, v),
        primitive => (super::coerce::to_object(sub_ctx.vm, primitive)?, primitive),
    };
    sub_ctx.vm.stack[wrapper_slot] = JsValue::Object(obj_id);
    // GetV(V, P) (§7.3.3): an accessor getter must see the
    // original primitive `receiver` as `this`, not the boxed
    // wrapper (which is only the prototype-chain anchor for
    // the lookup).  `try_get_property_value` resolves getters
    // with `this = Object(obj_id)` — wrong for strict-mode
    // user getters on `Number.prototype.toLocaleString`.
    let method = if matches!(receiver, JsValue::Object(_)) {
        let key = JsValue::String(sub_ctx.vm.well_known.to_locale_string);
        Some(sub_ctx.vm.get_element(receiver, key)?)
    } else {
        super::coerce::get_property(sub_ctx.vm, obj_id, to_locale_key)
            .map(|prop| sub_ctx.vm.resolve_property(prop, receiver))
            .transpose()?
    };
    let str_sid = match method {
        Some(JsValue::Object(fn_id)) if sub_ctx.get_object(fn_id).kind.is_callable() => {
            let ret = sub_ctx.call_function(fn_id, receiver, invoke_args)?;
            sub_ctx.to_string_val(ret)?
        }
        // Per `Invoke` semantics (§7.3.20) `?Call(?GetV(V, P), …)`
        // throws TypeError when the resolved property is either
        // present-but-non-callable OR absent (GetV returns
        // undefined → Call rejects undefined as not-a-function).
        // An own property can also shadow the inherited method.
        Some(_) | None => {
            return Err(VmError::type_error(
                "Failed to execute 'toLocaleString' on 'Array': \
                     element's toLocaleString is not callable",
            ));
        }
    };
    Ok(str_sid)
}
