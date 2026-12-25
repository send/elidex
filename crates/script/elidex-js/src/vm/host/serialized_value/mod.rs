//! Structured serialization of VM values (HTML §2.7 Safe passing of structured data).
//!
//! A clone is a record made by `serialize` and used up by `deserialize`. The
//! record names strings by the VM's handles, so it stays inside this module: no
//! function here gives one out. Source and target are the VM's one realm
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
pub(in crate::vm) mod test_seam;

use elidex_serialized_value::{BuildError, SerializedValue, StringHandle};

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
        // A defect of the serializer, never the page's doing.
        BuildError::Unfilled => VmError::dom_exception(
            vm.strings.intern("UnknownError"),
            "the value could not be serialized",
        ),
    }
}
