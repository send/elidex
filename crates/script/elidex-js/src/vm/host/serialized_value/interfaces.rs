//! The steps of the serializable platform objects (HTML §2.7.1 Serializable
//! objects).

use std::sync::Arc;

use elidex_indexeddb::key_path::{
    BLOB_BYTES_FIELD, BLOB_INTERFACE, BLOB_TYPE_FIELD, FILE_INTERFACE, FILE_LAST_MODIFIED_FIELD,
    FILE_NAME_FIELD,
};
use elidex_serialized_value::{Field, Num, Value};

use super::super::super::coerce::f64_to_int64;
use super::super::super::value::{ObjectId, StringId, VmError};
use super::super::super::VmInner;
use super::super::blob::{blob_bytes, blob_type, create_blob_from_bytes};
use super::super::canvas::image_data::{image_data_from_state, image_data_state};
use super::super::dom_exception::released_row_error;
use super::super::dom_rect::DomRectState;
use super::super::file::{create_file_from_bytes, file_name_and_time};
use super::super::platform_object::{generic_interface, GenericInterface};
use super::classify::data_clone_error;
use super::deserialize::Targets;
use super::serialize::Serializer;

type NamedField = (StringId, Field<StringId>);

/// The steps of one interface. They run no script. A record is stored, so
/// `deserialize` must accept every list of fields that `serialize` ever wrote.
pub(in crate::vm) struct Steps {
    /// The fields that the serialization steps set.
    pub(super) serialize: fn(&mut Serializer<'_>, ObjectId) -> Result<Vec<NamedField>, VmError>,
    /// A new object with the state that the fields give, or `None` where they are
    /// not what `serialize` writes.
    pub(super) deserialize: fn(&mut Targets<'_>, &[NamedField]) -> Option<ObjectId>,
}

fn named<const N: usize>(
    vm: &mut VmInner,
    fields: [(&str, Field<StringId>); N],
) -> Vec<NamedField> {
    let fields = fields.map(|(name, field)| (vm.strings.intern(name), field));
    fields.into()
}

/// Whether the code units of `id` are those of `text`.
pub(super) fn is_text(vm: &VmInner, id: StringId, text: &str) -> bool {
    text.encode_utf16().eq(vm.strings.get(id).iter().copied())
}

/// What the fields hold, where they are those of `names` and in that order.
fn contents<'f, const N: usize>(
    vm: &VmInner,
    fields: &'f [NamedField],
    names: [&str; N],
) -> Option<[&'f Field<StringId>; N]> {
    let fields: &[NamedField; N] = fields.try_into().ok()?;
    let mut pairs = fields.iter().zip(names);
    pairs
        .all(|((name, _), wanted)| is_text(vm, *name, wanted))
        .then(|| fields.each_ref().map(|(_, field)| field))
}

fn number(n: f64) -> Field<StringId> {
    Field::Value(Value::Number(Num::new(n)))
}

/// The bytes and the type of a Blob or a File.
fn blob_fields(vm: &VmInner, id: ObjectId) -> [(&'static str, Field<StringId>); 2] {
    let bytes = Field::Bytes(blob_bytes(vm, id));
    let blob_type = Field::Value(Value::String(blob_type(vm, id)));
    [(BLOB_BYTES_FIELD, bytes), (BLOB_TYPE_FIELD, blob_type)]
}

/// File API §3, the serialization and deserialization steps of Blob. A Blob's bytes
/// are in memory and never change, so there is no snapshot state, and the clone
/// shares them.
pub(super) static BLOB: Steps = Steps {
    serialize: |s, id| {
        let fields = blob_fields(&s.vm, id);
        Ok(named(&mut s.vm, fields))
    },
    deserialize: |t, fields| {
        let [Field::Bytes(bytes), Field::Value(Value::String(blob_type))] =
            contents(&t.vm, fields, [BLOB_BYTES_FIELD, BLOB_TYPE_FIELD])?
        else {
            return None;
        };
        Some(create_blob_from_bytes(
            &mut t.vm,
            Arc::clone(bytes),
            *blob_type,
        ))
    },
};

/// File API §4, the serialization and deserialization steps of File: the fields of a
/// Blob, then the name and the modification time, a `long long`.
pub(super) static FILE: Steps = Steps {
    serialize: |s, id| {
        let [bytes, file_type] = blob_fields(&s.vm, id);
        let (name, last_modified) = file_name_and_time(&s.vm, id);
        let name = Field::Value(Value::String(name));
        Ok(named(
            &mut s.vm,
            [
                bytes,
                file_type,
                (FILE_NAME_FIELD, name),
                (FILE_LAST_MODIFIED_FIELD, number(last_modified)),
            ],
        ))
    },
    deserialize: |t, fields| {
        let names = [
            BLOB_BYTES_FIELD,
            BLOB_TYPE_FIELD,
            FILE_NAME_FIELD,
            FILE_LAST_MODIFIED_FIELD,
        ];
        let [Field::Bytes(bytes), Field::Value(Value::String(file_type)), Field::Value(Value::String(name)), Field::Value(Value::Number(last_modified))] =
            contents(&t.vm, fields, names)?
        else {
            return None;
        };
        let last_modified = last_modified.get();
        // The attribute has only values that the conversion gives.
        if f64_to_int64(last_modified).to_bits() != last_modified.to_bits() {
            return None;
        }
        Some(create_file_from_bytes(
            &mut t.vm,
            *name,
            *file_type,
            Arc::clone(bytes),
            last_modified,
        ))
    },
};

pub(super) const CRYPTO_KEY_INTERFACE: &str = "CryptoKey";

/// WebCrypto §13.5. The record keeps `[[extractable]]`, so the clone of a key that
/// is not extractable is not either.
pub(super) static CRYPTO_KEY: Steps = Steps {
    serialize: |s, id| {
        let vm = &mut *s.vm;
        // A wrapper can outlive its key, which ends with the document.
        let Some(key) = vm.crypto_key_states.get(&id) else {
            return Err(released_row_error(vm, CRYPTO_KEY_INTERFACE));
        };
        let strings = &mut vm.strings;
        Ok(elidex_api_crypto::serialized::to_fields(key, |text| {
            strings.intern(text)
        }))
    },
    deserialize: |t, fields| {
        let vm = &mut *t.vm;
        let key =
            elidex_api_crypto::serialized::from_fields(fields, |&id| vm.strings.get_utf8(id))?;
        Some(vm.alloc_crypto_key(key))
    },
};

const DOM_EXCEPTION_FIELDS: [&str; 2] = ["name", "message"];

/// Web IDL §4.4. The VM's exceptions have no `[[Stack]]`, so step 3 of the
/// serialization steps writes nothing (VM-defined).
pub(in crate::vm::host) static DOM_EXCEPTION: Steps = Steps {
    serialize: |s, id| {
        let Some(state) = s.vm.dom_exception_state(id) else {
            return Err(data_clone_error(&s.vm, "DOMException"));
        };
        let [name, message] = DOM_EXCEPTION_FIELDS;
        let text = |text| Field::Value(Value::String(text));
        Ok(named(
            &mut s.vm,
            [(name, text(state.name)), (message, text(state.message))],
        ))
    },
    deserialize: |t, fields| {
        let [Field::Value(Value::String(name)), Field::Value(Value::String(message))] =
            contents(&t.vm, fields, DOM_EXCEPTION_FIELDS)?
        else {
            return None;
        };
        Some(t.vm.alloc_dom_exception(*name, *message))
    },
};

const DOM_RECT_FIELDS: [&str; 4] = ["x", "y", "width", "height"];

/// Geometry Interfaces §7, for both interfaces.
fn serialize_rect(s: &mut Serializer<'_>, id: ObjectId) -> Result<Vec<NamedField>, VmError> {
    let Some(rect) = s.vm.dom_rect_state(id) else {
        return Err(data_clone_error(&s.vm, "DOMRect"));
    };
    let [x, y, width, height] = DOM_RECT_FIELDS;
    Ok(named(
        &mut s.vm,
        [
            (x, number(rect.x)),
            (y, number(rect.y)),
            (width, number(rect.width)),
            (height, number(rect.height)),
        ],
    ))
}

fn deserialize_rect(
    t: &mut Targets<'_>,
    interface: GenericInterface,
    fields: &[NamedField],
) -> Option<ObjectId> {
    let [Field::Value(Value::Number(x)), Field::Value(Value::Number(y)), Field::Value(Value::Number(width)), Field::Value(Value::Number(height))] =
        contents(&t.vm, fields, DOM_RECT_FIELDS)?
    else {
        return None;
    };
    let state = DomRectState {
        x: x.get(),
        y: y.get(),
        width: width.get(),
        height: height.get(),
    };
    Some(t.vm.alloc_dom_rect(interface, state))
}

pub(in crate::vm::host) static DOM_RECT: Steps = Steps {
    serialize: serialize_rect,
    deserialize: |t, fields| deserialize_rect(t, generic_interface!(DOMRect), fields),
};

pub(in crate::vm::host) static DOM_RECT_READ_ONLY: Steps = Steps {
    serialize: serialize_rect,
    deserialize: |t, fields| deserialize_rect(t, generic_interface!(DOMRectReadOnly), fields),
};

const IMAGE_DATA_FIELDS: [&str; 3] = ["data", "width", "height"];

/// HTML §8.11.1. The VM's `ImageData` has no `colorSpace` and no `pixelFormat`, so
/// steps 4 and 5 write nothing (VM-defined).
pub(in crate::vm::host) static IMAGE_DATA: Steps = Steps {
    serialize: |s, id| {
        let Some((array, width, height)) = image_data_state(&s.vm, id) else {
            return Err(data_clone_error(&s.vm, "ImageData"));
        };
        let array = Field::Value(s.leaf(array)?);
        let [data_name, width_name, height_name] = IMAGE_DATA_FIELDS;
        Ok(named(
            &mut s.vm,
            [
                (data_name, array),
                (width_name, number(width)),
                (height_name, number(height)),
            ],
        ))
    },
    deserialize: |t, fields| {
        let [Field::Value(Value::Node(array)), Field::Value(Value::Number(width)), Field::Value(Value::Number(height))] =
            contents(&t.vm, fields, IMAGE_DATA_FIELDS)?
        else {
            return None;
        };
        let array = t.made(*array)?;
        image_data_from_state(&mut t.vm, array, width.get(), height.get())
    },
};

/// The identifier and the steps of the serializable interfaces that
/// `PlatformInterface` does not have.
pub(super) static INTERFACES: [(&str, &Steps); 3] = [
    (BLOB_INTERFACE, &BLOB),
    (FILE_INTERFACE, &FILE),
    (CRYPTO_KEY_INTERFACE, &CRYPTO_KEY),
];

#[cfg(test)]
mod tests {
    use elidex_plugin::PlatformInterface;

    #[test]
    fn an_interface_has_its_steps_in_one_place() {
        for (name, _) in super::INTERFACES {
            assert!(
                PlatformInterface::ALL.iter().all(|i| i.name() != name),
                "{name}"
            );
        }
    }
}
