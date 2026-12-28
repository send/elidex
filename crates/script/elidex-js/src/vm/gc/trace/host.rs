//! Trace strong edges stored in engine side tables.

use super::{mark_object, mark_value, ObjectId};
use std::collections::HashMap;

// `AbortSignal`'s mutable state lives out-of-band in
// `VmInner::abort_signal_states`, keyed by this object's
// own `ObjectId`.  Trace it now so reachable callbacks +
// the `reason` value survive the sweep.  An entry that's
// missing from the map is treated as empty (matches a
// freshly allocated signal whose state was never
// touched — should not happen because
// `create_abort_signal` always inserts, but defensive
// here costs nothing and makes the trace robust to
// partial construction).
pub(super) fn abort_signal(
    obj_idx: u32,
    abort_signal_states: &HashMap<ObjectId, crate::vm::host::abort::AbortSignalState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = abort_signal_states.get(&ObjectId(obj_idx)) {
        if let Some(reason) = state.reason {
            mark_value(reason, obj_marks, work);
        }
        // `state.links` (the DOM §3.2 source signals / dependent
        // signals weak sets) is NOT traced: the sets are weak by
        // spec, so a member reachable only through them is
        // collectable and the sweep tail prunes it
        // (`DependentLinks::retain_live`).  The §3.2.1 root for a
        // listenered dependent is the keepalive arm slot
        // `#11-abort-signal-dependent-keepalive`, not a trace edge.
        // The signal's own `'abort'` listeners + `onabort`
        // handler now live in the unified `vm_event_listeners`
        // home; their callback `ObjectId`s are rooted via
        // `HostData::listener_store` (`gc_root_object_ids`),
        // not here.  `bound_listener_removals` carries
        // (ListenerId → DispatchTarget) pairs — neither the
        // `Entity` bits nor the `VmObject` target `ObjectId`
        // are marked (a signal must NOT keep a bound target
        // alive), and the `ListenerId → callback` lookup goes
        // through `listener_store`.  No tracing needed here.
    }
}

// --- IndexedDB (D-20 `#11-indexed-db-vm`) ---
fn mark_record_values(
    values: crate::vm::host::indexeddb::IdbRecordValues,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    mark_value(values.key, obj_marks, work);
    mark_value(values.primary_key, obj_marks, work);
    mark_value(values.value, obj_marks, work);
}

pub(super) fn idb_request(
    obj_idx: u32,
    idb_request_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbRequestState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = idb_request_states.get(&ObjectId(obj_idx)) {
        mark_value(state.result, obj_marks, work);
        if let Some(err) = state.error {
            mark_object(err, obj_marks, work);
        }
        if let Some(src) = state.source {
            mark_object(src, obj_marks, work);
        }
        if let Some(txn) = state.transaction {
            mark_object(txn, obj_marks, work);
        }
        match &state.deferred {
            Some(crate::vm::host::indexeddb::DeferredOutcome::Success(v)) => {
                mark_value(*v, obj_marks, work);
            }
            Some(crate::vm::host::indexeddb::DeferredOutcome::Error(e)) => {
                mark_object(*e, obj_marks, work);
            }
            // The staged cursor-iteration outcome roots the cursor
            // across the continue→delivery window — the handler's
            // `e.target.result` local drops on return and
            // `request.result` is reset on re-fire, so this is the
            // cursor's (and its snapshots') only root then (DR-3).
            Some(crate::vm::host::indexeddb::DeferredOutcome::CursorIteration {
                cursor_id,
                record,
            }) => {
                mark_object(*cursor_id, obj_marks, work);
                if let Some(record) = record {
                    mark_record_values(*record, obj_marks, work);
                }
            }
            Some(crate::vm::host::indexeddb::DeferredOutcome::Deleted { .. }) | None => {}
        }
        // `on<event>` handlers + `addEventListener` callbacks now
        // live in the unified `vm_event_listeners` home; their
        // callback `ObjectId`s are rooted via
        // `HostData::listener_store` (`gc_root_object_ids`), not
        // here.
    }
}

pub(super) fn idb_transaction(
    obj_idx: u32,
    idb_transaction_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbTransactionState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = idb_transaction_states.get(&ObjectId(obj_idx)) {
        if let Some(db) = state.db {
            mark_object(db, obj_marks, work);
        }
        for &req in &state.request_list {
            mark_object(req, obj_marks, work);
        }
        for &store in state.store_handles.values() {
            mark_object(store, obj_marks, work);
        }
        if let Some(req) = state.upgrade_request {
            mark_object(req, obj_marks, work);
        }
        if let Some(err) = state.error {
            mark_object(err, obj_marks, work);
        }
        // Handlers + listeners now live in `vm_event_listeners`
        // (rooted via `listener_store`).
    }
}

pub(super) fn idb_object_store(
    obj_idx: u32,
    idb_object_store_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbObjectStoreState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = idb_object_store_states.get(&ObjectId(obj_idx)) {
        if let Some(txn) = state.transaction {
            mark_object(txn, obj_marks, work);
        }
        // The per-store IDBIndex handle cache (§4.5 `index()`
        // same-instance identity) keeps each vended index alive
        // while the store lives.
        for &idx in state.index_handles.values() {
            mark_object(idx, obj_marks, work);
        }
    }
}

pub(super) fn idb_index(
    obj_idx: u32,
    idb_index_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbIndexState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = idb_index_states.get(&ObjectId(obj_idx)) {
        mark_object(state.object_store, obj_marks, work);
    }
}

pub(super) fn idb_record(
    obj_idx: u32,
    idb_record_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbRecordValues>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(values) = idb_record_states.get(&ObjectId(obj_idx)) {
        mark_record_values(*values, obj_marks, work);
    }
}

pub(super) fn idb_cursor(
    obj_idx: u32,
    idb_cursor_states: &HashMap<ObjectId, crate::vm::host::indexeddb::IdbCursorState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = idb_cursor_states.get(&ObjectId(obj_idx)) {
        mark_object(state.source, obj_marks, work);
        mark_object(state.request, obj_marks, work);
        mark_record_values(state.values, obj_marks, work);
    }
}

// `Request` / `Response` carry their paired Headers
// as an `ObjectId` in `request_states` /
// `response_states`.  Without marking it here the
// companion Headers would be collected whenever the
// user code only retained the Request / Response
// itself.  Body bytes (`body_data[id]`) are plain
// `Vec<u8>` — no ObjectId fan-out, so no marking
// required.  URL / method / statusText are pool-
// permanent StringIds.
//
// Entries missing from `request_states` /
// `response_states` are treated as empty (matches a
// freshly allocated instance whose state was never
// installed — defensive, should not happen).
//
// `trace_work_list`'s immutable borrow on `objects`
// forbids us from also borrowing `VmInner` here, so
// the trace function takes the two state maps as
// explicit arguments.
pub(super) fn request(
    obj_idx: u32,
    request_states: &HashMap<ObjectId, crate::vm::host::request_response::RequestState>,
    body_streams: &HashMap<ObjectId, ObjectId>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(headers_id) = request_states.get(&ObjectId(obj_idx)).map(|s| s.headers_id) {
        mark_object(headers_id, obj_marks, work);
    }
    if let Some(&stream_id) = body_streams.get(&ObjectId(obj_idx)) {
        mark_object(stream_id, obj_marks, work);
    }
}

pub(super) fn response(
    obj_idx: u32,
    response_states: &HashMap<ObjectId, crate::vm::host::request_response::ResponseState>,
    body_streams: &HashMap<ObjectId, ObjectId>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(headers_id) = response_states
        .get(&ObjectId(obj_idx))
        .map(|s| s.headers_id)
    {
        mark_object(headers_id, obj_marks, work);
    }
    if let Some(&stream_id) = body_streams.get(&ObjectId(obj_idx)) {
        mark_object(stream_id, obj_marks, work);
    }
}

// `ArrayBuffer` / `Blob` payloads are bytes-only —
// ArrayBuffer's `Vec<u8>` and Blob's `Arc<[u8]>` both
// hold no ObjectId references, so there is nothing to
// fan out here.  The sweep tail prunes `body_data`
// (ArrayBuffer storage, shared with Request / Response)
// and `blob_data` (Blob storage) entries whose key was
// collected, mirroring `headers_states` /
// `abort_signal_states`.
//
// Wasm-backed ArrayBuffer exception: when the buffer
// aliases wasm linear memory (DR-11), the routing layer
// assumes `wasm_memory_storage[mem_id]` survives as long
// as the buffer wrapper does — otherwise the next
// routing access panics via `.expect("coupling
// invariant")`.  The Memory→buffer mark direction is
// wired at `WasmMemory` below; here we wire the
// buffer→Memory back-mark so a JS-rooted `.buffer`
// outliving its parent `mem` keeps the underlying
// payload alive.
pub(super) fn array_buffer(
    obj_idx: u32,
    wasm_backed_buffers: &HashMap<ObjectId, ObjectId>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(&mem_id) = wasm_backed_buffers.get(&ObjectId(obj_idx)) {
        mark_object(mem_id, obj_marks, work);
    }
}

// `CryptoKey`: the key material side-store (`crypto_key_states`)
// holds only bytes + enums (no `ObjectId`), but the cached
// `algorithm` / `usages` wrappers (`[[algorithm_cached]]` /
// `[[usages_cached]]`, §13.4) are JS objects that must survive
// while the key is reachable — they persist across native
// calls, when GC runs, so mark both if built.  The sweep tail
// prunes both side-stores for collected keys.
pub(super) fn crypto_key(
    obj_idx: u32,
    crypto_key_js_cache: &HashMap<ObjectId, crate::vm::host::crypto_key::CryptoKeyJsCache>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(cache) = crypto_key_js_cache.get(&ObjectId(obj_idx)) {
        if let Some(algorithm) = cache.algorithm {
            mark_object(algorithm, obj_marks, work);
        }
        if let Some(usages) = cache.usages {
            mark_object(usages, obj_marks, work);
        }
    }
}

// `URLSearchParams`'s entry list lives in
// `url_search_params_states` and carries only interned
// `StringId`s (pool-permanent).  The wrapper does have
// a back-edge into `usp_parent_url` (Phase 4 of slot
// #9.5) — when that side-table maps the searchParams
// `ObjectId` to a parent URL, mark the URL so a script
// holding only the searchParams keeps the URL alive
// (matches `URLSearchParams` mutation routing through
// `usp_parent_url` in `host::url_search_params`).
// Sweep tail prunes dead-key entries — same pattern
// as `headers_states`.
pub(super) fn url_search_params(
    obj_idx: u32,
    usp_parent_url: &HashMap<ObjectId, ObjectId>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(&parent_url) = usp_parent_url.get(&ObjectId(obj_idx)) {
        mark_object(parent_url, obj_marks, work);
    }
}

// `URL` per-instance state (`url_states`) holds a
// [`url::Url`] (pool-permanent string contents, no
// `ObjectId`) plus the linked `URLSearchParams`
// `ObjectId` allocated by the constructor for the
// `searchParams` IDL attribute.  Mark that link so
// `let p = new URL("…").searchParams; …` keeps the URL
// alive when only the searchParams reference is held
// (the `url_search_params` helper above is the symmetric
// half).  `search_params: None` (Phase 1 standalone)
// is a no-op.  Sweep tail prunes dead-key entries.
pub(super) fn url(
    obj_idx: u32,
    url_states: &HashMap<ObjectId, crate::vm::host::url::UrlState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = url_states.get(&ObjectId(obj_idx)) {
        if let Some(sp_id) = state.search_params {
            mark_object(sp_id, obj_marks, work);
        }
    }
}

// `FormData`'s entry list (`form_data_states`) carries
// Blob `ObjectId`s for `FormDataValue::Blob` entries;
// mark each one so the Blobs survive as long as the
// FormData itself is reachable.  String entries hold
// only pool-permanent `StringId`s.  Filenames are
// `StringId`s too (no marking required).
pub(super) fn form_data(
    obj_idx: u32,
    form_data_states: &HashMap<ObjectId, Vec<crate::vm::host::form_data::FormDataEntry>>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(entries) = form_data_states.get(&ObjectId(obj_idx)) {
        for entry in entries {
            if let crate::vm::host::form_data::FormDataValue::Blob(blob_id) = entry.value {
                mark_object(blob_id, obj_marks, work);
            }
        }
    }
}

// `ReadableStream` per-instance state holds the
// controller / reader back-refs, queue chunks (arbitrary
// `JsValue`s for default streams), the source callbacks
// (`start` / `pull` / `cancel`), the queuing-strategy
// size algorithm, and the stored error reason.  All
// need marking so a stream that is reachable through a
// user variable keeps its enqueued chunks + source
// callbacks alive between read() ticks.
pub(super) fn readable_stream(
    obj_idx: u32,
    readable_stream_states: &HashMap<
        ObjectId,
        crate::vm::host::readable_stream::ReadableStreamState,
    >,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = readable_stream_states.get(&ObjectId(obj_idx)) {
        mark_object(state.controller_id, obj_marks, work);
        if let Some(reader_id) = state.reader_id {
            mark_object(reader_id, obj_marks, work);
        }
        for &(chunk, _size) in &state.queue {
            mark_value(chunk, obj_marks, work);
        }
        if let Some(alg) = state.size_algorithm {
            mark_value(alg, obj_marks, work);
        }
        if let Some(cb) = state.source_start {
            mark_value(cb, obj_marks, work);
        }
        if let Some(cb) = state.source_pull {
            mark_value(cb, obj_marks, work);
        }
        if let Some(cb) = state.source_cancel {
            mark_value(cb, obj_marks, work);
        }
        if let Some(uso) = state.underlying_source {
            mark_value(uso, obj_marks, work);
        }
        mark_value(state.stored_error, obj_marks, work);
    }
}

// `ReadableStreamDefaultReader` owns the FIFO of
// pending `read()` Promises (spec §4.3.2
// `[[readRequests]]`) plus the cached `closed` Promise;
// all live in `readable_stream_reader_states`.  Mark
// each so a reader reachable through user code keeps
// its in-flight reads' Promises alive until they
// settle.  The stream back-ref is also marked here so
// a reader that has outlived the user's reference to
// the stream still keeps the stream alive (matches
// spec §4.3 ownership of the parent stream).
pub(super) fn readable_stream_default_reader(
    obj_idx: u32,
    readable_stream_reader_states: &HashMap<
        ObjectId,
        crate::vm::host::readable_stream::ReaderState,
    >,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = readable_stream_reader_states.get(&ObjectId(obj_idx)) {
        if let Some(stream_id) = state.stream_id {
            mark_object(stream_id, obj_marks, work);
        }
        for &p in &state.pending_read_promises {
            mark_object(p, obj_marks, work);
        }
        mark_object(state.closed_promise, obj_marks, work);
    }
}

// D-9 events-modern-input (slot `#11-events-modern-input`).
// `DataTransfer` state holds `[SameObject]` wrapper
// caches + per-entry blob references — mark all
// reachable ObjectIds.
pub(super) fn data_transfer(
    obj_idx: u32,
    data_transfer_states: &HashMap<ObjectId, crate::vm::host::events_modern::DataTransferState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = data_transfer_states.get(&ObjectId(obj_idx)) {
        if let Some(items_wrapper) = state.items_wrapper {
            mark_object(items_wrapper, obj_marks, work);
        }
        if let Some(files_wrapper) = state.files_wrapper {
            mark_object(files_wrapper, obj_marks, work);
        }
        for entry in &state.items {
            if let crate::vm::host::events_modern::DataTransferEntry::File { file_id, .. } = entry {
                mark_object(*file_id, obj_marks, work);
            }
        }
        // D-14 `#11-file-api` — `file_entries` carries the
        // `[SameObject]` File wrapper IDs surfaced via
        // `DataTransfer.files`.  Mark them so the FileList
        // wrapper + each File survives across GC cycles
        // while the DataTransfer is reachable.
        for &file_id in &state.file_entries {
            mark_object(file_id, obj_marks, work);
        }
        // `drag_image_entity` is raw `entity_bits` (not an
        // ObjectId); the corresponding HostObject wrapper
        // is rooted via `HostData::wrapper_cache` separately,
        // so no extra mark needed here.
    }
}

// `Touch` state holds the EventTarget `target` ObjectId
// (HostObject / AbortSignal / etc.).  Mark it so the
// target survives as long as the Touch is reachable.
pub(super) fn touch(
    obj_idx: u32,
    touch_states: &HashMap<ObjectId, crate::vm::host::events_modern::TouchState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = touch_states.get(&ObjectId(obj_idx)) {
        if let Some(target) = state.target {
            mark_object(target, obj_marks, work);
        }
    }
}

// `TouchList` state holds the ordered Vec of member
// `Touch` ObjectIds; mark each.
pub(super) fn touch_list(
    obj_idx: u32,
    touch_list_states: &HashMap<ObjectId, crate::vm::host::events_modern::TouchListState>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = touch_list_states.get(&ObjectId(obj_idx)) {
        for &touch_id in &state.items {
            mark_object(touch_id, obj_marks, work);
        }
    }
}

pub(super) fn file_list(
    obj_idx: u32,
    file_list_data: &HashMap<ObjectId, crate::vm::host::file_list::FileListSideData>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = file_list_data.get(&ObjectId(obj_idx)) {
        for &file_id in &state.file_ids {
            mark_object(file_id, obj_marks, work);
        }
    }
}

pub(super) fn file_reader(
    obj_idx: u32,
    file_reader_data: &HashMap<ObjectId, crate::vm::host::file_reader::FileReaderSideData>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(state) = file_reader_data.get(&ObjectId(obj_idx)) {
        if let Some(blob) = state.target_blob {
            mark_object(blob, obj_marks, work);
        }
        if let Some(err) = state.error {
            mark_object(err, obj_marks, work);
        }
        if let crate::vm::host::file_reader::ReaderResult::ArrayBuffer(buf_id) = state.result {
            mark_object(buf_id, obj_marks, work);
        }
    }
}

// D-16 `#11-wasm-vm` (WASM JS API §5.2) — `WebAssembly.Instance`.
// Mark `module_id` (always set at ctor time — keeps the parent
// Module alive) + `exports_id` if `Some` (the cached
// wrapper-identity-stable exports namespace per
// `initialize an instance object` step 3; without marking it
// the namespace + per-export wrappers would be collected
// even while the Instance is reachable, breaking the
// `i.exports === i.exports` identity contract).
pub(super) fn wasm_instance(
    obj_idx: u32,
    wasm_instance_storage: &HashMap<ObjectId, crate::vm::wasm_payload::WasmInstancePayload>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(payload) = wasm_instance_storage.get(&ObjectId(obj_idx)) {
        mark_object(payload.module_id, obj_marks, work);
        if let Some(exports_id) = payload.exports_id {
            mark_object(exports_id, obj_marks, work);
        }
    }
}

// D-16 `#11-wasm-vm` (WASM JS API §5.3) — `WebAssembly.Memory`.
// Mark `buffer_id` if `Some` (the cached JS `ArrayBuffer`
// aliasing wasm linear memory must survive while the Memory
// is reachable so `mem.buffer === mem.buffer` ergonomics
// hold; IDL has no `[SameObject]`, this is an elidex impl
// choice motivated by `Object.isFrozen` + identity-across-
// access patterns).  The stashed `view: WasmMemoryView` is
// not a JS ObjectId reference (engine-bridge state only), so
// no mark needed — drop-on-payload-drop is sufficient.
pub(super) fn wasm_memory(
    obj_idx: u32,
    wasm_memory_storage: &HashMap<ObjectId, crate::vm::wasm_payload::WasmMemoryPayload>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(payload) = wasm_memory_storage.get(&ObjectId(obj_idx)) {
        if let Some(buffer_id) = payload.buffer_id {
            mark_object(buffer_id, obj_marks, work);
        }
    }
}

// `WebAssembly.Table` (WASM JS API §5.4).  An exported table keeps its
// instance, whose exports keep the wrappers of the functions the table holds:
// `t.get(i)` finds them by looking them up, and refers to none itself.
pub(super) fn wasm_table(
    obj_idx: u32,
    wasm_table_storage: &HashMap<ObjectId, crate::vm::wasm_payload::WasmTablePayload>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    let payload = wasm_table_storage.get(&ObjectId(obj_idx));
    if let Some(instance_id) = payload.and_then(|p| p.instance_id) {
        mark_object(instance_id, obj_marks, work);
    }
}

// `WebAssembly.Global` (WASM JS API §5.5), as `wasm_table`.
pub(super) fn wasm_global(
    obj_idx: u32,
    wasm_global_storage: &HashMap<ObjectId, crate::vm::wasm_payload::WasmGlobalPayload>,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    let payload = wasm_global_storage.get(&ObjectId(obj_idx));
    if let Some(instance_id) = payload.and_then(|p| p.instance_id) {
        mark_object(instance_id, obj_marks, work);
    }
}

// D-16 `#11-wasm-vm` (WASM JS API §5.6) — exported function.
// Mark `instance_id` so the parent `WasmInstance` (and
// through it the wasm module + linker state) survives for
// the lifetime of the exported function; the engine-indep
// `WasmFunc` clone carries its own `WasmStoreHandle` (F1
// D-ii) so structural shared-store invariants are preserved
// independently of GC.
pub(super) fn wasm_exported_function(
    obj_idx: u32,
    wasm_exported_func_storage: &HashMap<
        ObjectId,
        crate::vm::wasm_payload::WasmExportedFuncPayload,
    >,
    obj_marks: &mut [u64],
    work: &mut Vec<u32>,
) {
    if let Some(payload) = wasm_exported_func_storage.get(&ObjectId(obj_idx)) {
        mark_object(payload.instance_id, obj_marks, work);
    }
}
