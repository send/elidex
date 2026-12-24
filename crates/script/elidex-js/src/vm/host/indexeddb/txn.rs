//! IDBTransaction commit / abort lifecycle (W3C IndexedDB §5.4 / §5.5).
//!
//! Two-phase by design: the synchronous phase (`state = committing` +
//! durable backend write, or rollback) runs in `commit_transaction` /
//! `abort_transaction`; the observable event (`complete` / `abort`) fires
//! from a deferred [`PendingTask`] so the auto-commit sweep can iterate the
//! transaction map without user JS mutating it mid-iteration (plan §4.3).

#![cfg(feature = "engine")]

use super::super::super::shape;
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::{
    factory, fire_idb_event, object_store, request, value, DeferredOutcome, IdbReadyState,
    IdbTransactionState, IdbTxnState,
};
use elidex_indexeddb::scheduling::StartStage;

/// W3C IDB §5.4 "commit a transaction".  Sets `state = committing` eagerly
/// (the de-dup predicate the auto-commit sweep reads, and the gate that blocks
/// new requests), then — per §5.4 step 2.1 "wait until every item in the
/// request list is processed" — only does the durable write when the request
/// list is already empty.  When explicit `commit()` is called with requests
/// still queued, the write is DEFERRED to [`finalize_commit`], driven from
/// [`request::run_post_dispatch`] when the last delivery empties the list; an
/// uncanceled error in that window still aborts + rolls back (the writes are
/// not yet committed).  No-op if already committing / finished (idempotent
/// under the two commit triggers — §5.9 step 8.3 and the sweep).
pub(crate) fn commit_transaction(vm: &mut VmInner, txn_id: ObjectId) {
    let empty = {
        let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
            return;
        };
        if matches!(st.state, IdbTxnState::Committing | IdbTxnState::Finished) {
            return;
        }
        st.state = IdbTxnState::Committing;
        st.request_list.is_empty()
    };
    if empty {
        finalize_commit(vm, txn_id);
    }
    // else: outstanding request deliveries remain — `finalize_commit` runs
    // from `run_post_dispatch` once the list drains.
}

/// Start a transaction (§2.7.1 step 2, the task that
/// [`PendingTask::IdbStartTransaction`] is): begin it in the backend, then run
/// the operations recorded on it in the order they were placed.  An upgrade
/// transaction has none yet: script first reaches it in `upgradeneeded`, whose
/// task is queued here (§5.7 steps 6 to 10).
///
/// If the backend cannot begin it, the transaction aborts with that error; the
/// open request of an upgrade fails without an `upgradeneeded`.
pub(crate) fn dispatch_start_transaction(vm: &mut VmInner, txn_id: ObjectId) {
    let Some(backend) = vm.idb_backend.clone() else {
        return;
    };
    let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
        return;
    };
    // Ended before it started.  A commit with no requests did not wait for this
    // (§5.4 step 2.1); its `IdbCommitDone` is queued.
    if st.state == IdbTxnState::Finished
        || (st.state == IdbTxnState::Committing && st.request_list.is_empty())
    {
        return;
    }
    let begun = match &st.upgrade_handle {
        Some(handle) => elidex_indexeddb::database::begin_upgrade(&backend, handle)
            .map_err(elidex_indexeddb::BackendError::from),
        None => elidex_indexeddb::IdbTransaction::begin(
            backend.conn(),
            &st.db_name,
            st.scope.clone(),
            st.mode,
        ),
    };
    match begun {
        Ok(backend_txn) => {
            st.backend_txn = Some(backend_txn);
            st.start = StartStage::Started;
        }
        Err(e) => {
            let exc = value::backend_error_to_dom_exception(vm, &e);
            abort_transaction(vm, txn_id, Some(exc));
            return;
        }
    }
    if let (Some(handle), Some(request_id)) = (&st.upgrade_handle, st.upgrade_request) {
        let db_name = handle.name().to_owned();
        let (old_version, new_version) = (st.upgrade_old_version, handle.version());
        // Only an upgrade that has begun is announced to other contexts.
        // `#11-idb-connection-queue` VM defect: see `enqueue_versionchange`.
        factory::enqueue_versionchange(vm, request_id, &db_name, old_version, Some(new_version));
        vm.queue_task(PendingTask::IdbUpgrade { txn_id });
        return;
    }
    // The transaction is a root until it finishes, and keeps its requests.
    for request_id in st.request_list.clone() {
        request::run_pending(vm, &backend, request_id);
    }
}

/// W3C IDB §5.4 steps 2.3-2.5: the durable backend write + the deferred
/// [`PendingTask::IdbCommitDone`] (`complete` event).  Runs once the
/// transaction is `Committing` AND its request list is empty.  A write failure
/// aborts (§5.4 step 2.4).  Idempotent: a no-op unless the txn is still
/// `Committing` (an abort in the wait window flips it to `Finished` first) and
/// not written yet, so one commit queues one `complete`.  A transaction that
/// never started has nothing to write and does not wait to start.
pub(super) fn finalize_commit(vm: &mut VmInner, txn_id: ObjectId) {
    let backend_txn = {
        let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
            return;
        };
        if st.state != IdbTxnState::Committing {
            return;
        }
        match st.backend_txn.take() {
            Some(backend_txn) => Some(backend_txn),
            None if !st.start.has_begun() => None,
            // Written already: `commit()` from a listener of the last request's
            // event found the list empty, and the dispatch has now ended.
            None => return,
        }
    };
    // Backend is synchronous, so the "in parallel" wait collapses to an
    // immediate commit here.
    if let (Some(mut backend_txn), Some(backend)) = (backend_txn, vm.idb_backend.clone()) {
        if let Err(e) = backend_txn.commit(backend.conn()) {
            // §5.4 step 2.4: write failed → roll back the still-open handle
            // FIRST (it was taken out of the state map above, so
            // `abort_transaction` can no longer reach it; the backend has
            // no `Drop` rollback, and a failed COMMIT leaves the SQLite
            // transaction active — dropping it would strand the shared
            // connection), then abort the JS transaction with the error.
            let _ = backend_txn.abort(backend.conn());
            let exc = value::backend_error_to_dom_exception(vm, &e);
            abort_transaction(vm, txn_id, Some(exc));
            return;
        }
    }
    // §5.4 step 2.5: queue the deferred finish + `complete` event.
    vm.queue_task(PendingTask::IdbCommitDone { txn_id });
}

/// W3C IDB §5.5 "abort a transaction" synchronous phase: roll back the
/// backend transaction, set `state = finished`, record `error` as the
/// transaction's error (step 5), give every still-pending request an
/// `AbortError` of its own (step 6), then queue the deferred
/// [`PendingTask::IdbAbortDone`] for the `abort` event.
pub(crate) fn abort_transaction(vm: &mut VmInner, txn_id: ObjectId, error: Option<ObjectId>) {
    let mut scope = vm.push_stack_scope();
    let vm = &mut *scope;
    let (backend_txn, requests, upgrade_handle, upgrade_request, old_version, db) = {
        let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
            return;
        };
        if st.state == IdbTxnState::Finished {
            return;
        }
        st.state = IdbTxnState::Finished;
        // §4.10 `error`: record the abort cause so `transaction.error` reports
        // it (overrides any earlier value; the last abort cause wins).
        if error.is_some() {
            st.error = error;
        }
        (
            st.backend_txn.take(),
            std::mem::take(&mut st.request_list),
            st.upgrade_handle.take(),
            st.upgrade_request,
            st.upgrade_old_version,
            st.db,
        )
    };
    // A finished transaction is no longer a root, nor is its request list once
    // taken, and each `AbortError` below is an allocation.  Nothing above
    // allocates on the VM heap.
    vm.stack.extend(
        std::iter::once(txn_id)
            .chain(upgrade_request)
            .chain(error)
            .chain(requests.iter().copied())
            .map(JsValue::Object),
    );
    if let Some(mut bt) = backend_txn {
        if let Some(backend) = vm.idb_backend.clone() {
            let _ = bt.abort(backend.conn());
        }
    }
    // §5.8 abort an upgrade transaction: the rollback has restored the database;
    // what is left is the connection.  Its object store set (step 4) is read
    // from the backend, so the rollback has restored that too.
    if upgrade_handle.is_some() {
        if let Some(dbid) = db {
            if let Some(dbs) = vm.idb_database_states.get_mut(&dbid) {
                if dbs.upgrade_txn == Some(txn_id) {
                    dbs.upgrade_txn = None;
                }
                // §5.8 step 3: the version before the upgrade, 0 for a newly
                // created database.
                dbs.version = old_version;
                // §5.1 step 10 / §5.8: a failed upgrade closes the connection —
                // the version bump was rolled back, so the half-upgraded
                // `IDBDatabase` (a script may have stashed `event.target.result`)
                // must not stay usable.  `closed` makes a later `db.transaction()`
                // throw `InvalidStateError` instead of operating on a
                // rolled-back database.
                dbs.closed = true;
            }
        }
    }
    // §5.5 step 6: abort each still-pending request — done, with a newly created
    // `AbortError` (step 6.3; not the transaction's error), which is also staged
    // as its delivery outcome so the request's `IdbDeliver` task fires the
    // `error` event.  That task is queued already, unless the operation was
    // still waiting for the transaction to start.  The event bubbles to
    // `tx`/`db`; `run_post_dispatch` no-ops as the txn is already `Finished`.
    // The per-request `error` events drain before the `IdbAbortDone` `abort`
    // event queued below (step 7).
    for req in requests {
        let exc = request::build_abort_error(vm, "the request's transaction was aborted");
        if let Some(rs) = vm.idb_request_states.get_mut(&req) {
            rs.ready_state = IdbReadyState::Done;
            rs.result = JsValue::Undefined;
            rs.error = Some(exc);
            rs.deferred = Some(DeferredOutcome::Error(exc));
            if rs.pending_op.take().is_some() {
                vm.queue_task(PendingTask::IdbDeliver { request_id: req });
            }
        }
    }
    // An aborted upgrade transaction's open request fails with the error
    // (its `error` event fires via the IdbDeliver path is N/A here — set
    // directly + leave the open request's own error fire to the abort
    // event the caller observes; the open request error is surfaced by the
    // request `error` accessor).
    if let Some(req) = upgrade_request {
        if let Some(rs) = vm.idb_request_states.get_mut(&req) {
            rs.ready_state = IdbReadyState::Done;
            rs.error = error;
            rs.transaction = None;
        }
    }
    vm.queue_task(PendingTask::IdbAbortDone { txn_id });
}

/// Finishes the transaction and fires `complete` (IndexedDB §5.4 step 2.5).
/// #11-vm-idb-upgrade-open-success-same-task
/// VM defect: upgrades deliver the open request's `success` in this task.
/// The factory's `open` algorithm (§4.3 step 5.3) queues a separate task.
pub(crate) fn dispatch_commit_done(vm: &mut VmInner, txn_id: ObjectId) {
    let (upgrade_request, upgrade_handle, db) = {
        let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
            return;
        };
        if st.state != IdbTxnState::Committing {
            return;
        }
        st.state = IdbTxnState::Finished;
        (st.upgrade_request, st.upgrade_handle.take(), st.db)
    };
    if upgrade_handle.is_some() {
        // The version-change transaction is over — clear the db back-ref.
        if let Some(dbid) = db {
            if let Some(dbs) = vm.idb_database_states.get_mut(&dbid) {
                if dbs.upgrade_txn == Some(txn_id) {
                    dbs.upgrade_txn = None;
                }
            }
        }
    }
    let complete_sid = vm.well_known.complete;
    // The open request is used after the `complete` listeners, which may drop
    // every other reference to it.  The finished transaction is no longer a root
    // of its own, and is the target while its event is allocated.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(txn_id));
    scope.stack.extend(upgrade_request.map(JsValue::Object));
    let mut ctx = NativeContext::new_call(&mut scope);
    // step 2.5.3: fire `complete` (non-bubbling, non-cancelable).
    fire_idb_event(&mut ctx, txn_id, complete_sid, false, false);
    // Commit step 2.5.4 clears the open request's transaction before delivery.
    if let Some(req) = upgrade_request {
        if let Some(rs) = ctx.vm.idb_request_states.get_mut(&req) {
            rs.transaction = None;
            rs.ready_state = IdbReadyState::Done;
        }
        let success_sid = ctx.vm.well_known.success;
        fire_idb_event(&mut ctx, req, success_sid, false, false);
    }
}

/// Deferred phase of §5.5 (`PendingTask::IdbAbortDone`): fire `abort` at
/// the transaction (bubbling, non-cancelable).  When the aborted transaction
/// is an upgrade transaction, the open request also fails — fire `error` at it
/// (§5.1 step 10.8: a failed upgrade returns an `"AbortError"` and the open
/// request's `error` event fires) so an `openReq.onerror` handler runs, not
/// just the transaction's `onabort`.
pub(crate) fn dispatch_abort_done(vm: &mut VmInner, txn_id: ObjectId) {
    let upgrade_request = vm
        .idb_transaction_states
        .get(&txn_id)
        .and_then(|s| s.upgrade_request);
    let abort_sid = vm.well_known.abort;
    let error_sid = vm.well_known.error;
    // As in `dispatch_commit_done`.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(txn_id));
    scope.stack.extend(upgrade_request.map(JsValue::Object));
    let mut ctx = NativeContext::new_call(&mut scope);
    fire_idb_event(&mut ctx, txn_id, abort_sid, false, true);
    if let Some(req) = upgrade_request {
        // `abort_transaction` already set the open request's `error` +
        // `readyState = "done"` and cleared its `transaction`; just deliver
        // the event (error bubbles + is cancelable, like any request error).
        fire_idb_event(&mut ctx, req, error_sid, true, true);
    }
}

// ---------------------------------------------------------------------------
// IDBTransaction wrapper + JS-facing methods (§4.10)
// ---------------------------------------------------------------------------

/// Allocate a normal (non-upgrade) `IDBTransaction` wrapper (created by
/// `IDBDatabase.transaction`, §4.4).  Created `Active`, with its cleanup event
/// loop set (§4.4 `transaction()`), so the next microtask checkpoint sets it
/// inactive (`VmInner::idb_cleanup_transactions`).  It waits to start: `seq` is
/// its place in that order.
pub(crate) fn create_transaction(
    vm: &mut VmInner,
    db: ObjectId,
    db_name: &str,
    scope: Vec<String>,
    mode: elidex_indexeddb::IdbTransactionMode,
    seq: u64,
) -> ObjectId {
    let id = vm.alloc_object(Object {
        kind: ObjectKind::IdbTransaction,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.idb_transaction_prototype,
        extensible: true,
    });
    vm.idb_transaction_states.insert(
        id,
        IdbTransactionState {
            cleanup_pending: true,
            ..IdbTransactionState::new_active(mode, db, db_name, scope, seq)
        },
    );
    id
}

fn require_txn_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    if let JsValue::Object(id) = this {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::IdbTransaction) {
            return Ok(id);
        }
    }
    Err(VmError::type_error(format!(
        "IDBTransaction.prototype.{method} called on non-IDBTransaction"
    )))
}

/// `transaction.objectStore(name)` → `IDBObjectStore` (§4.10).
pub(crate) fn native_txn_object_store(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let txn_id = require_txn_this(ctx, this, "objectStore")?;
    let (db_name, scope, state, mode) = {
        let s = ctx
            .vm
            .idb_transaction_states
            .get(&txn_id)
            .ok_or_else(|| VmError::type_error("IDBTransaction state missing"))?;
        (s.db_name.clone(), s.scope.clone(), s.state, s.mode)
    };
    if state == IdbTxnState::Finished {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBTransaction.objectStore: the transaction has finished",
        ));
    }
    let name_arg = value::require_arg(args, 0, "IDBTransaction", "objectStore", 1)?;
    let name_sid = ctx.to_string_val(name_arg)?;
    let name = ctx.get_utf8(name_sid);
    // A versionchange transaction spans every store, so its (empty) scope
    // is not consulted; a normal transaction must name an in-scope store.
    if mode != elidex_indexeddb::IdbTransactionMode::VersionChange && !scope.contains(&name) {
        return Err(value::dom_exc(
            ctx,
            "NotFoundError",
            format!("IDBTransaction.objectStore: '{name}' is not in the transaction's scope"),
        ));
    }
    Ok(JsValue::Object(object_store::create_object_store_wrapper(
        ctx.vm, &db_name, &name, txn_id,
    )))
}

/// `transaction.commit()` (§4.10) — request an explicit commit.
pub(crate) fn native_txn_commit(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let txn_id = require_txn_this(ctx, this, "commit")?;
    let state = ctx.vm.idb_transaction_states.get(&txn_id).map(|s| s.state);
    // §4.10 commit(): the transaction must be active.  An inactive txn (control
    // already returned to the event loop — e.g. commit() from a later task) as well as a committing / finished one throws
    // InvalidStateError, rather than silently re-driving the lifecycle.
    if state != Some(IdbTxnState::Active) {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBTransaction.commit: the transaction is not active",
        ));
    }
    commit_transaction(ctx.vm, txn_id);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// Readonly accessors (W3C IDB §4.10)
// ---------------------------------------------------------------------------

/// `transaction.mode` → `"readonly"` / `"readwrite"` / `"versionchange"` (§4.10).
pub(crate) fn native_txn_get_mode(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_txn_this(ctx, this, "mode")?;
    let mode = ctx
        .vm
        .idb_transaction_states
        .get(&id)
        .map_or(elidex_indexeddb::IdbTransactionMode::ReadOnly, |s| s.mode);
    let s = match mode {
        elidex_indexeddb::IdbTransactionMode::ReadOnly => "readonly",
        elidex_indexeddb::IdbTransactionMode::ReadWrite => "readwrite",
        elidex_indexeddb::IdbTransactionMode::VersionChange => "versionchange",
    };
    Ok(JsValue::String(ctx.vm.strings.intern(s)))
}

/// `transaction.durability` (§4.10).  The backend enforces only `"default"`
/// durability (the hint is not yet honored — plan §1), so report `"default"`.
pub(crate) fn native_txn_get_durability(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_txn_this(ctx, this, "durability")?;
    Ok(JsValue::String(ctx.vm.strings.intern("default")))
}

/// `transaction.db` → the owning `IDBDatabase` (§4.10).
pub(crate) fn native_txn_get_db(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_txn_this(ctx, this, "db")?;
    let db = ctx.vm.idb_transaction_states.get(&id).and_then(|s| s.db);
    Ok(db.map_or(JsValue::Null, JsValue::Object))
}

/// `transaction.error` → the abort `DOMException`, else `null` (§4.10).
pub(crate) fn native_txn_get_error(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_txn_this(ctx, this, "error")?;
    let err = ctx.vm.idb_transaction_states.get(&id).and_then(|s| s.error);
    Ok(err.map_or(JsValue::Null, JsValue::Object))
}

/// `transaction.objectStoreNames` (§4.10).  Sorted `Array<string>` (no
/// `DOMStringList` in this VM).  A versionchange transaction spans every
/// store, so it lists the database's stores; a normal transaction lists its
/// scope.
pub(crate) fn native_txn_get_object_store_names(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_txn_this(ctx, this, "objectStoreNames")?;
    let (db_name, scope, mode) = {
        let Some(s) = ctx.vm.idb_transaction_states.get(&id) else {
            return Ok(JsValue::Object(ctx.vm.create_array_object(Vec::new())));
        };
        (s.db_name.clone(), s.scope.clone(), s.mode)
    };
    let mut names = if mode == elidex_indexeddb::IdbTransactionMode::VersionChange {
        let backend = ctx.vm.require_idb_backend()?;
        backend.list_store_names(&db_name).unwrap_or_default()
    } else {
        scope
    };
    names.sort();
    let elems: Vec<JsValue> = names
        .iter()
        .map(|n| JsValue::String(ctx.vm.strings.intern(n)))
        .collect();
    Ok(JsValue::Object(ctx.vm.create_array_object(elems)))
}

/// `transaction.abort()` (§4.10).
pub(crate) fn native_txn_abort(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let txn_id = require_txn_this(ctx, this, "abort")?;
    let state = ctx.vm.idb_transaction_states.get(&txn_id).map(|s| s.state);
    // §4.10 abort(): reject once the transaction is committing or finished —
    // otherwise `tx.commit(); tx.abort();` would queue both a `complete`
    // (from the pending commit) and an `abort`, an impossible sequence.
    if matches!(state, Some(IdbTxnState::Committing | IdbTxnState::Finished)) {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBTransaction.abort: the transaction has already committed or aborted",
        ));
    }
    // §5.5 abort a transaction: a user-initiated abort with no supplied error
    // aborts with a freshly created "AbortError" `DOMException`, which
    // `transaction.error` then exposes (§4.10).
    let abort_err = request::build_abort_error(ctx.vm, "the transaction was aborted");
    abort_transaction(ctx.vm, txn_id, Some(abort_err));
    Ok(JsValue::Undefined)
}
