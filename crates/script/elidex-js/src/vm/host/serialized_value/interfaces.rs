//! The serializable platform objects: the interface identifier a record holds, and
//! the steps of the interface (HTML §2.7.1 Serializable objects).

use std::sync::Arc;

use elidex_indexeddb::key_path::{BLOB_BYTES_FIELD, BLOB_INTERFACE, BLOB_TYPE_FIELD};
use elidex_serialized_value::{Field, Value};

use super::super::super::value::{ObjectId, StringId, VmError};
use super::super::super::VmInner;
use super::super::blob::{blob_bytes, blob_type, create_blob_from_bytes};
use super::classify::data_clone_error;

type NamedField = (StringId, Field<StringId>);

pub(in crate::vm) struct Interface {
    /// The identifier of the interface, `[[Type]]` of HTML §2.7.4 step 20.3.
    pub(super) name: &'static str,
    /// The fields that the serialization steps set. They run no script.
    pub(super) serialize: fn(&mut VmInner, ObjectId) -> Result<Vec<NamedField>, VmError>,
    /// A new object with the state that the fields give, or `None` where they are
    /// not what `serialize` writes.
    pub(super) deserialize: fn(&mut VmInner, &[NamedField]) -> Option<ObjectId>,
}

/// File API §3, the serialization and deserialization steps of Blob. A Blob's bytes
/// are in memory and never change, so there is no snapshot state, and the clone
/// shares them.
pub(super) static BLOB: Interface = Interface {
    name: BLOB_INTERFACE,
    serialize: |vm, id| {
        let bytes = Field::Bytes(blob_bytes(vm, id));
        let blob_type = Field::Value(Value::String(blob_type(vm, id)));
        Ok(vec![
            (vm.strings.intern(BLOB_BYTES_FIELD), bytes),
            (vm.strings.intern(BLOB_TYPE_FIELD), blob_type),
        ])
    },
    deserialize: |vm, fields| {
        let [(bytes_name, Field::Bytes(bytes)), (type_name, Field::Value(Value::String(blob_type)))] =
            fields
        else {
            return None;
        };
        if *bytes_name != vm.strings.intern(BLOB_BYTES_FIELD)
            || *type_name != vm.strings.intern(BLOB_TYPE_FIELD)
        {
            return None;
        }
        Some(create_blob_from_bytes(vm, Arc::clone(bytes), *blob_type))
    },
};

/// WebCrypto §13.5. The record keeps `[[extractable]]`, so the clone of a key that
/// is not extractable is not either.
pub(super) static CRYPTO_KEY: Interface = Interface {
    name: "CryptoKey",
    serialize: |vm, id| {
        // A wrapper can outlive its key, which `Vm::unbind` clears.
        let Some(key) = vm.crypto_key_states.get(&id) else {
            return Err(data_clone_error(vm, "CryptoKey"));
        };
        let strings = &mut vm.strings;
        Ok(elidex_api_crypto::serialized::to_fields(key, |text| {
            strings.intern(text)
        }))
    },
    deserialize: |vm, fields| {
        let key =
            elidex_api_crypto::serialized::from_fields(fields, |&id| vm.strings.get_utf8(id))?;
        Some(vm.alloc_crypto_key(key))
    },
};

/// Every interface a record can hold an object of.
pub(super) static INTERFACES: [&Interface; 2] = [&BLOB, &CRYPTO_KEY];
