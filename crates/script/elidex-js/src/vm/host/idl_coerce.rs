//! IDL argument-coercion helpers shared across per-tag prototype
//! setters (slot `#11-tags-T2b-passive` and beyond).
//!
//! Dedicated home for the cross-element `long` / `unsigned long` /
//! string IDL setter coercion logic so per-tag files stay focused on
//! their accessor surface rather than re-implementing the shape
//! dispatch for each new long-typed reflect.
//!
//! ## Layering
//!
//! Engine-bound thin marshalling layer.  The actual saturation
//! semantics live in
//! [`elidex_dom_api::element::numeric_reflect::js_number_to_i32_saturating`]
//! (engine-indep); this module's responsibility is routing JS argument
//! values through the spec ToNumber pipeline (which can invoke
//! user-defined `valueOf` / `toString`) and then handing the resulting
//! `f64` to the saturating cast.
//!
//! Non-`engine` builds skip this module entirely (matches the
//! `html_*_proto` per-tag files which all live behind
//! `#![cfg(feature = "engine")]`).

#![cfg(feature = "engine")]

use elidex_dom_api::element::numeric_reflect::js_number_to_i32_saturating;

use super::super::coerce::to_number;
use super::super::value::{JsValue, NativeContext, VmError};

/// WebIDL required-argument arity check — overload resolution rejects a call
/// with too few arguments with a `TypeError` *before* any coercion runs
/// (`open()`, `store.add()`, `IDBKeyRange.only()`, … all have a required
/// first argument).  Returns the argument at `index`; an explicit `undefined`
/// at that position IS a supplied argument and is returned for normal
/// coercion.  `required` is the operation's total required-argument count
/// (for the diagnostic message).
pub(in crate::vm::host) fn require_arg(
    args: &[JsValue],
    index: usize,
    interface: &str,
    method: &str,
    required: usize,
) -> Result<JsValue, VmError> {
    args.get(index).copied().ok_or_else(|| {
        VmError::type_error(format!(
            "Failed to execute '{method}' on '{interface}': \
             {required} argument{} required, but only {} present.",
            if required == 1 { "" } else { "s" },
            args.len()
        ))
    })
}

/// Convert the first argument of an IDL `long` reflect setter to its
/// content-attribute serialisation (base-10 decimal `i32`).
///
/// WebIDL §3.2.4.5 converts a `long` modulo 2³² after ToNumber and
/// truncation. The shared helper saturates on overflow instead
/// (#11-webidl-integer-conversion-canonical).
///
/// `Symbol` and `BigInt` arguments throw `TypeError` per spec, raised
/// from `to_number`.
pub(super) fn serialise_long_idl_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<String, VmError> {
    let raw = args.first().copied().unwrap_or(JsValue::Undefined);
    let n = to_number(ctx.vm, raw)?;
    Ok(js_number_to_i32_saturating(n).to_string())
}

/// Coerce a required IDL `long` argument (e.g. `deleteRow(index)`) to
/// its `i32` representation. WebIDL §3.2.4.5 specifies modular conversion.
/// This uses the same saturating helper as [`serialise_long_idl_arg`]
/// (#11-webidl-integer-conversion-canonical).
///
/// Used by HTMLTable family mutation method dispatch sites
/// (`<table>.deleteRow` / `<tr>.insertCell` / etc., slot
/// `#11-tags-T2c-table`) so the spec ToNumber pipeline applies
/// uniformly.  Same `Symbol` / `BigInt` rejection as
/// [`serialise_long_idl_arg`].
pub(super) fn coerce_long_idl_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<i32, VmError> {
    let raw = args.first().copied().unwrap_or(JsValue::Undefined);
    let n = to_number(ctx.vm, raw)?;
    Ok(js_number_to_i32_saturating(n))
}

/// Coerce an optional IDL `long` argument with default value (e.g.
/// `insertRow(optional long index = -1)`) to `i32`. WebIDL §3.6 uses the
/// default for an omitted argument or explicit `undefined`. Other values
/// use the same saturating conversion as [`coerce_long_idl_arg`].
pub(super) fn coerce_optional_long_idl_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    default: i32,
) -> Result<i32, VmError> {
    let raw = args.first().copied().unwrap_or(JsValue::Undefined);
    if matches!(raw, JsValue::Undefined) {
        return Ok(default);
    }
    let n = to_number(ctx.vm, raw)?;
    Ok(js_number_to_i32_saturating(n))
}

/// Coerce a required IDL `double` argument (e.g. `<progress>.value`
/// setter, `<meter>.value` setter) to its `f64` representation.
/// Sibling of [`coerce_long_idl_arg`] for
/// floating-point reflect setters (slot `#11-tags-T2d-interactive`).
///
/// WebIDL §3.2.7 step 1 calls ToNumber. Object conversion can invoke
/// user code. `Symbol` and `BigInt` inputs throw `TypeError`.
/// Step 2 throws `TypeError` for `NaN` and both infinities. HTML
/// §4.10.13 (`progress`) and §4.10.14 (`meter`) both declare `value`
/// as `double`, so this finite-value check applies to both setters.
pub(super) fn coerce_double_idl_arg(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
) -> Result<f64, VmError> {
    let raw = args.first().copied().unwrap_or(JsValue::Undefined);
    let n = to_number(ctx.vm, raw)?;
    if !n.is_finite() {
        return Err(VmError::type_error(
            "value cannot be converted to a finite double per WebIDL §3.2.7",
        ));
    }
    Ok(n)
}
