//! `Blob` interface (File API §3, minimal Phase 2 form).
//!
//! `Blob` is a WebIDL interface rooted at `Object` — not an
//! `EventTarget`, not a `Node`.  Prototype chain:
//!
//! ```text
//! Blob instance (ObjectKind::Blob, payload-free)
//!   → Blob.prototype  (this module)
//!     → Object.prototype
//! ```
//!
//! ## Scope
//!
//! - `new Blob(blobParts?, options?)` accepts a sequence of BlobPart values
//!   and an optional dictionary with `type` and `endings` members.
//! - `.size` / `.type` IDL readonly attrs — authoritative internal
//!   slot (PR5a2 R7.1 lesson: `delete blob.size` must not break
//!   reads).
//! - `.slice(start?, end?, contentType?)` — range copy with
//!   optional type override.
//! - `.text()` / `.arrayBuffer()` — Promise-returning body reads.
//!   `.text()` uses `String::from_utf8_lossy` (TextDecoder comes
//!   with the next tranche).
//!
//! ## Deferred
//!
//! - See [`parse_blob_options_type`] for the constructor’s type validation gap.
//!
//! ## File subclass integration (slot `#11-file-api`)
//!
//! `File` extends `Blob` per FileAPI §4.  Each File has its own
//! `ObjectKind::File` discriminator with bytes stored in
//! [`VmInner::blob_data`] keyed by the File's own `ObjectId`.  The
//! Blob.prototype accessors (`size` / `type` / `slice` / `text` /
//! `stream` / `arrayBuffer`) accept either kind via
//! [`require_blob_or_file_this`], routing all reads through
//! `blob_data` directly.  Line-ending normalisation for `endings:
//! "native"` is implemented in [`process_blob_parts`]
//! and used by both Blob and File ctors.

#![cfg(feature = "engine")]

use std::sync::Arc;

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, StringId, VmError,
};
use super::super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
use super::super::{NativeFn, VmInner};
use super::array_buffer::relative_index;

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// Per-`Blob` out-of-band state, keyed in
/// [`super::super::VmInner::blob_data`] by the instance's
/// `ObjectId`.  Bytes are an `Arc<[u8]>` so whole-buffer ownership
/// can be shared cheaply (e.g. `.arrayBuffer()` hands a cloned
/// `Arc` to the new ArrayBuffer without copying).  `.slice()`
/// currently materialises a fresh `Arc<[u8]>` for the selected
/// sub-range rather than creating a shared offset/length view —
/// same trade-off as `ArrayBuffer.prototype.slice` (copy-on-slice
/// until the backing store is refactored to support shared
/// sub-range references).
///
/// `type_sid` holds the type returned by the accessor. An empty type uses
/// `well_known.empty`. See [`parse_blob_options_type`] for constructor input.
#[derive(Debug)]
pub(crate) struct BlobData {
    pub(crate) type_sid: StringId,
    pub(crate) bytes: Arc<[u8]>,
}

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Allocate `Blob.prototype`, install its accessor / method
    /// suite, and expose the `Blob` constructor on the global object.
    ///
    /// Runs during `register_globals()` after `register_prototypes`.
    ///
    /// # Panics
    ///
    /// Panics if `object_prototype` is `None` — indicates a
    /// mis-ordered registration pass.
    pub(in crate::vm) fn register_blob_global(&mut self) {
        let object_proto = self
            .object_prototype
            .expect("register_blob_global called before register_prototypes");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(object_proto),
            extensible: true,
        });
        self.install_blob_members(proto_id);
        self.blob_prototype = Some(proto_id);

        let ctor = self.create_constructor_only_function("Blob", native_blob_constructor);
        let proto_key = PropertyKey::String(self.well_known.prototype);
        self.define_shaped_property(
            ctor,
            proto_key,
            PropertyValue::Data(JsValue::Object(proto_id)),
            PropertyAttrs::BUILTIN,
        );
        let ctor_key = PropertyKey::String(self.well_known.constructor);
        self.define_shaped_property(
            proto_id,
            ctor_key,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
        let name_sid = self.well_known.blob_global;
        self.define_global_property(
            name_sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
    }

    fn install_blob_members(&mut self, proto_id: ObjectId) {
        // Snapshot StringIds up front so the subsequent `&mut self`
        // calls can't conflict with a live `&self.well_known`
        // borrow (E0502 — same pattern as ArrayBuffer / Headers).
        let accessors: [(StringId, NativeFn); 2] = [
            (self.well_known.size, native_blob_get_size as NativeFn),
            (self.well_known.event_type, native_blob_get_type as NativeFn),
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

        let methods: [(StringId, NativeFn); 4] = [
            (self.well_known.slice, native_blob_slice as NativeFn),
            (self.well_known.text, native_blob_text as NativeFn),
            (self.well_known.stream, native_blob_stream as NativeFn),
            (
                self.well_known.array_buffer,
                native_blob_array_buffer as NativeFn,
            ),
        ];
        for (name_sid, func) in methods {
            self.install_native_method(proto_id, name_sid, func, PropertyAttrs::METHOD);
        }
    }
}

// ---------------------------------------------------------------------------
// Brand check + helpers
// ---------------------------------------------------------------------------

/// Brand check that accepts both `Blob` and `File` instances.  Slot
/// `#11-file-api`: File IS-A Blob per FileAPI §4, and both store
/// bytes / type in [`VmInner::blob_data`] keyed by the instance's own
/// `ObjectId`.  All `Blob.prototype.*` accessors / methods use this
/// helper so a File receiver works through prototype inheritance
/// without needing duplicate method install on File.prototype.
pub(crate) fn require_blob_or_file_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "Blob.prototype.{method} called on non-Blob"
        )));
    };
    if matches!(
        ctx.vm.get_object(id).kind,
        ObjectKind::Blob | ObjectKind::File
    ) {
        Ok(id)
    } else {
        Err(VmError::type_error(format!(
            "Blob.prototype.{method} called on non-Blob"
        )))
    }
}

/// Length of the backing bytes, reading the authoritative slot.
pub(crate) fn blob_byte_length(vm: &VmInner, id: ObjectId) -> usize {
    vm.blob_data.get(&id).map_or(0, |d| d.bytes.len())
}

/// Return the backing `Arc<[u8]>` handle without cloning the
/// underlying bytes.  Used by the Body mixin when wrapping a Blob
/// into a Request / Response body (reference-counted share).
pub(crate) fn blob_bytes(vm: &VmInner, id: ObjectId) -> Arc<[u8]> {
    vm.blob_data
        .get(&id)
        .map_or_else(|| Arc::from(&[][..]), |d| Arc::clone(&d.bytes))
}

/// Return the blob's MIME type `StringId`, or `well_known.empty`
/// if no entry exists (defensive for a freshly allocated but
/// uninstalled instance).
pub(crate) fn blob_type(vm: &VmInner, id: ObjectId) -> StringId {
    vm.blob_data
        .get(&id)
        .map_or(vm.well_known.empty, |d| d.type_sid)
}

/// Allocate a `Blob` instance whose bytes are `bytes` and MIME
/// type is `type_sid`.  Used by `.slice()` and by the Body
/// mixin's `.blob()`.
pub(crate) fn create_blob_from_bytes(
    vm: &mut VmInner,
    bytes: Arc<[u8]>,
    type_sid: StringId,
) -> ObjectId {
    let proto = vm.blob_prototype;
    let id = vm.alloc_object(Object {
        kind: ObjectKind::Blob,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    vm.blob_data.insert(id, BlobData { type_sid, bytes });
    id
}

/// Resolve `promise` with `value` via the standard
/// [`super::super::natives_promise::settle_promise`] path
/// (fulfill branch).  Kept as a thin helper because call sites
/// read more clearly with `resolve_promise_sync(vm, p, v)` than
/// with the 4-arg `settle_promise(vm, p, false, v)`.
///
/// The `_sync` name is historical: the earlier implementation
/// bypassed microtask scheduling / unhandled-rejection queueing
/// entirely, but that silently dropped rejections whose user
/// code lacked a `.catch` (Copilot R14/R15 findings).  Now we
/// delegate to the full settlement path — it is still
/// synchronous from the caller's perspective (the Promise
/// status flips immediately, no `await` needed by callers), but
/// reactions are properly enqueued and rejections participate in
/// unhandled-rejection tracking.
pub(super) fn resolve_promise_sync(vm: &mut VmInner, promise: ObjectId, value: JsValue) {
    let _ = super::super::natives_promise::settle_promise(vm, promise, false, value);
}

/// Reject `promise` with `reason` via
/// [`super::super::natives_promise::settle_promise`]'s reject
/// branch.  Symmetric with [`resolve_promise_sync`] — see that
/// helper for the `_sync` naming note.
///
/// Rejections that settle with no attached reaction are queued
/// on [`VmInner::pending_rejections`]; the end-of-drain scan
/// then either dispatches `unhandledrejection` (if a listener is
/// registered on the document) or logs to stderr, matching
/// WHATWG HTML §8.1.4.7.
pub(super) fn reject_promise_sync(vm: &mut VmInner, promise: ObjectId, reason: JsValue) {
    let _ = super::super::natives_promise::settle_promise(vm, promise, true, reason);
}

// ---------------------------------------------------------------------------
// Constructor
// ---------------------------------------------------------------------------

/// `new Blob(blobParts?, options?)` (File API §3.1).
fn native_blob_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(inst_id) = this else {
        unreachable!("constructor `this` is always an Object after `do_new`");
    };

    let parts_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let options_arg = args.get(1).copied().unwrap_or(JsValue::Undefined);

    let parts = (!matches!(parts_arg, JsValue::Undefined)).then_some(parts_arg);
    let (bytes, type_sid) = process_blob_parts(ctx, parts, |ctx| {
        let endings = parse_blob_options_endings(ctx, options_arg, "Blob")?;
        let type_sid = parse_blob_options_type(ctx, options_arg)?;
        Ok((endings, type_sid))
    })?;

    // Promote the pre-allocated Ordinary instance to Blob — do not
    // touch `prototype` so the `new.target.prototype` chain
    // installed by `do_new` survives (PR5a2 R7.2/R7.3 lesson).
    ctx.vm.get_object_mut(inst_id).kind = ObjectKind::Blob;
    ctx.vm
        .blob_data
        .insert(inst_id, BlobData { type_sid, bytes });
    Ok(JsValue::Object(inst_id))
}

/// File API §3.1.1 defines the line-ending policy for string parts. The File
/// constructor invokes the same processing algorithm in §4.1 step 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndingsKind {
    /// `endings: "transparent"` (default) — USVString entries are
    /// UTF-8 encoded verbatim, no line-ending transformation.
    Transparent,
    /// Convert string parts with [`normalize_line_endings_native`].
    Native,
}

/// File API §3.1.1 selects CRLF on platforms that use it and LF elsewhere.
fn normalize_line_endings_native(s: &str, crlf: bool) -> String {
    let newline = if crlf { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '\r' | '\n') {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push_str(newline);
        } else {
            out.push(c);
        }
    }
    out
}

/// Append one BlobPart per File API §3.1.1. Blob and File contribute their
/// stored bytes, and buffer sources contribute the bytes in their range.
/// String parts use UTF-8 after applying the requested line-ending policy.
fn append_blob_part_bytes(
    ctx: &mut NativeContext<'_>,
    out: &mut Vec<u8>,
    part: JsValue,
    endings: EndingsKind,
) {
    match part {
        JsValue::String(sid) => {
            let raw = ctx.vm.strings.get_utf8(sid);
            append_usv_bytes(out, &raw, endings);
        }
        JsValue::Object(part_id) => match ctx.vm.get_object(part_id).kind {
            ObjectKind::ArrayBuffer => {
                // Web IDL #dfn-get-buffer-source-copy. A detached buffer contributes an empty byte sequence.
                if super::array_buffer::is_detached_buffer(ctx.vm, part_id) {
                    return;
                }
                let bytes = super::array_buffer::array_buffer_bytes(ctx.vm, part_id);
                out.extend_from_slice(&bytes);
            }
            // File IS-A Blob per FileAPI §4; both store bytes in
            // `blob_data` keyed by their own `ObjectId`, so the
            // shared accessor here works for either kind.
            ObjectKind::Blob | ObjectKind::File => {
                let bytes = blob_bytes(ctx.vm, part_id);
                out.extend_from_slice(&bytes);
            }
            // Copy the bytes within the view’s offset and length.
            ObjectKind::TypedArray {
                buffer_id,
                byte_offset,
                byte_length,
                ..
            }
            | ObjectKind::DataView {
                buffer_id,
                byte_offset,
                byte_length,
            } => {
                // Apply the same detached-buffer check to this view’s backing buffer.
                if super::array_buffer::is_detached_buffer(ctx.vm, buffer_id) {
                    return;
                }
                // Read `body_data[buffer_id]` once and extend
                // directly from the requested sub-range — avoids
                // cloning the full backing buffer just to copy a
                // small view (the `array_buffer_bytes` /
                // `array_buffer_view_bytes` helpers materialise an
                // owned Vec, which is wasted when the consumer is
                // an `extend_from_slice` into an existing buffer).
                //
                // **DR-11 routing extension** (D-16 `#11-wasm-vm`
                // plan §5 Stage 4.1): wasm-backed views surface via
                // `new Blob([new Uint8Array(memory.buffer)])` — a
                // legitimate JS pattern.  Without the
                // `wasm_backed_buffers` consultation the path would
                // silently produce an empty Blob over wasm memory.
                // Keep the perf-inline body_data fast path for
                // non-wasm-backed cases (the typical input).
                if ctx.vm.wasm_backed_buffers.contains_key(&buffer_id) {
                    let bytes = super::array_buffer::array_buffer_view_bytes(
                        ctx.vm,
                        buffer_id,
                        byte_offset as usize,
                        byte_length as usize,
                    );
                    out.extend_from_slice(&bytes);
                } else {
                    let start = byte_offset as usize;
                    let end = start.saturating_add(byte_length as usize);
                    if let Some(slice) = ctx
                        .vm
                        .body_data
                        .get(&buffer_id)
                        .and_then(|src| src.get(start..end))
                    {
                        out.extend_from_slice(slice);
                    }
                }
            }
            _ => unreachable!("converted binary BlobPart"),
        },
        _ => unreachable!("converted BlobPart"),
    }
}

fn append_usv_bytes(out: &mut Vec<u8>, raw: &str, endings: EndingsKind) {
    match endings {
        EndingsKind::Transparent => out.extend_from_slice(raw.as_bytes()),
        EndingsKind::Native => {
            let normalised = normalize_line_endings_native(raw, cfg!(windows));
            out.extend_from_slice(normalised.as_bytes());
        }
    }
}

/// Web IDL §§3.2.21 and 3.2.25. Convert each BlobPart before asking
/// for the next item. Keep binary sources by reference until processing.
fn convert_blob_parts(
    ctx: &mut NativeContext<'_>,
    parts: JsValue,
) -> Result<Vec<JsValue>, VmError> {
    let msgs = SeqMessages {
        not_iterable: "Failed to construct 'Blob': \
                       The provided value cannot be converted to a sequence",
        iter_not_object: "Failed to construct 'Blob': @@iterator must return an object",
        cap_exceeded: "Failed to construct 'Blob': blobParts exceeds the maximum supported length",
    };
    webidl_sequence_to_vec(ctx, parts, usize::MAX, &msgs, |ctx, _, part| {
        if let JsValue::Object(id) = part {
            // Web IDL §3.2.26 preserves the reference even for a detached source.
            if matches!(
                ctx.vm.get_object(id).kind,
                ObjectKind::Blob
                    | ObjectKind::File
                    | ObjectKind::ArrayBuffer
                    | ObjectKind::TypedArray { .. }
                    | ObjectKind::DataView { .. }
            ) {
                return Ok(part);
            }
        }
        Ok(JsValue::String(super::super::webidl_string::to_usv_string(
            ctx, part,
        )?))
    })
}

/// File API §§3.1, 3.1.1 and 4.1. Convert the sequence, then the remaining
/// arguments, before reading any bytes from the converted buffer sources.
pub(super) fn process_blob_parts<T>(
    ctx: &mut NativeContext<'_>,
    parts: Option<JsValue>,
    remaining: impl FnOnce(&mut NativeContext<'_>) -> Result<(EndingsKind, T), VmError>,
) -> Result<(Arc<[u8]>, T), VmError> {
    let mut scope = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut scope);
    let parts = match parts {
        Some(input) => convert_blob_parts(ctx, input)?,
        None => Vec::new(),
    };
    ctx.vm.stack.extend_from_slice(&parts);
    let (endings, metadata) = remaining(ctx)?;
    let mut bytes = Vec::new();
    for part in parts {
        append_blob_part_bytes(ctx, &mut bytes, part, endings);
    }
    Ok((bytes.into(), metadata))
}

/// Read the `endings` dictionary member. File API §3.1.1 defaults it to
/// `"transparent"`. Web IDL enum conversion rejects unrecognised values.
pub(crate) fn parse_blob_options_endings(
    ctx: &mut NativeContext<'_>,
    options: JsValue,
    interface: &str,
) -> Result<EndingsKind, VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok(EndingsKind::Transparent),
        JsValue::Object(opts_id) => {
            let endings_key = PropertyKey::String(ctx.vm.well_known.endings);
            let endings_val = ctx.get_property_value(opts_id, endings_key)?;
            match endings_val {
                JsValue::Undefined => Ok(EndingsKind::Transparent),
                other => {
                    let sid = super::super::coerce::to_string(ctx.vm, other)?;
                    let raw = ctx.vm.strings.get_utf8(sid);
                    if raw == "transparent" {
                        Ok(EndingsKind::Transparent)
                    } else if raw == "native" {
                        Ok(EndingsKind::Native)
                    } else {
                        Err(VmError::type_error(format!(
                            "Failed to construct '{interface}': The provided value '{raw}' \
                             is not a valid enum value of type EndingType."
                        )))
                    }
                }
            }
        }
        _ => Err(VmError::type_error(format!(
            "Failed to construct '{interface}': options must be an object"
        ))),
    }
}

/// Parse the optional `options` dict's `type` member into a
/// lowercased `StringId`. File API §3.1 step 3 permits U+0020 through U+007E.
/// The VM also accepts ASCII control characters (#11-core-browser-parity-deviations).
pub(crate) fn parse_blob_options_type(
    ctx: &mut NativeContext<'_>,
    options: JsValue,
) -> Result<StringId, VmError> {
    match options {
        JsValue::Undefined | JsValue::Null => Ok(ctx.vm.well_known.empty),
        JsValue::Object(opts_id) => {
            let type_key = PropertyKey::String(ctx.vm.well_known.event_type);
            let type_val = ctx.get_property_value(opts_id, type_key)?;
            match type_val {
                JsValue::Undefined => Ok(ctx.vm.well_known.empty),
                other => {
                    let sid = super::super::coerce::to_string(ctx.vm, other)?;
                    let raw = ctx.vm.strings.get_utf8(sid);
                    // Keep the stored type empty when the ASCII check fails.
                    let type_sid = if raw.bytes().all(|b| b.is_ascii()) {
                        let lower = raw.to_ascii_lowercase();
                        if lower == raw {
                            sid
                        } else {
                            ctx.vm.strings.intern(&lower)
                        }
                    } else {
                        ctx.vm.well_known.empty
                    };
                    Ok(type_sid)
                }
            }
        }
        _ => Err(VmError::type_error(
            "Failed to construct 'Blob': options must be an object",
        )),
    }
}

// ---------------------------------------------------------------------------
// Accessors
// ---------------------------------------------------------------------------

fn native_blob_get_size(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "size")?;
    #[allow(clippy::cast_precision_loss)]
    let size = blob_byte_length(ctx.vm, id) as f64;
    Ok(JsValue::Number(size))
}

fn native_blob_get_type(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "type")?;
    Ok(JsValue::String(blob_type(ctx.vm, id)))
}

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

/// `Blob.prototype.slice(start?, end?, contentType?)` (File API §3.2.5).
fn native_blob_slice(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "slice")?;
    let len = blob_byte_length(ctx.vm, id);
    #[allow(clippy::cast_precision_loss)]
    let len_f = len as f64;

    let begin = match args.first().copied() {
        Some(JsValue::Undefined) | None => 0.0,
        Some(v) => super::super::coerce::to_number(ctx.vm, v)?,
    };
    let end = match args.get(1).copied() {
        Some(JsValue::Undefined) | None => len_f,
        Some(v) => super::super::coerce::to_number(ctx.vm, v)?,
    };
    let ct_sid = match args.get(2).copied() {
        Some(JsValue::Undefined) | None => ctx.vm.well_known.empty,
        Some(v) => {
            let sid = super::super::coerce::to_string(ctx.vm, v)?;
            let raw = ctx.vm.strings.get_utf8(sid);
            if raw.bytes().all(|b| b.is_ascii()) {
                let lower = raw.to_ascii_lowercase();
                if lower == raw {
                    sid
                } else {
                    ctx.vm.strings.intern(&lower)
                }
            } else {
                ctx.vm.well_known.empty
            }
        }
    };

    let start = relative_index(begin, len_f);
    let stop = relative_index(end, len_f);
    let final_len = stop.saturating_sub(start);

    let bytes: Arc<[u8]> = if final_len == 0 {
        Arc::from(&[][..])
    } else {
        let src = blob_bytes(ctx.vm, id);
        Arc::from(&src[start..stop])
    };
    let new_id = create_blob_from_bytes(ctx.vm, bytes, ct_sid);
    Ok(JsValue::Object(new_id))
}

/// `Blob.prototype.text()` → `Promise<string>` (File API §3.2.5).
/// Synchronously decodes the bytes as UTF-8 (lossy) and resolves
/// the returned Promise — spec calls for an async read, but our
/// Blob storage is already in memory so a microtask-free settle
/// matches observable behaviour for fulfilled promises.
fn native_blob_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "text")?;
    let promise = super::super::natives_promise::create_promise(ctx.vm);
    // Keep `promise` rooted across the subsequent StringPool
    // intern — `alloc_object` inside intern() could otherwise
    // trigger GC between `create_promise` and
    // `resolve_promise_sync`, reclaiming the promise's slot
    // while it is only held in this Rust local.  The guard's
    // `Drop` pops the stack entry on every exit path.
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    let bytes = blob_bytes(&g, id);
    let decoded = String::from_utf8_lossy(&bytes).into_owned();
    let sid = g.strings.intern(&decoded);
    resolve_promise_sync(&mut g, promise, JsValue::String(sid));
    drop(g);
    Ok(JsValue::Object(promise))
}

/// `Blob.prototype.stream()` → `ReadableStream<Uint8Array>`
/// (File API §3.2.6).  Returns a fresh stream on every call —
/// Blob is immutable so re-streaming the bytes is always safe.
fn native_blob_stream(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "stream")?;
    let bytes = blob_bytes(ctx.vm, id).to_vec();
    let stream_id = super::readable_stream::create_body_backed_stream(ctx.vm, bytes);
    Ok(JsValue::Object(stream_id))
}

/// `Blob.prototype.arrayBuffer()` → `Promise<ArrayBuffer>`
/// (File API §3.2.5).
fn native_blob_array_buffer(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_blob_or_file_this(ctx, this, "arrayBuffer")?;
    let promise = super::super::natives_promise::create_promise(ctx.vm);
    // Root `promise` across the subsequent `ArrayBuffer` alloc
    // (see `native_blob_text` for rationale).  The Blob instance
    // `id` is already reachable from JS (method receiver) so
    // `blob_bytes` stays safe without extra rooting.
    let mut g = ctx.vm.push_temp_root(JsValue::Object(promise));
    // BlobData stores `bytes` as `Arc<[u8]>` (per-spec immutable);
    // the new ArrayBuffer needs an owned `Vec<u8>` for `body_data`,
    // so snapshot at the pool boundary via `to_vec()`.
    let bytes = blob_bytes(&g, id).to_vec();
    let buf_id = super::array_buffer::create_array_buffer_from_bytes(&mut g, bytes);
    resolve_promise_sync(&mut g, promise, JsValue::Object(buf_id));
    drop(g);
    Ok(JsValue::Object(promise))
}

// `relative_index` is shared with ArrayBuffer.slice — see
// [`super::array_buffer::relative_index`].  Not hoisted into a
// dedicated helpers module because it only serves these two call
// sites at present.

#[test]
fn conversion_native_endings_fold_each_newline_once() {
    let input = "α\rb\r\nc\n\n";
    assert_eq!(normalize_line_endings_native(input, false), "α\nb\nc\n\n");
    assert_eq!(
        normalize_line_endings_native(input, true),
        "α\r\nb\r\nc\r\n\r\n"
    );
}
