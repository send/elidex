//! `ArrayBuffer` interface (ECMA-262 §25.1, minimal Phase 2 form).
//!
//! `ArrayBuffer` is an ES built-in whose prototype chain is simply:
//!
//! ```text
//! ArrayBuffer instance (ObjectKind::ArrayBuffer, payload-free)
//!   → ArrayBuffer.prototype  (this module)
//!     → Object.prototype
//! ```
//!
//! ## Scope
//!
//! - `new ArrayBuffer(length)` — `length` coerced via a `ToIndex`-shaped
//!   path (negative / non-finite integers reject with `RangeError`).
//! - `.byteLength` IDL readonly attr (authoritative internal slot).
//! - `.slice(begin?, end?)` — allocates a fresh ArrayBuffer whose
//!   bytes are a range copy of the receiver's backing buffer.
//!   Range resolution matches `Array.prototype.slice` for negative
//!   indices and out-of-range clamping.
//!
//! ## Storage
//!
//! The backing bytes live in [`super::super::VmInner::body_data`]
//! (shared with `Request` / `Response` / Blob body reads) — not a
//! private `array_buffer_data` map.  This keeps GC sweep pruning
//! unified: the existing `body_data.retain(|id, _| live)` in
//! `gc.rs` already drops dead entries, so `ArrayBuffer` adds no
//! new post-sweep logic.
//!
//! ## Deferred
//!
//! - `SharedArrayBuffer` (gated by `#11-wasm-threads`) — including its
//!   own `IsDetachedBuffer` branch (SAB has no detach per spec, but
//!   several methods need a conditional carve-out).
//! - `resizable` / `maxByteLength` (ES2024 — requires resizable backing
//!   infrastructure, separate concern from detach state).
//! - `.transfer()` / `.transferToFixedLength()` / `.resize()` — ES2024,
//!   require source-buffer detach + new-buffer alloc + key-paired
//!   detach state.
//! - TypedArray views (`Uint8Array` / `DataView` / …) — next tranche.
//! - `ArrayBuffer.isView` static (pointless without any views).

#![cfg(feature = "engine")]

use super::super::coerce;
use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    element_kind_index, ElementKind, JsValue, NativeContext, Object, ObjectId, ObjectKind,
    PropertyKey, PropertyStorage, PropertyValue, VmError,
};
use super::super::VmInner;

// ---------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------

impl VmInner {
    /// Allocate `ArrayBuffer.prototype`, install the accessor /
    /// method suite, and expose the `ArrayBuffer` constructor on
    /// the global object, and return it.
    ///
    /// Runs during `register_globals()` after `register_prototypes`
    /// populates `object_prototype`.
    ///
    /// # Panics
    ///
    /// Panics if `object_prototype` is `None` — indicates a
    /// mis-ordered registration pass.
    pub(in crate::vm) fn register_array_buffer_global(&mut self) -> ObjectId {
        let object_proto = self
            .object_prototype
            .expect("register_array_buffer_global called before register_prototypes");

        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(object_proto),
            extensible: true,
        });
        self.install_array_buffer_members(proto_id);
        self.install_builtin_tag(proto_id, "ArrayBuffer"); // ECMA-262 §25.1.6.10
        self.array_buffer_prototype = Some(proto_id);

        let ctor =
            self.create_constructor_only_function("ArrayBuffer", native_array_buffer_constructor);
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
        let name_sid = self.well_known.array_buffer_global;
        self.define_global_property(
            name_sid,
            PropertyValue::Data(JsValue::Object(ctor)),
            PropertyAttrs::METHOD,
        );
        ctor
    }

    /// Install `ArrayBuffer.isView` static on the `ArrayBuffer`
    /// constructor (ECMA-262 §25.1.5.1).  Returns `true` for
    /// `ObjectKind::TypedArray` / `ObjectKind::DataView` instances,
    /// `false` for everything else (including plain ArrayBuffers —
    /// the spec is deliberate: `isView(ab)` is `false`).  No throw,
    /// no coerce.
    ///
    /// Must run **after** `register_typed_array_prototype_global`
    /// and `register_data_view_global` — the function body's
    /// brand check pattern-matches both variants, which exist
    /// unconditionally (inline in `ObjectKind`), but callers of
    /// this getter expect to observe real TypedArray / DataView
    /// instances in the runtime.  `ctor` is what
    /// [`Self::register_array_buffer_global`] returned.
    pub(in crate::vm) fn install_array_buffer_is_view(&mut self, ctor: ObjectId) {
        let is_view_sid = self.strings.intern("isView");
        self.install_native_method(
            ctor,
            is_view_sid,
            native_array_buffer_is_view,
            PropertyAttrs::METHOD,
        );
    }

    fn install_array_buffer_members(&mut self, proto_id: ObjectId) {
        self.install_accessor_pair(
            proto_id,
            self.well_known.byte_length,
            native_array_buffer_get_byte_length,
            None,
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        // `ArrayBuffer.prototype.detached` getter — ECMA-262
        // §25.1.6.3 (anchor `#sec-get-arraybuffer.prototype.detached`).
        // Trivial accessor over `VmInner::detached_buffers`; ships in
        // F3 v1 because shipping `IsDetachedBuffer` infrastructure
        // without exposing the spec getter would be artificial.
        // The other ES2024 ArrayBuffer accessors
        // (`.resizable` / `.maxByteLength`) remain deferred — they
        // require resizable-backing infrastructure, separate concern.
        self.install_accessor_pair(
            proto_id,
            self.well_known.detached,
            native_array_buffer_get_detached,
            None,
            PropertyAttrs::WEBIDL_RO_ACCESSOR,
        );

        self.install_native_method(
            proto_id,
            self.well_known.slice,
            native_array_buffer_slice,
            PropertyAttrs::METHOD,
        );
    }
}

// ---------------------------------------------------------------------------
// Brand check + helpers
// ---------------------------------------------------------------------------

fn require_array_buffer_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    let JsValue::Object(id) = this else {
        return Err(VmError::type_error(format!(
            "ArrayBuffer.prototype.{method} called on non-ArrayBuffer"
        )));
    };
    if matches!(ctx.vm.get_object(id).kind, ObjectKind::ArrayBuffer) {
        Ok(id)
    } else {
        Err(VmError::type_error(format!(
            "ArrayBuffer.prototype.{method} called on non-ArrayBuffer"
        )))
    }
}

/// Length of the backing bytes for an ArrayBuffer.  Missing map
/// entry ⇒ zero-length, which matches a freshly allocated but
/// uninstalled instance (defensive — should not happen).
///
/// **DR-11 routing extension** (D-16 `#11-wasm-vm` plan §5 Stage
/// 4.1): wasm-backed ArrayBuffers report the current `WasmMemoryView`
/// byte size (live; reflects post-grow size).  Detached buffers
/// short-circuit via [`is_detached_buffer`] in the caller
/// (`native_array_buffer_get_byte_length`) BEFORE this fn runs, so
/// the wasm-backed branch only fires on non-detached state.
pub(crate) fn array_buffer_byte_length(vm: &VmInner, id: ObjectId) -> usize {
    if let Some(&mem_id) = vm.wasm_backed_buffers.get(&id) {
        let payload = vm
            .wasm_memory_storage
            .get(&mem_id)
            .expect("wasm_backed_buffers → wasm_memory_storage coupling invariant");
        let view = payload
            .view
            .as_ref()
            .expect("wasm_backed_buffers → view Some coupling invariant");
        return view.byte_size().unwrap_or(0) as usize;
    }
    vm.body_data.get(&id).map_or(0, std::vec::Vec::len)
}

/// `IsDetachedBuffer(arrayBuffer)` per ECMA-262 §25.1.3.4
/// (anchor `#sec-isdetachedbuffer`).  Step 1 returns `true` if
/// `arrayBuffer.[[ArrayBufferData]]` is `null`. Step 2 returns `false`.  In elidex the `[[ArrayBufferData]]`-null state is
/// encoded by membership in `VmInner::detached_buffers`.
pub(crate) fn is_detached_buffer(vm: &VmInner, id: ObjectId) -> bool {
    vm.detached_buffers.contains(&id)
}

/// `DetachArrayBuffer(arrayBuffer, [, key])` per ECMA-262 §25.1.3.5
/// (anchor `#sec-detacharraybuffer`).  Effect of spec steps 5–6: sets
/// `[[ArrayBufferData]]` to `null` + `[[ArrayBufferByteLength]]` to
/// `0`; in elidex this is encoded as `detached_buffers.insert(id)` +
/// `body_data.remove(&id)`.  Subsequent
/// [`array_buffer_byte_length`] then returns `0` naturally via the
/// missing-entry path, while membership in `detached_buffers` lets
/// slice and DataView operations detect detachment. A TypedArray indexed read
/// returns undefined. An indexed write converts the RHS first and can throw
/// before the detached check skips the store (§10.4.5.18 steps 1–3).
///
/// Idempotent — re-detaching is a no-op (the second
/// `body_data.remove` is also a no-op).
///
/// **Optional `key` parameter elided in v1**: spec signature is
/// `DetachArrayBuffer(arrayBuffer, [, key])` where the optional key
/// is matched against `[[ArrayBufferDetachKey]]` per spec steps 2-3.
/// No v1 elidex caller uses paired-key detach (that's for
/// `ArrayBuffer.prototype.transfer` ES2024 + HTML postMessage
/// transfer — both deferred).  Reintroduce `key: Option<JsValue>`
/// when the first paired-detach caller lands.
///
/// **Wasm-backed routing cleanup** (D-16 DR-11): if `id` is
/// registered in `wasm_backed_buffers`, this helper is the SoT for
/// removing the reverse-lookup entry AND nulling the parent
/// `WasmMemoryPayload.{view, buffer_id}`.  Callers (Memory.grow,
/// any future `transfer` / structuredClone-with-transfer caller)
/// only need to invoke `array_buffer_detach(vm, buf_id)` — the
/// coupling invariant
/// `wasm_backed_buffers.get(&buf_id) == Some(&mem_id) ⇔
/// wasm_memory_storage[&mem_id].view.is_some()` (where the `Some(_)`
/// is `HashMap::get`'s `Option<&V>`, not the value type) is
/// encapsulated here per `feedback_one-issue-one-way` (single detach
/// contract, not distributed across N detach sites).
pub(crate) fn array_buffer_detach(vm: &mut VmInner, id: ObjectId) {
    vm.detached_buffers.insert(id);
    vm.body_data.remove(&id);
    #[cfg(feature = "engine")]
    if let Some(mem_id) = vm.wasm_backed_buffers.remove(&id) {
        if let Some(payload) = vm.wasm_memory_storage.get_mut(&mem_id) {
            payload.buffer_id = None;
            payload.view = None;
        }
    }
}

/// Buffer initialization checks detachment at step 6. Typed-source initialization validates
/// bounds at step 7. The VM callers check attachment before copying or accepting a view; the
/// buffer helper already sampled byte length. (InitializeTypedArrayFromArrayBuffer
/// §23.2.5.1.3.)
pub(crate) fn array_buffer_require_attached(vm: &VmInner, id: ObjectId) -> Result<(), VmError> {
    if is_detached_buffer(vm, id) {
        return Err(VmError::type_error("operation on a detached ArrayBuffer"));
    }
    Ok(())
}

/// Return a snapshot of the full backing byte slice as an owned
/// `Vec<u8>`.  Used by the Body mixin and other cross-subsystem
/// readers to ferry bytes out of `VmInner::body_data` for
/// independent ownership (the new owner inserts the Vec into its
/// own `body_data` entry, wraps it in `Arc<[u8]>` for shared pools
/// like `BlobData`, or feeds it into a stream / decoder).  Missing
/// entry ⇒ empty Vec.
///
/// **DR-11 routing extension** (D-16 `#11-wasm-vm` plan §5 Stage
/// 4.1): wasm-backed ArrayBuffers route through the live
/// `WasmMemoryView::read` so consumers (BlobInit / fetch /
/// TextDecoder / ImageData) observe actual wasm bytes rather than
/// silently reading from an empty `body_data` entry.
pub(crate) fn array_buffer_bytes(vm: &VmInner, id: ObjectId) -> Vec<u8> {
    if let Some(&mem_id) = vm.wasm_backed_buffers.get(&id) {
        let payload = vm
            .wasm_memory_storage
            .get(&mem_id)
            .expect("wasm_backed_buffers → wasm_memory_storage coupling invariant");
        let view = payload
            .view
            .as_ref()
            .expect("wasm_backed_buffers → view Some coupling invariant");
        let byte_size = view.byte_size().unwrap_or(0);
        return view.read(0, byte_size).unwrap_or_default();
    }
    vm.body_data.get(&id).cloned().unwrap_or_default()
}

/// Return a snapshot of `body_data[buffer_id]` over `[byte_offset,
/// byte_offset + byte_length)` as an owned `Vec<u8>`, sized to the
/// requested view (not the full backing buffer) when the range is
/// in-bounds.  Used by `BufferSource` extractors
/// (TextDecoder.decode, Body init, Blob construction) where a
/// small TypedArray / DataView over a large ArrayBuffer must not
/// clone the entire backing buffer.  Missing entry or out-of-range
/// slice ⇒ empty Vec.
pub(crate) fn array_buffer_view_bytes(
    vm: &VmInner,
    buffer_id: ObjectId,
    byte_offset: usize,
    byte_length: usize,
) -> Vec<u8> {
    // DR-11 routing extension (D-16 `#11-wasm-vm` plan §5 Stage 4.1).
    // Wasm-backed buffers are inherently `u32`-sized in v1 (per-memory
    // byte_size ≤ 2^32), so `try_from` is the right guard: an offset /
    // length above `u32::MAX` is unreachable for a real wasm-backed
    // buffer and surfaces as an empty out-of-range read rather than a
    // silently-truncated wrap.  Ordinary ArrayBuffers can exceed 4 GiB
    // (constructor allows up to `min(2^53-1, usize::MAX)`), so the
    // body_data branch indexes with `usize` directly.
    if let Some(&mem_id) = vm.wasm_backed_buffers.get(&buffer_id) {
        let payload = vm
            .wasm_memory_storage
            .get(&mem_id)
            .expect("wasm_backed_buffers → wasm_memory_storage coupling invariant");
        let view = payload
            .view
            .as_ref()
            .expect("wasm_backed_buffers → view Some coupling invariant");
        let Ok(off_u32) = u32::try_from(byte_offset) else {
            return Vec::new();
        };
        let Ok(len_u32) = u32::try_from(byte_length) else {
            return Vec::new();
        };
        return view.read(off_u32, len_u32).unwrap_or_default();
    }
    let end = byte_offset.saturating_add(byte_length);
    vm.body_data
        .get(&buffer_id)
        .and_then(|src| src.get(byte_offset..end))
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// A `BufferSource` → bytes conversion failure (Web IDL §4.2 `BufferSource`
/// typedef + ECMA-262 §25.1.3.4 IsDetachedBuffer), carrying enough to build
/// either a positional or member-named TypeError message.
pub(super) enum BufferSourceError {
    Detached,
    ViewDetached,
    NotBufferSource,
}

impl BufferSourceError {
    pub(super) fn describe(&self) -> &'static str {
        match self {
            Self::Detached => "is a detached ArrayBuffer",
            Self::ViewDetached => "is a view onto a detached ArrayBuffer",
            Self::NotBufferSource => "is not of type 'BufferSource'",
        }
    }
}

/// Whether `value` is a `BufferSource` *type* (ArrayBuffer / TypedArray /
/// DataView) — the Web IDL type check, with **no** detached check and **no**
/// byte copy.  Used for WebCrypto §18.4.4 step-6 member-by-member validation,
/// which must classify each member before reading the next; the detached
/// check + byte copy happen later (step 10, via [`extract_buffer_source_member`](super::text_encoding::extract_buffer_source_member)).
pub(super) fn is_buffer_source(ctx: &NativeContext<'_>, value: JsValue) -> bool {
    match value {
        JsValue::Object(id) => matches!(
            ctx.vm.get_object(id).kind,
            ObjectKind::ArrayBuffer | ObjectKind::TypedArray { .. } | ObjectKind::DataView { .. }
        ),
        _ => false,
    }
}

/// Web IDL §4.2 "get a copy of the bytes held by the buffer source", with a
/// detached buffer reported before any byte is read (the algorithm itself gives
/// an empty copy for one).
pub(super) fn buffer_source_to_vec(
    vm: &VmInner,
    input: JsValue,
) -> Result<Vec<u8>, BufferSourceError> {
    let JsValue::Object(id) = input else {
        return Err(BufferSourceError::NotBufferSource);
    };
    match vm.get_object(id).kind {
        ObjectKind::ArrayBuffer => {
            if is_detached_buffer(vm, id) {
                return Err(BufferSourceError::Detached);
            }
            Ok(array_buffer_bytes(vm, id))
        }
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
            if is_detached_buffer(vm, buffer_id) {
                return Err(BufferSourceError::ViewDetached);
            }
            Ok(array_buffer_view_bytes(
                vm,
                buffer_id,
                byte_offset as usize,
                byte_length as usize,
            ))
        }
        _ => Err(BufferSourceError::NotBufferSource),
    }
}

/// Allocate an `ArrayBuffer` instance whose bytes are `bytes`.
/// Used by `.slice()` and by the Body mixin's `.arrayBuffer()`.
/// Empty input intentionally skips `body_data.insert`; in this
/// representation, `body_data.contains_key(&id)` implies a
/// non-empty backing store, while absence is treated as zero
/// length (`array_buffer_byte_length` falls back to `0` on
/// missing entries).
pub(crate) fn create_array_buffer_from_bytes(vm: &mut VmInner, bytes: Vec<u8>) -> ObjectId {
    let proto = vm.array_buffer_prototype;
    let id = vm.alloc_object(Object {
        kind: ObjectKind::ArrayBuffer,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    if !bytes.is_empty() {
        vm.body_data.insert(id, bytes);
    }
    id
}

/// Allocate a fresh `ArrayBuffer` wrapper backed by a wasm
/// `WasmMemoryView` (D-16 `#11-wasm-vm` plan §5 Stage 4.1).
///
/// Unlike [`create_array_buffer_from_bytes`], this helper does NOT
/// populate [`VmInner::body_data`] — the wasm-backed routing
/// invariant relies on `body_data.contains_key(&id) == false` so
/// that `body_data` lookups fall through to the
/// `wasm_backed_buffers` reverse-lookup path on every accessor /
/// hot-path consumer.
///
/// The caller (typically `memory::native_wasm_memory_buffer_get`)
/// is responsible for the paired:
/// - `vm.wasm_memory_storage[mem_id].buffer_id = Some(buf_id)`
/// - `vm.wasm_memory_storage[mem_id].view = Some(view)`
/// - `vm.wasm_backed_buffers.insert(buf_id, mem_id)`
///
/// writes to maintain the coupling invariant.
pub(crate) fn create_wasm_backed_array_buffer(vm: &mut VmInner) -> ObjectId {
    let proto = vm.array_buffer_prototype;
    vm.alloc_object(Object {
        kind: ObjectKind::ArrayBuffer,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    })
    // Intentionally NO `body_data` insert — see fn docstring.
}

/// Allocate a TypedArray of element kind `ek` whose fresh backing `ArrayBuffer`
/// owns `bytes` (length must already be a whole number of elements). The buffer
/// is temp-rooted across the view allocation via the RAII `push_temp_root`
/// guard so the stack is restored on every exit path. Shared by every
/// Rust-side "wrap these bytes in a typed array" site (`TextEncoder.encode` →
/// `Uint8Array`, canvas `ImageData.data` → `Uint8ClampedArray`, …).
///
/// Returns `RangeError` if `bytes.len()` exceeds `u32::MAX` (the TypedArray
/// `[[ByteLength]]` slot is `u32`, so a silent truncation would desync the view
/// length from its buffer).
pub(crate) fn create_typed_array_from_bytes(
    vm: &mut VmInner,
    bytes: Vec<u8>,
    ek: ElementKind,
) -> Result<ObjectId, VmError> {
    // The generic API admits any `ElementKind`, so enforce the whole-number-of-
    // elements invariant at runtime (not just `debug_assert`) — a `byte_length`
    // that isn't a multiple of the element size would desync the view's element
    // count from its backing buffer for any >1-byte kind.
    if !bytes
        .len()
        .is_multiple_of(usize::from(ek.bytes_per_element()))
    {
        return Err(VmError::range_error(
            "typed array byte length is not a whole number of elements",
        ));
    }
    let byte_length = u32::try_from(bytes.len())
        .map_err(|_| VmError::range_error("typed array byte length exceeds 4 GiB"))?;
    let buffer_id = create_array_buffer_from_bytes(vm, bytes);
    let mut g = vm.push_temp_root(JsValue::Object(buffer_id));
    let proto = g.subclass_array_prototypes[element_kind_index(ek)];
    let view_id = g.alloc_object(Object {
        kind: ObjectKind::TypedArray {
            buffer_id,
            byte_offset: 0,
            byte_length,
            element_kind: ek,
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    Ok(view_id)
}

/// `ToIndex` (ECMA-262 §7.1.24) converts the requested length through
/// [`coerce::to_index_u64`]. The backing store uses a VM-defined `usize`
/// limit. A valid index above `usize::MAX` raises a separate `RangeError`.
fn to_index_for_array_buffer(
    ctx: &mut NativeContext<'_>,
    val: JsValue,
    what: &str,
) -> Result<usize, VmError> {
    let as_u64 = coerce::to_index_u64(ctx, val, "Failed to construct 'ArrayBuffer'", what)?;
    if as_u64 > usize::MAX as u64 {
        return Err(VmError::range_error(format!(
            "Failed to construct 'ArrayBuffer': {what} exceeds the maximum supported length on this platform"
        )));
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(as_u64 as usize)
}

// ---------------------------------------------------------------------------
// Constructor
// ---------------------------------------------------------------------------

/// `new ArrayBuffer(length)` (ECMA-262 §25.1.4.1).
fn native_array_buffer_constructor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Object(inst_id) = this else {
        unreachable!("constructor `this` is always an Object after `do_new`");
    };

    let length = match args.first().copied() {
        Some(JsValue::Undefined) | None => 0,
        Some(v) => to_index_for_array_buffer(ctx, v, "length")?,
    };

    // Promote the pre-allocated Ordinary instance to ArrayBuffer.
    // The `do_new`-allocated receiver already carries
    // `new.target.prototype`, so we must not touch `prototype` here
    // (PR5a2 R7.2/R7.3 lesson — subclass chain preservation).
    ctx.vm.get_object_mut(inst_id).kind = ObjectKind::ArrayBuffer;
    if length > 0 {
        // Allocate the zero-filled Vec directly into `body_data` —
        // no intermediate wrap; subsequent TypedArray / DataView
        // writes mutate in place via `byte_io`.
        ctx.vm.body_data.insert(inst_id, vec![0_u8; length]);
    }
    Ok(JsValue::Object(inst_id))
}

// ---------------------------------------------------------------------------
// Statics
// ---------------------------------------------------------------------------

/// `ArrayBuffer.isView(arg)` (ECMA-262 §25.1.5.1).  Returns `true` for
/// TypedArray / DataView instances, `false` otherwise.  Never
/// throws; never coerces.
fn native_array_buffer_is_view(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let result = matches!(
        arg,
        JsValue::Object(id) if matches!(
            ctx.vm.get_object(id).kind,
            ObjectKind::TypedArray { .. } | ObjectKind::DataView { .. }
        )
    );
    Ok(JsValue::Boolean(result))
}

// ---------------------------------------------------------------------------
// Accessors
// ---------------------------------------------------------------------------

fn native_array_buffer_get_byte_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_array_buffer_this(ctx, this, "byteLength")?;
    // ECMA-262 §25.1.6.1 step 4: "If IsDetachedBuffer(O) is true,
    // return +0𝔽".  Structurally redundant given that
    // `array_buffer_detach` also drops the `body_data` entry (so the
    // length read below would naturally return 0), but kept for
    // spec-prose fidelity + future-safety against `body_data`
    // semantics drift.
    if is_detached_buffer(ctx.vm, id) {
        return Ok(JsValue::Number(0.0));
    }
    #[allow(clippy::cast_precision_loss)]
    let len = array_buffer_byte_length(ctx.vm, id) as f64;
    Ok(JsValue::Number(len))
}

/// `get ArrayBuffer.prototype.detached` per ECMA-262 §25.1.6.3
/// (anchor `#sec-get-arraybuffer.prototype.detached`).  Spec step 4:
/// "Return IsDetachedBuffer(O)".
fn native_array_buffer_get_detached(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_array_buffer_this(ctx, this, "detached")?;
    Ok(JsValue::Boolean(is_detached_buffer(ctx.vm, id)))
}

// ---------------------------------------------------------------------------
// Methods
// ---------------------------------------------------------------------------

/// `ArrayBuffer.prototype.slice(begin?, end?)` (ECMA-262 §25.1.6.7).
///
/// Index resolution mirrors `Array.prototype.slice`:
/// - negative indices count from the end (`begin < 0` → `len + begin`).
/// - `undefined` end → `len`.
/// - out-of-range indices clamp to `[0, len]`.
fn native_array_buffer_slice(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_array_buffer_this(ctx, this, "slice")?;
    // ECMA-262 §25.1.6.7 step 4: "If IsDetachedBuffer(O) is true,
    // throw a TypeError exception".  Short-circuit before the
    // begin / end coercion + range math so a detached buffer cannot
    // surface a 0-byte fresh ArrayBuffer (which would happen if we
    // relied on the missing-`body_data` path through
    // `array_buffer_byte_length`).
    if is_detached_buffer(ctx.vm, id) {
        return Err(VmError::type_error(
            "ArrayBuffer.prototype.slice called on detached ArrayBuffer",
        ));
    }
    let len = array_buffer_byte_length(ctx.vm, id);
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

    let start = relative_index(begin, len_f);
    let stop = relative_index(end, len_f);
    let final_len = stop.saturating_sub(start);

    // Copy the slice into a fresh `Vec<u8>`.  Sub-range zero-copy
    // sharing was only meaningful while `body_data` held immutable
    // `Arc<[u8]>`; with owned `Vec<u8>` storage every owner has
    // its own buffer (per-view mutability is a spec invariant for
    // ArrayBuffer.slice — the new buffer is independent of the
    // source).
    //
    // **DR-11 routing** (D-16 `#11-wasm-vm` plan §5 Stage 4.1):
    // route through [`array_buffer_view_bytes`] so wasm-backed
    // sources surface actual current wasm bytes rather than the
    // empty-`body_data` zero-byte snapshot they would otherwise
    // yield.  The newly-allocated slice ArrayBuffer is a plain
    // (non-wasm-backed) buffer holding a snapshot copy in standard
    // `body_data` — no recursive routing concern.
    let bytes: Vec<u8> = if final_len == 0 {
        Vec::new()
    } else {
        // `array_buffer_view_bytes` is `usize`-typed so ArrayBuffers
        // > 4 GiB (constructor allows up to `min(2^53-1, usize::MAX)`)
        // slice correctly without u32 truncation.
        array_buffer_view_bytes(ctx.vm, id, start, final_len)
    };
    let new_id = create_array_buffer_from_bytes(ctx.vm, bytes);
    Ok(JsValue::Object(new_id))
}

/// Clamp `n` to `[0, len]`, applying the spec
/// `ToIntegerOrInfinity` truncation first (ECMA-262 §7.1.5 —
/// truncation toward zero, NaN → 0) so fractional
/// arguments match browser semantics: `slice(-1.9)` is `slice(-1)`
/// not `slice(-1.9)`.  Matches the slice-range helper used by
/// `ArrayBuffer.prototype.slice` (ECMA-262 §25.1.6.7) and
/// `Blob.prototype.slice` (File API §3.2.3).  Shared here so
/// `blob.rs` doesn't re-implement the same function — both
/// callers live under `vm::host` (R24.1).  Thin usize-typed wrapper
/// around [`super::super::coerce::relative_index_f64`]; the clamp at
/// the canonical helper guarantees `0.0 <= clamped <= len`, so the
/// final `as usize` cast is exact when `len` originated from a
/// `usize` value.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn relative_index(n: f64, len: f64) -> usize {
    coerce::relative_index_f64(n, len) as usize
}
