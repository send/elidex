//! The structured clone algorithm. For an empty transfer list, the VM fuses
//! HTML §2.7.5 StructuredSerialize (which runs §2.7.4
//! StructuredSerializeInternal) and §2.7.7 StructuredDeserialize into a single
//! recursive pass ([`clone_value`]). The `structuredClone(value, options?)`
//! global (HTML §2.7.11) and its WebIDL binding live in
//! `super::structured_clone_binding`.
//!
//! The clone is *same-realm* only (VM-defined): source and target are the
//! VM's one realm. For an Error's prototype, see `clone_error`.
//! Cross-realm / worker clone is owned by
//! `#11-history-state-structured-serialize-fidelity`.
//!
//! ## Algorithm
//!
//! - Primitive values other than Symbols pass through. Object values dispatch
//!   on [`ObjectKind`]. Unsupported kinds produce `DataCloneError`; HTML
//!   §2.7.4 checks Symbols at step 6, platform objects at step 21, and
//!   callable objects at step 22.
//! - A cycle memo (source `ObjectId` → cloned `ObjectId`) makes
//!   `a.self = a` round-trip and shared references observe the same
//!   cloned identity on the output side.  **Memo insert happens
//!   before the recursive content walk** so self-references resolve
//!   against the just-allocated placeholder rather than re-cloning.
//!
//! ## GC contract
//!
//! Native entry disables automatic GC, but getters can re-enter JS.
//! One stack scope protects both sides of every memo entry, pending
//! collection snapshots and an error whose name is being read until the
//! entire clone returns.
//!
//! ## Deferred types
//!
//! `Date` and `TypedArray` / `DataView` are implemented (see `classify`).
//!
//! - File / FileList — defect: they are `[Serializable]` (File API §4 / §5;
//!   HTML §2.7.1 Serializable objects) but `classify` maps them to
//!   `Unclonable`; receiver `#11-file-filelist-serializable`.
//! - ImageData — defect: it is `[Serializable]` (HTML §2.7.1 Serializable
//!   objects) but the VM builds it as `ObjectKind::Ordinary`
//!   (`canvas/image_data.rs`), so `structuredClone(imageData)` silently
//!   yields a plain object; receiver `#11-imagedata-serializable`.
//!   ImageBitmap: the VM has no ImageBitmap.
//! - Transferable objects (HTML §2.7.2 Transferable objects) — MessagePort:
//!   `#11-messageport-transfer`; OffscreenCanvas:
//!   `#11-offscreen-canvas-worker-transfer`.  The VM supports no transferable
//!   (VM-defined restriction against §2.7.8 StructuredSerializeWithTransfer
//!   step 2, which admits a non-empty transfer list), so
//!   a non-empty list is rejected after Web IDL sequence conversion
//!   by `super::structured_clone_binding::TransferList`.

#![cfg(feature = "engine")]

use std::collections::HashMap;
use std::sync::Arc;

use super::super::array_index::{own_property, OwnKey, OwnSnapshot};
use super::super::coerce;
use super::super::globals_errors::serialized_error_name;
use super::super::shape;
use super::super::value::{
    JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue, VmError,
};
use super::super::VmInner;
use super::blob::BlobData;
use super::serialized_value::classify::{classify, data_clone_error, CloneKind};

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Clone `input` using the fused no-transfer path described above.
///
/// Returns the cloned value on success, or a
/// `DOMException("DataCloneError")` when the input contains an
/// unsupported type.  Primitive inputs pass through unchanged.
///
/// Native callers disable automatic collection outside JS re-entry.
pub(super) fn clone_value(vm: &mut VmInner, input: JsValue) -> Result<JsValue, VmError> {
    debug_assert!(!vm.gc_enabled);
    let mut roots = vm.push_stack_scope();
    roots.stack.push(input);
    clone_recursive(&mut roots, input, &mut HashMap::new())
}

/// HTML §2.7.8 steps 2–5. The VM cannot deliver transfers yet. For
/// a valid nonempty list, still serialize for observable getters and
/// errors before checking detachment. This graph never escapes, so
/// source handles can stand in for uninitialized transfer records.
pub(super) fn check_pending_transfer(
    vm: &mut VmInner,
    input: JsValue,
    buffers: &[ObjectId],
) -> Result<(), VmError> {
    let mut roots = vm.push_stack_scope();
    roots.stack.push(input);
    let mut memo = HashMap::new();
    for &id in buffers {
        if !matches!(roots.get_object(id).kind, ObjectKind::ArrayBuffer)
            || memo.insert(id, id).is_some()
        {
            return Err(data_clone_error(
                &roots,
                "invalid or duplicate Transferable",
            ));
        }
        roots.stack.push(JsValue::Object(id));
    }
    clone_recursive(&mut roots, input, &mut memo)?;
    if buffers
        .iter()
        .any(|&id| super::array_buffer::is_detached_buffer(&roots, id))
    {
        return Err(data_clone_error(&roots, "detached ArrayBuffer"));
    }
    Err(data_clone_error(
        &roots,
        "Transferable objects are not yet supported",
    ))
}

// A getter can sever the last reference to a source object. Keep the
// source ID from being recycled and its partial clone reachable.
fn remember(
    vm: &mut VmInner,
    memo: &mut HashMap<ObjectId, ObjectId>,
    src: ObjectId,
    dest: ObjectId,
) {
    vm.stack
        .extend([JsValue::Object(src), JsValue::Object(dest)]);
    memo.insert(src, dest);
}

// ---------------------------------------------------------------------------
// Recursive worker
// ---------------------------------------------------------------------------

fn clone_recursive(
    vm: &mut VmInner,
    input: JsValue,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    // W-6: every recursive edge enters here, including collection entries.
    crate::stack_guard::ensure_stack().map_err(|_| VmError::resource_limit())?;
    let src_id = match input {
        // Strings and BigInts use permanent pool handles.
        JsValue::Empty
        | JsValue::Undefined
        | JsValue::Null
        | JsValue::Boolean(_)
        | JsValue::Number(_)
        | JsValue::String(_)
        | JsValue::BigInt(_) => return Ok(input),
        // HTML §2.7.4 step 6 rejects Symbol primitives.
        JsValue::Symbol(_) => return Err(data_clone_error(vm, "Symbol")),
        JsValue::Object(id) => id,
    };

    if let Some(&cloned) = memo.get(&src_id) {
        return Ok(JsValue::Object(cloned));
    }

    match classify(&vm.get_object(src_id).kind) {
        CloneKind::Ordinary | CloneKind::Array => clone_properties(vm, src_id, memo),
        CloneKind::Collection => clone_collection(vm, src_id, memo),
        CloneKind::RegExp => {
            let new_id = clone_regexp(vm, src_id);
            if let JsValue::Object(id) = new_id {
                remember(vm, memo, src_id, id);
            }
            Ok(new_id)
        }
        CloneKind::Error => clone_error(vm, src_id, memo),
        CloneKind::NumberWrapper(n) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::NumberWrapper(n),
            vm.number_prototype,
            memo,
        ))),
        // HTML §2.7.4 step 12 records [[DateValue]]; §2.7.7 step 11 creates the new Date.
        CloneKind::Date(t) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::Date(t),
            vm.date_prototype,
            memo,
        ))),
        CloneKind::StringWrapper(sid) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::StringWrapper(sid),
            vm.string_prototype,
            memo,
        ))),
        CloneKind::BooleanWrapper(b) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::BooleanWrapper(b),
            vm.boolean_prototype,
            memo,
        ))),
        CloneKind::BigIntWrapper(id) => Ok(JsValue::Object(alloc_memoized_wrapper(
            vm,
            src_id,
            ObjectKind::BigIntWrapper(id),
            vm.bigint_prototype,
            memo,
        ))),
        CloneKind::ArrayBuffer => Ok(JsValue::Object(clone_array_buffer(vm, src_id, memo)?)),
        CloneKind::Blob => Ok(JsValue::Object(clone_blob(vm, src_id, memo))),
        CloneKind::TypedArray => Ok(JsValue::Object(clone_typed_array(vm, src_id, memo)?)),
        CloneKind::DataView => Ok(JsValue::Object(clone_data_view(vm, src_id, memo)?)),
        CloneKind::CryptoKey => Ok(JsValue::Object(clone_crypto_key(vm, src_id, memo)?)),
        CloneKind::Unclonable(label) => Err(data_clone_error(vm, label)),
    }
}

/// Memoize this wrapper so repeated source references share one clone.
/// HTML §2.7.4 steps 2 and 27 reuse and record serialized objects; §2.7.7
/// steps 2 and 24 do the same when rebuilding them.
fn alloc_memoized_wrapper(
    vm: &mut VmInner,
    src: ObjectId,
    kind: ObjectKind,
    proto: Option<ObjectId>,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> ObjectId {
    let new_id = alloc_wrapper(vm, kind, proto);
    remember(vm, memo, src, new_id);
    new_id
}

// ---------------------------------------------------------------------------
// Per-kind clone helpers
// ---------------------------------------------------------------------------

/// Clone a plain object or an Array (HTML §2.7.4 steps 19 and 25, §2.7.7).
/// An Array keeps the length it has here.
fn clone_properties(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let dest = if let Some(len) = vm.get_object(src).kind.array_len() {
        let id = vm.create_array_object(Vec::new());
        vm.array_set_length(id, crate::vm::array_length::LengthWrite::Resize(len))?;
        id
    } else {
        vm.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: vm.object_prototype,
            extensible: true,
        })
    };
    remember(vm, memo, src, dest);
    clone_enumerable_properties(vm, src, dest, memo, &[])?;
    Ok(JsValue::Object(dest))
}

/// Copy `src`'s own enumerable string-keyed properties to `dest`, a fresh
/// object, leaving out the names in `skip` (HTML §2.7.4 step 28.4, §2.7.7).
/// Snapshot the keys, not the values. Re-check ownership before Get, without
/// testing enumerability again after an earlier getter has run.
fn clone_enumerable_properties(
    vm: &mut VmInner,
    src: ObjectId,
    dest: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
    skip: &[PropertyKey],
) -> Result<(), VmError> {
    let keys: Vec<_> = OwnSnapshot::new(vm, src)?
        .into_keys()
        .filter(|key| match key {
            OwnKey::Named(PropertyKey::Symbol(_)) => false,
            OwnKey::Named(name) => !skip.contains(name),
            OwnKey::Dense(_) => true,
        })
        .filter(|key| key.ordinary(vm, src).is_some_and(|p| p.enumerable))
        .collect();
    for key in keys {
        let Some(prop) = key.ordinary(vm, src) else {
            continue;
        };
        let value = key.get(vm, src, prop)?;
        let cloned = clone_recursive(vm, value, memo)?;
        match key {
            OwnKey::Dense(i) => vm.write_array_index(dest, i, cloned)?,
            OwnKey::Named(k) => {
                if !vm.create_data_property(dest, k, cloned)? {
                    return Err(VmError::internal("cannot define fresh clone property"));
                }
            }
        }
    }
    Ok(())
}

/// HTML §§2.7.4, 2.7.7. A nested getter can clear the source collection
/// before later entries are cloned. Keep the entire snapshot alive.
fn clone_collection(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let ObjectKind::Collection(store) = &vm.get_object(src).kind else {
        unreachable!()
    };
    let brand = store.brand;
    let entries: Vec<_> = store.entries().collect();
    for &(key, value) in &entries {
        vm.stack.push(key);
        vm.stack.extend(value);
    }
    let dest = vm.alloc_keyed_collection(brand, brand.prototype(vm));
    remember(vm, memo, src, dest);
    for (key, value) in entries {
        let key = clone_recursive(vm, key, memo)?;
        let value = value.map(|v| clone_recursive(vm, v, memo)).transpose()?;
        vm.insert_keyed_entry(JsValue::Object(dest), key, value)?;
    }
    Ok(JsValue::Object(dest))
}

/// HTML §2.7.4 step 13 and §2.7.7 step 12 copy the matcher along with
/// source and flags. The fresh instance starts with lastIndex zero.
fn clone_regexp(vm: &mut VmInner, src: ObjectId) -> JsValue {
    let ObjectKind::RegExp {
        pattern,
        flags,
        compiled,
    } = &vm.get_object(src).kind
    else {
        unreachable!("classify dispatched non-RegExp to clone_regexp");
    };
    vm.new_regexp(*pattern, *flags, (**compiled).clone(), vm.regexp_prototype)
}

/// The own properties of an error that its clone gets first, whether or not
/// they are enumerable: those the error constructors define, and `cause`.
const ERROR_PROPERTIES: [&str; 4] = ["name", "message", "cause", "errors"];

/// Clone an object with an `[[ErrorData]]` slot (HTML §2.7.4
/// StructuredSerializeInternal step 18, §2.7.7 StructuredDeserialize step 22).
/// The clone's prototype is the intrinsic that the serialized name selects,
/// whatever the source's prototype is.
///
/// Of the source's own properties, the clone gets [`ERROR_PROPERTIES`] where
/// they are data properties, with their attributes, and then what the clone of
/// a plain object would get of the others ([`clone_enumerable_properties`]).
/// An accessor under one of the four names is not copied, and `message` is
/// converted with ToString (steps 18.3-18.4). `name` is copied only where its
/// value is a String. The rest is VM-defined, as step 18.7 leaves the
/// accompanying data to the user agent: the choice of `cause`, `errors` and the
/// enumerable properties, the attributes `cause` and `errors` keep, and that a
/// hidden property of another name or a Symbol-keyed one is dropped.
///
/// Defects, slot `#11-structured-clone-error-record-fidelity`: the clone has a
/// string own `name`, its `message` keeps the source's attributes where steps
/// 22.10-22.11 make it writable, non-enumerable and configurable, and an
/// accompanying value (`cause`, `errors` or another copied property) that
/// cannot be cloned makes the whole clone throw.
fn clone_error(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    // The name getter can drop the last reference to the error.
    vm.stack.push(JsValue::Object(src));
    // Steps 18.1-18.2.
    let name = vm.get_property_value(src, PropertyKey::String(vm.well_known.name))?;
    let name = serialized_error_name(vm, name);
    // Steps 18.3-18.4, before `dest` exists. ToString runs page code, which can
    // drop the last reference to the value. The attributes are read before it.
    let name_key = PropertyKey::String(vm.well_known.name);
    let message_key = PropertyKey::String(vm.well_known.message);
    let mut message = None;
    if let Some(prop) = own_property(vm, src, message_key) {
        let attrs = prop.attrs();
        if let PropertyValue::Data(value) = prop.slot {
            vm.stack.push(value);
            message = Some((coerce::to_string(vm, value)?, attrs));
        }
    }
    let dest = vm.create_error_object(vm.error_intrinsic_prototype(name));
    // Before any property is visited, so that a cycle through the error
    // resolves to `dest`; after the name, as step 27 follows step 18.1.
    remember(vm, memo, src, dest);
    let four = ERROR_PROPERTIES.map(|key| PropertyKey::String(vm.strings.intern(key)));
    for key in four {
        if key == message_key {
            if let Some((text, attrs)) = message {
                let text = PropertyValue::Data(JsValue::String(text));
                vm.define_shaped_property(dest, key, text, attrs);
            }
            continue;
        }
        let Some(prop) = own_property(vm, src, key) else {
            continue;
        };
        let PropertyValue::Data(value) = prop.slot else {
            continue;
        };
        if key == name_key && !matches!(value, JsValue::String(_)) {
            continue;
        }
        let cloned = clone_recursive(vm, value, memo)?;
        vm.define_shaped_property(dest, key, PropertyValue::Data(cloned), prop.attrs());
    }
    clone_enumerable_properties(vm, src, dest, memo, &four)?;
    Ok(JsValue::Object(dest))
}

fn alloc_wrapper(vm: &mut VmInner, kind: ObjectKind, proto: Option<ObjectId>) -> ObjectId {
    vm.alloc_object(Object {
        kind,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    })
}

/// Deep-copy the backing bytes (HTML §2.7.4 step 14.2.4). Changes to the
/// source buffer after the copy do not affect the clone.
///
/// Reuse one cloned buffer across views, following the memo rules in
/// [`alloc_memoized_wrapper`]. This helper records the buffer after copying it.
///
/// A detached source throws `DataCloneError` (HTML §2.7.4 step 14.2.1).
fn clone_array_buffer(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId, VmError> {
    // §2.7.4 step 15.1 checks each new view even when a previous
    // property already serialized its buffer before a getter detached it.
    if super::array_buffer::is_detached_buffer(vm, src) {
        return Err(data_clone_error(vm, "detached ArrayBuffer"));
    }
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    // Copy into owned storage, as required by the byte-copy step above.
    //
    // **DR-11 routing extension** (D-16 `#11-wasm-vm` plan §5
    // Stage 4.1): wasm-backed source ArrayBuffers — surfacing here
    // via `structuredClone(memory.buffer)` per HTML §2.7 "Safe
    // Passing of Structured Data" — must clone the actual current
    // wasm bytes rather than the (empty) `body_data` entry.  The
    // cloned ArrayBuffer is plain (non-wasm-backed) holding the
    // snapshot in standard `body_data`; no recursive routing
    // concern.
    let new_bytes: Vec<u8> = super::array_buffer::array_buffer_bytes(vm, src);
    let new_id = super::array_buffer::create_array_buffer_from_bytes(vm, new_bytes);
    remember(vm, memo, src, new_id);
    Ok(new_id)
}

/// Deep-copy a Blob.  Bytes are `to_vec()`-copied for the same
/// independence guarantee as ArrayBuffer; `type` is a pool-interned
/// `StringId` and so survives the clone without re-interning.
/// Memo-threaded for the same reason as `clone_array_buffer` —
/// two references to the same Blob clone to the same cloned Blob.
fn clone_blob(vm: &mut VmInner, src: ObjectId, memo: &mut HashMap<ObjectId, ObjectId>) -> ObjectId {
    if let Some(&cached) = memo.get(&src) {
        return cached;
    }
    let (bytes, type_sid) = match vm.blob_data.get(&src) {
        Some(BlobData { bytes, type_sid }) => (Arc::clone(bytes), *type_sid),
        None => (Arc::from(&[][..]), vm.well_known.empty),
    };
    let new_bytes: Arc<[u8]> = Arc::<[u8]>::from(&bytes[..]);
    let new_id = super::blob::create_blob_from_bytes(vm, new_bytes, type_sid);
    remember(vm, memo, src, new_id);
    new_id
}

/// Clone a `CryptoKey` (WebCrypto §13.5 serialize + deserialize steps).
///
/// The serialized form is the side-store [`elidex_api_crypto::CryptoKeyData`]
/// in full — `[[type]]` / `[[extractable]]` / `[[algorithm]]` /
/// `[[usages]]` / `[[handle]]` (key material) — so serialize+deserialize
/// collapse to a value-clone of that record into a fresh wrapper +
/// side-store entry.  The clone preserves `[[extractable]]` exactly, so a
/// non-extractable key stays non-extractable (its material is never
/// exposed — `exportKey` still throws `InvalidAccessError`), satisfying
/// the §13.5 note that material must not leak via deserialization.  The
/// cloned wrapper starts with no `crypto_key_js_cache` entry; its first
/// `algorithm` / `usages` read builds a fresh cached object (a clone is a
/// distinct object, so distinct cached accessors are correct).
///
/// A `CryptoKey` brand that lost its side-store entry (e.g. retained
/// across `Vm::unbind`) is a `DataCloneError`, mirroring the brand-check
/// in the accessors / operations.
fn clone_crypto_key(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId, VmError> {
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    let Some(data) = vm.crypto_key_states.get(&src).cloned() else {
        return Err(data_clone_error(vm, "CryptoKey"));
    };
    let new_id = vm.alloc_crypto_key(data);
    remember(vm, memo, src, new_id);
    Ok(new_id)
}

/// Clone a `TypedArray` view.  First clones the underlying
/// ArrayBuffer (or reuses the memo-cached clone if another view
/// already triggered the buffer clone), then allocates a fresh
/// `ObjectKind::TypedArray { ... }` with the same `byte_offset` /
/// `byte_length` / `element_kind` pointing at the cloned buffer.
/// Two views of the same source buffer observably share the same
/// cloned buffer (identity preserved).
///
/// HTML §2.7.4 step 15.1 rejects an out-of-bounds view. For this fixed-size
/// backing buffer, detachment is checked by `clone_array_buffer`.
fn clone_typed_array(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId, VmError> {
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    let ObjectKind::TypedArray {
        buffer_id,
        byte_offset,
        byte_length,
        element_kind,
    } = vm.get_object(src).kind
    else {
        unreachable!("clone_typed_array called on non-TypedArray")
    };
    let cloned_buffer = clone_array_buffer(vm, buffer_id, memo)?;
    // Pick the subclass-specific prototype.  Falls back to the
    // abstract `%TypedArray%.prototype` if any subclass field is
    // unexpectedly missing.
    let proto = super::typed_array_methods::subclass_prototype_for(vm, element_kind);
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::TypedArray {
            buffer_id: cloned_buffer,
            byte_offset,
            byte_length,
            element_kind,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    remember(vm, memo, src, new_id);
    Ok(new_id)
}

/// Clone a `DataView` — same pattern as `clone_typed_array`, no
/// `element_kind` slot. See `clone_typed_array` for the view bounds check.
fn clone_data_view(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId, VmError> {
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    let ObjectKind::DataView {
        buffer_id,
        byte_offset,
        byte_length,
    } = vm.get_object(src).kind
    else {
        unreachable!("clone_data_view called on non-DataView")
    };
    let cloned_buffer = clone_array_buffer(vm, buffer_id, memo)?;
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::DataView {
            buffer_id: cloned_buffer,
            byte_offset,
            byte_length,
        },
        storage: super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE),
        prototype: vm.data_view_prototype,
        extensible: true,
    });
    remember(vm, memo, src, new_id);
    Ok(new_id)
}
