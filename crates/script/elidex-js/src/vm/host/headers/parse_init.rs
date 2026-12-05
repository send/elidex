//! `init` parsing for `new Headers(init)` and the shared
//! `init.headers` path used by `Request` / `fetch`.
//!
//! Split from [`super`] (`headers/mod.rs`) so the per-file
//! 1000-line convention is preserved across the WHATWG Fetch §5.2
//! "fill a Headers object" branches (Headers source / Array
//! source / generic iterable / record).

#![cfg(feature = "engine")]

use super::super::super::value::{
    JsValue, NativeContext, ObjectKind, PropertyKey, StringId, VmError,
};
use super::super::super::webidl_sequence::webidl_iter_to_vec;
use super::{append_entry, validate_and_normalise, ObjectId};

/// Populate `headers_id` from an `init` value per WHATWG Fetch
/// §5.2 "fill a Headers object".
///
/// `pub(in crate::vm::host)` (re-exported via [`super`]) so the
/// `request_response` module can reuse this logic for its
/// `init.headers` member (avoids a parallel reimplementation —
/// validation / lowercase / revalidation skipping on
/// `Headers`-source all stay in one place).
pub(in crate::vm::host) fn fill_headers_from_init(
    ctx: &mut NativeContext<'_>,
    headers_id: ObjectId,
    init: JsValue,
    error_prefix: &str,
) -> Result<(), VmError> {
    let entries = parse_headers_init_entries(ctx, init, error_prefix)?;
    for (name_sid, value_sid) in entries {
        append_entry(ctx, headers_id, name_sid, value_sid)?;
    }
    Ok(())
}

/// Parse `init` per WHATWG Fetch §5.2 "fill a Headers object"
/// into an owned `Vec<(StringId, StringId)>` of
/// (lowercased-name, trimmed-value) pairs — **without**
/// allocating a `Headers` instance or touching
/// `headers_states`.  Used by the `fetch()` host when it needs
/// the parsed entries directly for the broker-facing
/// `elidex_net::Request`; that path formerly allocated a
/// throwaway `Headers` JS object, filled it, snapshotted its
/// list, and left the object to the next GC (R8.2).  The
/// shared [`fill_headers_from_init`] wrapper above now
/// delegates here so the validation / source-type branches do
/// not drift.
pub(in crate::vm::host) fn parse_headers_init_entries(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
    error_prefix: &str,
) -> Result<Vec<(StringId, StringId)>, VmError> {
    if matches!(init, JsValue::Undefined | JsValue::Null) {
        return Ok(Vec::new());
    }
    if let JsValue::Object(id) = init {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::Headers) {
            return Ok(ctx
                .vm
                .headers_states
                .get(&id)
                .map(|s| s.list.clone())
                .unwrap_or_default());
        }
    }
    map_headers_init(
        ctx,
        init,
        error_prefix,
        validate_pair_entry,
        |ctx, obj, name, prefix| {
            let value = ctx.get_property_value(obj, PropertyKey::String(name))?;
            let value = super::super::super::coerce::to_string(ctx.vm, value)?;
            validate_and_normalise(ctx.vm, name, value, prefix)
        },
    )
}

/// Convert HeadersInit before entering a method; Fetch checks pair length and
/// field syntax later, when it fills the response headers.
pub(in crate::vm::host) fn convert_response_headers(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
) -> Result<Vec<Vec<StringId>>, VmError> {
    use super::super::super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
    map_headers_init(
        ctx,
        init,
        "ResponseInit.headers",
        |ctx, pair, _| {
            webidl_sequence_to_vec(
                ctx,
                pair,
                usize::MAX,
                &SeqMessages {
                    not_iterable: "ResponseInit.headers: expected an iterable entry",
                    iter_not_object: "ResponseInit.headers: iterator must return an object",
                    cap_exceeded: "ResponseInit.headers: entry is too long",
                },
                |ctx, _, value| to_byte_string(ctx, value),
            )
        },
        |ctx, obj, name, _| {
            let name = to_byte_string(ctx, JsValue::String(name))?;
            let value = ctx.get_property_value(obj, PropertyKey::String(name))?;
            let value = to_byte_string(ctx, value)?;
            Ok(vec![name, value])
        },
    )
}

pub(in crate::vm::host) fn to_byte_string(
    ctx: &mut NativeContext<'_>,
    value: JsValue,
) -> Result<StringId, VmError> {
    let id = super::super::super::coerce::to_string(ctx.vm, value)?;
    if ctx.vm.strings.get(id).iter().any(|&unit| unit > 255) {
        return Err(VmError::type_error("Value is outside the ByteString range"));
    }
    Ok(id)
}

fn map_headers_init<T>(
    ctx: &mut NativeContext<'_>,
    init: JsValue,
    error_prefix: &str,
    pair_entry: impl Fn(&mut NativeContext<'_>, JsValue, &str) -> Result<T, VmError>,
    record_entry: impl Fn(&mut NativeContext<'_>, ObjectId, StringId, &str) -> Result<T, VmError>,
) -> Result<Vec<T>, VmError> {
    match init {
        JsValue::Object(obj_id) => {
            // WebIDL union resolution for `HeadersInit` (§Fetch 5.2:
            // `sequence<sequence<ByteString>> or record<ByteString,
            // ByteString>`): probe `@@iterator` first.  If callable,
            // the sequence branch wins; otherwise fall through to the
            // record branch.  `GetMethod` semantics: null/undefined →
            // not iterable (record branch); any other non-callable →
            // TypeError.  Arrays carry `Array.prototype[@@iterator]`
            // so they take the sequence branch via the shared helper
            // — strict spec compliance, no dense-Array fast path
            // (overridden Array iterators must be honoured).
            let iter_key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
            let iter_method = ctx.get_property_value(obj_id, iter_key)?;
            let iter_fn = match iter_method {
                JsValue::Undefined | JsValue::Null => None,
                JsValue::Object(id) if ctx.vm.get_object(id).kind.is_callable() => {
                    Some(iter_method)
                }
                _ => {
                    return Err(VmError::type_error(format!(
                        "{error_prefix}: @@iterator is not callable"
                    )));
                }
            };
            if let Some(fn_val) = iter_fn {
                let iter = ctx.vm.call_value(fn_val, init, &[])?;
                if !matches!(iter, JsValue::Object(_)) {
                    return Err(VmError::type_error(format!(
                        "{error_prefix}: @@iterator must return an object"
                    )));
                }
                let cap_exceeded_msg = format!(
                    "{error_prefix}: HeadersInit sequence exceeds the maximum supported length",
                );
                return webidl_iter_to_vec(
                    ctx,
                    iter,
                    usize::MAX,
                    &cap_exceeded_msg,
                    |ctx, _idx, pair| pair_entry(ctx, pair, error_prefix),
                );
            }
            // Record branch: no `@@iterator` — iterate own enumerable
            // string keys (§10.1.11.1 order) and coerce each value.
            let keys =
                super::super::super::coerce_format::collect_own_keys_es_order(ctx.vm, obj_id)?;
            let mut out = Vec::with_capacity(keys.len());
            for key_sid in keys {
                let pair = record_entry(ctx, obj_id, key_sid, error_prefix)?;
                out.push(pair);
            }
            Ok(out)
        }
        _ => Err(VmError::type_error(format!(
            "{error_prefix}: The provided value is not of type 'HeadersInit'."
        ))),
    }
}

/// Validate one `[name, value]` pair from the sequence-init form
/// and return the normalised `(name_sid, value_sid)` tuple.
///
/// Any iterable yielding exactly two items qualifies (plain
/// `[name, value]` arrays, `new Set([name, value])`, user-defined
/// `[Symbol.iterator]` objects, etc.) — except that an Array pair
/// takes the dense read below, see its ⚠.  Arity ≠ 2
/// is TypeError; iteration abrupt completion closes the inner
/// iterator via `.return()` (§7.4.11) (R22.1).
fn validate_pair_entry(
    ctx: &mut NativeContext<'_>,
    pair: JsValue,
    error_prefix: &str,
) -> Result<(StringId, StringId), VmError> {
    let [name_val, value_val] = collect_header_pair_values(ctx, pair, error_prefix)?;
    let name_sid = super::super::super::coerce::to_string(ctx.vm, name_val)?;
    let value_sid = super::super::super::coerce::to_string(ctx.vm, value_val)?;
    validate_and_normalise(ctx.vm, name_sid, value_sid, error_prefix)
}

/// Extract exactly two values from an inner pair.  Fast-path a
/// plain VM `Array` (skips the iterator protocol overhead); fall
/// back to `[Symbol.iterator]` for any other iterable.  Early-exit
/// on the third yielded item to bound cost on pathological
/// iterables — spec allows this since the arity check fails either
/// way.  `IteratorClose` is called on abrupt completion so custom
/// iterables can run `.return()` cleanup.
fn collect_header_pair_values(
    ctx: &mut NativeContext<'_>,
    pair: JsValue,
    error_prefix: &str,
) -> Result<[JsValue; 2], VmError> {
    let JsValue::Object(pair_id) = pair else {
        return Err(VmError::type_error(format!(
            "{error_prefix}: Sequence header init must contain iterables of length 2"
        )));
    };
    // ⚠ Reads the inner pair's dense `elements` directly, so an Array
    // pair with an overridden `Symbol.iterator` does not honour the
    // override — WebIDL §3.2.21 step 2 requires `GetMethod`. The outer
    // level has no such fast path (see this function's sibling above and
    // `webidl_sequence.rs`'s module docs, which record why the class was
    // removed there). Slot: `#11-webidl-sequence-dense-array-fast-path`.
    if let ObjectKind::Array { elements } = &ctx.vm.get_object(pair_id).kind {
        if elements.len() != 2 {
            return Err(VmError::type_error(format!(
                "{error_prefix}: Sequence header init must contain iterables of length 2"
            )));
        }
        return Ok([elements[0], elements[1]]);
    }
    // Generic iterator protocol for any other iterable (Set,
    // custom `[Symbol.iterator]`, etc.).  `resolve_iterator` None →
    // non-iterable → TypeError, matching WebIDL sequence
    // conversion.
    let iter = match ctx.vm.resolve_iterator(pair)? {
        Some(iter @ JsValue::Object(_)) => iter,
        Some(_) => {
            return Err(VmError::type_error(format!(
                "{error_prefix}: @@iterator must return an object"
            )));
        }
        None => {
            return Err(VmError::type_error(format!(
                "{error_prefix}: Sequence header init must contain iterables of length 2"
            )));
        }
    };
    let mut values: Vec<JsValue> = Vec::with_capacity(2);
    // `iter_next` throw → iterator already considered closed
    // (§7.4.9 / §7.4.10 IteratorStep / IteratorStepValue set
    // `[[Done]] = true` on a throw from `.next()`); propagate
    // without `.return()`.
    while let Some(v) = ctx.vm.iter_next(iter)? {
        values.push(v);
        if values.len() > 2 {
            // Early exit on arity overflow.  Closing the iterator
            // lets its `.return()` run; a throw from `.return()`
            // wins over the triggering arity error (§7.4.11
            // step 6-7).
            let close_err = ctx.vm.iter_close(iter).err();
            let arity_err = VmError::type_error(format!(
                "{error_prefix}: Sequence header init must contain iterables of length 2"
            ));
            return Err(close_err.unwrap_or(arity_err));
        }
    }
    if values.len() != 2 {
        // Exhaustion with <2 items: the iterator has already
        // reported `done=true` so `[[Done]] = true` is set by
        // §7.4.9 / §7.4.10 (IteratorStep / IteratorStepValue);
        // no `.return()` call needed.
        return Err(VmError::type_error(format!(
            "{error_prefix}: Sequence header init must contain iterables of length 2"
        )));
    }
    Ok([values[0], values[1]])
}
