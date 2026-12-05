//! Web IDL HeadersInit conversion and Fetch §5.2 header filling.

#![cfg(feature = "engine")]

use super::super::super::value::{JsValue, NativeContext, PropertyKey, StringId, VmError};
use super::super::super::webidl_sequence::{
    webidl_iter_to_vec, webidl_sequence_to_vec, SeqMessages,
};
use super::{append_entry, validate_and_normalise, ObjectId};

/// Converted ByteStrings. The Fetch fill operation checks sequence entry lengths
/// and HTTP field syntax after Web IDL argument conversion.
#[derive(Default)]
pub(in crate::vm::host) struct HeadersInit(Vec<Vec<StringId>>);

impl HeadersInit {
    pub(in crate::vm::host) fn convert(
        ctx: &mut NativeContext<'_>,
        input: JsValue,
        prefix: &str,
    ) -> Result<Self, VmError> {
        let JsValue::Object(id) = input else {
            return Err(VmError::type_error(format!(
                "{prefix}: expected HeadersInit object"
            )));
        };
        let key = PropertyKey::Symbol(ctx.vm.well_known_symbols.iterator);
        let method = ctx.get_property_value(id, key)?;
        let entries = if matches!(method, JsValue::Null | JsValue::Undefined) {
            // #11-headersinit-webidl-record-sequence-conversion: this snapshot omits
            // Symbol keys and does not recheck each descriptor after earlier getters.
            let keys = super::super::super::coerce_format::collect_own_keys_es_order(ctx.vm, id)?;
            let mut entries = Vec::with_capacity(keys.len());
            for key in keys {
                let name = to_byte_string(ctx, JsValue::String(key))?;
                let value = ctx.get_property_value(id, PropertyKey::String(key))?;
                entries.push(vec![name, to_byte_string(ctx, value)?]);
            }
            entries
        } else {
            let iter = ctx.vm.call_value(method, input, &[])?;
            if !matches!(iter, JsValue::Object(_)) {
                return Err(VmError::type_error(
                    "HeadersInit iterator must return an object",
                ));
            }
            let msgs = SeqMessages {
                not_iterable: "HeadersInit entry must be iterable",
                iter_not_object: "HeadersInit iterator must return an object",
                cap_exceeded: "HeadersInit sequence is too long",
            };
            webidl_iter_to_vec(ctx, iter, usize::MAX, msgs.cap_exceeded, |ctx, _, pair| {
                webidl_sequence_to_vec(ctx, pair, usize::MAX, &msgs, |ctx, _, value| {
                    to_byte_string(ctx, value)
                })
            })?
        };
        Ok(Self(entries))
    }

    fn into_entries(
        self,
        ctx: &mut NativeContext<'_>,
        prefix: &str,
    ) -> Result<Vec<(StringId, StringId)>, VmError> {
        self.0
            .into_iter()
            .map(|entry| {
                let [name, value] = entry.as_slice() else {
                    return Err(VmError::type_error(format!(
                        "{prefix}: expected two items per header entry"
                    )));
                };
                validate_and_normalise(ctx.vm, *name, *value, prefix)
            })
            .collect()
    }

    pub(in crate::vm::host) fn fill(
        self,
        ctx: &mut NativeContext<'_>,
        target: ObjectId,
        prefix: &str,
    ) -> Result<(), VmError> {
        for (name, value) in self.into_entries(ctx, prefix)? {
            append_entry(ctx, target, name, value)?;
        }
        Ok(())
    }
}

/// Web IDL §3.2.11 steps 1–2 apply ToString and reject code units above 255.
/// The TypeError message is VM-defined.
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

pub(in crate::vm::host) fn fill_headers_from_init(
    ctx: &mut NativeContext<'_>,
    target: ObjectId,
    input: JsValue,
    prefix: &str,
) -> Result<(), VmError> {
    if matches!(input, JsValue::Undefined) {
        return Ok(());
    }
    HeadersInit::convert(ctx, input, prefix)?.fill(ctx, target, prefix)
}

pub(in crate::vm::host) fn parse_headers_init_entries(
    ctx: &mut NativeContext<'_>,
    input: JsValue,
    prefix: &str,
) -> Result<Vec<(StringId, StringId)>, VmError> {
    HeadersInit::convert(ctx, input, prefix)?.into_entries(ctx, prefix)
}
