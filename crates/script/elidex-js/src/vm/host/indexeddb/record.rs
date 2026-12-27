//! `IDBRecord` (W3C `IndexedDB` 3.0): a snapshot of one record, an item of the
//! `getAllRecords()` result.

#![cfg(feature = "engine")]

use elidex_indexeddb::IdbKey;
use elidex_serialized_value::SerializedValue;

use super::super::super::shape::{self, PropertyAttrs};
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::super::super::VmInner;
use super::super::serialized_value::deserialize_from_storage;
use super::{value, IdbRecordValues};

/// The attribute values of one record, from what the backend read.  Each stays
/// rooted while the later ones are allocated; on return they are in no root.
///
/// # Errors
///
/// A stored value that cannot be deserialized.
pub(super) fn record_values(
    vm: &mut VmInner,
    key: &IdbKey,
    primary_key: &IdbKey,
    stored: Option<SerializedValue>,
) -> Result<IdbRecordValues, VmError> {
    let mut roots = vm.push_stack_scope();
    let key = value::idb_key_to_js(&mut roots, key);
    roots.stack.push(key);
    let primary_key = value::idb_key_to_js(&mut roots, primary_key);
    roots.stack.push(primary_key);
    let value = match stored {
        Some(stored) => deserialize_from_storage(&mut roots, stored)?,
        None => JsValue::Undefined,
    };
    Ok(IdbRecordValues {
        key,
        primary_key,
        value,
    })
}

/// An `IDBRecord` of `record`.  Its attribute values are made here, once, so
/// every read of `value` returns the same object.
///
/// # Errors
///
/// A stored value that cannot be deserialized.
pub(super) fn create_record(
    vm: &mut VmInner,
    record: elidex_indexeddb::Record,
) -> Result<JsValue, VmError> {
    let values = record_values(vm, &record.key, &record.primary_key, record.value)?;
    let mut roots = vm.push_stack_scope();
    roots
        .stack
        .extend([values.key, values.primary_key, values.value]);
    let prototype = roots.idb_record_prototype;
    let id = roots.alloc_object(Object {
        kind: ObjectKind::IdbRecord,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype,
        extensible: true,
    });
    roots.idb_record_states.insert(id, values);
    Ok(JsValue::Object(id))
}

/// Brand-check `this` and read one attribute of its snapshot.
fn attribute(
    ctx: &NativeContext<'_>,
    this: JsValue,
    member: &str,
    read: fn(&IdbRecordValues) -> JsValue,
) -> Result<JsValue, VmError> {
    if let JsValue::Object(id) = this {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::IdbRecord) {
            return Ok(ctx
                .vm
                .idb_record_states
                .get(&id)
                .map_or(JsValue::Undefined, read));
        }
    }
    Err(VmError::type_error(format!(
        "IDBRecord.prototype.{member} called on non-IDBRecord"
    )))
}

pub(super) fn native_record_get_key(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    attribute(ctx, this, "key", |r| r.key)
}

pub(super) fn native_record_get_primary_key(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    attribute(ctx, this, "primaryKey", |r| r.primary_key)
}

pub(super) fn native_record_get_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    attribute(ctx, this, "value", |r| r.value)
}

impl VmInner {
    /// The `Symbol.toStringTag` of `IDBRecord.prototype`.
    pub(super) fn idb_install_record_tag(&mut self, proto: ObjectId) {
        let tag = self.strings.intern("IDBRecord");
        self.define_shaped_property(
            proto,
            PropertyKey::Symbol(self.well_known_symbols.to_string_tag),
            PropertyValue::Data(JsValue::String(tag)),
            shape::PropertyAttrs {
                configurable: true,
                ..PropertyAttrs::BUILTIN
            },
        );
    }
}
