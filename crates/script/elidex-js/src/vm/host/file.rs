//! `File` interface (File API §4) — `Blob` subclass.
//!
//! ```text
//! File instance (ObjectKind::File, payload-free)
//!   → File.prototype  (this module)
//!     → Blob.prototype  (vm/host/blob.rs)
//!       → Object.prototype
//! ```
//!
//! ## Storage design (v1.2 simplification of plan v1.1)
//!
//! Each File has its own `ObjectId` with `ObjectKind::File` (brand
//! distinct from `Blob`).  The bytes + MIME type live in
//! [`super::super::VmInner::blob_data`] keyed by the File's own
//! `ObjectId` — so inherited `Blob.prototype.size` / `.type` /
//! `.slice()` / `.text()` / `.stream()` / `.arrayBuffer()` accessors
//! work after widening their brand checks to accept `Blob | File`
//! (see [`super::blob::require_blob_or_file_this`]).  The File-only
//! side-table here carries the spec-extension fields
//! (`name`, `lastModified`) that Blob does not have.
//!
//! This avoids the alternative "inner Blob ObjectId" design (plan v1.1)
//! which required an extra allocation per File + GC trace fan-out for
//! the inner Blob — the simpler design matches the spec's single
//! inheritance semantics (File IS-A Blob).
//!
//! ## Scope
//!
//! - File and Blob share BlobPart conversion and byte processing.
//! - `.name` preserves the supplied USVString (File API §4.1 step 2).
//! - `.lastModified` IDL readonly attr (long long, epoch ms; default
//!   `Date.now()` at construction time per FileAPI §4.1 step 3).
//! - File API §4.1 step 1 delegates to blob-part processing (§3.1.1).
//!   With native endings, string parts use CRLF on Windows and LF elsewhere.
//!   BufferSource and Blob parts retain their bytes.

#![cfg(feature = "engine")]

use std::sync::Arc;

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, StringId,
    VmError,
};
use super::super::webidl_string::to_usv_string;
use super::super::{NativeFn, VmInner};
use super::blob::{
    parse_blob_options_endings, parse_blob_options_type, process_blob_parts, BlobData, EndingsKind,
};
use super::events::install_ctor;

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// Per-`File` out-of-band state, keyed in
/// [`super::super::VmInner::file_data`] by the instance's `ObjectId`.
///
/// Only carries File-specific extension fields — bytes + MIME type
/// live alongside Blob entries in [`super::super::VmInner::blob_data`]
/// keyed by the same `ObjectId` (the File IS-A Blob in WebIDL terms).
#[derive(Debug)]
pub(crate) struct FileSideData {
    /// Filename stored by the constructor and returned by the name getter.
    pub(crate) name: StringId,
    /// `File.lastModified` long long, epoch ms.  Default `Date.now()`
    /// at construction time per FileAPI §4.1 step 3.  Stored as f64
    /// because JS Number is the only numeric representation; values
    /// are coerced from WebIDL `long long` at ctor time.
    pub(crate) last_modified_ms: f64,
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Allocate `File.prototype` (chains through `Blob.prototype` per
    /// FileAPI §4 inheritance), install the `name` + `lastModified`
    /// accessors, and expose the `File` constructor on the global object.
    ///
    /// Must run after `register_blob_global` because the prototype
    /// chains on `blob_prototype`.
    pub(in crate::vm) fn register_file_global(&mut self) {
        let blob_proto = self
            .blob_prototype
            .expect("register_file_global called before register_blob_global");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(blob_proto),
            extensible: true,
        });
        self.install_file_members(proto_id);
        self.file_prototype = Some(proto_id);

        install_ctor(
            self,
            proto_id,
            "File",
            native_file_constructor,
            self.well_known.file_global,
            super::super::value::CallShape::ConstructorOnly,
        );
    }

    fn install_file_members(&mut self, proto_id: ObjectId) {
        let accessors: [(StringId, NativeFn); 2] = [
            (self.well_known.name, native_file_get_name as NativeFn),
            (
                self.well_known.last_modified,
                native_file_get_last_modified as NativeFn,
            ),
        ];
        for (name_sid, getter) in accessors {
            self.install_accessor_pair(
                proto_id,
                name_sid,
                getter,
                None,
                PropertyAttrs::WEBIDL_RO_ACCESSOR,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Brand check
// ---------------------------------------------------------------------------

fn require_file_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "File.prototype.{method} called on non-File"
        )));
    };
    if matches!(ctx.vm.get_object(id).kind, ObjectKind::File) {
        Ok(id)
    } else {
        Err(VmError::type_error(format!(
            "File.prototype.{method} called on non-File"
        )))
    }
}

// ---------------------------------------------------------------------------
// Constructor
// ---------------------------------------------------------------------------

/// `new File(fileBits, fileName, options?)` (File API §4.1).
fn native_file_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(inst_id) = this else {
        unreachable!("constructor `this` is always an Object after `do_new`");
    };

    // WebIDL `required` enforcement — both `fileBits` and `fileName`
    // are required positional args; missing them is a TypeError
    // before any coercion (File API §4 interface declaration).
    if args.len() < 2 {
        return Err(VmError::type_error(format!(
            "Failed to construct 'File': 2 arguments required, but only {} present.",
            args.len()
        )));
    }
    let bits_arg = args[0];
    let name_arg = args[1];
    let options_arg = args.get(2).copied().unwrap_or(JsValue::Undefined);

    let (bytes, (name_sid, type_sid, last_modified_ms)) =
        process_blob_parts(ctx, Some(bits_arg), |ctx| {
            let name = to_usv_string(ctx, name_arg)?;
            let (mime, endings, modified) = parse_file_options(ctx, options_arg)?;
            Ok((endings, (name, mime, modified)))
        })?;

    // Promote the pre-allocated Ordinary instance to File — do not
    // touch `prototype` so the `new.target.prototype` chain installed
    // by `do_new` survives (PR5a2 R7.2/R7.3 lesson, same invariant as
    // Blob ctor).
    ctx.vm.get_object_mut(inst_id).kind = ObjectKind::File;
    // Insert into BOTH side-tables.  blob_data is keyed by the File's
    // own ObjectId so inherited Blob.prototype accessors (size / type /
    // slice / text / stream / arrayBuffer) work transparently once
    // their brand checks accept Blob | File.
    ctx.vm
        .blob_data
        .insert(inst_id, BlobData { type_sid, bytes });
    ctx.vm.file_data.insert(
        inst_id,
        FileSideData {
            name: name_sid,
            last_modified_ms,
        },
    );

    Ok(JsValue::Object(inst_id))
}

/// The name and the modification time of the File `id`.
pub(super) fn file_name_and_time(vm: &VmInner, id: ObjectId) -> (StringId, f64) {
    vm.file_data
        .get(&id)
        .map_or((vm.well_known.empty, 0.0), |file| {
            (file.name, file.last_modified_ms)
        })
}

/// A `File` that the VM makes itself.
pub(super) fn create_file_from_bytes(
    vm: &mut VmInner,
    name: StringId,
    type_sid: StringId,
    bytes: Arc<[u8]>,
    last_modified_ms: f64,
) -> ObjectId {
    let prototype = vm.file_prototype;
    let id = vm.alloc_object(Object {
        kind: ObjectKind::File,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype,
        extensible: true,
    });
    vm.blob_data.insert(id, BlobData { type_sid, bytes });
    vm.file_data.insert(
        id,
        FileSideData {
            name,
            last_modified_ms,
        },
    );
    id
}

/// Parse the options dict into `(type, endings, lastModified)`.
/// FileAPI §4.1 step 3 — `lastModified` defaults to "current epoch
/// timestamp" (i.e. `Date.now()` at construction time).
fn parse_file_options(
    ctx: &mut NativeContext<'_>,
    options: JsValue,
) -> Result<(StringId, EndingsKind, f64), VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok((
            ctx.vm.well_known.empty,
            EndingsKind::Transparent,
            super::super::natives_date::now_epoch_ms(),
        )),
        JsValue::Object(opts_id) => {
            // Web IDL §3.2.17 visits inherited members first, in lexical order.
            let endings = parse_blob_options_endings(ctx, options, "File")?;
            let type_sid = parse_blob_options_type(ctx, options)?;
            let last_modified_key = PropertyKey::String(ctx.vm.well_known.last_modified);
            let last_modified_val = ctx.get_property_value(opts_id, last_modified_key)?;
            let last_modified_ms = match last_modified_val {
                JsValue::Undefined => super::super::natives_date::now_epoch_ms(),
                other => {
                    // WebIDL `long long` coercion: ToNumber then
                    // ToInt64 (truncate toward zero, modulo 2^64).
                    // For File.lastModified, negative and large
                    // values are spec-allowed (the value is opaque
                    // to UA — just stored verbatim).
                    let n = super::super::coerce::to_number(ctx.vm, other)?;
                    // Truncate to long long range — finite trunc, NaN → 0.
                    // Normalize `-0` (from e.g. `-0.5.trunc()`) to `+0`
                    // per WebIDL §3.2.4.7 `long long` and §3.2.4.9 ConvertToInt.
                    if n.is_finite() {
                        let t = n.trunc();
                        if t == 0.0 {
                            0.0
                        } else {
                            t
                        }
                    } else {
                        0.0
                    }
                }
            };
            Ok((type_sid, endings, last_modified_ms))
        }
        _ => Err(VmError::type_error(
            "Failed to construct 'File': options must be an object",
        )),
    }
}

// ---------------------------------------------------------------------------
// Accessors
// ---------------------------------------------------------------------------

fn native_file_get_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_file_this(ctx, this, "name")?;
    Ok(JsValue::String(file_name_and_time(ctx.vm, id).0))
}

fn native_file_get_last_modified(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_file_this(ctx, this, "lastModified")?;
    Ok(JsValue::Number(file_name_and_time(ctx.vm, id).1))
}
