//! Web IDL §3.2.23, records with string keys and values.
//! Keep the original JS key for Get even when conversion changes its spelling.

use super::array_index::{OwnKey, OwnSnapshot};
use super::coerce_format::parse_array_index_u32;
use super::host::{array_buffer, dataset};
use super::value::{JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, StringId, VmError};
use super::VmInner;
use std::collections::HashMap;

/// The caller selects ByteString or USVString conversion. On a string or
/// symbol key these conversions cannot run script. Value conversion can.
pub(super) fn convert_string_record(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
    convert: fn(&mut NativeContext<'_>, JsValue) -> Result<StringId, VmError>,
) -> Result<Vec<(StringId, StringId)>, VmError> {
    let mut frame = ctx.vm.push_stack_scope();
    let source = JsValue::Object(id);
    frame.stack.push(source);
    let mut entries = Vec::new();
    let mut positions = HashMap::new();
    for key in record_keys(&mut frame, id)? {
        // §3.2.23 steps 4.1–4.2. Check before converting even a Symbol.
        let descriptor = key.current(&mut frame, id);
        match descriptor {
            Some(prop) if !prop.enumerable => continue,
            None if !virtual_enumerable(&mut frame, id, key)? => continue,
            _ => {}
        }
        let raw = match key.materialize(&mut frame) {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        };
        let name = convert(&mut NativeContext::new_call(&mut frame), raw)?;
        let value = match descriptor {
            Some(prop) => key.get(&mut frame, id, prop)?,
            None => frame.get_element(source, raw)?,
        };
        let mut step = frame.push_stack_scope();
        step.stack.push(value);
        let converted = convert(&mut NativeContext::new_call(&mut step), value)?;
        // Two different UTF-16 names can convert to the same USVString.
        let position = *positions.entry(name).or_insert(entries.len());
        if position == entries.len() {
            entries.push((name, converted));
        } else {
            entries[position] = (name, converted);
        }
    }
    Ok(entries)
}

// Snapshot the virtual key prefix once. OwnKey::current checks each live descriptor.
fn virtual_length(vm: &VmInner, id: ObjectId) -> usize {
    match vm.get_object(id).kind {
        ObjectKind::StringWrapper(s) => vm.strings.get(s).len(),
        ObjectKind::TypedArray {
            buffer_id,
            byte_length,
            element_kind,
            ..
        } if !array_buffer::is_detached_buffer(vm, buffer_id) => {
            (byte_length / u32::from(element_kind.bytes_per_element())) as usize
        }
        _ => 0,
    }
}

fn record_keys(vm: &mut VmInner, id: ObjectId) -> Result<impl Iterator<Item = OwnKey>, VmError> {
    let len = virtual_length(vm, id);
    let names = match vm.get_object(id).kind {
        ObjectKind::DOMStringMap { .. } => dataset::collect_keys(vm, id),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => super::host::storage::collect_keys(vm, id),
        _ => None,
    }
    .transpose()?
    .unwrap_or_default();
    let own = OwnSnapshot::new(vm, id).into_keys();
    // Virtual indices form a prefix. Do not retain a borrow across Get.
    let mut remaining = own.peekable();
    if len != 0 {
        while let Some(OwnKey::Named(PropertyKey::String(s))) = remaining.peek() {
            if parse_array_index_u32(vm.strings.get(*s)).is_none_or(|i| (i as usize) >= len) {
                break;
            }
            remaining.next();
        }
    }
    Ok((0..len)
        .map(OwnKey::Dense)
        .chain(
            names
                .into_iter()
                .map(|s| OwnKey::Named(PropertyKey::String(s))),
        )
        .chain(remaining))
}

fn virtual_enumerable(vm: &mut VmInner, id: ObjectId, key: OwnKey) -> Result<bool, VmError> {
    let name = match key {
        OwnKey::Dense(_) => return Ok(false),
        OwnKey::Named(PropertyKey::String(s)) => JsValue::String(s),
        OwnKey::Named(PropertyKey::Symbol(_)) => return Ok(false),
    };
    match vm.get_object(id).kind {
        ObjectKind::DOMStringMap { .. } => dataset::try_has(vm, id, name),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => super::host::storage::try_has(vm, id, name),
        _ => None,
    }
    .unwrap_or(Ok(false))
}
