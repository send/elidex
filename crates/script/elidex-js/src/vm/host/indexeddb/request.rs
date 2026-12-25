//! IDBRequest lifecycle (W3C IndexedDB §4.1 / §5.6 / §5.9 / §5.10).
//!
//! For store, index and cursor requests, [`PendingTask::IdbDeliver`]
//! delivers the staged backend outcome (§5.6). The VM reuses this task
//! for ordinary factory results, whose delivery is specified in §4.3.
//! Upgrade completion follows the VM path in `txn`.

#![cfg(feature = "engine")]

use super::super::super::shape;
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::super::serialized_value::deserialize_from_storage;
use super::object_store::check_source;
use super::{
    fire_idb_event, fire_version_change_event, record, txn, value, DeferredOutcome, FireResult,
    IdbReadyState, IdbRequestState, IdbTxnState,
};
use std::convert::Infallible;

use elidex_indexeddb::{BackendError, IdbBackend, RequestOperation, RequestResult};

/// Allocate a fresh `IDBRequest` (or `IDBOpenDBRequest` when `is_open`)
/// wrapper + its side-store state.  Prototype is chosen so
/// `instanceof IDBOpenDBRequest` / `IDBRequest` holds.
pub(crate) fn create_request(
    vm: &mut VmInner,
    source: Option<ObjectId>,
    transaction: Option<ObjectId>,
    is_open: bool,
) -> ObjectId {
    let proto = if is_open {
        vm.idb_open_db_request_prototype
    } else {
        vm.idb_request_prototype
    };
    let id = vm.alloc_object(Object {
        kind: ObjectKind::IdbRequest,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: proto,
        extensible: true,
    });
    vm.idb_request_states.insert(
        id,
        IdbRequestState {
            source,
            transaction,
            ..Default::default()
        },
    );
    id
}

/// [`async_execute`] with a new request sourced at `source` in `txn`, returned
/// as the method's result (§5.6 step 3).  `cursor` is that of the operation.
pub(crate) fn issue(
    ctx: &mut NativeContext<'_>,
    source: ObjectId,
    txn: ObjectId,
    op: RequestOperation,
    cursor: Option<ObjectId>,
) -> Result<JsValue, VmError> {
    let request = create_request(ctx.vm, Some(source), Some(txn), false);
    async_execute(ctx, request, txn, op, cursor)?;
    Ok(JsValue::Object(request))
}

/// Place `op` as `request` on its transaction `txn` — the one entry for every
/// store / index / cursor request (§5.6 steps 2 and 4).
///
/// The method's synchronous steps (brand / active / writable checks, key
/// conversion, value clone, the checks of the arguments) have already run at
/// the call site; what reaches here is the backend-touching part as owned data.
/// It runs at once if the transaction has started, and is recorded for
/// [`txn::dispatch_start_transaction`] if not (§2.7.1: "the implementation must
/// keep track of the requests and their order").
///
/// `cursor` names the cursor the cursor variants run against (its
/// `IdbCursorState::backend`); other operations have none.  `request` is new, or
/// the cursor's own when it iterates.
///
/// A failure of the operation is never thrown: it becomes the request's `error`
/// outcome.
pub(crate) fn async_execute(
    ctx: &mut NativeContext<'_>,
    request: ObjectId,
    txn: ObjectId,
    op: RequestOperation,
    cursor: Option<ObjectId>,
) -> Result<(), VmError> {
    // Converting a query key can invoke an array getter that aborts
    // the transaction. Never execute an operation on that backend.
    super::object_store::require_active(ctx, txn, "request")?;
    let backend = ctx.vm.require_idb_backend()?;
    let vm = &mut *ctx.vm;
    let Some(st) = vm.idb_transaction_states.get_mut(&txn) else {
        return Ok(());
    };
    st.request_list.push(request);
    if st.start.has_begun() {
        run_recorded(vm, &backend, request, op, cursor);
        return Ok(());
    }
    // Only an open: script gets the cursor of any other from an event, so after
    // the start.
    debug_assert!(cursor.is_none() || matches!(op, RequestOperation::CursorOpen));
    if let Some(rs) = vm.idb_request_states.get_mut(&request) {
        rs.pending_op = Some(op);
        rs.deferred = cursor.map(|cursor_id| DeferredOutcome::CursorIteration {
            cursor_id,
            record: None,
        });
    }
    Ok(())
}

/// Run the operation that [`async_execute`] recorded on `request` while its
/// transaction waited to start, if there is one.
pub(super) fn run_pending(vm: &mut VmInner, backend: &IdbBackend, request: ObjectId) {
    let Some(rs) = vm.idb_request_states.get_mut(&request) else {
        return;
    };
    let Some(op) = rs.pending_op.take() else {
        return;
    };
    let cursor = match rs.deferred {
        Some(DeferredOutcome::CursorIteration { cursor_id, .. }) => Some(cursor_id),
        _ => None,
    };
    run_recorded(vm, backend, request, op, cursor);
}

/// Perform `op` and queue the delivery of its result at `request` (§5.6 steps
/// 5.2 and 5.6).  The request is in its transaction's request list, which keeps
/// it while the result is converted.
///
/// If the request's source has been deleted, by script that ran after the check
/// of its method, the operation fails with `NotFoundError` and does not reach a
/// store or index created with the same names.  VM-defined: the specification
/// does not say what an operation on a destroyed store or index does.
fn run_recorded(
    vm: &mut VmInner,
    backend: &IdbBackend,
    request: ObjectId,
    op: RequestOperation,
    cursor: Option<ObjectId>,
) {
    let source = vm.idb_request_states.get(&request).and_then(|r| r.source);
    let live = source.map_or(Ok(()), |s| check_source(vm, backend, s));
    let result = {
        let cursor_state = cursor
            .and_then(|c| vm.idb_cursor_states.get_mut(&c))
            .map(|st| &mut st.backend);
        live.and_then(|()| op.execute(backend, cursor_state))
    };
    let outcome = match result {
        Ok(r) => outcome_of(vm, r, cursor),
        Err(e) => DeferredOutcome::Error(value::backend_error_to_dom_exception(vm, &e)),
    };
    stage_outcome(vm, request, outcome);
}

/// Marshal an operation's owned [`RequestResult`] into the request's staged
/// outcome.  A stored value that cannot be deserialized fails the whole request
/// with `NotReadableError`: no row is skipped and none reads as `undefined`.
pub(crate) fn outcome_of(
    vm: &mut VmInner,
    result: RequestResult,
    cursor: Option<ObjectId>,
) -> DeferredOutcome {
    converted_outcome(vm, result, cursor).unwrap_or_else(|_| {
        let error = BackendError::NotReadable("a stored value cannot be read".into());
        DeferredOutcome::Error(value::backend_error_to_dom_exception(vm, &error))
    })
}

/// [`outcome_of`], with the error of a value that cannot be made.
fn converted_outcome(
    vm: &mut VmInner,
    result: RequestResult,
    cursor: Option<ObjectId>,
) -> Result<DeferredOutcome, VmError> {
    let keys_of = |vm: &mut VmInner, keys: &[elidex_indexeddb::IdbKey]| {
        let Ok(array) = value::converted_array(vm, keys, |vm, key| {
            Ok::<_, Infallible>(value::idb_key_to_js(vm, key))
        });
        array
    };
    Ok(match result {
        RequestResult::StoredKey(k) | RequestResult::Key(Some(k)) => {
            DeferredOutcome::Success(value::idb_key_to_js(vm, &k))
        }
        RequestResult::Value(Some(stored)) => {
            DeferredOutcome::Success(deserialize_from_storage(vm, stored)?)
        }
        RequestResult::Value(None) | RequestResult::Key(None) | RequestResult::Done => {
            DeferredOutcome::Success(JsValue::Undefined)
        }
        RequestResult::Values(rows) => {
            DeferredOutcome::Success(value::converted_array(vm, rows, deserialize_from_storage)?)
        }
        RequestResult::Keys(keys) => DeferredOutcome::Success(keys_of(vm, &keys)),
        RequestResult::Records(records) => {
            DeferredOutcome::Success(value::converted_array(vm, records, record::create_record)?)
        }
        #[allow(clippy::cast_precision_loss)]
        RequestResult::Count(n) => DeferredOutcome::Success(JsValue::Number(n as f64)),
        // §4.9 update: the request's result is the record's primary key — the
        // cursor's snapshot, which the write does not change.
        RequestResult::Updated => DeferredOutcome::Success(
            cursor
                .and_then(|c| vm.idb_cursor_states.get(&c))
                .map_or(JsValue::Undefined, |c| c.primary_key),
        ),
        // `expect` (release-abort entry, axes.md Axis 3): reachable only if a
        // `CursorMoved` result arrives with no cursor.  `CursorMoved` is
        // returned only by the cursor variants of `RequestOperation::execute`,
        // each after `require_cursor` succeeded, i.e. after `run_recorded`
        // passed a cursor whose state exists.  It gets the cursor from
        // `async_execute`, where every host caller of those variants passes
        // `Some(cursor_id)`, or for a recorded operation from `run_pending`,
        // which reads it back from the `CursorIteration` that `async_execute`
        // stored in `deferred`.  Check:
        //   /usr/bin/grep -n "CursorMoved\|require_cursor(cursor)" \
        //     crates/dom/elidex-indexeddb/src/request_op.rs
        // (each `CursorMoved` line follows a `require_cursor` line), and
        //   /usr/bin/grep -n "RequestOperation::Cursor" \
        //     crates/script/elidex-js/src/vm/host/indexeddb/*.rs
        // (every site passes `Some(cursor_id)` as the cursor argument).
        RequestResult::CursorMoved => {
            let cursor_id = cursor.expect("a cursor operation names its cursor");
            DeferredOutcome::CursorIteration {
                cursor_id,
                record: super::cursor::iteration_record(vm, cursor_id)?,
            }
        }
    })
}

/// Stage an already-decided `outcome` at `request` and queue its delivery (§5.6;
/// §4.3 for factory results, which carry no transaction).  The request is reset
/// to a clean Pending state first: a cursor's request still has the result of
/// the iteration before (§4.1), which would also stay GC-rooted.
pub(crate) fn stage_outcome(vm: &mut VmInner, request: ObjectId, outcome: DeferredOutcome) {
    if let Some(st) = vm.idb_request_states.get_mut(&request) {
        st.ready_state = IdbReadyState::Pending;
        st.result = JsValue::Undefined;
        st.error = None;
        st.deferred = Some(outcome);
    }
    vm.queue_task(PendingTask::IdbDeliver {
        request_id: request,
    });
}

/// Drain step for [`PendingTask::IdbDeliver`]. For a transaction request,
/// §5.6 step 5.6 removes it from the request list before event dispatch.
/// For an ordinary factory result, §4.3 queues delivery without a transaction.
/// Both paths set the done flag and result or error before firing the event.
pub(crate) fn dispatch_idb_deliver(vm: &mut VmInner, request_id: ObjectId) {
    let Some(st) = vm.idb_request_states.get(&request_id) else {
        return;
    };
    let txn_id = st.transaction;
    let error = match &st.deferred {
        None => return,
        Some(DeferredOutcome::Error(e)) => Some(*e),
        Some(_) => None,
    };
    // The task has left the queue, so nothing else keeps these two: a listener
    // may drop its references, and the steps after the dispatch use both.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(request_id));
    scope.stack.extend(txn_id.map(JsValue::Object));
    let vm = &mut *scope;
    // §5.6 step 5.3: an operation that failed while its transaction is
    // committing aborts it with that error.  The request is still in the list,
    // so the abort replaces its outcome with an `AbortError` (§5.5 step 6.3),
    // which is delivered below.  VM-defined: "committing" is as of the delivery.
    // Nothing has been written yet: the commit was waiting for this request.
    if let (Some(tid), Some(_)) = (txn_id, error) {
        let state = vm.idb_transaction_states.get(&tid).map(|st| st.state);
        if state == Some(IdbTxnState::Committing) {
            txn::abort_transaction(vm, tid, error);
        }
    }
    let Some(outcome) = vm
        .idb_request_states
        .get_mut(&request_id)
        .and_then(|st| st.deferred.take())
    else {
        return;
    };
    // §5.6 step 5.6.1: remove request from the transaction's request list.
    // MUST precede firing — fire_success/§5.9 step 8.3 reads the list to
    // decide auto-commit (plan §4.2 load-bearing invariant).
    if let Some(tid) = txn_id {
        if let Some(tx) = vm.idb_transaction_states.get_mut(&tid) {
            tx.request_list.retain(|&r| r != request_id);
        }
    }
    let is_error = match outcome {
        DeferredOutcome::Success(v) => {
            let st = vm
                .idb_request_states
                .get_mut(&request_id)
                .expect("request state present (just read above)");
            st.ready_state = IdbReadyState::Done;
            st.result = v;
            st.error = None;
            false
        }
        DeferredOutcome::Error(e) => {
            let st = vm
                .idb_request_states
                .get_mut(&request_id)
                .expect("request state present (just read above)");
            st.ready_state = IdbReadyState::Done;
            st.result = JsValue::Undefined;
            st.error = Some(e);
            true
        }
        DeferredOutcome::Deleted { old_version } => {
            let st = vm
                .idb_request_states
                .get_mut(&request_id)
                .expect("request state present (just read above)");
            st.ready_state = IdbReadyState::Done;
            // §4.3 deleteDatabase step 4.3.2.  There is no transaction for the
            // steps of §5.9 to act on.
            let success = vm.well_known.success;
            let mut ctx = NativeContext::new_call(vm);
            fire_version_change_event(&mut ctx, request_id, success, old_version, None);
            return;
        }
        // §6.7 "iterate a cursor": read the cursor's backend position and
        // commit the §4.9 attribute snapshots + got-value flag + result
        // (cursor or null).  Always a success-typed delivery (a failed open /
        // continue staged an `Error` outcome instead).
        DeferredOutcome::CursorIteration { cursor_id, record } => {
            super::cursor::commit_iteration(vm, request_id, cursor_id, record);
            false
        }
    };
    let error_id = if is_error {
        vm.idb_request_states.get(&request_id).and_then(|s| s.error)
    } else {
        None
    };
    let mut ctx = NativeContext::new_call(vm);
    if is_error {
        fire_error(&mut ctx, request_id, txn_id, error_id);
    } else {
        fire_success(&mut ctx, request_id, txn_id);
    }
}

/// Fire a `success` event at a request (W3C IDB §5.9).
pub(crate) fn fire_success(
    ctx: &mut NativeContext<'_>,
    request_id: ObjectId,
    txn_id: Option<ObjectId>,
) {
    let success_sid = ctx.vm.well_known.success;
    if let Some(tid) = txn_id {
        reactivate_if_inactive(ctx.vm, tid);
    }
    // §5.9 step 7: dispatch (success is non-bubbling, non-cancelable).
    let res = fire_idb_event(ctx, request_id, success_sid, false, false);
    if let Some(tid) = txn_id {
        run_post_dispatch(ctx, tid, &res, None);
    }
}

/// Fire an `error` event at a request (W3C IDB §5.10).  Bubbling +
/// cancelable; when not canceled the error aborts the transaction.
pub(crate) fn fire_error(
    ctx: &mut NativeContext<'_>,
    request_id: ObjectId,
    txn_id: Option<ObjectId>,
    error_obj: Option<ObjectId>,
) {
    let type_sid = ctx.vm.well_known.error;
    if let Some(tid) = txn_id {
        reactivate_if_inactive(ctx.vm, tid);
    }
    // §5.10 step 7: dispatch (error bubbles + is cancelable).
    let res = fire_idb_event(ctx, request_id, type_sid, true, true);
    if let Some(tid) = txn_id {
        run_post_dispatch(ctx, tid, &res, error_obj);
    }
}

/// §5.9 step 6 / §5.10 step 6: reactivate an inactive transaction for the
/// duration of event dispatch so a handler may issue new requests.
fn reactivate_if_inactive(vm: &mut VmInner, txn_id: ObjectId) {
    if let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) {
        if st.state == IdbTxnState::Inactive {
            st.state = IdbTxnState::Active;
        }
    }
}

/// The steps after an event's dispatch that decide the transaction's fate:
/// §5.9 step 8 and §5.10 step 8, and the same for `upgradeneeded` (§5.7 step
/// 10.6).  `error_to_abort` is the request's error on the §5.10 path.
///
/// They apply only to a transaction that is still active.  One on which a
/// listener has called `commit()` or `abort()` has its outcome already: an
/// exception of a later listener, or an uncancelled error, does not change it.
pub(super) fn run_post_dispatch(
    ctx: &mut NativeContext<'_>,
    txn_id: ObjectId,
    res: &FireResult,
    error_to_abort: Option<ObjectId>,
) {
    let Some(st) = ctx.vm.idb_transaction_states.get_mut(&txn_id) else {
        return;
    };
    let empty = st.request_list.is_empty();
    match st.state {
        // §5.4 step 2.1: `commit()` was called while requests were
        // outstanding; the last of them has now been processed.
        IdbTxnState::Committing if empty => txn::finalize_commit(ctx.vm, txn_id),
        IdbTxnState::Active => {
            st.state = IdbTxnState::Inactive;
            if res.threw {
                let abort_err =
                    build_abort_error(ctx.vm, "transaction aborted: an event handler threw");
                txn::abort_transaction(ctx.vm, txn_id, Some(abort_err));
            } else if let Some(err) = error_to_abort.filter(|_| !res.canceled) {
                txn::abort_transaction(ctx.vm, txn_id, Some(err));
            } else if empty {
                txn::commit_transaction(ctx.vm, txn_id);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Readonly accessors (W3C IDB §4.1)
// ---------------------------------------------------------------------------

/// Brand-check that `this` is an `IDBRequest` / `IDBOpenDBRequest`.
fn require_request_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    member: &str,
) -> Result<ObjectId, VmError> {
    if let JsValue::Object(id) = this {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::IdbRequest) {
            return Ok(id);
        }
    }
    Err(VmError::type_error(format!(
        "IDBRequest.prototype.{member} called on non-IDBRequest"
    )))
}

/// `request.readyState` → `"pending"` / `"done"` (§4.1).
pub(crate) fn native_req_get_ready_state(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_request_this(ctx, this, "readyState")?;
    let state = ctx
        .vm
        .idb_request_states
        .get(&id)
        .map_or(IdbReadyState::Pending, |s| s.ready_state);
    let sid = ctx.vm.strings.intern(state.as_str());
    Ok(JsValue::String(sid))
}

/// `request.result` (§4.1) — `InvalidStateError` while still pending.
pub(crate) fn native_req_get_result(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_request_this(ctx, this, "result")?;
    match ctx.vm.idb_request_states.get(&id) {
        // §4.1 step 2: return the result, or `undefined` if the request
        // resulted in an error (a done-with-error request must NOT expose a
        // stale result — e.g. an aborted upgrade whose open request still
        // holds the connection it was given before the abort).
        Some(s) if s.ready_state == IdbReadyState::Done => {
            if s.error.is_some() {
                Ok(JsValue::Undefined)
            } else {
                Ok(s.result)
            }
        }
        _ => Err(super::value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBRequest.result: the request has not completed",
        )),
    }
}

/// `request.error` (§4.1) — the `DOMException` on failure, else `null`.
/// `InvalidStateError` while still pending (symmetric with `result`: the
/// §4.1 getter throws when the request's done flag is false).
pub(crate) fn native_req_get_error(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_request_this(ctx, this, "error")?;
    match ctx.vm.idb_request_states.get(&id) {
        Some(s) if s.ready_state == IdbReadyState::Done => {
            Ok(s.error.map_or(JsValue::Null, JsValue::Object))
        }
        _ => Err(super::value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBRequest.error: the request has not completed",
        )),
    }
}

/// `request.source` (§4.1) — the object store / index / cursor, else `null`.
pub(crate) fn native_req_get_source(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_request_this(ctx, this, "source")?;
    let src = ctx.vm.idb_request_states.get(&id).and_then(|s| s.source);
    Ok(src.map_or(JsValue::Null, JsValue::Object))
}

/// `request.transaction` (§4.1) — the owning transaction, else `null`.
pub(crate) fn native_req_get_transaction(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_request_this(ctx, this, "transaction")?;
    let txn = ctx
        .vm
        .idb_request_states
        .get(&id)
        .and_then(|s| s.transaction);
    Ok(txn.map_or(JsValue::Null, JsValue::Object))
}

/// A new `"AbortError"` `DOMException`.
pub(super) fn build_abort_error(vm: &mut VmInner, message: &str) -> ObjectId {
    let name = vm.well_known.abort_error;
    value::dom_exception_object(vm, name, message)
}
