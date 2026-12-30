//! Mark-phase tracer for the elidex-js VM GC.
//!
//! Split from [`super`] to keep both files below the
//! 1000-line convention (cleanup tranche 2).  The mark phase
//! breaks naturally into two halves — the root-set walker
//! ([`super::roots::mark_roots`]) which seeds the work list, and
//! the work-list trace
//! ([`trace_work_list`]) which drains it by visiting the
//! transitive closure of each enqueued object.  The latter is the
//! larger of the two and the only one whose body grows linearly
//! with `ObjectKind` variants, so it lives here.
//!
//! Engine side-table helpers in `host` receive only the maps used by each arm.
//!
//! Sweep + IC invalidation + the `collect_garbage` orchestrator
//! stay in [`super::sweep`] / [`super::collect`] alongside the
//! bit-vector helpers and the single-object [`super::mark_value`] /
//! [`super::mark_object`] / [`super::mark_upvalue`] /
//! [`super::mark_frame`] primitives that this tracer calls back into.

#[cfg(feature = "engine")]
mod host;

use super::super::coroutine_types::SuspendedFrame;
use super::super::frame::Upvalue;
use super::super::private_elements::PrivateElements;
#[cfg(feature = "engine")]
use super::super::value::ObjectId;
use super::super::value::{Object, ObjectKind, PropertyStorage, PropertyValue};
use super::{mark_frame, mark_object, mark_reaction_target, mark_upvalue, mark_value};

/// Trace the work list: pop enqueued ObjectIds, mark their transitive references.
///
/// Uses exhaustive matching on `ObjectKind` — adding a new variant without
/// updating this function will produce a compile error (no wildcard fallback).
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub(super) fn trace_work_list(
    objects: &[Option<Object>],
    upvalues: &[Upvalue],
    private_elements: &[Option<Box<PrivateElements>>],
    #[cfg(feature = "engine")] abort_signal_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::abort::AbortSignalState,
    >,
    #[cfg(feature = "engine")] dependent_candidates: &std::collections::HashSet<ObjectId>,
    #[cfg(feature = "engine")] listeners: &std::collections::HashMap<
        ObjectId,
        elidex_script_session::EventListeners,
    >,
    #[cfg(feature = "engine")] listener_host: Option<&crate::vm::host_data::HostData>,
    #[cfg(feature = "engine")] request_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::request_response::RequestState,
    >,
    #[cfg(feature = "engine")] attr_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::attr_proto::AttrState,
    >,
    #[cfg(feature = "engine")] response_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::request_response::ResponseState,
    >,
    #[cfg(feature = "engine")] form_data_states: &std::collections::HashMap<
        ObjectId,
        Vec<super::super::host::form_data::FormDataEntry>,
    >,
    #[cfg(feature = "engine")] readable_stream_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::readable_stream::ReadableStreamState,
    >,
    #[cfg(feature = "engine")] readable_stream_reader_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::readable_stream::ReaderState,
    >,
    #[cfg(feature = "engine")] body_streams: &std::collections::HashMap<ObjectId, ObjectId>,
    #[cfg(feature = "engine")] url_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::url::UrlState,
    >,
    #[cfg(feature = "engine")] usp_parent_url: &std::collections::HashMap<ObjectId, ObjectId>,
    #[cfg(feature = "engine")] data_transfer_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::events_modern::DataTransferState,
    >,
    #[cfg(feature = "engine")] touch_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::events_modern::TouchState,
    >,
    #[cfg(feature = "engine")] touch_list_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::events_modern::TouchListState,
    >,
    // Copilot R8: TreeWalker / NodeIterator filter ObjectIds traced
    // per-wrapper from the state tables so unreachable wrappers
    // drop their filter root (avoids the leak cycle when a filter
    // closure captures the wrapper).
    #[cfg(feature = "engine")] tree_walker_states: &std::collections::HashMap<
        u64,
        super::super::host_data::TreeWalkerState,
    >,
    #[cfg(feature = "engine")] tree_walker_instances: &std::collections::HashMap<u64, ObjectId>,
    #[cfg(feature = "engine")] node_iterator_states_shared: &std::sync::Arc<
        std::sync::Mutex<std::collections::HashMap<u64, elidex_dom_api::NodeIteratorState>>,
    >,
    #[cfg(feature = "engine")] node_iterator_instances: &std::collections::HashMap<u64, ObjectId>,
    // D-14 `#11-file-api` — FileList / FileReader payload fan-out.
    // FileList marks each `File` wrapper in its `file_ids` Vec; FileReader
    // marks `target_blob`, `error`, the 6 on* handler ObjectIds, and an
    // `ArrayBuffer` wrapper referenced from `result`.  File has no
    // ObjectId payload (FileSideData carries StringId / f64 only) so the
    // arm is a no-op for that variant.
    #[cfg(feature = "engine")] file_list_data: &std::collections::HashMap<
        ObjectId,
        super::super::host::file_list::FileListSideData,
    >,
    #[cfg(feature = "engine")] file_reader_data: &std::collections::HashMap<
        ObjectId,
        super::super::host::file_reader::FileReaderSideData,
    >,
    // `#11-wrapper-identity-seam` — unified wrapper-identity store.
    // The `input.files` wrapper cache lives
    // here keyed by `WrapperKey::object(input_id, FileList)`: when the
    // HTMLInputElement `HostObject` is marked, its cached FileList must
    // be marked too (`MarkAgent::ViaOwnerTrace`) — otherwise the entry
    // gets sweep-pruned and the next `input.files` read allocates a
    // fresh wrapper, breaking `input.files === input.files` across GC.
    #[cfg(feature = "engine")] wrapper_store: &std::collections::HashMap<
        super::super::wrapper_intern::WrapperKey,
        ObjectId,
    >,
    #[cfg(feature = "engine")] cssom: &mut super::cssom::CssomEdges,
    // (WebSocket and EventSource callbacks use the common listener
    // trace. The `websocket_states` /
    // `event_source_states` side-stores carry no `ObjectId` fields now,
    // so they are no longer threaded into the mark phase — only the
    // sweep phase in `gc/prune.rs` still prunes their dead entries.)
    // D-16 `#11-wasm-vm` — WebAssembly side-store fan-out.  Instance arms
    // mark `module_id` (always set) + `exports_id` if `Some` so the
    // parent Module + cached exports namespace survive while the
    // Instance is reachable.  Memory arms mark `buffer_id` if `Some`
    // so the cached `ArrayBuffer` aliasing wasm linear memory survives
    // (SameObject-style identity, plan-memo DR-11).  ExportedFunction
    // arms mark `instance_id` so the parent `WasmInstance` (and through
    // it the wasm module + linker state keeping the function callable)
    // survives.  Table / Global arms mark `instance_id` if `Some` (an
    // export), which keeps the wrappers of the functions they hold.  The
    // Module arm is a no-op (no internal `ObjectId` references).
    #[cfg(feature = "engine")] wasm_instance_storage: &std::collections::HashMap<
        ObjectId,
        super::super::wasm_payload::WasmInstancePayload,
    >,
    #[cfg(feature = "engine")] wasm_memory_storage: &std::collections::HashMap<
        ObjectId,
        super::super::wasm_payload::WasmMemoryPayload,
    >,
    #[cfg(feature = "engine")] wasm_table_storage: &std::collections::HashMap<
        ObjectId,
        super::super::wasm_payload::WasmTablePayload,
    >,
    #[cfg(feature = "engine")] wasm_global_storage: &std::collections::HashMap<
        ObjectId,
        super::super::wasm_payload::WasmGlobalPayload,
    >,
    #[cfg(feature = "engine")] wasm_exported_func_storage: &std::collections::HashMap<
        ObjectId,
        super::super::wasm_payload::WasmExportedFuncPayload,
    >,
    // D-16 `#11-wasm-vm` — ArrayBuffer→WasmMemory back-mark.  When a JS
    // `ArrayBuffer` aliasing wasm linear memory is reachable but its
    // parent `WasmMemory` wrapper isn't (e.g. `var b = mem.buffer; mem
    // = null;`), the parent must survive so the routing layer's
    // `wasm_memory_storage[mem_id].view` coupling invariant isn't
    // broken on the next hot-path access (which would panic via
    // `.expect("coupling invariant")` at byte_io / array_buffer
    // read sites).  Symmetric to the WasmMemory → buffer_id mark; the
    // reverse-lookup `wasm_backed_buffers[buf_id] = mem_id` makes this
    // O(1).
    #[cfg(feature = "engine")] wasm_backed_buffers: &std::collections::HashMap<ObjectId, ObjectId>,
    // D-20 `#11-indexed-db-vm` — IndexedDB side-store fan-out.  IDBRequest
    // arms mark result / error / source / transaction / staged deferred
    // result + every `on*` handler + `addEventListener` callback so a
    // user-assigned closure isn't collected while the request is reachable.
    // IDBTransaction arms mark the owning db + every request in the request
    // list + the upgrade request.  IDBObjectStore arms mark the owning
    // transaction.  IDBFactory / IDBKeyRange carry no `ObjectId` references
    // (no-op).  IDBDatabase is also a no-op here: its handlers + listeners
    // now live in `vm_event_listeners` (traced from the target), and
    // its one `ObjectId` field (`IdbDatabaseState::upgrade_txn`) is already
    // rooted by `mark_roots` (j.2b) for the upgrade transaction's whole
    // live window — see the `IdbDatabase` arm for the full invariant.
    #[cfg(feature = "engine")] idb_request_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbRequestState,
    >,
    #[cfg(feature = "engine")] idb_transaction_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbTransactionState,
    >,
    #[cfg(feature = "engine")] idb_object_store_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbObjectStoreState,
    >,
    #[cfg(feature = "engine")] idb_index_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbIndexState,
    >,
    #[cfg(feature = "engine")] idb_cursor_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbCursorState,
    >,
    #[cfg(feature = "engine")] idb_record_states: &std::collections::HashMap<
        ObjectId,
        super::super::host::indexeddb::IdbRecordValues,
    >,
    // `#11-crypto-subtle-full` — CryptoKey cached `algorithm` / `usages`
    // wrappers (`[[algorithm_cached]]` / `[[usages_cached]]`, §13.4).  The
    // `ObjectKind::CryptoKey` arm marks both cached `ObjectId`s so they
    // survive while the key is reachable (they outlive the building native
    // call, when GC may run); IDL has no `[SameObject]` but §13.4 prose
    // mandates the caching, mirroring the WasmMemory `buffer_id` mark.
    #[cfg(feature = "engine")] crypto_key_js_cache: &std::collections::HashMap<
        ObjectId,
        super::super::host::crypto_key::CryptoKeyJsCache,
    >,
    // S5-3c — observer `(callback, instance)` bindings, keyed by the
    // per-registry monotonic `observer_id`.  The `ObjectKind::Observer` arm
    // marks its `binding.callback` (an OWNERSHIP edge: the observer instance
    // owns its callback) so the callback survives while the observer instance
    // is reachable — including the JS-referenced-but-idle case, where the
    // keepalive predicate does NOT push the pair (no active observation nor —
    // MutationObserver — queued records) yet the callback must survive so a
    // later `observe()` still fires.  Mirrors the TreeWalker / NodeIterator
    // filter fan-out (Copilot R8): reachable-from-the-instance, not a
    // keepalive root.  The `instance` field is not marked here (marking self is
    // a no-op; the instance is the arm's own reachable object).
    #[cfg(feature = "engine")] mutation_observer_bindings: &std::collections::HashMap<
        u64,
        super::super::host::observer_common::ObserverBinding,
    >,
    #[cfg(feature = "engine")] resize_observer_bindings: &std::collections::HashMap<
        u64,
        super::super::host::observer_common::ObserverBinding,
    >,
    #[cfg(feature = "engine")] intersection_observer_bindings: &std::collections::HashMap<
        u64,
        super::super::host::observer_common::ObserverBinding,
    >,
    obj_marks: &mut [u64],
    uv_marks: &mut [u64],
    work: &mut Vec<u32>,
) -> super::weak::Ephemerons {
    let mut weak = super::weak::Ephemerons::default();
    while let Some(obj_idx) = work.pop() {
        weak.activate(obj_idx, obj_marks, work);
        #[cfg(feature = "engine")]
        if !cssom.is_empty() {
            cssom.trace(ObjectId(obj_idx), obj_marks, work);
        }
        let Some(obj) = &objects[obj_idx as usize] else {
            continue;
        };

        // DOM §2.7: listeners are strong edges from their target.
        #[cfg(feature = "engine")]
        if !listeners.is_empty() && obj.kind.is_non_node_event_target() {
            host::listeners(ObjectId(obj_idx), listeners, listener_host, obj_marks, work);
        }

        // Prototype
        if let Some(proto) = obj.prototype {
            mark_object(proto, obj_marks, work);
        }

        // Property storage
        trace_storage(&obj.storage, obj_marks, work);

        // Private elements: here, in the loop, because a value can lead to an
        // object that has elements of its own.
        if let Some(Some(elements)) = private_elements.get(obj_idx as usize) {
            elements.trace(obj_marks, work);
        }

        // ObjectKind — exhaustive, no wildcard
        match &obj.kind {
            ObjectKind::Array { store } => {
                for &v in &store.elements {
                    if !v.is_empty() {mark_value(v, obj_marks, work);}
                }
                if let Some(table) = &store.sparse {
                    for p in table.values() {trace_property_value(&p.slot, obj_marks, work);}
                }
            }
            ObjectKind::Function(fo) => {
                for &uv_id in fo.upvalue_ids.iter() {
                    mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
                }
                if let Some(env) = fo.this_env {
                    mark_object(env.object_id(), obj_marks, work);
                }
                if let Some(elements) = &fo.instance_elements {
                    for id in [elements.brand, elements.initializer].into_iter().flatten() {
                        mark_object(id, obj_marks, work);
                    }
                }
            }
            ObjectKind::ThisEnvironment(record, constructor) => {
                if let Some((home, target)) = constructor {
                    mark_object(*home, obj_marks, work);
                    mark_object(*target, obj_marks, work);
                }
                if let Some(v) = record.traced_value() {
                    mark_value(v, obj_marks, work);
                }
            }
            ObjectKind::BoundFunction {
                target,
                bound_this,
                bound_args,
            } => {
                mark_object(*target, obj_marks, work);
                mark_value(*bound_this, obj_marks, work);
                for &v in bound_args {
                    mark_value(v, obj_marks, work);
                }
            }
            ObjectKind::CollectionIterator(cursor) => {
                if let Some(owner) = cursor.owner {
                    mark_object(owner, obj_marks, work);
                }
            }
            ObjectKind::WeakCollection(store) => weak.visit(obj_idx, store, obj_marks, work),
            ObjectKind::Collection(store) => {
                for (key, value) in store.entries() {
                    mark_value(key, obj_marks, work);
                    if let Some(v) = value {
                        mark_value(v, obj_marks, work);
                    }
                }
            }
            ObjectKind::AsyncFromSync { record } => mark_object(*record, obj_marks, work),
            ObjectKind::AsyncUnwrap { .. } => {}
            ObjectKind::AsyncRejectClose { iterator } => mark_value(*iterator, obj_marks, work),
            ObjectKind::IteratorRecord { iterator, next, .. } => {
                mark_value(*iterator, obj_marks, work);
                mark_value(*next, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::PairIterator(cursor) => mark_object(cursor.target, obj_marks, work),
            ObjectKind::ForInIterator(state) => {
                if let Some(id) = state.current {
                    mark_object(id, obj_marks, work);
                }
            }
            ObjectKind::RegExpStringIterator(state) => {
                if let Some(state) = state {
                    mark_object(state.search.id, obj_marks, work);
                }
            }
            ObjectKind::ArrayIterator(state) => {
                if let Some(id) = state.array_id {
                    mark_object(id, obj_marks, work);
                }
            }
            ObjectKind::Arguments { values } => {
                for &v in values {
                    mark_value(v, obj_marks, work);
                }
            }
            ObjectKind::Promise(state) => {
                mark_value(state.result, obj_marks, work);
                for reaction in &state.fulfill_reactions {
                    if let Some(h) = reaction.handler {
                        mark_object(h, obj_marks, work);
                    }
                    mark_reaction_target(reaction.target, obj_marks, work);
                }
                for reaction in &state.reject_reactions {
                    if let Some(h) = reaction.handler {
                        mark_object(h, obj_marks, work);
                    }
                    mark_reaction_target(reaction.target, obj_marks, work);
                }
            }
            ObjectKind::PromiseCapability {
                result,
                resolve,
                reject,
            } => {
                for id in [*result, *resolve, *reject] {
                    mark_object(id, obj_marks, work);
                }
            }
            ObjectKind::PromiseExecutor(pair) => {
                for &v in pair {
                    mark_value(v, obj_marks, work);
                }
            }
            ObjectKind::PromiseResolver { promise, .. } => {
                if let Some(id) = promise.get() {
                    mark_object(id, obj_marks, work);
                }
            }
            ObjectKind::PromiseCombinatorState(state) => {
                mark_object(state.capability, obj_marks, work);
                mark_object(state.resolve, obj_marks, work);
                mark_object(state.reject, obj_marks, work);
                for &v in &state.values {
                    mark_value(v, obj_marks, work);
                }
            }
            ObjectKind::PromiseCombinatorStep(step) => {
                use super::super::value::PromiseCombinatorStep as Step;
                let state_id = match step {
                    Step::AllFulfill { state, .. }
                    | Step::AllSettledFulfill { state, .. }
                    | Step::AllSettledReject { state, .. }
                    | Step::AnyReject { state, .. } => *state,
                };
                mark_object(state_id, obj_marks, work);
            }
            ObjectKind::PromiseFinallyStep { action, .. } => {
                use super::super::object_kind::FinallyAction;
                match action {
                    FinallyAction::Cleanup {callback, constructor} => {
                        mark_object(*callback, obj_marks, work);
                        mark_object(*constructor, obj_marks, work);
                    }
                    FinallyAction::Restore(value) => mark_value(*value, obj_marks, work),
                }
            }
            ObjectKind::AsyncDriverStep { gen, .. } => {
                mark_object(*gen, obj_marks, work);
            }
            ObjectKind::Event {
                composed_path,
                #[cfg(feature = "engine")]
                state,
                ..
            } => {
                #[cfg(feature = "engine")]
                {
                    use crate::vm::event_state::EventDetail;

                    for id in [state.target, state.current, state.related.object()]
                        .into_iter()
                        .flatten()
                    {
                        mark_object(id, obj_marks, work);
                    }
                    mark_value(state.view, obj_marks, work);
                    if let EventDetail::Custom(value) = state.detail {
                        mark_value(value, obj_marks, work);
                    }
                    state.data.visit_values(|value| mark_value(value, obj_marks, work));
                }
                if let Some(id) = *composed_path {
                    mark_object(id, obj_marks, work);
                }
            }
            ObjectKind::Generator(state) => {
                if let Some(wrapper) = state.wrapper {
                    mark_object(wrapper, obj_marks, work);
                }
                if let Some(susp) = &state.suspended {
                    // The frame's handles go through the one enumeration;
                    // the stack slice and the open-upvalue slots are
                    // `SuspendedFrame`'s own (a subset of the cells the
                    // frame tracks; marked by D-2's rule).
                    let SuspendedFrame {
                        frame,
                        stack_slice,
                        upvalue_slots,
                    } = susp;
                    mark_frame(frame, upvalues, uv_marks, obj_marks, work);
                    for &v in stack_slice {
                        mark_value(v, obj_marks, work);
                    }
                    for &(uv_id, _slot) in upvalue_slots {
                        mark_upvalue(uv_id, upvalues, uv_marks, obj_marks, work);
                    }
                }
            }
            #[cfg(feature = "engine")]
            ObjectKind::AbortSignal => {
                host::abort_signal(obj_idx, abort_signal_states, dependent_candidates, obj_marks, work);
            }
            // `MediaQueryList` (CSSOM-View §4.2): its out-of-band state
            // (`media_query_list_registry`) is a CSS AST + a `bool` + the
            // `seq` integer + the `document` `Entity` — ZERO `ObjectId`/`JsValue` to
            // mark.  The `change` listeners
            // live in `vm_event_listeners` (traced from the target),
            // not here.  So this is a deliberate no-op trace arm; the
            // sweep tail prunes dead entries.  Engine-only (the variant
            // is `#[cfg(feature = "engine")]`).
            #[cfg(feature = "engine")]
            ObjectKind::MediaQueryList => {}
            // `AbortController` carries the paired signal `ObjectId`
            // as an internal slot — mark it so the signal survives as
            // long as the controller is reachable.  Same arm runs on
            // both feature flavours because the variant exists
            // unconditionally.
            ObjectKind::AbortController { signal_id } => {
                mark_object(*signal_id, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbRequest => {
                host::idb_request(obj_idx, idb_request_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbTransaction => {
                host::idb_transaction(obj_idx, idb_transaction_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbObjectStore => {
                host::idb_object_store(obj_idx, idb_object_store_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbIndex => {
                host::idb_index(obj_idx, idb_index_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbRecord => {
                host::idb_record(obj_idx, idb_record_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::IdbCursor => {
                host::idb_cursor(obj_idx, idb_cursor_states, obj_marks, work);
            }
            // IDBFactory singleton + IDBKeyRange carry no `ObjectId`
            // references (backend `IdbKeyRange` holds only `IdbKey` values).
            // IDBDatabase's handlers + listeners now live in
            // `vm_event_listeners` (traced from the target).  Its one
            // remaining `ObjectId` field — `IdbDatabaseState::upgrade_txn`,
            // the active `versionchange` transaction — is deliberately NOT
            // marked here: an upgrade transaction is non-`Finished` for its
            // entire live window, so it is already a GC root via `mark_roots`
            // (j.2b — the `idb_transaction_states` non-`Finished` loop), and
            // `upgrade_txn` is cleared to `None` in lockstep with the
            // `Finished` transition (`txn.rs` `dispatch_commit_done` /
            // `abort_transaction`, both synchronous — no GC point between).
            // So no GC-observable moment has `upgrade_txn = Some` pointing at
            // a collectible object, and this arm stays a no-op.
            #[cfg(feature = "engine")]
            ObjectKind::IdbFactory | ObjectKind::IdbKeyRange | ObjectKind::IdbDatabase => {}
            // Cache API (D-19 PR-1) — `CacheStorage` is a stateless façade
            // over `HostData::cache_backend`; `Cache` carries only its name
            // in `cache_handle_states` (a `String`, no `ObjectId`).  Neither
            // fans out.  The sweep tail prunes `cache_handle_states` entries
            // whose key was collected (mirrors `headers_states`).
            #[cfg(feature = "engine")]
            ObjectKind::CacheStorage | ObjectKind::Cache => {}
            // `Client` (SW §4.2) — payload-free brand; the snapshot in
            // `client_states` holds only owned data (no `ObjectId`).  The
            // sweep tail prunes dead `client_states` keys.  (FetchEvent /
            // ExtendableEvent are `ObjectKind::Event` — traced via that arm;
            // their `respondWith` / `waitUntil` promises are marked as roots
            // from `fetch_event_states` / `extendable_event_states` in the
            // `gc/collect.rs` mark phase for the dispatch+pump window.)
            #[cfg(feature = "engine")]
            ObjectKind::Client => {}
            // `ServiceWorkerContainer` / `ServiceWorkerRegistration` /
            // `ServiceWorker` (SW §3.1/§3.2/§3.4, D-19 PR-3) — payload-free
            // brands.  The container state is VM-level; the registration/worker
            // scope-recovery side-stores (`sw_registration_states` /
            // `service_worker_states`) hold only a `StringId`, and the registry
            // / worker data lives in `sw_registrations`.  No inline `ObjectId`,
            // so no fan-out.  Live interned wrappers are marked by the
            // `sw_registrations` registry-walk loop in `gc/collect.rs`; the
            // brand side-stores are value-mark swept.
            #[cfg(feature = "engine")]
            ObjectKind::ServiceWorkerContainer
            | ObjectKind::ServiceWorkerRegistration
            | ObjectKind::ServiceWorker => {}
            #[cfg(feature = "engine")]
            ObjectKind::RestrictedWindow { method, .. } => mark_object(*method, obj_marks, work),
            #[cfg(feature = "engine")]
            // The slots hold no ObjectId.
            ObjectKind::PlatformObject(_) => {}
            // No ObjectId references — only StringId / scalar fields.
            ObjectKind::Ordinary
            // A private name's description is a pooled string.
            | ObjectKind::PrivateName { .. }
            | ObjectKind::NativeFunction(_)
            | ObjectKind::RegExp { .. }
            | ObjectKind::Error
            | ObjectKind::StringIterator(_)
            | ObjectKind::NumberWrapper(_)
            // `Date`'s `[[DateValue]]` is a plain `f64` — no GC edges.
            | ObjectKind::Date(_)
            | ObjectKind::StringWrapper(_)
            | ObjectKind::BooleanWrapper(_)
            | ObjectKind::BigIntWrapper(_)
            | ObjectKind::SymbolWrapper(_) => {}
            // Mark the cached FileList, if this host wrapper has an entry in the shared wrapper store.
            ObjectKind::HostObject { .. } => {
                #[cfg(feature = "engine")]
                if let Some(&file_list_id) =
                    wrapper_store.get(&super::super::wrapper_intern::WrapperKey::object(
                        ObjectId(obj_idx),
                        super::super::wrapper_intern::WrapperKind::FileList,
                    ))
                {
                    mark_object(file_list_id, obj_marks, work);
                }
            }
            // Non-engine builds never construct AbortSignal — the
            // variant exists in `ObjectKind` regardless of feature
            // (gating an enum variant requires `cfg_attr` on the
            // enum, which fragments downstream matching).  Tracing
            // it as a no-op leak is correct because the
            // `abort_signal_states` HashMap doesn't exist either —
            // there's nothing to trace through.
            #[cfg(not(feature = "engine"))]
            ObjectKind::AbortSignal => {}
            // `Headers` payload (header list + guard) lives in
            // `VmInner::headers_states`; entries hold interned
            // `StringId`s only (pool-permanent), so there is
            // nothing to `mark_value` / `mark_object` here.  The
            // sweep tail prunes entries whose key is dead — same
            // pattern as `dom_exception_states`.  Engine-only: the
            // variant itself is gated behind `feature = "engine"`.
            #[cfg(feature = "engine")]
            ObjectKind::Headers => {}
            #[cfg(feature = "engine")]
            ObjectKind::Request => {
                host::request(obj_idx, request_states, body_streams, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::Response => {
                host::response(obj_idx, response_states, body_streams, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::ArrayBuffer => {
                host::array_buffer(obj_idx, wasm_backed_buffers, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::Blob => {}
            // `HtmlCollection` / `NodeList` payloads (stored in
            // `live_collection_states` as
            // `elidex_dom_api::LiveCollection`) contain only
            // `Entity`, owned `String` / `Vec<String>` (filter
            // needles for `ByTagName` / `ByName` / `ByClassNames`),
            // `Vec<Entity>` (cached snapshot + Snapshot-variant
            // frozen list), and `u64` (subtree version) — no
            // `ObjectId` references, so the trace step has nothing
            // to fan out.  The sweep tail in [`super::sweep`] prunes
            // entries whose key `ObjectId` was collected.
            #[cfg(feature = "engine")]
            ObjectKind::HtmlCollection | ObjectKind::NodeList => {}
            #[cfg(feature = "engine")]
            ObjectKind::NamedNodeMap => {}
            #[cfg(feature = "engine")]
            ObjectKind::Attr => {
                if let Some(list) = attr_states.get(&ObjectId(obj_idx)).and_then(|attr| attr.child_nodes) {
                    mark_object(list, obj_marks, work);
                }
            }
            // `DOMTokenList` / `DOMStringMap` carry only an inline
            // `entity_bits: u64` (not an `ObjectId`) and have no
            // side table — every accessor reads through to the
            // owner `Entity`'s `class` / `data-*` attributes via
            // `elidex_dom_api` handlers.  Trace fan-out is a no-op;
            // identity caches (`class_list_wrapper_cache` /
            // `dataset_wrapper_cache`) are scanned in mark-roots
            // step `(e3)` and pruned in the sweep tail.
            #[cfg(feature = "engine")]
            ObjectKind::DOMTokenList { .. } | ObjectKind::DOMStringMap { .. } | ObjectKind::SvgAnimatedString { .. } => {}
            // `CSSStyleDeclaration` carries only `(source, key_bits)`
            // inline — no `ObjectId` references and no side table.
            // Inline-source identity is tracked by
            // `style_wrapper_cache` (scanned in mark-roots `(e3)`,
            // pruned in the sweep tail); Computed-source wrappers are
            // not cached.  Trace fan-out is a no-op.
            #[cfg(feature = "engine")]
            ObjectKind::CSSStyleDeclaration { .. } => {}
            // Active rule wrappers are rooted via the owner. Detached
            // wrapper edges are traced by rule key in the work loop above.
            #[cfg(feature = "engine")]
            ObjectKind::CSSStyleSheet { .. }
            | ObjectKind::CSSRuleList { .. }
            | ObjectKind::CSSRule { .. }
            | ObjectKind::MediaList { .. }
            | ObjectKind::CSSRuleStyleDeclaration { .. }
            | ObjectKind::StyleSheetList { .. } => {}
            // Observer-family (MutationObserver / ResizeObserver /
            // IntersectionObserver) — unified `ObjectKind::Observer`
            // variant.  Carries the inline `(kind, observer_id)`; the
            // JS `(callback, instance)` pair lives on
            // `HostData::*_observer_bindings` keyed by `observer_id`.
            // Mark the `callback` (an OWNERSHIP edge — the observer
            // instance owns its callback) so it survives while the
            // instance is reachable, including the JS-referenced-but-idle
            // case where the keepalive predicate pushes nothing (no active
            // observation nor — MutationObserver — queued records) yet a
            // later `observe()` must still
            // find + fire its callback (S5-3c; mirrors the TreeWalker /
            // NodeIterator filter fan-out).  The registries'
            // queued records / target lists / init config hold only
            // `Entity` / `String` values (no `ObjectId`), so they need no
            // trace pass; the `instance` is this arm's own reachable object.
            #[cfg(feature = "engine")]
            ObjectKind::Observer { kind, observer_id } => {
                use super::super::value::ObserverKind;
                let bindings = match kind {
                    ObserverKind::Mutation => mutation_observer_bindings,
                    ObserverKind::Resize => resize_observer_bindings,
                    ObserverKind::Intersection => intersection_observer_bindings,
                };
                if let Some(binding) = bindings.get(observer_id) {
                    mark_object(binding.callback, obj_marks, work);
                }
            }
            // `Storage` instances carry only the `is_local: bool`
            // discriminator inline (not an `ObjectId`).  The cached
            // `localStorage` / `sessionStorage` wrappers are rooted
            // via `VmInner::storage_local_instance` /
            // `VmInner::storage_session_instance` (mark-roots step).
            // No trace fan-out here.
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            ObjectKind::Storage { .. } => {}
            // `Crypto` / `SubtleCrypto` are payload-free singletons.
            // The cached `crypto` / `crypto.subtle` wrappers are rooted
            // via `VmInner::crypto_instance` /
            // `VmInner::subtle_crypto_instance` (mark-roots step).
            // No side-table state, no inline `ObjectId` — trace
            // fan-out is a no-op.
            #[cfg(feature = "engine")]
            ObjectKind::Crypto | ObjectKind::SubtleCrypto => {}
            #[cfg(feature = "engine")]
            ObjectKind::CryptoKey => {
                host::crypto_key(obj_idx, crypto_key_js_cache, obj_marks, work);
            }
            // `CustomElementRegistry` is a payload-free singleton.
            // Registered constructor `ObjectId`s + pending whenDefined
            // resolvers live on `HostData` (per-VM, traced through the
            // host-data GC root path), not inline on the wrapper.
            #[cfg(feature = "engine")]
            ObjectKind::CustomElementRegistry => {}
            // `ValidityState` carries only an `entity_bits: u64` —
            // no inline `ObjectId` payload to trace.  The
            // `validity_state_wrappers` cache is pruned in the
            // sweep tail so a recycled entity never inherits a
            // stale wrapper.
            #[cfg(feature = "engine")]
            ObjectKind::ValidityState { .. } => {}
            // `TypedArray` / `DataView` each carry the backing
            // `ArrayBuffer`'s `ObjectId` inline — the trace step
            // keeps the buffer alive while any view is reachable.
            // No side table: all other fields (`byte_offset` /
            // `byte_length` / `element_kind`) are plain `Copy`
            // values, and the buffer's own bytes live in
            // `body_data` (pruned alongside ArrayBuffer itself).
            ObjectKind::TypedArray { buffer_id, .. } | ObjectKind::DataView { buffer_id, .. } => {
                mark_object(*buffer_id, obj_marks, work);
            }
            // `TextEncoder` is stateless (payload-free variant, no
            // side table).  `TextDecoder`'s state
            // (`text_decoder_states`) holds no `ObjectId`
            // references — `encoding: &'static Encoding` and the
            // opaque `encoding_rs::Decoder` are entirely non-GC —
            // so the trace step has nothing to fan out.  Sweep
            // tail prunes `text_decoder_states` entries whose key
            // `ObjectId` was collected.
            #[cfg(feature = "engine")]
            ObjectKind::TextEncoder | ObjectKind::TextDecoder => {}
            // `DOMParser` / `XMLSerializer` are stateless payload-free
            // brands (no side table) — the trace step has nothing to
            // fan out, same as `TextEncoder`.
            #[cfg(feature = "engine")]
            ObjectKind::DomParser | ObjectKind::XmlSerializer => {}
            // `Screen` is a payload-free singleton: its dimensions derive from
            // the VM-global `ViewportState` monitor-dims fields (no inline
            // `ObjectId`, no side table), so the trace step has nothing to fan
            // out (the `DOMParser` precedent). The cached singleton is rooted
            // via `VmInner::screen_instance` (mark-roots step). S5-2.
            #[cfg(feature = "engine")]
            ObjectKind::Screen => {}
            #[cfg(feature = "engine")]
            ObjectKind::EventTarget => {}
            // `VisualViewport` is a payload-free singleton: its geometry
            // derives from the VM-global `ViewportState`, so the trace step has
            // nothing to fan out (the `DOMParser` precedent; its
            // `resize`/`scroll` listeners live in `vm_event_listeners`, traced
            // via that map's own root). S5-2.
            #[cfg(feature = "engine")]
            ObjectKind::VisualViewport => {}
            #[cfg(feature = "engine")]
            ObjectKind::URLSearchParams => {
                host::url_search_params(obj_idx, usp_parent_url, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::URL => {
                host::url(obj_idx, url_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::FormData => {
                host::form_data(obj_idx, form_data_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::ReadableStream => {
                host::readable_stream(obj_idx, readable_stream_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::ReadableStreamDefaultReader => {
                host::readable_stream_default_reader(obj_idx, readable_stream_reader_states, obj_marks, work);
            }
            // `ReadableStreamDefaultController` only carries the
            // parent stream's `ObjectId` inline; mark it so the
            // controller doesn't outlive its stream — the
            // controller's mutable state lives on the stream side
            // table, so reachability of the controller alone (e.g.
            // captured in a closure variable) must keep the stream
            // reachable too.
            #[cfg(feature = "engine")]
            ObjectKind::ReadableStreamDefaultController { stream_id } => {
                mark_object(*stream_id, obj_marks, work);
            }
            // Internal stream step callables — each holds the
            // stream / promise `ObjectId` they fire against in an
            // internal slot.  Mark it so the target survives until
            // the step actually runs (the source-callback Promise
            // may sit in the microtask queue across a GC tick).
            #[cfg(feature = "engine")]
            ObjectKind::ReadableStreamStartStep { stream_id, .. }
            | ObjectKind::ReadableStreamPullStep { stream_id, .. } => {
                mark_object(*stream_id, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::ReadableStreamCancelStep { promise, .. } => {
                mark_object(*promise, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::DataTransfer => {
                host::data_transfer(obj_idx, data_transfer_states, obj_marks, work);
            }
            // `DataTransferItem` / `DataTransferItemList` carry the
            // parent DataTransfer `ObjectId` inline; mark it so the
            // parent stays reachable through any held wrapper.
            #[cfg(feature = "engine")]
            ObjectKind::DataTransferItem { parent_dt_id, .. } => {
                mark_object(*parent_dt_id, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::DataTransferItemList { parent_dt_id } => {
                mark_object(*parent_dt_id, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::Touch => {
                host::touch(obj_idx, touch_states, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::TouchList => {
                host::touch_list(obj_idx, touch_list_states, obj_marks, work);
            }
            // D-8 PR-A2 — `Range` carries only the registry ID
            // inline.  Range struct fields (start/end containers,
            // owner_document) are Entity bits (ECS-managed, NOT
            // GC-rooted — dangling-collapse handles post-destroy
            // semantics).  No filter callback → no trace fan-out.
            #[cfg(feature = "engine")]
            ObjectKind::Range { .. } => {}
            // `StaticRange` boundaries are eagerly captured entity
            // bits; no filter / no ObjectId payload.  Stale entity
            // bits return `isValid() == false`.
            #[cfg(feature = "engine")]
            ObjectKind::StaticRange { .. } => {}
            // Copilot R8: trace fan-out marks the filter ObjectId
            // ONLY when the wrapper itself is reachable (via the
            // wrapper → state-table → filter chain).  Previously,
            // `HostData::gc_root_object_ids` rooted filters
            // unconditionally, which leaked the wrapper when the
            // filter closure captured it (cycle: filter root → wrapper
            // mark → state-table preserved → filter still rooted).
            // Wrapper unreachability now correctly drops the filter.
            #[cfg(feature = "engine")]
            ObjectKind::TreeWalker { walker_id } => {
                // Reverse-look-up the walker_id from the instance
                // map; if its wrapper ObjectId matches the current
                // object we're tracing, mark the filter.  (The
                // tree_walker_instances map's value IS this
                // ObjectId, so the lookup-by-key gives the canonical
                // filter ObjectId.)
                if tree_walker_instances.get(walker_id) == Some(&ObjectId(obj_idx)) {
                    if let Some(state) = tree_walker_states.get(walker_id) {
                        if let Some(filter) = &state.filter {
                            #[allow(clippy::cast_possible_truncation)]
                            mark_object(ObjectId(filter.callback_bits as u32), obj_marks, work);
                        }
                    }
                }
            }
            #[cfg(feature = "engine")]
            ObjectKind::NodeIterator { iterator_id } => {
                if node_iterator_instances.get(iterator_id) == Some(&ObjectId(obj_idx)) {
                    if let Ok(guard) = node_iterator_states_shared.lock() {
                        if let Some(state) = guard.get(iterator_id) {
                            if let Some(filter) = &state.filter {
                                #[allow(clippy::cast_possible_truncation)]
                                mark_object(ObjectId(filter.callback_bits as u32), obj_marks, work);
                            }
                        }
                    }
                }
            }
            // Payload-free. The wrapper and the range it is associated with are
            // roots (`HostData::gc_root_object_ids`).
            #[cfg(feature = "engine")]
            ObjectKind::Selection => {}
            // D-14 `#11-file-api` — File API trace fan-outs.  File's
            // bytes live in `vm.blob_data` keyed by the File's own
            // ObjectId (already marked at this point) so File itself
            // has no extra payload to walk.  FileList marks each File
            // in `file_ids`; FileReader marks `target_blob`, `error`, and
            // `result::ArrayBuffer(buf_id)` — without this, a live
            // FileReader whose `r.result` is the only reference to the
            // ArrayBuffer can see it swept while still JS-observable.  Its
            // event listeners + on* handlers are traced from the target
            // (they live in `vm_event_listeners` now, not a FileReader
            // side-store).
            #[cfg(feature = "engine")]
            ObjectKind::File | ObjectKind::DOMStringList(_) => {}
            #[cfg(feature = "engine")]
            ObjectKind::FileList => {
                host::file_list(obj_idx, file_list_data, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::FileReader => {
                host::file_reader(obj_idx, file_reader_data, obj_marks, work);
            }
            // The target already traces its listeners through vm_event_listeners.
            #[cfg(feature = "engine")]
            ObjectKind::WebSocket | ObjectKind::EventSource => {}
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            ObjectKind::Xhr { upload, response } => {
                mark_object(*upload, obj_marks, work);
                if let Some(value) = response {
                    mark_value(*value, obj_marks, work);
                }
            }
            #[cfg(all(feature = "engine", feature = "compat-webapi"))]
            ObjectKind::XhrUpload => {}
            // D-16 `#11-wasm-vm` (WASM JS API §5.1) — `WebAssembly.Module`
            // engine-indep `WasmModule` handle holds source bytes
            // (`Arc<[u8]>`) internally; no `ObjectId` references.  Sweep
            // tail prunes `wasm_module_storage` entries whose key was
            // collected.
            #[cfg(feature = "engine")]
            ObjectKind::WasmModule => {}
            #[cfg(feature = "engine")]
            ObjectKind::WasmInstance => {
                host::wasm_instance(obj_idx, wasm_instance_storage, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::WasmMemory => {
                host::wasm_memory(obj_idx, wasm_memory_storage, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::WasmTable => {
                host::wasm_table(obj_idx, wasm_table_storage, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::WasmGlobal => {
                host::wasm_global(obj_idx, wasm_global_storage, obj_marks, work);
            }
            #[cfg(feature = "engine")]
            ObjectKind::WasmExportedFunction => {
                host::wasm_exported_function(obj_idx, wasm_exported_func_storage, obj_marks, work);
            }
        }
    }
    weak
}

fn trace_storage(storage: &PropertyStorage, obj_marks: &mut [u64], work: &mut Vec<u32>) {
    match storage {
        PropertyStorage::Shaped { slots, .. } => {
            for slot in slots {
                trace_property_value(slot, obj_marks, work);
            }
        }
        PropertyStorage::Dictionary(dict) => {
            for (_, prop) in dict.iter() {
                trace_property_value(&prop.slot, obj_marks, work);
            }
        }
    }
}

#[inline]
fn trace_property_value(pv: &PropertyValue, obj_marks: &mut [u64], work: &mut Vec<u32>) {
    match pv {
        PropertyValue::Data(v) => mark_value(*v, obj_marks, work),
        PropertyValue::Accessor { getter, setter } => {
            if let Some(g) = getter {
                mark_object(*g, obj_marks, work);
            }
            if let Some(s) = setter {
                mark_object(*s, obj_marks, work);
            }
        }
    }
}
