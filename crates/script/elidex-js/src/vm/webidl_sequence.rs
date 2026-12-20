//! WebIDL §3.2.21 ("`sequence<T>`") — convert a JS value to an IDL
//! sequence.
//!
//! Shared replacement for hand-rolled `sequence<T>` converters. Each
//! site previously inlined the same four pieces — `@@iterator`
//! resolution, `iter_next_with_method` loop, element conversion
//! (Web IDL §3.2.21.1 step 3.3), and a per-call cap — with subtle drift between copies
//! (notably the dense-`ObjectKind::Array` fast path, which skips
//! `Array.prototype[@@iterator]` overrides in violation of §3.2.21
//! step 2's `GetMethod`).
//!
//! Two entry points:
//! - [`webidl_sequence_to_vec`] resolves the iterator from `raw`; use
//!   it for plain `sequence<T>` members.
//! - [`webidl_iter_to_vec`] accepts a pre-resolved iterator object;
//!   use it for union resolution (`HeadersInit`, `URLSearchParamsInit`)
//!   where the caller probes `@@iterator` first to pick the sequence
//!   vs. record branch — the iterator factory must not be invoked
//!   twice.
//!
//! Strict spec compliance: no dense-Array fast path. An Array whose
//! `[Symbol.iterator]` is overridden honours the override at the cost
//! of one virtual call per element; the cap parameter bounds runaway
//! iterators independently of the dispatch.

#![cfg(feature = "engine")]

use super::value::{JsValue, NativeContext, PropertyKey, VmError};

/// Caller-supplied wording for [`webidl_sequence_to_vec`]'s three
/// iterator-protocol failure modes.  Pre-formatted so each interface
/// can keep its own legacy message (`"Failed to construct 'X'"` vs
/// `"Failed to execute 'm' on 'X'"`).
pub(crate) struct SeqMessages<'a> {
    /// Thrown when the value cannot become a sequence — either it is
    /// not an Object (WebIDL §3.2.21 step 1, e.g. a **string primitive**,
    /// which is rejected outright rather than iterated per code point) or
    /// it has no `@@iterator` at all (step 3 → ES `GetIterator` step 2 —
    /// numbers, booleans, plain objects without the symbol).
    pub not_iterable: &'a str,
    /// Thrown when `@@iterator` resolves to a callable that returns a
    /// non-Object value (ES `GetIterator` step 5).
    pub iter_not_object: &'a str,
    /// Thrown when the iterator yields more than `cap` items.  Custom
    /// iterables' `.return()` cleanup runs first per §7.4.11.
    pub cap_exceeded: &'a str,
}

/// Convert `raw` to an IDL `sequence<T>` per WebIDL §3.2.21,
/// validating each element via `validator` and collecting the results.
///
/// A non-Object `raw` (notably a string primitive) is rejected up front
/// per step 1, before `@@iterator` is consulted — it is **not** iterated
/// per code point.
///
/// `validator` receives `(ctx, index, value)` so per-element errors can
/// reference the failing index. Web IDL §3.2.21.1 step 3.3 propagates
/// element conversion errors directly. The VM closes the iterator on cap overflow.
///
/// Each yielded value stays rooted through validation and later steps, including
/// when the output contains its ObjectId. Callers own rooting after handoff.
pub(crate) fn webidl_sequence_to_vec<T, F>(
    ctx: &mut NativeContext<'_>,
    raw: JsValue,
    cap: usize,
    msgs: &SeqMessages<'_>,
    validator: F,
) -> Result<Vec<T>, VmError>
where
    F: FnMut(&mut NativeContext<'_>, usize, JsValue) -> Result<T, VmError>,
{
    // WebIDL §3.2.21 step 1: a non-Object value is a TypeError *before*
    // `@@iterator` is looked up (step 2).  This rejects a string
    // **primitive** — which `resolve_iterator` would otherwise resolve
    // `String.prototype[@@iterator]` for and walk per code point.  Only the
    // *primitive* is forbidden as a `sequence<T>` source: a `String`
    // *object* (`new String(..)`) is an Object, so it (correctly) passes
    // this guard and proceeds to the step-2 `@@iterator` lookup like any
    // other object.
    if !matches!(raw, JsValue::Object(_)) {
        return Err(VmError::type_error(msgs.not_iterable.to_owned()));
    }
    let iter = match ctx.vm.resolve_iterator(raw)? {
        Some(iter @ JsValue::Object(_)) => iter,
        Some(_) => return Err(VmError::type_error(msgs.iter_not_object.to_owned())),
        None => return Err(VmError::type_error(msgs.not_iterable.to_owned())),
    };
    webidl_iter_to_vec(ctx, iter, cap, msgs.cap_exceeded, validator)
}

/// Variant of [`webidl_sequence_to_vec`] that accepts a pre-resolved
/// iterator object.  Use when the caller has already invoked
/// `@@iterator` (e.g. for union resolution that needs to inspect
/// whether the value is iterable before committing to the sequence
/// branch). A scalar factory result raises a TypeError. Callers can
/// check it earlier to provide an interface-specific message.
pub(crate) fn webidl_iter_to_vec<T, F>(
    ctx: &mut NativeContext<'_>,
    iter: JsValue,
    cap: usize,
    cap_exceeded_msg: &str,
    mut validator: F,
) -> Result<Vec<T>, VmError>
where
    F: FnMut(&mut NativeContext<'_>, usize, JsValue) -> Result<T, VmError>,
{
    let (mut rooted_next, next) = ctx.vm.root_iterator(iter)?;
    let mut ctx = NativeContext::new_call(&mut rooted_next);
    let mut out: Vec<T> = Vec::new();
    let mut index = 0usize;
    loop {
        // `iter_next_with_method`'s own throw — per ECMA-262 §7.4.9 / §7.4.10 (IteratorStep /
        // IteratorStepValue), the spec sets `iteratorRecord.[[Done]] = true` and
        // propagates the completion WITHOUT invoking `IteratorClose` / `.return()`.
        // IteratorNext step 5 also rejects a non-object result from the next method.
        let Some(elem) = ctx.vm.iter_next_with_method(iter, next)? else {
            return Ok(out);
        };
        if index >= cap {
            // Cap exceeded is an abrupt completion from OUR loop body
            // (not from `iter_next_with_method` itself), so `IteratorClose` runs.
            // A `.return()` throw wins over the cap error.
            let close_err = ctx.vm.iter_close(iter).err();
            return Err(
                close_err.unwrap_or_else(|| VmError::type_error(cap_exceeded_msg.to_owned()))
            );
        }
        ctx.vm.stack.push(elem);
        out.push(validator(&mut ctx, index, elem)?);
        index += 1;
    }
}

/// Web IDL §3.2.25 step 11 and §3.2.10. Resolve the method only once
/// for `(DOMString or sequence<DOMString>)`. Both consumers take UTF-8.
pub(super) fn dom_string_or_sequence(
    ctx: &mut NativeContext<'_>,
    input: JsValue,
) -> Result<Vec<String>, VmError> {
    fn convert(ctx: &mut NativeContext<'_>, value: JsValue) -> Result<String, VmError> {
        let id = ctx.to_string_val(value)?;
        Ok(ctx.get_utf8(id))
    }

    if let JsValue::Object(id) = input {
        let key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
        let method = ctx.get_property_value(id, key)?;
        if !matches!(method, JsValue::Undefined | JsValue::Null) {
            let iter = ctx.vm.call_value(method, input, &[])?;
            return webidl_iter_to_vec(
                ctx,
                iter,
                usize::MAX,
                "DOMString sequence too long",
                |ctx, _, item| convert(ctx, item),
            );
        }
    }
    Ok(vec![convert(ctx, input)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{error::VmErrorKind, Vm};

    #[test]
    fn shared_drain_rejects_scalar_iterator_factory_result() {
        let mut vm = Vm::new();
        let iter = vm
            .eval("({ [Symbol.iterator]() { return 42; } })[Symbol.iterator]()")
            .unwrap();
        let mut ctx = NativeContext::new_call(&mut vm.inner);
        let error = webidl_iter_to_vec(&mut ctx, iter, usize::MAX, "cap exceeded", |_, _, v| Ok(v))
            .unwrap_err();
        assert!(matches!(error.kind, VmErrorKind::TypeError));
    }
}
