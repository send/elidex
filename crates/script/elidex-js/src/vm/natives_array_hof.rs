//! Array iterator construction and static methods (ECMA-262 §23.1).
//! Array.prototype reads share the algorithms in `array_like`.

use super::natives_array::{check_len, create_array, index_to_number};
use super::shape;
use super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, VmError,
};

pub(super) fn array_iterator(
    ctx: &mut NativeContext<'_>,
    arr_id: ObjectId,
    kind: super::value::ArrayIterKind,
) -> JsValue {
    let iter_obj = ctx.alloc_object(Object {
        kind: ObjectKind::ArrayIterator(super::value::ArrayIterState {
            array_id: Some(arr_id),
            index: 0,
            kind,
        }),
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: ctx.vm.array_iterator_prototype,
        extensible: true,
    });
    JsValue::Object(iter_obj)
}

// ---------------------------------------------------------------------------
// Group 5: Array static methods
// ---------------------------------------------------------------------------

/// Drain an iterator into a `Vec`, optionally applying a map function.
/// Delegates to `VmInner::iter_next_with_method` for spec-compliant protocol handling.
///
/// §7.4.11: any abrupt completion *after* `.next()` succeeded (e.g.
/// `mapFn` throws, or the result exceeds `DENSE_ARRAY_LEN_LIMIT`) must
/// call `IteratorClose` on the iterator.  If that `.return()` itself
/// throws, its error takes precedence over the original abrupt.  An
/// abrupt from `.next()` itself does NOT close — per spec, an iterator
/// that threw is already considered closed.
pub(super) fn drain_iterator(
    ctx: &mut NativeContext<'_>,
    iter_val: JsValue,
    map_fn: Option<ObjectId>,
    this_arg: JsValue,
) -> Result<Vec<JsValue>, VmError> {
    let (mut frame, next) = ctx.vm.root_iterator(iter_val)?;
    let start = frame.stack.len();
    let mut ctx = NativeContext::new_call(&mut frame);
    // Err here = iterator's own `.next()` threw → no IteratorClose.
    while let Some(value) = ctx.vm.iter_next_with_method(iter_val, next)? {
        // Any error below this point is an abrupt completion of the
        // for-of-like body; close the iterator before propagating.
        let mapped_result: Result<JsValue, VmError> = if let Some(fn_id) = map_fn {
            ctx.call_function(
                fn_id,
                this_arg,
                &[value, index_to_number(ctx.vm.stack.len() - start)],
            )
        } else {
            Ok(value)
        };
        let mapped = match mapped_result {
            Ok(v) => v,
            Err(e) => return Err(close_with_precedence(&mut ctx, iter_val, e)),
        };
        ctx.vm.stack.push(mapped);
        if let Err(e) = check_len(ctx.vm.stack.len() - start) {
            return Err(close_with_precedence(&mut ctx, iter_val, e));
        }
    }
    Ok(ctx.vm.stack[start..].to_vec())
}

/// Helper: close `iter_val` via `.return()` and return the higher-
/// precedence error — a throw from `.return()` wins over the triggering
/// abrupt completion (§7.4.11 IteratorClose step 6-7).
fn close_with_precedence(
    ctx: &mut NativeContext<'_>,
    iter_val: JsValue,
    fallback: VmError,
) -> VmError {
    ctx.vm.iter_close(iter_val).err().unwrap_or(fallback)
}

/// `Array.from(arrayLike, mapFn?, thisArg?)` — create array from iterable/array-like.
pub(super) fn native_array_from(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let items = args.first().copied().unwrap_or(JsValue::Undefined);
    let map_fn = match args.get(1).copied() {
        Some(JsValue::Object(id)) => Some(id),
        Some(JsValue::Undefined) | None => None,
        Some(_) => return Err(VmError::type_error("mapFn is not a function")),
    };
    let this_arg = args.get(2).copied().unwrap_or(JsValue::Undefined);

    if matches!(items, JsValue::Object(_) | JsValue::String(_)) {
        // ECMA-262 §7.3.10 GetMethod: treat null/undefined @@iterator as absent.
        let has_iterator = match items {
            JsValue::Object(obj_id) => {
                let iter_key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
                match super::coerce::get_property(ctx.vm, obj_id, iter_key) {
                    Some(prop) => {
                        let val = ctx.vm.resolve_property(prop, items)?;
                        !val.is_nullish()
                    }
                    None => false,
                }
            }
            JsValue::String(_) => true,
            _ => false,
        };
        if has_iterator {
            let iter = ctx.vm.resolve_iterator(items)?;
            let Some(iter_val) = iter else {
                return Ok(create_array(ctx, Vec::new()));
            };
            let result = drain_iterator(ctx, iter_val, map_fn, this_arg)?;
            return Ok(create_array(ctx, result));
        }
    }

    if let JsValue::Object(obj_id) = items {
        let len_key = PropertyKey::String(ctx.vm.well_known.length);
        let len_val = ctx.get_property_value(obj_id, len_key)?;
        let len = ctx.to_number(len_val)?.trunc();
        if len.is_nan() || len < 0.0 {
            return Ok(create_array(ctx, Vec::new()));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let len = len as usize;
        check_len(len)?;
        let mut result = Vec::with_capacity(len);
        for i in 0..len {
            let idx = index_to_number(i);
            let val = ctx.vm.get_element(JsValue::Object(obj_id), idx)?;
            let mapped = if let Some(fn_id) = map_fn {
                ctx.call_function(fn_id, this_arg, &[val, idx])?
            } else {
                val
            };
            result.push(mapped);
        }
        return Ok(create_array(ctx, result));
    }

    Ok(create_array(ctx, Vec::new()))
}

/// `Array.of(...items)` — create array from arguments.
pub(super) fn native_array_of(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    check_len(args.len())?;
    Ok(create_array(ctx, args.to_vec()))
}
