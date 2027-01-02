//! What the structured clone algorithm does with each [`ObjectKind`] (HTML
//! §2.7.4 StructuredSerializeInternal), and the `DataCloneError` it throws.

use elidex_indexeddb::key_path::{BLOB_INTERFACE, FILE_INTERFACE};

use super::super::super::value::{ObjectKind, VmError};
use super::super::super::VmInner;
use super::super::host_brand::interface_of;
use super::super::platform_object::{platform_body, PlatformBody};
use super::interfaces::{Steps, BLOB, CRYPTO_KEY, CRYPTO_KEY_INTERFACE, FILE};

/// Compact intermediate discriminator — lets the dispatch read a
/// single owned value instead of continuing to hold `&Object` borrows
/// while allocating.  Variants that carry data copy the primitive
/// payload out of the source kind so the clone path never needs to
/// re-borrow the source.
pub(in crate::vm::host) enum CloneKind {
    Ordinary,
    Collection,
    Array,
    RegExp,
    Error,
    NumberWrapper(f64),
    /// A `Date` — cloned as a new Date carrying the same `[[DateValue]]`.
    Date(f64),
    StringWrapper(super::super::super::value::StringId),
    BooleanWrapper(bool),
    BigIntWrapper(super::super::super::value::BigIntId),
    ArrayBuffer,
    TypedArray,
    DataView,
    /// A platform object, with the identifier and the steps of its interface.
    Platform(&'static str, &'static Steps),
    Unclonable(&'static str),
}

#[allow(clippy::too_many_lines)] // a flat exhaustive match over every ObjectKind variant
pub(in crate::vm::host) fn classify(kind: &ObjectKind) -> CloneKind {
    match kind {
        ObjectKind::RestrictedWindow { .. } => CloneKind::Unclonable("WindowProxy"),
        ObjectKind::Ordinary => CloneKind::Ordinary,
        ObjectKind::ModuleNamespace(_) => CloneKind::Unclonable("Module namespace"),
        ObjectKind::PlatformObject(slots) => {
            let interface = interface_of(slots.brand());
            match platform_body(interface) {
                PlatformBody::Generic(Some(steps)) => CloneKind::Platform(interface.name(), steps),
                PlatformBody::Abstract | PlatformBody::Generic(None) | PlatformBody::OwnKind(_) => {
                    CloneKind::Unclonable(interface.name())
                }
            }
        }
        ObjectKind::Collection(_) => CloneKind::Collection,
        ObjectKind::WeakCollection(_) => CloneKind::Unclonable("Weak collection"),
        ObjectKind::Array { .. } => CloneKind::Array,
        ObjectKind::RegExp { .. } => CloneKind::RegExp,
        ObjectKind::Error => CloneKind::Error,
        ObjectKind::NumberWrapper(n) => CloneKind::NumberWrapper(*n),
        ObjectKind::Date(t) => CloneKind::Date(*t),
        ObjectKind::StringWrapper(s) => CloneKind::StringWrapper(*s),
        ObjectKind::BooleanWrapper(b) => CloneKind::BooleanWrapper(*b),
        ObjectKind::BigIntWrapper(id) => CloneKind::BigIntWrapper(*id),
        ObjectKind::ArrayBuffer => CloneKind::ArrayBuffer,
        ObjectKind::Blob => CloneKind::Platform(BLOB_INTERFACE, &BLOB),
        // Explicit unclonables — labels feed the DOMException message
        // so authors see which type tripped the error.
        ObjectKind::Function(_)
        | ObjectKind::NativeFunction(_)
        | ObjectKind::BoundFunction { .. }
        | ObjectKind::ThisEnvironment(..)
        | ObjectKind::PrivateName { .. }
        | ObjectKind::ReadableStreamStartStep { .. }
        | ObjectKind::ReadableStreamPullStep { .. }
        | ObjectKind::ReadableStreamCancelStep { .. } => CloneKind::Unclonable("Function"),
        ObjectKind::SymbolWrapper(_) => CloneKind::Unclonable("Symbol"),
        ObjectKind::Promise(_)
        | ObjectKind::PromiseCapability { .. }
        | ObjectKind::PromiseExecutor(_)
        | ObjectKind::PromiseResolver { .. }
        | ObjectKind::PromiseCombinatorState(_)
        | ObjectKind::PromiseCombinatorStep(_)
        | ObjectKind::PromiseFinallyStep { .. }
        | ObjectKind::AsyncDriverStep { .. } => CloneKind::Unclonable("Promise"),
        ObjectKind::Generator(_) => CloneKind::Unclonable("Generator"),
        ObjectKind::HostObject { .. } => CloneKind::Unclonable("HostObject"),
        ObjectKind::Event { .. } => CloneKind::Unclonable("Event"),
        ObjectKind::AsyncFromSync { .. }
        | ObjectKind::AsyncUnwrap { .. }
        | ObjectKind::AsyncRejectClose { .. }
        | ObjectKind::IteratorRecord { .. }
        | ObjectKind::ForInIterator(_)
        | ObjectKind::CollectionIterator(_)
        | ObjectKind::ArrayIterator(_)
        | ObjectKind::PairIterator(_)
        | ObjectKind::RegExpStringIterator(_)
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
        ObjectKind::IdbRecord => CloneKind::Unclonable("IDBRecord"),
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
        // DOM §2.7 EventTarget has no [Serializable] declaration.
        ObjectKind::EventTarget => CloneKind::Unclonable("EventTarget"),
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
        ObjectKind::SvgAnimatedString { .. } => CloneKind::Unclonable("SVGAnimatedString"),
        ObjectKind::DOMStringMap { .. } => CloneKind::Unclonable("DOMStringMap"),
        ObjectKind::CSSStyleDeclaration { .. } => CloneKind::Unclonable("CSSStyleDeclaration"),
        ObjectKind::CSSStyleSheet { .. } => CloneKind::Unclonable("CSSStyleSheet"),
        ObjectKind::CSSRuleList { .. } => CloneKind::Unclonable("CSSRuleList"),
        ObjectKind::CSSRule { .. } => CloneKind::Unclonable("CSSRule"),
        #[cfg(feature = "engine")]
        ObjectKind::MediaList { .. } => CloneKind::Unclonable("MediaList"),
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
        // A view refers to the node of its buffer, which the
        // serializer's memo keeps single: two views of one buffer
        // share it in the clone.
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
        ObjectKind::File => CloneKind::Platform(FILE_INTERFACE, &FILE),
        // `FileList` is `[Serializable]` (File API §5), so classifying it
        // `Unclonable` is a defect against the spec; slot
        // `#11-file-filelist-serializable`.
        // FileReader is an EventTarget and is not serializable.
        ObjectKind::FileList => CloneKind::Unclonable("FileList"),
        // HTML §2.6.5: not `[Serializable]`.
        ObjectKind::DOMStringList(_) => CloneKind::Unclonable("DOMStringList"),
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
        // a fresh wrapper (see `CRYPTO_KEY` in `interfaces.rs`).
        ObjectKind::CryptoKey => CloneKind::Platform(CRYPTO_KEY_INTERFACE, &CRYPTO_KEY),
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
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        ObjectKind::Xhr { .. } => CloneKind::Unclonable("XMLHttpRequest"),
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

pub(in crate::vm::host) fn data_clone_error(vm: &VmInner, label: &str) -> VmError {
    VmError::dom_exception(
        vm.well_known.dom_exc_data_clone_error,
        format!("{label} could not be cloned."),
    )
}
