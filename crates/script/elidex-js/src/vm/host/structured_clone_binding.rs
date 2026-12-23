//! `structuredClone` global installation and its WebIDL binding layer
//! (the argument checks, the `options` dictionary read, and the
//! transfer-list conversion that `window.postMessage` shares).
//!
//! The clone algorithm itself is [`super::structured_clone`]; this module
//! only receives `structuredClone`'s arguments and hands `value` to
//! [`super::structured_clone::clone_value`].

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, VmError};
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
/// Web IDL conversion precedes HTML §2.7.8 transfer validation.
/// Errors from getters propagate unchanged.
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
    convert_transfer(ctx, options)?.check(ctx, value)?;

    clone_value(ctx.vm, value)
}

fn convert_transfer(
    ctx: &mut NativeContext<'_>,
    options: JsValue,
) -> Result<TransferList, VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok(TransferList::default()),
        JsValue::Object(opts_id) => {
            // WebIDL dictionary conversion: ordinary `Get` walks
            // proto chain and fires getters — a `storage.get` direct
            // read would silently skip accessor-defined / inherited
            // `transfer` entries.
            let transfer_key = PropertyKey::String(ctx.vm.strings.intern("transfer"));
            let transfer_val = ctx.vm.get_property_value(opts_id, transfer_key)?;
            TransferList::convert(ctx, transfer_val)
        }
        _ => Err(VmError::type_error(
            "Failed to execute 'structuredClone' on 'Window': The provided value is not of type 'StructuredSerializeOptions'.",
        )),
    }
}

/// Conversion and HTML §2.7.8 validation occur at different points.
#[derive(Default)]
pub(super) struct TransferList(Vec<ObjectId>);

impl TransferList {
    pub(super) fn convert(ctx: &mut NativeContext<'_>, input: JsValue) -> Result<Self, VmError> {
        if matches!(input, JsValue::Undefined) {
            return Ok(Self::default());
        }
        let msgs = SeqMessages {
            not_iterable: "transfer is not iterable",
            iter_not_object: "transfer iterator must return an object",
            cap_exceeded: "transfer list is too long",
        };
        // Web IDL §3.2.21.1 and §3.2.13. Convert every item before
        // reporting unsupported transfer, including after the first object.
        let items = webidl_sequence_to_vec(ctx, input, usize::MAX, &msgs, |_, _, value| {
            if let JsValue::Object(id) = value {
                Ok(id)
            } else {
                Err(VmError::type_error("transfer item must be an object"))
            }
        })?;
        Ok(Self(items))
    }

    pub(super) fn check(
        self,
        ctx: &mut NativeContext<'_>,
        message: JsValue,
    ) -> Result<(), VmError> {
        if self.0.is_empty() {
            return Ok(());
        }
        super::structured_clone::check_pending_transfer(ctx.vm, message, &self.0)
    }
}
