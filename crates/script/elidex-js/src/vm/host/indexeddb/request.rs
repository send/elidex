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
use super::{
    fire_idb_event, txn, value, DeferredOutcome, FireResult, IdbReadyState, IdbRequestState,
    IdbTxnState,
};
use elidex_indexeddb::{RequestOperation, RequestResult};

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

/// Issue a plain store / index request sourced at `source` (a store or index
/// handle) in `txn`: [`async_execute`] with no cursor and no existing request,
/// returning the new `IDBRequest` as the method's result (§5.6).
pub(crate) fn issue(
    ctx: &mut NativeContext<'_>,
    source: ObjectId,
    txn: ObjectId,
    op: &RequestOperation,
) -> Result<JsValue, VmError> {
    Ok(JsValue::Object(async_execute(
        ctx,
        Some(source),
        Some(txn),
        op,
        None,
        None,
    )?))
}

/// A new request (`source`, `transaction`) whose outcome is the `error`
/// `DOMException` for `err`: the way a backend failure that is not thrown at
/// the call site reaches script (§5.6 step 5.6.3 delivers it as an `error`
/// event; uncancelled, that aborts the transaction, §5.10).
pub(crate) fn failed_request(
    ctx: &mut NativeContext<'_>,
    source: Option<ObjectId>,
    transaction: Option<ObjectId>,
    err: &elidex_indexeddb::BackendError,
) -> ObjectId {
    let exc = value::backend_error_to_dom_exception(ctx.vm, err);
    stage_outcome(
        ctx.vm,
        source,
        transaction,
        DeferredOutcome::Error(exc),
        None,
    )
}

/// Run a request's backend operation and stage the request that delivers its
/// result — the one entry for every store / index / cursor request (§5.6 step
/// 5.2; prereq C plan D4).
///
/// The method's synchronous steps (brand / active / writable checks, key
/// conversion, value clone, the `add()` / `put()` `DataError` checks) have
/// already run at the call site; what reaches here is the backend-touching
/// part as owned data.  Under the current in-line scheduling the operation
/// runs at once ([`RequestOperation::execute`]); the result is converted into
/// the request's outcome ([`outcome_of`]) and handed to [`stage_outcome`].
///
/// `cursor` names the cursor the cursor variants run against (its
/// `IdbCursorState::backend`); other operations ignore it.  `request`
/// follows [`stage_outcome`] (`Some` for a cursor iteration re-fire and for
/// the open of a cursor whose request was created first).
///
/// Errors are thrown synchronously, before any request exists, only where
/// [`RequestOperation::throws_synchronously`] says so (it separates the
/// spec's throws from two VM-defined departures); every other backend error
/// becomes the request's `error` outcome.
pub(crate) fn async_execute(
    ctx: &mut NativeContext<'_>,
    source: Option<ObjectId>,
    transaction: Option<ObjectId>,
    op: &RequestOperation,
    cursor: Option<ObjectId>,
    request: Option<ObjectId>,
) -> Result<ObjectId, VmError> {
    // Converting a query key can invoke an array getter that aborts
    // the transaction. Never execute an operation on that backend.
    if let Some(txn) = transaction {
        super::object_store::require_active(ctx, txn, "request")?;
    }
    let backend = ctx.vm.require_idb_backend()?;
    let result = {
        let cursor_state = cursor
            .and_then(|c| ctx.vm.idb_cursor_states.get_mut(&c))
            .map(|st| &mut st.backend);
        op.execute(&backend, cursor_state)
    };
    let outcome = match result {
        Ok(r) => outcome_of(ctx.vm, r, cursor),
        Err(e) if op.throws_synchronously(&e) => {
            return Err(value::backend_error_as_throw(ctx, &e));
        }
        Err(e) => DeferredOutcome::Error(value::backend_error_to_dom_exception(ctx.vm, &e)),
    };
    Ok(stage_outcome(ctx.vm, source, transaction, outcome, request))
}

/// Marshal an operation's owned [`RequestResult`] into the request's staged
/// outcome (the JS-value conversion that used to sit at each call site).
pub(crate) fn outcome_of(
    vm: &mut VmInner,
    result: RequestResult,
    cursor: Option<ObjectId>,
) -> DeferredOutcome {
    match result {
        RequestResult::StoredKey(k) | RequestResult::Key(Some(k)) => {
            DeferredOutcome::Success(value::idb_key_to_js(vm, &k))
        }
        RequestResult::Value(Some(json)) => DeferredOutcome::Success(value::json_to_js(vm, &json)),
        RequestResult::Value(None) | RequestResult::Key(None) | RequestResult::Done => {
            DeferredOutcome::Success(JsValue::Undefined)
        }
        RequestResult::Values(rows) => {
            DeferredOutcome::Success(value::converted_array(vm, &rows, |vm, json| {
                value::json_to_js(vm, json)
            }))
        }
        RequestResult::Keys(keys) => {
            DeferredOutcome::Success(value::converted_array(vm, &keys, value::idb_key_to_js))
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
        // each after `require_cursor` succeeded, i.e. after `async_execute`
        // passed a cursor whose state exists; every host caller of those
        // variants passes `Some(cursor_id)`.  Check:
        //   /usr/bin/grep -n "CursorMoved\|require_cursor(cursor)" \
        //     crates/dom/elidex-indexeddb/src/request_op.rs
        // (each `CursorMoved` line follows a `require_cursor` line), and
        //   /usr/bin/grep -n "RequestOperation::Cursor" \
        //     crates/script/elidex-js/src/vm/host/indexeddb/*.rs
        // (every site passes `Some(cursor_id)` as the cursor argument).
        RequestResult::CursorMoved => DeferredOutcome::CursorIteration {
            cursor_id: cursor.expect("a cursor operation names its cursor"),
        },
    }
}

/// Stage an already-decided `outcome` and queue its delivery (§5.6; §4.3 for
/// factory results, which carry no transaction).
///
/// * `request == None` ⇒ the common case: create a fresh `IDBRequest`
///   (`source` / `transaction` links), then proceed.
/// * `request == Some(r)` ⇒ reuse `r` (reset its done flag to Pending) — the
///   factory `open` / `deleteDatabase` flow (request created up-front to
///   return synchronously) and the cursor iteration re-fire
///   (`continue` / `advance`, plan §3 DR-1) both take this branch.
///
/// Only requests with a transaction join its request list (§5.6 step 4).
pub(crate) fn stage_outcome(
    vm: &mut VmInner,
    source: Option<ObjectId>,
    transaction: Option<ObjectId>,
    outcome: DeferredOutcome,
    request: Option<ObjectId>,
) -> ObjectId {
    let req = if let Some(r) = request {
        // Reuse an existing request: reset it to a clean Pending state — clear
        // the previous `result` / `error` so the §4.1 "result is undefined
        // while pending" invariant holds and a stale prior result object is not
        // kept artificially GC-rooted across the re-fire window (a re-fired
        // cursor request, or a harmless reset of a just-created factory request).
        if let Some(st) = vm.idb_request_states.get_mut(&r) {
            st.ready_state = IdbReadyState::Pending;
            st.result = JsValue::Undefined;
            st.error = None;
        }
        r
    } else {
        // Keep the outcome rooted while its request is allocated.
        let held = match &outcome {
            DeferredOutcome::Success(v) => *v,
            DeferredOutcome::Error(e) => JsValue::Object(*e),
            DeferredOutcome::CursorIteration { cursor_id } => JsValue::Object(*cursor_id),
        };
        let mut roots = vm.push_stack_scope();
        roots.stack.push(held);
        create_request(&mut roots, source, transaction, false)
    };
    if let Some(st) = vm.idb_request_states.get_mut(&req) {
        st.deferred = Some(outcome);
    }
    // §5.6 step 4: append to the request's OWN transaction's request list.
    // Reading it from the request (rather than the `transaction` arg) unifies
    // the create path (just set it) and the reuse path (factory open carries
    // `None` → no push; a re-fired cursor carries its txn → re-push so
    // auto-commit waits for the iteration).
    let tid = vm.idb_request_states.get(&req).and_then(|s| s.transaction);
    if let Some(tid) = tid {
        if let Some(tx) = vm.idb_transaction_states.get_mut(&tid) {
            tx.request_list.push(req);
        }
    }
    vm.queue_task(PendingTask::IdbDeliver { request_id: req });
    req
}

/// Drain step for [`PendingTask::IdbDeliver`]. For a transaction request,
/// §5.6 step 5.6 removes it from the request list before event dispatch.
/// For an ordinary factory result, §4.3 queues delivery without a transaction.
/// Both paths set the done flag and result or error before firing the event.
pub(crate) fn dispatch_idb_deliver(vm: &mut VmInner, request_id: ObjectId) {
    let (outcome, txn_id) = {
        let Some(st) = vm.idb_request_states.get_mut(&request_id) else {
            return;
        };
        let Some(outcome) = st.deferred.take() else {
            return;
        };
        (outcome, st.transaction)
    };
    // §5.6 step 5.6.1: remove request from the transaction's request list.
    // MUST precede firing — fire_success/§5.9 step 8.3 reads the list to
    // decide auto-commit (plan §4.2 load-bearing invariant).
    if let Some(tid) = txn_id {
        if let Some(tx) = vm.idb_transaction_states.get_mut(&tid) {
            tx.request_list.retain(|&r| r != request_id);
        }
    }
    // The task has left the queue, so nothing else keeps these two: a listener
    // may drop its references, and the steps after the dispatch use both.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(request_id));
    scope.stack.extend(txn_id.map(JsValue::Object));
    let vm = &mut *scope;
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
        // §6.7 "iterate a cursor": read the cursor's backend position and
        // commit the §4.9 attribute snapshots + got-value flag + result
        // (cursor or null).  Always a success-typed delivery (a failed open /
        // continue staged an `Error` outcome instead).
        DeferredOutcome::CursorIteration { cursor_id } => {
            super::cursor::commit_iteration(vm, request_id, cursor_id);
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
    let committing = txn_id.is_some_and(|tid| {
        ctx.vm
            .idb_transaction_states
            .get(&tid)
            .is_some_and(|st| st.state == IdbTxnState::Committing)
    });
    if let Some(tid) = txn_id {
        reactivate_if_inactive(ctx.vm, tid);
    }
    // §5.10 step 7: dispatch (error bubbles + is cancelable).
    let res = fire_idb_event(ctx, request_id, type_sid, true, true);
    if let Some(tid) = txn_id {
        // §5.6 step 5.3: a request that fails while its transaction is
        // committing aborts it, whatever the event's listeners do.  The spec
        // aborts instead of firing this event; here it has been fired first
        // (VM-defined).  Nothing has been written yet: the commit was waiting
        // for this request.
        if committing {
            txn::abort_transaction(ctx.vm, tid, error_obj);
            return;
        }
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
                let abort_err = build_abort_error(ctx.vm);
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

/// Build an `"AbortError"` `DOMException` (WHATWG DOM) for §5.9 step 8.2.
fn build_abort_error(vm: &mut VmInner) -> ObjectId {
    let name = vm.strings.intern("AbortError");
    match vm.build_dom_exception(name, "transaction aborted: an event handler threw") {
        JsValue::Object(id) => id,
        _ => unreachable!("build_dom_exception returned a non-object"),
    }
}
