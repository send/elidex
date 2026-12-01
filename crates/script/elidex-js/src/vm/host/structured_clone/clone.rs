#![cfg(feature = "engine")]

//! Per-kind clone helpers (split out of the parent module; pure move).

use std::collections::HashMap;
use std::sync::Arc;

use super::super::super::shape::{self, PropertyAttrs};
use super::super::super::value::{
    JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue, VmError,
};
use super::super::super::VmInner;
use super::super::blob::BlobData;
use super::clone_recursive;
/// The VM copies enumerable own data properties. HTML §2.7.4 step 28.4
/// walks own enumerable string keys and calls Get, including for accessors.
/// This implementation skips accessors and can include symbol keys.
pub(super) fn clone_ordinary(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.object_prototype,
        extensible: true,
    });
    memo.insert(src, new_id);

    // Snapshot the (key, value) list before recursing — `clone_recursive`
    // takes `&mut vm` and may invalidate any `&Object` borrow.
    let entries: Vec<(PropertyKey, JsValue)> = vm
        .get_object(src)
        .storage
        .iter_properties(&vm.shapes)
        .filter_map(|(key, val, attrs)| {
            if !attrs.enumerable || attrs.is_accessor {
                return None;
            }
            match val {
                PropertyValue::Data(v) => Some((key, *v)),
                PropertyValue::Accessor { .. } => None,
            }
        })
        .collect();

    for (key, v) in entries {
        let cloned = clone_recursive(vm, v, memo)?;
        vm.define_shaped_property(
            new_id,
            key,
            PropertyValue::Data(cloned),
            PropertyAttrs::DATA,
        );
    }
    Ok(JsValue::Object(new_id))
}

/// Clone an Array — recurse each element (hole preservation via
/// [`JsValue::Empty`]) and drop any own `length` / indexed data
/// properties onto the dense storage.  Non-index enumerable own data
/// properties (e.g. `arr.foo = 1`) are copied onto the result with
/// [`PropertyAttrs::DATA`].
pub(super) fn clone_array(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let src_elements: Vec<JsValue> = match &vm.get_object(src).kind {
        ObjectKind::Array { elements } => elements.clone(),
        _ => unreachable!("classify dispatched non-Array to clone_array"),
    };
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::Array {
            elements: Vec::with_capacity(src_elements.len()),
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.array_prototype,
        extensible: true,
    });
    memo.insert(src, new_id);

    let mut cloned_elements = Vec::with_capacity(src_elements.len());
    for v in src_elements {
        // Holes (Empty) carry over literally — cloning a sparse array
        // must preserve hole positions, not densify them.
        if v.is_empty() {
            cloned_elements.push(JsValue::Empty);
        } else {
            cloned_elements.push(clone_recursive(vm, v, memo)?);
        }
    }
    if let ObjectKind::Array { elements } = &mut vm.get_object_mut(new_id).kind {
        *elements = cloned_elements;
    }

    // Named own enumerable data properties (e.g. `arr.tag = "x"`).
    let extra: Vec<(PropertyKey, JsValue)> = vm
        .get_object(src)
        .storage
        .iter_properties(&vm.shapes)
        .filter_map(|(key, val, attrs)| {
            if !attrs.enumerable || attrs.is_accessor {
                return None;
            }
            match val {
                PropertyValue::Data(v) => Some((key, *v)),
                PropertyValue::Accessor { .. } => None,
            }
        })
        .collect();
    for (key, v) in extra {
        let cloned = clone_recursive(vm, v, memo)?;
        vm.define_shaped_property(
            new_id,
            key,
            PropertyValue::Data(cloned),
            PropertyAttrs::DATA,
        );
    }
    Ok(JsValue::Object(new_id))
}

/// HTML §2.7.4 step 13 records the RegExp source and flags; §2.7.7 step 12
/// constructs a fresh RegExp whose `lastIndex` starts at zero.
pub(super) fn clone_regexp(vm: &mut VmInner, src: ObjectId) -> Result<JsValue, VmError> {
    let (pattern, flags) = match &vm.get_object(src).kind {
        ObjectKind::RegExp { pattern, flags, .. } => (*pattern, *flags),
        _ => unreachable!("classify dispatched non-RegExp to clone_regexp"),
    };
    let pattern_str = vm.strings.get_utf8(pattern);
    let flags_str = vm.strings.get_utf8(flags);
    let regex_flags = super::super::super::dispatch_helpers::regress_flags_from_str(&flags_str);
    // A valid source RegExp's pattern + flags re-compile unchanged;
    // the error branch is defensive and never observed in practice.
    let compiled = regress::Regex::with_flags(&pattern_str, regex_flags).map_err(|e| {
        VmError::type_error(format!("structuredClone: failed to re-compile RegExp: {e}"))
    })?;
    let proto = vm.regexp_prototype;
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::RegExp {
            pattern,
            flags,
            compiled: Box::new(compiled),
        },
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    // Match the `Constant::RegExp` literal layout in `dispatch_helpers`.
    vm.define_shaped_property(
        new_id,
        PropertyKey::String(vm.well_known.source),
        PropertyValue::Data(JsValue::String(pattern)),
        PropertyAttrs::BUILTIN,
    );
    vm.define_shaped_property(
        new_id,
        PropertyKey::String(vm.well_known.flags),
        PropertyValue::Data(JsValue::String(flags)),
        PropertyAttrs::BUILTIN,
    );
    vm.define_shaped_property(
        new_id,
        PropertyKey::String(vm.well_known.last_index),
        PropertyValue::Data(JsValue::Number(0.0)),
        PropertyAttrs::WRITABLE_HIDDEN,
    );
    Ok(JsValue::Object(new_id))
}

/// Clone an Error — preserve both the `ObjectKind::Error { name }`
/// payload and the source `.prototype` (so `new TypeError(...)`
/// round-trips as a TypeError).  `stack` is non-standard and is
/// deliberately dropped.
///
/// The `memo` is threaded the same way as `clone_ordinary` /
/// `clone_array`: the `src → new_id` entry is installed **before**
/// recursive value walks, so an Error participating in a cycle
/// (`err.cause === err`, or `obj.err = err; err.obj = obj`) resolves
/// to the just-allocated placeholder rather than re-cloning.  Own
/// data property values (notably `cause`) are recursively cloned so
/// the clone graph shares no object references with the source.
pub(super) fn clone_error(
    vm: &mut VmInner,
    src: ObjectId,
    src_proto: Option<ObjectId>,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    // `new TypeError(...)` allocates an Ordinary with
    // `error_prototype`; the VM-internal thrown path allocates
    // `ObjectKind::Error { name }`.  The clone carries the kind
    // through so JSON / toString / typeof agree with the source.
    let kind = match &vm.get_object(src).kind {
        ObjectKind::Error { name } => ObjectKind::Error { name: *name },
        ObjectKind::Ordinary => ObjectKind::Ordinary,
        _ => unreachable!("classify dispatched non-Error to clone_error"),
    };
    let new_id = vm.alloc_object(Object {
        kind,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: src_proto.or(vm.error_prototype),
        extensible: true,
    });
    // Install memo BEFORE recursive walks so self-referencing Errors
    // (`err.cause = err`) resolve to `new_id` instead of re-cloning.
    memo.insert(src, new_id);
    // §20.5.1.1 replicates: copy own `.name` and `.message` data
    // properties with METHOD attrs, matching the ctor.  Any other
    // own data properties (incl. `cause`) also copy through —
    // recursively cloned so object values do not leak references
    // back to the source graph.
    let entries: Vec<(PropertyKey, JsValue, PropertyAttrs)> = vm
        .get_object(src)
        .storage
        .iter_properties(&vm.shapes)
        .filter_map(|(key, val, attrs)| {
            if attrs.is_accessor {
                return None;
            }
            match val {
                PropertyValue::Data(v) => Some((key, *v, attrs)),
                PropertyValue::Accessor { .. } => None,
            }
        })
        .collect();
    let stack_sid = vm.strings.intern("stack");
    for (key, v, attrs) in entries {
        if matches!(key, PropertyKey::String(sid) if sid == stack_sid) {
            continue;
        }
        let cloned = clone_recursive(vm, v, memo)?;
        vm.define_shaped_property(new_id, key, PropertyValue::Data(cloned), attrs);
    }
    Ok(JsValue::Object(new_id))
}

/// Returns `true` if `proto` is the Error-family prototype chain
/// (Error.prototype or AggregateError.prototype).  In elidex every
/// subclass ctor (TypeError / RangeError / …) shares
/// `error_prototype`, so a user `new TypeError(...)` instance's
/// prototype is exactly that value.
pub(super) fn is_error_like_proto(vm: &VmInner, proto: Option<ObjectId>) -> bool {
    match proto {
        Some(p) => vm.error_prototype == Some(p) || vm.aggregate_error_prototype == Some(p),
        None => false,
    }
}

pub(super) fn alloc_wrapper(
    vm: &mut VmInner,
    kind: ObjectKind,
    proto: Option<ObjectId>,
) -> ObjectId {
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
pub(super) fn clone_array_buffer(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<ObjectId, VmError> {
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    if super::super::array_buffer::is_detached_buffer(vm, src) {
        return Err(data_clone_error(vm, "detached ArrayBuffer"));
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
    let new_bytes: Vec<u8> = super::super::array_buffer::array_buffer_bytes(vm, src);
    let new_id = super::super::array_buffer::create_array_buffer_from_bytes(vm, new_bytes);
    memo.insert(src, new_id);
    Ok(new_id)
}

/// Deep-copy a Blob.  Bytes are `to_vec()`-copied for the same
/// independence guarantee as ArrayBuffer; `type` is a pool-interned
/// `StringId` and so survives the clone without re-interning.
/// Memo-threaded for the same reason as `clone_array_buffer` —
/// two references to the same Blob clone to the same cloned Blob.
pub(super) fn clone_blob(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> ObjectId {
    if let Some(&cached) = memo.get(&src) {
        return cached;
    }
    let (bytes, type_sid) = match vm.blob_data.get(&src) {
        Some(BlobData { bytes, type_sid }) => (Arc::clone(bytes), *type_sid),
        None => (Arc::from(&[][..]), vm.well_known.empty),
    };
    let new_bytes: Arc<[u8]> = Arc::<[u8]>::from(&bytes[..]);
    let new_id = super::super::blob::create_blob_from_bytes(vm, new_bytes, type_sid);
    memo.insert(src, new_id);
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
pub(super) fn clone_crypto_key(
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
    memo.insert(src, new_id);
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
pub(super) fn clone_typed_array(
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
    let proto = super::super::typed_array_methods::subclass_prototype_for(vm, element_kind);
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::TypedArray {
            buffer_id: cloned_buffer,
            byte_offset,
            byte_length,
            element_kind,
        },
        storage: super::super::super::value::PropertyStorage::shaped(
            super::super::super::shape::ROOT_SHAPE,
        ),
        prototype: proto,
        extensible: true,
    });
    memo.insert(src, new_id);
    Ok(new_id)
}

/// Clone a `DataView` — same pattern as `clone_typed_array`, no
/// `element_kind` slot. See `clone_typed_array` for the view bounds check.
pub(super) fn clone_data_view(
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
        storage: super::super::super::value::PropertyStorage::shaped(
            super::super::super::shape::ROOT_SHAPE,
        ),
        prototype: vm.data_view_prototype,
        extensible: true,
    });
    memo.insert(src, new_id);
    Ok(new_id)
}

// ---------------------------------------------------------------------------
// Error helper
// ---------------------------------------------------------------------------

pub(super) fn data_clone_error(vm: &VmInner, label: &str) -> VmError {
    VmError::dom_exception(
        vm.well_known.dom_exc_data_clone_error,
        format!("{label} could not be cloned."),
    )
}
