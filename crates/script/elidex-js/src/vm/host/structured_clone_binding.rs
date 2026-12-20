//! `structuredClone` global installation and its WebIDL binding layer
//! (the argument checks, the `options` dictionary read, and the
//! transfer-list conversion that `window.postMessage` shares).
//!
//! The clone algorithm itself is [`super::structured_clone`]; this module
//! only receives `structuredClone`'s arguments and hands `value` to
//! [`super::structured_clone::clone_value`].

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, ObjectKind, PropertyKey, VmError};
use super::super::VmInner;
use super::structured_clone::clone_value;

// ---------------------------------------------------------------------------
// Global registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install `window.structuredClone` — runs during
    /// `register_globals()` after `register_blob_global()` /
    /// `register_array_buffer_global()` so the wrapper-allocation
    /// helpers have their prototypes in place.
    pub(in crate::vm) fn register_structured_clone_global(&mut self) {
        let name = "structuredClone";
        let fn_id = self.create_native_function(name, native_structured_clone);
        let name_sid = self.strings.intern(name);
        self.globals.insert(name_sid, JsValue::Object(fn_id));
    }
}

/// HTML §2.7.11 `structuredClone(value, options?)` binding.
///
/// Binding-level checks: missing `value` → sync `TypeError`,
/// non-empty `options.transfer` → rejected synchronously
/// (the VM supports no transferable — a VM-defined restriction against
/// HTML §2.7.8 StructuredSerializeWithTransfer step 2, which admits a
/// non-empty list; receivers `#11-messageport-transfer` and
/// `#11-offscreen-canvas-worker-transfer`; a non-empty list is therefore
/// never satisfiable).
///
/// All post-binding failures (unsupported `ObjectKind` inside
/// `value`) throw `DOMException("DataCloneError")` synchronously —
/// structuredClone is itself synchronous (no Promise wrapping), so
/// the error surface is the standard throw path.
fn native_structured_clone(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(&value) = args.first() else {
        return Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': 1 argument required, but only 0 present.",
        ));
    };

    // Only an empty transfer list is accepted; see
    // `ensure_empty_transfer_list` for how each input is judged empty.
    let options = args.get(1).copied().unwrap_or(JsValue::Undefined);
    validate_transfer(ctx, options)?;

    clone_value(ctx.vm, value)
}

fn validate_transfer(ctx: &mut NativeContext<'_>, options: JsValue) -> Result<(), VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok(()),
        JsValue::Object(opts_id) => {
            // WebIDL dictionary conversion: ordinary `Get` walks
            // proto chain and fires getters — a `storage.get` direct
            // read would silently skip accessor-defined / inherited
            // `transfer` entries.
            let transfer_key = PropertyKey::String(ctx.vm.strings.intern("transfer"));
            let transfer_val = ctx.vm.get_property_value(opts_id, transfer_key)?;
            ensure_empty_transfer_list(
                ctx,
                transfer_val,
                "Failed to execute 'structuredClone' on 'Window'",
            )
        }
        _ => Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': The provided value is not of type 'StructuredSerializeOptions'.",
        )),
    }
}

/// Check that a transfer-list argument (WebIDL `sequence<object>`) is empty.
///
/// - `undefined` (the argument or member is missing) is accepted.
/// - An Array is judged by its stored elements alone: none is accepted, any
///   is rejected.  Its `@@iterator` is never read, a defect against WebIDL
///   §3.2.21 steps 2-3 (`GetMethod`, then a `TypeError` when the method is
///   undefined), so an Array whose `@@iterator` is overridden or undefined
///   can get the wrong outcome: slot `#11-webidl-sequence-dense-array-fast-path`.
/// - Any other Object is judged by its iterator: accepted when the first
///   `next()` reports done, rejected when it yields an item.  One that is not
///   iterable (e.g. a plain `{}`, or an Object whose `@@iterator` is
///   undefined) throws `TypeError` per WebIDL §3.2.21 step 3.
/// - `null` is also accepted, a defect against WebIDL §3.2.21 step 1 (a
///   value that is not an Object throws a `TypeError`): slot
///   `#11-webidl-sequence-null-transfer`.
/// - Any other primitive throws `TypeError` per step 1.
///
/// "Rejected" above is a `DataCloneError`.  VM-defined restriction: the VM
/// supports no transferable (receivers `#11-messageport-transfer`,
/// `#11-offscreen-canvas-worker-transfer`).
///
/// Shared by `structuredClone`'s
/// `StructuredSerializeOptions.transfer` and
/// `window.postMessage`'s transfer argument (legacy and dict form).
pub(super) fn ensure_empty_transfer_list(
    ctx: &mut NativeContext<'_>,
    transfer: JsValue,
    err_prefix: &str,
) -> Result<(), VmError> {
    match transfer {
        JsValue::Undefined | JsValue::Null => Ok(()),
        JsValue::Object(obj_id) => {
            // ⚠ Dense-Array read, so an Array whose `Symbol.iterator` is
            // overridden does not go through §3.2.21 step 2's `GetMethod`.
            // Slot: `#11-webidl-sequence-dense-array-fast-path`.
            if let ObjectKind::Array { elements, .. } = &ctx.vm.get_object(obj_id).kind {
                if elements.is_empty() {
                    return Ok(());
                }
                return Err(VmError::dom_exception(
                    ctx.vm.well_known.dom_exc_data_clone_error,
                    format!("{err_prefix}: Transferable objects are not yet supported."),
                ));
            }
            // Non-Array object → probe `@@iterator` (WebIDL §3.2.21
            // step 2-3).  Missing `@@iterator` → TypeError, not
            // DataCloneError.
            let iter_key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
            let iter_method = ctx.vm.get_property_value(obj_id, iter_key)?;
            let iter_fn = match iter_method {
                JsValue::Undefined | JsValue::Null => {
                    return Err(VmError::type_error(format!(
                        "{err_prefix}: transfer is not iterable"
                    )));
                }
                JsValue::Object(id) if ctx.vm.get_object(id).kind.is_callable() => iter_method,
                _ => {
                    return Err(VmError::type_error(format!(
                        "{err_prefix}: @@iterator is not callable"
                    )));
                }
            };
            // Invoke the iterator and probe just the first `next()`.
            // Empty iterable → OK; non-empty → rejected (VM-defined:
            // no transferable is supported).
            let iter = ctx.vm.call_value(iter_fn, transfer, &[])?;
            if !matches!(iter, JsValue::Object(_)) {
                return Err(VmError::type_error(format!(
                    "{err_prefix}: @@iterator must return an object"
                )));
            }
            // An `Err` from `iter_next_with_method` comes from calling `.next()`, from
            // its result not being an Object, or from reading `done` /
            // `value` off that result — per ECMA-262 §7.4.9 / §7.4.10
            // (IteratorStep / IteratorStepValue), the spec sets
            // `iteratorRecord.[[Done]] = true` and propagates the
            // completion WITHOUT invoking `IteratorClose`.  WebIDL
            // §3.2.21.1 "Creating a sequence from an iterable" inherits
            // that behaviour via `?`.  Same convention documented
            // in `headers.rs` (`parse_init`) and `blob.rs`
            // (`blob_ctor_parts`); propagating the error via `?`
            // is spec-compliant.
            let (mut frame, next) = ctx.vm.root_iterator(iter)?;
            if frame.iter_next_with_method(iter, next)?.is_none() {
                Ok(())
            } else {
                // The close and the order of exceptions are VM-defined:
                // WebIDL §3.2.21.1 iterates to completion and has no
                // IteratorClose step. The VM stops at the first item, calls
                // `.return()`, and lets a throw from it win over the
                // DataCloneError. ECMA-262 §7.4.11 step 5 would keep the
                // original throw completion instead (slot
                // `#11-vm-iteratorclose-precedence-convention`).
                if let Some(close_err) = frame.iter_close(iter).err() {
                    return Err(close_err);
                }
                Err(VmError::dom_exception(
                    frame.well_known.dom_exc_data_clone_error,
                    format!("{err_prefix}: Transferable objects are not yet supported."),
                ))
            }
        }
        _ => Err(VmError::type_error(format!(
            "{err_prefix}: transfer is not iterable"
        ))),
    }
}
