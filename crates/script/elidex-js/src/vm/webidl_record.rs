//! Web IDL §3.2.23, records with string keys and values.
//! Keep the original JS key for Get even when conversion changes its spelling.

use super::array_index::OwnSnapshot;
use super::value::{JsValue, NativeContext, ObjectId, PropertyKey, StringId, VmError};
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
    for key in OwnSnapshot::capture(&mut frame, id)?.into_keys() {
        // §3.2.23 steps 4.1–4.2. Check before converting even a Symbol.
        let Some(prop) = key.current(&mut frame, id)? else {
            continue;
        };
        if !prop.enumerable {
            continue;
        }
        let raw = match key.materialize(&mut frame) {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        };
        let name = convert(&mut NativeContext::new_call(&mut frame), raw)?;
        let value = key.get(&mut frame, id, prop)?;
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
