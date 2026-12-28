//! IndexedDB host bindings (W3C Indexed Database API 3.0) — slot
//! `#11-indexed-db-vm` (D-20).
//!
//! ```text
//! indexedDB (ObjectKind::IdbFactory singleton)
//! IDBRequest / IDBOpenDBRequest (ObjectKind::IdbRequest)  → IDBRequest.prototype
//!   → EventTarget.prototype  (vm/host/event_target.rs)
//! IDBDatabase  (ObjectKind::IdbDatabase)    → IDBDatabase.prototype → EventTarget.prototype
//! IDBTransaction (ObjectKind::IdbTransaction) → ... → EventTarget.prototype
//! IDBObjectStore (ObjectKind::IdbObjectStore)
//! IDBKeyRange  (ObjectKind::IdbKeyRange)
//! IDBRecord    (ObjectKind::IdbRecord)
//! ```
//!
//! ## Layering (CLAUDE.md Layering mandate)
//!
//! This module is marshalling + the §5.x event-loop orchestration ONLY.
//! Every record / key / index / cursor / range algorithm lives in the
//! engine-independent `elidex-indexeddb` backend crate
//! (`key.rs` / `ops.rs` / `index.rs` / `cursor.rs` / `key_range.rs`).
//! host/ converts `JsValue` ↔ `IdbKey` / value, fires events on the VM
//! event loop, and runs the transaction lifecycle state machine — all
//! engine-bound concerns.
//!
//! ## Async model (W3C IDB §5.6 / §5.9 / §2.7.1)
//!
//! `IDBRequest` is a non-Node `EventTarget`. A store, index or cursor request
//! records its operation until its transaction has started, which is a task of
//! its own ([`super::pending_tasks::PendingTask::IdbStartTransaction`]); the
//! operation then runs synchronously against the SQLite backend, but its result
//! is delivered via a **database task** (§5.6 step 5.6 "queue a database
//! task") — [`super::pending_tasks::PendingTask::IdbDeliver`] drained at the
//! `drain_tasks` tail — so the success/error event fires after control
//! returns to the event loop, never inline (the boa bridge fired inline =
//! bug, NOT copied).  Transactions auto-commit when their request list
//! empties after event dispatch (§5.9 step 8.3) or, for a zero-request txn,
//! via the microtask-checkpoint cleanup
//! ([`super::super::VmInner::idb_cleanup_transactions`]).
//!
//! [`schedule`] decides which transaction, upgrade or deletion takes the
//! backend next (§2.7.2); [`conn_queue`] takes the open requests of each
//! database one at a time (§2.8.2).

#![cfg(feature = "engine")]

use std::collections::HashMap;

use super::super::value::{JsValue, ObjectId, VmError};
use super::super::VmInner;
use super::dom_exception::released_row_error;

pub(crate) mod conn_queue;
pub(crate) mod cursor;
pub(crate) mod database;
pub(crate) mod factory;
pub(crate) mod index;
pub(crate) mod key_range;
pub(crate) mod object_store;
mod record;
mod register;
pub(crate) mod request;
mod retrieve;
pub(crate) mod schedule;
pub(crate) mod txn;
pub(crate) mod value;

/// `IDBRequest.readyState` (W3C IDB §4.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum IdbReadyState {
    /// Operation in flight; result not yet available.
    #[default]
    Pending,
    /// Operation finished; `result` / `error` populated.
    Done,
}

impl IdbReadyState {
    /// JS string form (`"pending"` / `"done"`) for the `readyState` getter.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            IdbReadyState::Pending => "pending",
            IdbReadyState::Done => "done",
        }
    }
}

/// Transaction lifecycle state (W3C IDB §2.7.1).
///
/// `Active` during the creating script's synchronous run and during an
/// event dispatch from one of its requests; `Inactive` after control
/// returns to the event loop; `Committing` once it starts to commit;
/// `Finished` after commit / abort.  Requests may only be issued while
/// `Active`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum IdbTxnState {
    #[default]
    Active,
    Inactive,
    Committing,
    Finished,
}

/// Outcome of a request's backend operation, staged in
/// [`IdbRequestState::deferred`] between the operation (run at issue, or at the
/// start of its transaction) and delivery (the `IdbDeliver` database task that
/// fires the event).
#[derive(Debug)]
pub(crate) enum DeferredOutcome {
    /// Result value to assign to `request.result` (already marshalled to a
    /// `JsValue` when the operation ran; a heap `ObjectId` inside is GC-rooted by the
    /// owning [`IdbRequestState`]'s trace step).
    Success(JsValue),
    /// `DOMException` wrapper `ObjectId` to assign to `request.error`.
    Error(ObjectId),
    /// Cursor iteration result (W3C IDB §6.7 "iterate a cursor").  Richer
    /// than a plain `JsValue`: at delivery [`cursor::commit_iteration`] (called
    /// from [`request::dispatch_idb_deliver`]) either sets the §4.9 got-value
    /// flag + writes the `key` / `primaryKey` / `value` attributes from
    /// `record` and `request.result = cursor`, or, with no `record`, leaves
    /// got-value false with `request.result = null`.
    /// Staged by `openCursor` / `openKeyCursor` and re-staged on the SAME
    /// request by `continue` / `advance` / `continuePrimaryKey` (the
    /// iteration re-fire — plan §3).
    CursorIteration {
        cursor_id: ObjectId,
        /// The values of the record the cursor is at, made when the operation
        /// ran and traced by the request.  `None` for an exhausted cursor and
        /// for an open that has not run.
        record: Option<IdbRecordValues>,
    },
    /// A `deleteDatabase()` request succeeded: `success` is an
    /// `IDBVersionChangeEvent` with the version that the database had, 0 if
    /// there was none (§4.3 `deleteDatabase()` step 4.3.2).
    Deleted { old_version: u64 },
}

/// The `key`, `primaryKey` and `value` attributes of a record: of an
/// `IDBRecord`, of a cursor, and of the record at which a staged iteration is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct IdbRecordValues {
    pub(crate) key: JsValue,
    pub(crate) primary_key: JsValue,
    /// `Undefined` for a key-only cursor.
    pub(crate) value: JsValue,
}

impl IdbRecordValues {
    /// What the attributes are without a record.
    pub(crate) const UNDEFINED: Self = Self {
        key: JsValue::Undefined,
        primary_key: JsValue::Undefined,
        value: JsValue::Undefined,
    };
}

/// Per-`IDBRequest` / `IDBOpenDBRequest` state, keyed in
/// [`super::super::VmInner::idb_request_states`] by the instance `ObjectId`.
#[derive(Debug)]
pub(crate) struct IdbRequestState {
    pub(crate) ready_state: IdbReadyState,
    /// `request.result` after delivery (Done).  `Undefined` while Pending or
    /// on error.
    pub(crate) result: JsValue,
    /// `request.error` (`DOMException` `ObjectId`) on failure, else `None`.
    pub(crate) error: Option<ObjectId>,
    /// `request.source` — the IDBObjectStore / IDBIndex / IDBCursor that
    /// produced this request, or `None` (factory `open` / `deleteDatabase`).
    pub(crate) source: Option<ObjectId>,
    /// Owning `IDBTransaction` `ObjectId`.  `None` for a factory open request,
    /// except from the task that fires `upgradeneeded` (§5.7 step 10.2) until
    /// the upgrade transaction has fired `complete` or `abort`.
    pub(crate) transaction: Option<ObjectId>,
    /// Staged backend outcome awaiting its `IdbDeliver` database task.  A
    /// recorded cursor open has its `CursorIteration` here already, which names
    /// (and keeps) the cursor the operation will run against.
    pub(crate) deferred: Option<DeferredOutcome>,
    /// The operation of a request whose transaction has not started (§2.7.1).
    /// While it is here the request is pending and has no `IdbDeliver` queued.
    pub(crate) pending_op: Option<elidex_indexeddb::RequestOperation>,
    /// The place of an open request in the connection queue of its database;
    /// `None` once it is processed, and for other requests.
    pub(crate) conn_queue: Option<conn_queue::IdbConnQueueEntry>,
    /// The storage origin at the `open()` / `deleteDatabase()` call, for the
    /// `versionchange` sent to other contexts.  Not read at that later time: a
    /// navigation or an origin override in between would misplace it.
    pub(crate) open_origin: Option<String>,
}

impl Default for IdbRequestState {
    fn default() -> Self {
        IdbRequestState {
            ready_state: IdbReadyState::Pending,
            result: JsValue::Undefined,
            error: None,
            source: None,
            transaction: None,
            deferred: None,
            pending_op: None,
            conn_queue: None,
            open_origin: None,
        }
    }
}

/// Per-`IDBTransaction` state, keyed in
/// [`super::super::VmInner::idb_transaction_states`].
pub(crate) struct IdbTransactionState {
    pub(crate) state: IdbTxnState,
    pub(crate) mode: elidex_indexeddb::IdbTransactionMode,
    pub(crate) db_name: String,
    /// Store names in scope (§4.10 `objectStoreNames`).
    pub(crate) scope: Vec<String>,
    /// Owning `IDBDatabase` `ObjectId`.
    pub(crate) db: Option<ObjectId>,
    /// Creation order among everything that waits for the backend.
    pub(crate) seq: u64,
    /// How far the backend has got with this transaction.  Independent of
    /// `state`: a transaction that has not started can be active, inactive,
    /// committing or finished.
    pub(crate) start: elidex_indexeddb::scheduling::StartStage,
    /// Open backend SQLite transaction handle, which only a `Started`
    /// transaction can have.  `None` once committed / aborted.  Has no `Drop` rollback (backend `IdbTransaction` exposes
    /// only an explicit `abort`), so [`Vm::unbind`](crate::vm::Vm::unbind) must
    /// explicitly abort any still-open handle (plan §4.5).
    pub(crate) backend_txn: Option<elidex_indexeddb::IdbTransaction>,
    /// §5.6 "transaction's request list" — request `ObjectId`s in issue
    /// order.  Drives auto-commit: emptied list after event dispatch →
    /// commit (§5.9 step 8.3).
    pub(crate) request_list: Vec<ObjectId>,
    /// The object store handles of this transaction (§2.2.1) by store name.  In an
    /// upgrade the store of a name can be replaced, and its entry is then too.
    pub(crate) store_handles: std::collections::HashMap<String, ObjectId>,
    /// What the transaction was aborted with (§5.5 step 5).  `None` does not mean
    /// that it was not aborted: `abort()` gives no error.
    pub(crate) error: Option<ObjectId>,
    /// The open request associated with an upgrade transaction, until the end of
    /// the upgrade has given it its outcome.
    pub(crate) upgrade_request: Option<ObjectId>,
    /// Backend database handle of an upgrade transaction: what `begin_upgrade`
    /// writes to, and the version it writes.  `None` for a normal txn.
    pub(crate) upgrade_handle: Option<elidex_indexeddb::IdbDatabaseHandle>,
    /// The version before the upgrade, 0 for a new database: for the
    /// `upgradeneeded` event, and what an abort gives back to the connection
    /// (§5.8 step 3).
    pub(crate) upgrade_old_version: u64,
    /// Whether the transaction's "cleanup event loop" (§2.7.1) is set: a
    /// transaction that script created in the current task and that no
    /// checkpoint has cleaned up yet.  One flag, because a `Vm` has one event
    /// loop.  Only [`txn::create_transaction`] sets it; an upgrade
    /// transaction has no cleanup event loop.
    pub(crate) cleanup_pending: bool,
}

impl IdbTransactionState {
    /// Whether nothing is left to do for the transaction.  An upgrade is finished
    /// before its open request has its outcome, and until then that request holds
    /// back the next one in its connection queue ([`conn_queue`]).
    pub(super) fn is_settled(&self) -> bool {
        self.state == IdbTxnState::Finished && self.upgrade_request.is_none()
    }

    /// A freshly-`Active` transaction that waits to start, with the upgrade
    /// fields cleared (a normal `db.transaction(...)`).  The upgrade flow
    /// builds on this with `..IdbTransactionState::new_active(...)` + its
    /// `upgrade_*` overrides, so the full literal lives in one place.
    pub(super) fn new_active(
        mode: elidex_indexeddb::IdbTransactionMode,
        db: ObjectId,
        db_name: &str,
        scope: Vec<String>,
        seq: u64,
    ) -> Self {
        IdbTransactionState {
            state: IdbTxnState::Active,
            mode,
            db_name: db_name.to_string(),
            scope,
            db: Some(db),
            seq,
            start: elidex_indexeddb::scheduling::StartStage::Waiting,
            backend_txn: None,
            request_list: Vec::new(),
            store_handles: std::collections::HashMap::new(),
            error: None,
            upgrade_request: None,
            upgrade_handle: None,
            upgrade_old_version: 0,
            cleanup_pending: false,
        }
    }
}

/// Per-`IDBDatabase` connection state, keyed in
/// [`super::super::VmInner::idb_database_states`].
#[derive(Debug, Default)]
pub(crate) struct IdbDatabaseState {
    pub(crate) db_name: String,
    pub(crate) version: u64,
    /// The close pending flag (§5.2 step 1).  The connection is closed once its
    /// transactions have finished too (step 3).
    pub(crate) closed: bool,
    /// The active upgrade (`versionchange`) transaction `ObjectId` while an
    /// `upgradeneeded` handler runs, else `None` — `createObjectStore` /
    /// `deleteObjectStore` operate against it (§5.7).  Set by the factory
    /// open flow; cleared when the upgrade transaction finishes.  Not traced:
    /// until then that transaction is a GC root itself.
    pub(crate) upgrade_txn: Option<ObjectId>,
}

/// Per-`IDBObjectStore` handle state, keyed in
/// [`super::super::VmInner::idb_object_store_states`].  Metadata
/// (`keyPath` / `autoIncrement` / `indexNames`) is read on demand from the
/// backend so it never drifts from the schema.
#[derive(Debug, Default)]
pub(crate) struct IdbObjectStoreState {
    pub(crate) db_name: String,
    pub(crate) store_name: String,
    /// The store the handle was made for.
    pub(crate) id: Option<elidex_indexeddb::SourceId>,
    /// Owning `IDBTransaction` `ObjectId`.
    pub(crate) transaction: Option<ObjectId>,
    /// Per-store-instance `IDBIndex` handle cache (§4.5 `index()` NOTE:
    /// `store.index("x") === store.index("x")`, and `=== createIndex("x",…)`).
    /// Keyed by index name → the `IDBIndex` wrapper `ObjectId`.  Dies with the
    /// store on sweep; the cache↔index `object_store` back-ref is an
    /// intentional cycle, collected together once the store is unreachable.
    pub(crate) index_handles: std::collections::HashMap<String, ObjectId>,
}

/// Per-`IDBIndex` handle state, keyed in
/// [`super::super::VmInner::idb_index_states`] (§4.6).  Identity tuple only —
/// `name` / `keyPath` / `unique` / `multiEntry` metadata is read on demand
/// from the backend so it never drifts from the schema.
#[derive(Debug)]
pub(crate) struct IdbIndexState {
    pub(crate) db_name: String,
    pub(crate) store_name: String,
    pub(crate) index_name: String,
    /// The index the handle was made for; `None` if its creation failed.
    pub(crate) id: Option<elidex_indexeddb::SourceId>,
    /// The `IDBObjectStore` handle that vended this index (`index.objectStore`
    /// + the source store for cursors opened on the index).
    pub(crate) object_store: ObjectId,
}

/// Per-`IDBCursor` / `IDBCursorWithValue` state, keyed in
/// [`super::super::VmInner::idb_cursor_states`] (§4.9).
pub(crate) struct IdbCursorState {
    /// Backend iteration mechanics (position + direction + range) — the
    /// single source of truth for "where" the cursor is.
    pub(crate) backend: elidex_indexeddb::cursor::IdbCursorState,
    /// `cursor.source` — the `IDBObjectStore` or `IDBIndex` handle.
    pub(crate) source: ObjectId,
    /// `cursor.request` — the iteration request, re-fired by
    /// `continue` / `advance` / `continuePrimaryKey` (plan §3 DR-1).
    pub(crate) request: ObjectId,
    /// W3C IDB §4.9 "got value flag" — true once an iteration has delivered a
    /// record, false initially / after `continue`-before-delivery / on
    /// exhaustion.  The §4.9 InvalidStateError gate for
    /// `continue`/`advance`/`update`/`delete` (and the double-`continue`
    /// guard — plan §3 DR-2).
    pub(crate) got_value: bool,
    /// `cursor.key` / `primaryKey` / `value` — §4.9 attribute snapshots
    /// committed at delivery (DR-2); held across `delete()`/`update()` until
    /// the next iteration.
    pub(crate) values: IdbRecordValues,
}

// ---------------------------------------------------------------------------
// Backend lifecycle + auto-commit sweep (impl VmInner)
// ---------------------------------------------------------------------------

/// The row of `id`, a wrapper of `interface` by its brand check.
fn row<'a, T>(
    vm: &VmInner,
    rows: &'a HashMap<ObjectId, T>,
    id: ObjectId,
    interface: &str,
) -> Result<&'a T, VmError> {
    rows.get(&id)
        .ok_or_else(|| released_row_error(vm, interface))
}

/// The state behind a wrapper, for the members that need it.
impl VmInner {
    fn idb_request(&self, id: ObjectId) -> Result<&IdbRequestState, VmError> {
        row(self, &self.idb_request_states, id, "IDBRequest")
    }

    fn idb_transaction(&self, id: ObjectId) -> Result<&IdbTransactionState, VmError> {
        row(self, &self.idb_transaction_states, id, "IDBTransaction")
    }

    fn idb_database(&self, id: ObjectId) -> Result<&IdbDatabaseState, VmError> {
        row(self, &self.idb_database_states, id, "IDBDatabase")
    }

    fn idb_object_store(&self, id: ObjectId) -> Result<&IdbObjectStoreState, VmError> {
        row(self, &self.idb_object_store_states, id, "IDBObjectStore")
    }

    fn idb_index(&self, id: ObjectId) -> Result<&IdbIndexState, VmError> {
        row(self, &self.idb_index_states, id, "IDBIndex")
    }

    fn idb_cursor(&self, id: ObjectId) -> Result<&IdbCursorState, VmError> {
        row(self, &self.idb_cursor_states, id, "IDBCursor")
    }
}

impl VmInner {
    /// Return the per-origin IndexedDB backend, lazily creating an
    /// in-memory one on first use when the embedder installed none (boa
    /// bridge `ensure_idb_backend` parity).  `None` only if in-memory
    /// SQLite creation fails — the caller surfaces that to JS.
    pub(crate) fn ensure_idb_backend(
        &mut self,
    ) -> Option<std::rc::Rc<elidex_indexeddb::IdbBackend>> {
        if self.idb_backend.is_none() {
            match elidex_indexeddb::IdbBackend::open_in_memory() {
                Ok(backend) => self.idb_backend = Some(std::rc::Rc::new(backend)),
                Err(_) => return None,
            }
        }
        self.idb_backend.clone()
    }

    /// [`Self::ensure_idb_backend`] or a thrown `TypeError` — the
    /// backend-unavailable path is identical at every call site, so the
    /// message lives here once.
    pub(crate) fn require_idb_backend(
        &mut self,
    ) -> Result<std::rc::Rc<elidex_indexeddb::IdbBackend>, VmError> {
        self.ensure_idb_backend()
            .ok_or_else(|| VmError::type_error("IndexedDB backend unavailable"))
    }

    /// Abort every `IDBRequest` that is pending or whose outcome has not been
    /// delivered (the open request of an upgrade is done from `upgradeneeded`,
    /// before that) IN PLACE with an `AbortError`:
    /// set `readyState = "done"`, `error = AbortError`, and clear any staged
    /// outcome (so its queued `IdbDeliver` task no-ops) and transaction link.
    /// The request states are RETAINED — a held wrapper then resolves to
    /// `done` + `request.error` instead of hanging at `pending` forever, and
    /// GC reaps the entries with their wrappers.  Used when the backend is
    /// replaced out from under in-flight requests ([`Vm::install_idb_backend`](crate::vm::Vm::install_idb_backend)).
    ///
    /// The connection queues end with the backend.
    pub(crate) fn abort_pending_idb_requests(&mut self, message: &str) {
        let pending: Vec<ObjectId> = self
            .idb_request_states
            .iter_mut()
            .filter_map(|(id, s)| {
                // An open request has its outcome once it is out of its queue
                // and nothing is staged.
                let queued = s.conn_queue.take().is_some();
                let pending = s.ready_state == IdbReadyState::Pending;
                (queued || pending || s.deferred.is_some()).then_some(*id)
            })
            .collect();
        if pending.is_empty() {
            return;
        }
        let exc = Some(request::build_abort_error(self, message));
        for rid in pending {
            if let Some(s) = self.idb_request_states.get_mut(&rid) {
                s.ready_state = IdbReadyState::Done;
                s.result = JsValue::Undefined;
                s.error = exc;
                s.deferred = None;
                s.pending_op = None;
                s.transaction = None;
            }
        }
    }

    /// IndexedDB §2.7.1 "cleanup Indexed Database transactions", run at the end
    /// of every microtask checkpoint (HTML §8.1.7.3 "perform a microtask
    /// checkpoint" step 5): for each transaction whose cleanup event loop is
    /// set ([`IdbTransactionState::cleanup_pending`]), clear it and set the
    /// transaction inactive.
    ///
    /// Only a transaction that script has just created is touched.  A
    /// transaction that is active because one of its requests is dispatching an
    /// event (§5.9 / §5.10 step 6) has the flag clear already, and stays active
    /// for the rest of the dispatch; `request::run_post_dispatch` ends that.
    ///
    /// One that has no request commits here: no event will ever come to do it.
    /// One that script has already committed or aborted keeps its state, or a
    /// `commit()` that waits for outstanding requests would be lost.
    ///
    /// Then lets the next one take the backend, whatever was cleaned up: every
    /// way a transaction finishes is followed by a checkpoint.
    pub(crate) fn idb_cleanup_transactions(&mut self) {
        // Ids first: `commit_transaction` borrows the whole `VmInner`.  It
        // never inserts or removes entries.
        let mut created: Vec<(u64, ObjectId)> = self
            .idb_unfinished
            .transactions
            .iter()
            .filter_map(|id| {
                let st = self.idb_transaction_states.get_mut(id)?;
                std::mem::take(&mut st.cleanup_pending).then_some((st.seq, *id))
            })
            .collect();
        // VM-defined: §2.7.1 states no order for the cleanup.  It is the
        // creation order here, which the `complete` events of the transactions
        // that commit now follow.
        created.sort_unstable_by_key(|(seq, _)| *seq);
        for (_, id) in created {
            let Some(st) = self.idb_transaction_states.get_mut(&id) else {
                continue;
            };
            if st.state != IdbTxnState::Active {
                continue;
            }
            st.state = IdbTxnState::Inactive;
            if st.request_list.is_empty() {
                txn::commit_transaction(self, id);
            }
        }
        self.idb_schedule();
    }
}

// IDB UA-fire seam (W3C IDB §5.9/§5.10/§4.2) lives in `dispatch`; the
// EventTarget listener model + §2.9 dispatch are now the shared core
// (`#11-eventtarget-dispatch-core`).  Re-exported so callers keep using
// `super::*`.
pub(crate) mod dispatch;
pub(crate) use dispatch::{fire_idb_event, fire_version_change_event, FireResult};
