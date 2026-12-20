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
//! [`clone_value`] runs under the native-call invariant
//! (`vm.gc_enabled == false`) — intermediate allocations cannot be
//! swept mid-clone and therefore do not need temp-root protection.
//! A `debug_assert!` captures the precondition; when the GC safety
//! token refactor lands (`#11-vm-gc-safety-token`), the
//! assert becomes a type-level proof.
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

use super::super::shape::{self, PropertyAttrs};
use super::super::value::{
    JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue, VmError,
};
use super::super::VmInner;
use super::blob::BlobData;

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Clone `input` using the fused no-transfer path described above.
///
/// Returns the cloned value on success, or a
/// `DOMException("DataCloneError")` when the input contains an
/// unsupported type.  Primitive inputs pass through unchanged.
///
/// # Panics (debug builds)
///
/// Panics if `vm.gc_enabled` is `true` — clone allocates without
/// temp-rooting intermediates, which is safe only while the GC is
/// disabled (the guarantee held by every native-function entry).
pub(super) fn clone_value(vm: &mut VmInner, input: JsValue) -> Result<JsValue, VmError> {
    debug_assert!(
        !vm.gc_enabled,
        "clone_value requires gc_enabled == false (native-call invariant); allocations here are not temp-rooted",
    );
    let mut memo: HashMap<ObjectId, ObjectId> = HashMap::new();
    clone_recursive(vm, input, &mut memo)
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

    // Snapshot the fields we need from the source object up-front so
    // the subsequent `alloc_object` (which takes `&mut vm`) does not
    // run while we still hold a `&Object` borrow.
    let src_obj = vm.get_object(src_id);
    let src_proto = src_obj.prototype;
    let kind_kind = classify(&src_obj.kind);

    match kind_kind {
        // An `Ordinary` object whose prototype is `error_prototype`
        // (or any Error-subclass prototype that chains to it) is a
        // user-constructed `new Error(...) / new TypeError(...)` —
        // the elidex ctors allocate Ordinary with `ObjectKind::Ordinary`
        // rather than `ObjectKind::Error`, so we detect them by
        // prototype identity.  Routing through `clone_error`
        // preserves the proto chain so `instanceof TypeError` holds
        // on the clone; a plain `{}` still falls through to
        // `clone_ordinary`.
        CloneKind::Ordinary if is_error_like_proto(vm, src_proto) => {
            clone_error(vm, src_id, src_proto, memo)
        }
        CloneKind::Ordinary => clone_ordinary(vm, src_id, memo),
        CloneKind::Collection => clone_collection(vm, src_id, memo),
        CloneKind::Array => clone_array(vm, src_id, memo),
        CloneKind::RegExp => {
            let new_id = clone_regexp(vm, src_id)?;
            if let JsValue::Object(id) = new_id {
                memo.insert(src_id, id);
            }
            Ok(new_id)
        }
        CloneKind::Error => clone_error(vm, src_id, src_proto, memo),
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
    memo.insert(src, new_id);
    new_id
}

// ---------------------------------------------------------------------------
// Classification
// ---------------------------------------------------------------------------

/// Compact intermediate discriminator — lets the dispatch read a
/// single owned value instead of continuing to hold `&Object` borrows
/// while allocating.  Variants that carry data copy the primitive
/// payload out of the source kind so the clone path never needs to
/// re-borrow the source.
enum CloneKind {
    Ordinary,
    Collection,
    Array,
    RegExp,
    Error,
    NumberWrapper(f64),
    /// A `Date` — cloned as a new Date carrying the same `[[DateValue]]`.
    Date(f64),
    StringWrapper(super::super::value::StringId),
    BooleanWrapper(bool),
    BigIntWrapper(super::super::value::BigIntId),
    ArrayBuffer,
    Blob,
    TypedArray,
    DataView,
    CryptoKey,
    Unclonable(&'static str),
}

#[allow(clippy::too_many_lines)] // a flat exhaustive match over every ObjectKind variant
fn classify(kind: &ObjectKind) -> CloneKind {
    match kind {
        ObjectKind::Ordinary => CloneKind::Ordinary,
        ObjectKind::Collection(_) => CloneKind::Collection,
        ObjectKind::WeakCollection(_) => CloneKind::Unclonable("Weak collection"),
        ObjectKind::Array { .. } => CloneKind::Array,
        ObjectKind::RegExp { .. } => CloneKind::RegExp,
        ObjectKind::Error { .. } => CloneKind::Error,
        ObjectKind::NumberWrapper(n) => CloneKind::NumberWrapper(*n),
        ObjectKind::Date(t) => CloneKind::Date(*t),
        ObjectKind::StringWrapper(s) => CloneKind::StringWrapper(*s),
        ObjectKind::BooleanWrapper(b) => CloneKind::BooleanWrapper(*b),
        ObjectKind::BigIntWrapper(id) => CloneKind::BigIntWrapper(*id),
        ObjectKind::ArrayBuffer => CloneKind::ArrayBuffer,
        ObjectKind::Blob => CloneKind::Blob,
        // Explicit unclonables — labels feed the DOMException message
        // so authors see which type tripped the error.
        ObjectKind::Function(_)
        | ObjectKind::NativeFunction(_)
        | ObjectKind::BoundFunction { .. }
        | ObjectKind::ThisEnvironment(_)
        | ObjectKind::ReadableStreamStartStep { .. }
        | ObjectKind::ReadableStreamPullStep { .. }
        | ObjectKind::ReadableStreamCancelStep { .. } => CloneKind::Unclonable("Function"),
        ObjectKind::SymbolWrapper(_) => CloneKind::Unclonable("Symbol"),
        ObjectKind::Promise(_)
        | ObjectKind::PromiseResolver { .. }
        | ObjectKind::PromiseCombinatorState(_)
        | ObjectKind::PromiseCombinatorStep(_)
        | ObjectKind::PromiseFinallyStep { .. }
        | ObjectKind::AsyncDriverStep { .. } => CloneKind::Unclonable("Promise"),
        ObjectKind::Generator(_) => CloneKind::Unclonable("Generator"),
        ObjectKind::HostObject { .. } => CloneKind::Unclonable("HostObject"),
        ObjectKind::Event { .. } => CloneKind::Unclonable("Event"),
        ObjectKind::IteratorRecord { .. }
        | ObjectKind::ForInIterator(_)
        | ObjectKind::CollectionIterator(_)
        | ObjectKind::ArrayIterator(_)
        | ObjectKind::PairIterator(_)
        | ObjectKind::StringIterator(_) => CloneKind::Unclonable("Iterator"),
        ObjectKind::Arguments { .. } => CloneKind::Unclonable("Arguments"),
        ObjectKind::AbortSignal | ObjectKind::AbortController { .. } => {
            CloneKind::Unclonable("AbortSignal")
        }
        // `MediaQueryList` is not [Serializable] — it is a live per-VM
        // object whose state (parsed AST + match snapshot) lives in the
        // `media_query_list_registry` side table.
        #[cfg(feature = "engine")]
        ObjectKind::MediaQueryList => CloneKind::Unclonable("MediaQueryList"),
        ObjectKind::Headers => CloneKind::Unclonable("Headers"),
        // IndexedDB interfaces are not [Serializable]; identity is per-VM
        // (state lives on the `idb_*_states` side stores).  D-20.
        #[cfg(feature = "engine")]
        ObjectKind::IdbFactory => CloneKind::Unclonable("IDBFactory"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbRequest => CloneKind::Unclonable("IDBRequest"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbDatabase => CloneKind::Unclonable("IDBDatabase"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbObjectStore => CloneKind::Unclonable("IDBObjectStore"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbTransaction => CloneKind::Unclonable("IDBTransaction"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbKeyRange => CloneKind::Unclonable("IDBKeyRange"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbIndex => CloneKind::Unclonable("IDBIndex"),
        #[cfg(feature = "engine")]
        ObjectKind::IdbCursor => CloneKind::Unclonable("IDBCursor"),
        // Cache API interfaces are not [Serializable]; identity is per-VM
        // (the `caches` singleton + per-name `Cache` handles route through
        // `HostData::cache_backend`).  D-19 PR-1.
        #[cfg(feature = "engine")]
        ObjectKind::CacheStorage => CloneKind::Unclonable("CacheStorage"),
        #[cfg(feature = "engine")]
        ObjectKind::Cache => CloneKind::Unclonable("Cache"),
        // SW `Client` (§4.2) is not [Serializable] — identity is per-SW-realm.
        #[cfg(feature = "engine")]
        ObjectKind::Client => CloneKind::Unclonable("Client"),
        // SW client objects (§3.1/§3.2/§3.4) are not [Serializable] — identity
        // is per-realm (the container singleton; one reg/worker per scope, D-19 PR-3).
        #[cfg(feature = "engine")]
        ObjectKind::ServiceWorkerContainer => CloneKind::Unclonable("ServiceWorkerContainer"),
        #[cfg(feature = "engine")]
        ObjectKind::ServiceWorkerRegistration => CloneKind::Unclonable("ServiceWorkerRegistration"),
        #[cfg(feature = "engine")]
        ObjectKind::ServiceWorker => CloneKind::Unclonable("ServiceWorker"),
        ObjectKind::Request => CloneKind::Unclonable("Request"),
        ObjectKind::Response => CloneKind::Unclonable("Response"),
        ObjectKind::TextEncoder => CloneKind::Unclonable("TextEncoder"),
        ObjectKind::TextDecoder => CloneKind::Unclonable("TextDecoder"),
        // HTML §8.5.1 / §8.5.8 — `DOMParser` / `XMLSerializer` are not
        // [Serializable] (no IDL extended
        // attribute); both throw DataCloneError (StructuredSerializeInternal step 21).
        ObjectKind::DomParser => CloneKind::Unclonable("DOMParser"),
        ObjectKind::XmlSerializer => CloneKind::Unclonable("XMLSerializer"),
        // CSSOM-View §4.3 — `Screen` is a live per-window singleton, not
        // [Serializable]; StructuredSerializeInternal step 21 throws DataCloneError. Without
        // this arm the accessor-only Ordinary object would clone to `{}`
        // (DataCloneError-missing regression, T4). S5-2.
        ObjectKind::Screen => CloneKind::Unclonable("Screen"),
        // CSSOM-View §12.1 — `VisualViewport` is a live per-window
        // `EventTarget` singleton, not [Serializable]; throws DataCloneError in
        // StructuredSerializeInternal step 21. S5-2.
        ObjectKind::VisualViewport => CloneKind::Unclonable("VisualViewport"),
        ObjectKind::HtmlCollection => CloneKind::Unclonable("HTMLCollection"),
        ObjectKind::NodeList => CloneKind::Unclonable("NodeList"),
        ObjectKind::NamedNodeMap => CloneKind::Unclonable("NamedNodeMap"),
        ObjectKind::Attr => CloneKind::Unclonable("Attr"),
        ObjectKind::DOMTokenList { .. } => CloneKind::Unclonable("DOMTokenList"),
        ObjectKind::DOMStringMap { .. } => CloneKind::Unclonable("DOMStringMap"),
        ObjectKind::CSSStyleDeclaration { .. } => CloneKind::Unclonable("CSSStyleDeclaration"),
        ObjectKind::CSSStyleSheet { .. } => CloneKind::Unclonable("CSSStyleSheet"),
        ObjectKind::CSSRuleList { .. } => CloneKind::Unclonable("CSSRuleList"),
        ObjectKind::CSSStyleRule { .. } => CloneKind::Unclonable("CSSStyleRule"),
        ObjectKind::CSSRuleStyleDeclaration { .. } => {
            CloneKind::Unclonable("CSSRuleStyleDeclaration")
        }
        ObjectKind::StyleSheetList { .. } => CloneKind::Unclonable("StyleSheetList"),
        // Observer instances are not structured-cloneable: none of
        // MutationObserver / ResizeObserver / IntersectionObserver
        // carry [Serializable] / [Transferable] in their specs, and
        // identity is per-VM (the callback / instance ObjectIds live
        // on HostData side tables).  Surface the spec-correct
        // interface name from the inline `ObserverKind` discriminator.
        ObjectKind::Observer { kind, .. } => CloneKind::Unclonable(kind.interface_name()),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::Storage { .. } => CloneKind::Unclonable("Storage"),
        #[cfg(feature = "compat-webapi")]
        ObjectKind::StorageEvent => CloneKind::Unclonable("StorageEvent"),
        #[cfg(feature = "engine")]
        ObjectKind::ValidityState { .. } => CloneKind::Unclonable("ValidityState"),
        ObjectKind::URLSearchParams => CloneKind::Unclonable("URLSearchParams"),
        ObjectKind::URL => CloneKind::Unclonable("URL"),
        ObjectKind::FormData => CloneKind::Unclonable("FormData"),
        ObjectKind::ReadableStream => CloneKind::Unclonable("ReadableStream"),
        ObjectKind::ReadableStreamDefaultReader => {
            CloneKind::Unclonable("ReadableStreamDefaultReader")
        }
        ObjectKind::ReadableStreamDefaultController { .. } => {
            CloneKind::Unclonable("ReadableStreamDefaultController")
        }
        // TypedArray / DataView clone via shared underlying
        // buffer — see `clone_typed_array` / `clone_data_view`
        // for the memo-threaded handling that preserves
        // shared-buffer identity across two views of the same
        // source.
        ObjectKind::TypedArray { .. } => CloneKind::TypedArray,
        ObjectKind::DataView { .. } => CloneKind::DataView,
        // HTML §6.11.3 and Touch Events §§3–4 declare these interfaces
        // without [Serializable]. StructuredSerializeInternal (HTML §2.7.4)
        // throws DataCloneError for these platform objects.
        ObjectKind::DataTransfer => CloneKind::Unclonable("DataTransfer"),
        ObjectKind::DataTransferItem { .. } => CloneKind::Unclonable("DataTransferItem"),
        ObjectKind::DataTransferItemList { .. } => CloneKind::Unclonable("DataTransferItemList"),
        ObjectKind::Touch => CloneKind::Unclonable("Touch"),
        ObjectKind::TouchList => CloneKind::Unclonable("TouchList"),
        // D-8 PR-A2 — Range / StaticRange / TreeWalker /
        // NodeIterator are not structured-cloneable per WHATWG
        // DOM §5.6 Interface Range / §5.5 Interface StaticRange / §6.2
        // Interface TreeWalker / §6.1 Interface NodeIterator (no [Serializable] /
        // [Transferable] IDL extended attributes).
        ObjectKind::Range { .. } => CloneKind::Unclonable("Range"),
        ObjectKind::StaticRange { .. } => CloneKind::Unclonable("StaticRange"),
        ObjectKind::TreeWalker { .. } => CloneKind::Unclonable("TreeWalker"),
        ObjectKind::NodeIterator { .. } => CloneKind::Unclonable("NodeIterator"),
        ObjectKind::Selection => CloneKind::Unclonable("Selection"),
        // D-14 `#11-file-api` — File / FileList are `[Serializable]`
        // (File API §4 / §5), so classifying them `Unclonable` is a defect
        // against the spec; slot `#11-file-filelist-serializable`.
        // FileReader is an EventTarget and is not serializable.
        ObjectKind::File => CloneKind::Unclonable("File"),
        ObjectKind::FileList => CloneKind::Unclonable("FileList"),
        ObjectKind::FileReader => CloneKind::Unclonable("FileReader"),
        // WebCrypto §10 / §14 — Crypto / SubtleCrypto are not
        // structured-cloneable (no [Serializable] / [Transferable]
        // IDL extended attributes; cross-realm CSPRNG handle sharing
        // is non-spec).  Slot `#11-crypto-subtle-min`.
        ObjectKind::Crypto => CloneKind::Unclonable("Crypto"),
        ObjectKind::SubtleCrypto => CloneKind::Unclonable("SubtleCrypto"),
        // `CryptoKey` is `[Serializable]` (WebCrypto §13.5).  Its
        // serialized form is exactly the side-store `CryptoKeyData`
        // ([[type]] / [[extractable]] / [[algorithm]] / [[usages]] /
        // [[handle]]), so the clone is a value-clone of that record into
        // a fresh wrapper (see `clone_crypto_key`).
        ObjectKind::CryptoKey => CloneKind::CryptoKey,
        // D-12 `#11-net-ws-sse` — WebSocket / EventSource are not
        // structured-cloneable per WHATWG WebSockets §9.3 / HTML
        // §9.2.  Each wrapper holds a broker `conn_id` whose I/O
        // thread is per-VM owned; clone semantics would require
        // either duplicating the underlying connection (spec-
        // disallowed: a single open `conn_id` per JS instance) or
        // transferring it (no [Transferable] IDL extended attribute
        // on either interface).  Throws DataCloneError consistent
        // with StructuredSerializeInternal step 21.
        ObjectKind::WebSocket => CloneKind::Unclonable("WebSocket"),
        ObjectKind::EventSource => CloneKind::Unclonable("EventSource"),
        // D-17 `#11-custom-elements-vm` — `CustomElementRegistry` is a
        // per-realm singleton (HTML §4.13.4); cloning would require
        // duplicating registered constructor `ObjectId`s + the
        // reaction queue across realms, which the spec doesn't model.
        ObjectKind::CustomElementRegistry => CloneKind::Unclonable("CustomElementRegistry"),
        // D-16 `#11-wasm-vm` — WebAssembly `Module` / `Instance` /
        // `Memory` / `Table` / `Global` / exported function are
        // unclonable here.  Each wrapper carries an
        // engine-bridge `Wasm{Module,Instance,Memory,Table,Global,Func}`
        // handle whose `WasmStoreHandle` clone (F1 D-ii) belongs to the
        // owning agent's store (WebAssembly JS API §4.1).  None of the six is
        // `[Transferable]`.  Instance / Memory / Table / Global are not
        // `[Serializable]` either, so HTML StructuredSerializeInternal
        // step 21 rejects them as platform objects; the exported function
        // is not a platform object but is callable, so step 22 rejects
        // it.  Both throw `DataCloneError` (the helper turns `Unclonable`
        // into it upstream).
        //
        // Defect against the spec: WebAssembly Web API §3 Serialization
        // makes `Module` `[Serializable]` in web user agents ("Web user
        // agents must augment the Module interface with the [Serializable]
        // extended attribute"), so StructuredSerializeInternal step 20
        // applies and its serialization steps succeed when forStorage is
        // false (they throw only for storage).  Rejecting it here is
        // VM-defined and wrong; slot `#11-wasm-module-serializable`.
        ObjectKind::WasmModule => CloneKind::Unclonable("WebAssembly.Module"),
        ObjectKind::WasmInstance => CloneKind::Unclonable("WebAssembly.Instance"),
        ObjectKind::WasmMemory => CloneKind::Unclonable("WebAssembly.Memory"),
        ObjectKind::WasmTable => CloneKind::Unclonable("WebAssembly.Table"),
        ObjectKind::WasmGlobal => CloneKind::Unclonable("WebAssembly.Global"),
        // No `WebAssembly.Function` IDL type exists (wasm exported
        // functions are plain `Function` objects with `[[Call]]`);
        // match the sibling function-like arms above for the
        // DataCloneError message.
        ObjectKind::WasmExportedFunction => CloneKind::Unclonable("Function"),
    }
}

// ---------------------------------------------------------------------------
// Per-kind clone helpers
// ---------------------------------------------------------------------------

/// The VM copies enumerable own data properties. HTML §2.7.4 step 28.4
/// walks own enumerable string keys and calls Get, including for accessors.
/// This implementation skips accessors and can include symbol keys.
fn clone_ordinary(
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

/// HTML §§2.7.4, 2.7.7. Snapshot live entries before recursion. The
/// native-call GC guard in clone_value covers the snapshot and memo.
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
    let dest = vm.alloc_keyed_collection(brand, brand.prototype(vm));
    memo.insert(src, dest);
    for (key, value) in entries {
        let key = clone_recursive(vm, key, memo)?;
        let value = value.map(|v| clone_recursive(vm, v, memo)).transpose()?;
        vm.insert_keyed_entry(JsValue::Object(dest), key, value)?;
    }
    Ok(JsValue::Object(dest))
}

/// Clone an Array — recurse each element (hole preservation via
/// [`JsValue::Empty`]) and drop any own `length` / indexed data
/// properties onto the dense storage.  Non-index enumerable own data
/// properties (e.g. `arr.foo = 1`) are copied onto the result with
/// [`PropertyAttrs::DATA`].
fn clone_array(
    vm: &mut VmInner,
    src: ObjectId,
    memo: &mut HashMap<ObjectId, ObjectId>,
) -> Result<JsValue, VmError> {
    let (mut src_elements, has_descriptors) = match &vm.get_object(src).kind {
        ObjectKind::Array {
            elements,
            indexed_descriptors,
            ..
        } => (elements.clone(), *indexed_descriptors != 0),
        _ => unreachable!("classify dispatched non-Array to clone_array"),
    };
    // HTML §2.7.4: select enumerable own data before recursing. A
    // shadowed slot can contain an otherwise unreachable function.
    if has_descriptors {
        for (i, elem) in src_elements.iter_mut().enumerate() {
            let Some(prop) = crate::vm::array_index::OwnKey::Dense(i).current(vm, src) else {
                continue;
            };
            // Preserve the existing no-script behavior for accessors.
            if let PropertyValue::Data(value) = prop.slot {
                *elem = if prop.enumerable {
                    value
                } else {
                    JsValue::Empty
                };
            }
        }
    }
    let new_id = vm.alloc_object(Object {
        kind: ObjectKind::array(Vec::with_capacity(src_elements.len())),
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
    if let ObjectKind::Array { elements, .. } = &mut vm.get_object_mut(new_id).kind {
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
            // Indexed data already went into the clone's dense storage.
            if matches!(key, PropertyKey::String(sid)
                if crate::vm::coerce_format::parse_array_index_u32(vm.strings.get(sid)).is_some())
            {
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
fn clone_regexp(vm: &mut VmInner, src: ObjectId) -> Result<JsValue, VmError> {
    let (pattern, flags) = match &vm.get_object(src).kind {
        ObjectKind::RegExp { pattern, flags, .. } => (*pattern, *flags),
        _ => unreachable!("classify dispatched non-RegExp to clone_regexp"),
    };
    let pattern_str = vm.strings.get_utf8(pattern);
    let flags_str = vm.strings.get_utf8(flags);
    let regex_flags = super::super::dispatch_helpers::regress_flags_from_str(&flags_str);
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
/// round-trips as a TypeError), or use `error_prototype` when that is
/// `None`.  HTML §2.7.7 step 22 picks the intrinsic by the serialized name
/// instead: a defect, slot `#11-vm-native-error-prototypes`.  `stack` is
/// non-standard and is deliberately dropped.
///
/// The `memo` is threaded the same way as `clone_ordinary` /
/// `clone_array`: the `src → new_id` entry is installed **before**
/// recursive value walks, so an Error participating in a cycle
/// (`err.cause === err`, or `obj.err = err; err.obj = obj`) resolves
/// to the just-allocated placeholder rather than re-cloning.  Own
/// data property values (notably `cause`) are recursively cloned so
/// the clone graph shares no object references with the source.
fn clone_error(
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
fn is_error_like_proto(vm: &VmInner, proto: Option<ObjectId>) -> bool {
    match proto {
        Some(p) => vm.error_prototype == Some(p) || vm.aggregate_error_prototype == Some(p),
        None => false,
    }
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
    if let Some(&cached) = memo.get(&src) {
        return Ok(cached);
    }
    if super::array_buffer::is_detached_buffer(vm, src) {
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
    let new_bytes: Vec<u8> = super::array_buffer::array_buffer_bytes(vm, src);
    let new_id = super::array_buffer::create_array_buffer_from_bytes(vm, new_bytes);
    memo.insert(src, new_id);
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
    memo.insert(src, new_id);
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
    memo.insert(src, new_id);
    Ok(new_id)
}

// ---------------------------------------------------------------------------
// Error helper
// ---------------------------------------------------------------------------

fn data_clone_error(vm: &VmInner, label: &str) -> VmError {
    VmError::dom_exception(
        vm.well_known.dom_exc_data_clone_error,
        format!("{label} could not be cloned."),
    )
}
