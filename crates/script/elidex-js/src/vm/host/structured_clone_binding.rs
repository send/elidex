//! `structuredClone` global installation and its WebIDL binding layer
//! (the argument checks, the `options` dictionary read, and the
//! transfer-list conversion that `window.postMessage` shares).
//!
//! The clone algorithm itself is [`super::structured_clone`]; this module
//! only receives `structuredClone`'s arguments and hands `value` to
//! [`super::structured_clone::clone_value`].

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, PropertyKey, VmError};
use super::super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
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
            TransferList::convert(ctx, transfer_val)?.ensure_supported(
                ctx,
                "Failed to execute 'structuredClone' on 'Window'",
            )
        }
        _ => Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': The provided value is not of type 'StructuredSerializeOptions'.",
        )),
    }
}

/// Conversion and HTML §2.7.8 validation occur at different points.
/// The VM supports no transferables, so only emptiness survives conversion.
pub(super) enum TransferList {
    Empty,
    Nonempty,
}

impl TransferList {
    pub(super) fn convert(ctx: &mut NativeContext<'_>, input: JsValue) -> Result<Self, VmError> {
        if matches!(input, JsValue::Undefined) {
            return Ok(Self::Empty);
        }
        let msgs = SeqMessages {
            not_iterable: "transfer is not iterable",
            iter_not_object: "transfer iterator must return an object",
            cap_exceeded: "transfer list is too long",
        };
        // Web IDL §3.2.21.1 and §3.2.13. Convert every item before
        // reporting unsupported transfer, including after the first object.
        let items = webidl_sequence_to_vec(ctx, input, usize::MAX, &msgs, |_, _, value| {
            if matches!(value, JsValue::Object(_)) {
                Ok(())
            } else {
                Err(VmError::type_error("transfer item must be an object"))
            }
        })?;
        Ok(if items.is_empty() {
            Self::Empty
        } else {
            Self::Nonempty
        })
    }

    pub(super) fn ensure_supported(
        self,
        ctx: &NativeContext<'_>,
        prefix: &str,
    ) -> Result<(), VmError> {
        match self {
            Self::Empty => Ok(()),
            Self::Nonempty => Err(VmError::dom_exception(
                ctx.vm.well_known.dom_exc_data_clone_error,
                format!("{prefix}: Transferable objects are not yet supported."),
            )),
        }
    }
}
