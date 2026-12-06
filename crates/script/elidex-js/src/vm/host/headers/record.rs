//! Web IDL §3.2.23 record conversion for HeadersInit.

use super::super::super::coerce_format::{collect_own_keys_es_order, parse_array_index_u32};
use super::super::super::value::{
    JsValue, NativeContext, ObjectId, ObjectKind, PropertyKey, StringId, VmError,
};
use super::super::super::VmInner;
use super::to_byte_string;

pub(super) fn convert_record(
    ctx: &mut NativeContext<'_>,
    id: ObjectId,
) -> Result<Vec<Vec<StringId>>, VmError> {
    let keys = snapshot_keys(ctx.vm, id)?;
    let mut entries = Vec::with_capacity(keys.len());
    for key in keys {
        if !is_own_enumerable(ctx.vm, id, key)? {
            continue;
        }
        let raw = match key {
            PropertyKey::String(s) => JsValue::String(s),
            PropertyKey::Symbol(s) => JsValue::Symbol(s),
        };
        let name = to_byte_string(ctx, raw)?;
        let obj = ctx.vm.get_object(id);
        let value = if obj.storage.get(key, &ctx.vm.shapes).is_some() {
            ctx.get_property_value(id, key)?
        } else {
            // Arguments and boxed strings expose indexed values through numeric element access.
            let lookup = if matches!(
                obj.kind,
                ObjectKind::Arguments { .. } | ObjectKind::StringWrapper(_)
            ) {
                parse_array_index_u32(ctx.vm.strings.get(name))
                    .map_or(raw, |i| JsValue::Number(f64::from(i)))
            } else {
                raw
            };
            ctx.vm.get_element(JsValue::Object(id), lookup)?
        };
        entries.push(vec![name, to_byte_string(ctx, value)?]);
    }
    Ok(entries)
}

fn indexed_length(vm: &VmInner, id: ObjectId) -> usize {
    match &vm.get_object(id).kind {
        ObjectKind::Array { elements } => elements.len(),
        ObjectKind::Arguments { values } => values.len(),
        ObjectKind::StringWrapper(s) => vm.strings.get(*s).len(),
        ObjectKind::TypedArray {
            buffer_id,
            byte_length,
            element_kind,
            ..
        } if !super::super::array_buffer::is_detached_buffer(vm, *buffer_id) => {
            (*byte_length / u32::from(element_kind.bytes_per_element())) as usize
        }
        _ => 0,
    }
}

fn index_present(vm: &VmInner, id: ObjectId, index: usize) -> bool {
    if let ObjectKind::Array { elements } = &vm.get_object(id).kind {
        return elements.get(index).is_some_and(|v| !v.is_empty());
    }
    index < indexed_length(vm, id)
}

fn snapshot_keys(vm: &mut VmInner, id: ObjectId) -> Result<Vec<PropertyKey>, VmError> {
    let mut indices: Vec<usize> = match &vm.get_object(id).kind {
        ObjectKind::Array { elements } => elements
            .iter()
            .enumerate()
            .filter_map(|(i, value)| (!value.is_empty()).then_some(i))
            .collect(),
        _ => (0..indexed_length(vm, id)).collect(),
    };
    let mut names = Vec::new();
    let mut symbols = Vec::new();
    // Named platform objects supply their own key order.
    let is_named_platform_object =
        matches!(vm.get_object(id).kind, ObjectKind::DOMStringMap { .. });
    #[cfg(feature = "compat-webapi")]
    let is_named_platform_object =
        is_named_platform_object || matches!(vm.get_object(id).kind, ObjectKind::Storage { .. });
    if is_named_platform_object {
        names.extend(
            collect_own_keys_es_order(vm, id)?
                .into_iter()
                .map(PropertyKey::String),
        );
    }
    for (key, _) in vm.get_object(id).storage.iter_keys(&vm.shapes) {
        match key {
            PropertyKey::String(s) => match parse_array_index_u32(vm.strings.get(s)) {
                Some(index) => indices.push(index as usize),
                None => names.push(key),
            },
            PropertyKey::Symbol(_) => symbols.push(key),
        }
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices
        .into_iter()
        .map(|i| PropertyKey::String(vm.strings.intern(&i.to_string())))
        .chain(names)
        .chain(symbols)
        .collect())
}

fn is_own_enumerable(vm: &mut VmInner, id: ObjectId, key: PropertyKey) -> Result<bool, VmError> {
    if let Some((_, attrs)) = vm.get_object(id).storage.get(key, &vm.shapes) {
        return Ok(attrs.enumerable);
    }
    let PropertyKey::String(name) = key else {
        return Ok(false);
    };
    let named = match vm.get_object(id).kind {
        ObjectKind::DOMStringMap { .. } => {
            super::super::dataset::try_has(vm, id, JsValue::String(name))
        }
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => super::super::storage::try_has(vm, id, JsValue::String(name)),
        _ => None,
    };
    if let Some(result) = named {
        return result;
    }
    Ok(parse_array_index_u32(vm.strings.get(name))
        .is_some_and(|i| index_present(vm, id, i as usize)))
}
