//! Structured serialization of VM values (HTML §2.7 Safe passing of structured data).
//!
//! A clone is a record made by `serialize` and used up by `deserialize`. The
//! record names strings by the VM's handles, so it stays inside this module: no
//! function here gives one out. A stored value is the string-table form of the
//! record, which names no handle. Source and target are the VM's one realm
//! (VM-defined); a cross-realm or worker clone is
//! `#11-history-state-structured-serialize-fidelity`.
//!
//! # Not covered
//!
//! - `#11-file-filelist-serializable`: File and `FileList` are serializable (File
//!   API §4, §5) and are refused (defect).
//! - `#11-imagedata-serializable`: `ImageData` is serializable (HTML §2.7.1) and
//!   is built as an ordinary object, so its clone is a plain object (defect). The
//!   VM has no `ImageBitmap`.
//! - `#11-messageport-transfer`: `MessagePort` is not transferred. The VM
//!   transfers nothing (VM-defined), so every nonempty list is refused, where HTML
//!   §2.7.8 step 2 admits one.
//! - `#11-offscreen-canvas-worker-transfer`: `OffscreenCanvas` is not transferred.

#![cfg(feature = "engine")]

pub(super) mod classify;
mod deserialize;
mod interfaces;
mod serialize;
#[cfg(test)]
#[expect(unused_imports, reason = "a switch for the tests of `put`")]
pub(in crate::vm) use serialize::break_next_record;
#[cfg(test)]
pub(in crate::vm) mod test_seam;

#[cfg(test)]
use std::cell::Cell;

use elidex_serialized_value::{BigInt, BuildError, Invalid, SerializedValue, StringHandle};
use num_bigint::Sign;

use super::super::value::{BigIntId, JsValue, ObjectId, StringId, VmError};
use super::super::VmInner;

// The pool of the strings gives one id to equal texts. Neither pool removes an entry.
impl StringHandle for StringId {
    type BigInt = BigIntId;
}

type Record = SerializedValue<StringId>;

/// HTML §2.7.5 StructuredSerialize and §2.7.7 StructuredDeserialize in the same
/// realm. The clone is in no root of the collector.
///
/// # Errors
/// What a getter throws; `DataCloneError` for a value that has no clone; a
/// `RangeError` where a list grows past its limit or a RegExp cannot be compiled.
pub(in crate::vm) fn structured_clone(
    vm: &mut VmInner,
    input: JsValue,
) -> Result<JsValue, VmError> {
    let record = serialize::serialize(vm, input)?;
    deserialize::deserialize(vm, record)
}

/// HTML §2.7.5 StructuredSerialize, for a value that is stored (IndexedDB §5.11
/// steps 3-4). It calls getters.
///
/// # Errors
/// What a getter throws; `DataCloneError` for a value that has no clone; a
/// `RangeError` where a list grows past its limit; `UnknownError` for a record
/// that cannot be made or written (VM-defined).
pub(in crate::vm) fn serialize_for_storage(
    vm: &mut VmInner,
    input: JsValue,
) -> Result<SerializedValue, VmError> {
    let record = serialize::serialize(vm, input)?;
    into_table(vm, record).map_err(|_| serializer_defect(vm))
}

/// HTML §2.7.7 StructuredDeserialize of a stored value. It runs no script. The
/// result is in no root of the collector.
///
/// # Errors
/// A `RangeError` where the string pool is full; what deserialization throws for
/// an unknown platform object or a RegExp that cannot be compiled.
pub(in crate::vm) fn deserialize_from_storage(
    vm: &mut VmInner,
    record: SerializedValue,
) -> Result<JsValue, VmError> {
    let record = into_handles(vm, record)
        .map_err(|PoolFull| VmError::range_error("the string pool is full"))?;
    deserialize::deserialize(vm, record)
}

/// The string-table form of `record`, with the text and numbers of the pools.
fn into_table(vm: &VmInner, record: Record) -> Result<SerializedValue, Invalid> {
    record.into_table(
        |name| vm.strings.get(name),
        |n| {
            let (sign, magnitude) = vm.bigints.get(n).to_bytes_le();
            BigInt::new(sign == Sign::Minus, magnitude)
        },
    )
}

/// The string pool has no room for a string of the record.
#[derive(Debug)]
struct PoolFull;

/// The handle form of `record`, its strings and BigInts entered in the pools.
fn into_handles(vm: &mut VmInner, record: SerializedValue) -> Result<Record, PoolFull> {
    let VmInner {
        strings, bigints, ..
    } = vm;
    let empty = strings.intern_utf16(&[]);
    record.into_handles(
        |units| {
            let id = strings.intern_utf16(units);
            #[cfg(test)]
            if REPORT_POOL_FULL.replace(false) {
                return Err(PoolFull);
            }
            // A full pool answers with the empty string's handle.
            if id == empty && !units.is_empty() {
                return Err(PoolFull);
            }
            Ok(id)
        },
        |n| {
            let sign = if n.is_negative() {
                Sign::Minus
            } else {
                Sign::Plus
            };
            // An empty magnitude gives zero whatever the sign is.
            Ok(bigints.alloc(num_bigint::BigInt::from_bytes_le(sign, n.magnitude())))
        },
    )
}

#[cfg(test)]
thread_local! {
    static REPORT_POOL_FULL: Cell<bool> = const { Cell::new(false) };
}

/// Makes the next string that a stored value enters report a full pool.
#[cfg(test)]
#[expect(dead_code, reason = "a switch for the tests of `get`")]
pub(in crate::vm) fn report_pool_full_next() {
    REPORT_POOL_FULL.set(true);
}

/// HTML §2.7.8 StructuredSerializeWithTransfer steps 2 to 5 for a nonempty list,
/// and then a refusal, as the VM delivers no transfer (VM-defined,
/// `#11-messageport-transfer`). The message is serialized for the getters and
/// errors of step 3, and its record is dropped.
///
/// # Errors
/// Always: the first that applies of a transferable that is invalid or comes
/// twice, what the serialization throws, a detached buffer, and the refusal.
pub(in crate::vm) fn check_pending_transfer(
    vm: &mut VmInner,
    input: JsValue,
    buffers: &[ObjectId],
) -> Result<(), VmError> {
    serialize::serialize_with_transferred(vm, input, buffers)?;
    let what = if buffers
        .iter()
        .any(|&id| super::array_buffer::is_detached_buffer(vm, id))
    {
        "detached ArrayBuffer"
    } else {
        "Transferable objects are not yet supported"
    };
    Err(classify::data_clone_error(vm, what))
}

/// The exception for a record that cannot be made (VM-defined).
fn build_error(vm: &mut VmInner, error: BuildError) -> VmError {
    match error {
        BuildError::TooLarge => VmError::range_error("the value is too large to clone"),
        BuildError::Unfilled => serializer_defect(vm),
    }
}

/// The exception for a record that the serializer got wrong, never the page's
/// doing (VM-defined).
fn serializer_defect(vm: &mut VmInner) -> VmError {
    VmError::dom_exception(
        vm.strings.intern("UnknownError"),
        "the value could not be serialized",
    )
}
