//! IDBFactory — the `indexedDB` global (W3C IndexedDB §4.3) + the
//! database open / upgrade orchestration (§5.1 / §5.7).
//!
//! `open` / `deleteDatabase` return an `IDBOpenDBRequest` immediately, wait
//! their turn ([`super::schedule`]) and queue result delivery in their
//! respective §4.3 algorithms (open step 5.3 and deleteDatabase step 4.3).
//! `databases` returns a Promise and `cmp` compares keys.
//! All record/key algorithm lives in the `elidex-indexeddb` backend; this
//! module marshals arguments + drives the request / upgrade lifecycle.

#![cfg(feature = "engine")]

use super::super::super::natives_promise::{create_promise, settle_promise};
use super::super::super::shape::{self, PropertyAttrs};
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,
    PropertyValue, VmError,
};
use super::super::super::VmInner;
use super::{
    database, fire_version_change_event, request, value, DeferredOutcome, IdbTransactionState,
    IdbTxnState, OpenStepEntry, OpenStepKind,
};
use elidex_indexeddb::scheduling::OpenStepStage;
use elidex_indexeddb::{BackendError, IdbBackend, IdbOpenResult};

/// Brand-check that `this` is the `IDBFactory` singleton.
fn require_idb_factory_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<(), VmError> {
    if let JsValue::Object(id) = this {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::IdbFactory) {
            return Ok(());
        }
    }
    Err(VmError::type_error(format!(
        "IDBFactory.prototype.{method} called on non-IDBFactory"
    )))
}

/// Coerce the required name argument to a Rust `String` (ECMAScript
/// ToString, §4.3 `open` / `deleteDatabase` first argument is a `DOMString`).
///
/// WebIDL: `name` is a **required** `DOMString`, so a *missing* argument
/// (arity short) is a `TypeError` before any backend access — `open()` /
/// `deleteDatabase()` must not silently create / target a database literally
/// named `"undefined"`.  An *explicit* `undefined` is a supplied argument and
/// still converts normally via ToString → `"undefined"`.
fn arg_name(
    ctx: &mut NativeContext<'_>,
    args: &[JsValue],
    method: &str,
) -> Result<String, VmError> {
    let value = value::require_arg(args, 0, "IDBFactory", method, 1)?;
    let sid = ctx.to_string_val(value)?;
    Ok(ctx.get_utf8(sid))
}

/// Stage a cross-context version-change request on the `HostData` FIFO
/// (S5-6a B6 — IndexedDB-3 §4.2, dfn *fire a version change event*): this
/// VM cannot reach other contexts' open connections, so the shell drains
/// the queue (`HostDriver::take_pending_idb_versionchange_requests`),
/// broadcasts, and each receiving engine fires via
/// `deliver_idb_versionchange` (the receive half of the wire).  The two
/// callers are an upgrade that has begun (`new_version = Some`) and a deletion
/// (`new_version = None`).
///
/// `#11-idb-connection-queue`
/// VM defect: §5.1 steps 10.1 to 10.5 send `versionchange` and wait for the
/// other connections to close before the upgrade.  Here the upgrade begins
/// first and waits for none of them, and this VM's own connections get no
/// event.
pub(super) fn enqueue_versionchange(
    vm: &mut VmInner,
    request_id: ObjectId,
    db_name: &str,
    old_version: u64,
    new_version: Option<u64>,
) {
    let Some(origin) = vm
        .idb_request_states
        .get(&request_id)
        .and_then(|st| st.open_origin.clone())
    else {
        return;
    };
    if let Some(host) = vm.host_data.as_deref_mut() {
        host.enqueue_idb_versionchange_request(elidex_script_session::IdbVersionChangeRequest {
            origin,
            // The request's `ObjectId` value = the shell IPC correlation key
            // (echoed back to unblock the opener). Minted here; the identity is
            // gone by drain time.
            request_id: u64::from(request_id.0),
            db_name: db_name.to_string(),
            old_version,
            new_version,
        });
    }
}

/// `indexedDB.open(name, version?)` → `IDBOpenDBRequest` (W3C IDB §4.3 /
/// §5.1).
pub(crate) fn native_idb_open(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_idb_factory_this(ctx, this, "open")?;
    let name = arg_name(ctx, args, "open")?;
    // WebIDL `[EnforceRange] unsigned long long version`: ToNumber, reject
    // non-finite + out-of-[0, 2^64-1] with TypeError (no silent `as u64`
    // saturation), then truncate toward zero (a fractional version is NOT a
    // TypeError — it truncates).  §4.3 open step 1 then rejects version 0.
    let version = match args.get(1).copied() {
        None | Some(JsValue::Undefined) => None,
        Some(v) => {
            let n = ctx.to_number(v)?;
            let truncated = n.trunc();
            // Reject `>= 2^64` (NOT `> u64::MAX as f64`: `u64::MAX as f64`
            // rounds UP to 2^64, so a strict `>` would let exactly 2^64 — and
            // values rounding to it — saturate through).  `2^64` is exactly
            // representable in f64, so `< 2^64` is the precise upper bound and
            // every accepted `truncated` fits a `u64`.
            if !n.is_finite() || truncated < 0.0 || truncated >= 2.0_f64.powi(64) {
                return Err(VmError::type_error(
                    "IDBFactory.open: version is out of range for unsigned long long",
                ));
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let v = truncated as u64;
            if v == 0 {
                return Err(VmError::type_error(
                    "IDBFactory.open: version must not be 0",
                ));
            }
            Some(v)
        }
    };
    queue_open_request(ctx, OpenStepKind::Open { name, version })
}

/// A new open request (§2.8.1), last in line for its name (§5.1 and §5.3 steps
/// 1 and 2).
fn queue_open_request(ctx: &mut NativeContext<'_>, kind: OpenStepKind) -> Result<JsValue, VmError> {
    let backend = ctx.vm.require_idb_backend()?;
    let request_id = request::create_request(ctx.vm, None, None, true);
    // IndexedDB is partitioned by origin, and so is the broadcast of a
    // `versionchange`.  This is the key localStorage broadcasts under: an opaque
    // document keeps its per-VM sentinel, not a `"null"` that unrelated opaque
    // documents would share.
    let origin = ctx.vm.storage_origin_key();
    if let Some(st) = ctx.vm.idb_request_states.get_mut(&request_id) {
        st.open_origin = Some(origin);
        st.open_step = Some(OpenStepEntry {
            queue_seq: backend.next_occupant_seq(),
            kind,
            stage: OpenStepStage::Queued,
        });
        ctx.vm.idb_may_have_open_steps = true;
    }
    ctx.vm.idb_schedule();
    Ok(JsValue::Object(request_id))
}

/// Decide the open request `request_id`, which is the first for its name
/// (§5.1 steps 4 to 10, §5.3 step 4).  Reads the backend, so it need not wait
/// for the transaction that holds it: no other transaction, and no other name's
/// upgrade, writes what this reads.
///
/// `#11-idb-connection-queue` VM defect: §5.1 steps 10.1 to 10.5 are skipped
/// (see [`enqueue_versionchange`]).
///
/// An open comes to a result, delivered in a task, or to an upgrade
/// transaction.  A deletion of a database that exists goes on to wait for the
/// backend.
pub(super) fn decide_open_head(vm: &mut VmInner, backend: &IdbBackend, request_id: ObjectId) {
    // Without `open_step` nothing else keeps the request until its delivery is
    // queued, or a transaction refers to it.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(request_id));
    let vm = &mut *scope;
    let Some(step) = take_open_step(vm, request_id) else {
        return;
    };
    let outcome = match &step.kind {
        OpenStepKind::Open { name, version } => {
            match elidex_indexeddb::database::decide_open(backend, name, *version) {
                Ok(IdbOpenResult::Success(handle)) => {
                    let db = database::create_database_wrapper(vm, handle.name(), handle.version());
                    Ok(JsValue::Object(db))
                }
                Ok(IdbOpenResult::UpgradeNeeded {
                    handle,
                    old_version,
                }) => {
                    let db = database::create_database_wrapper(vm, handle.name(), handle.version());
                    vm.stack.push(JsValue::Object(db));
                    // The request shows neither the connection nor the
                    // transaction until `upgradeneeded` (§5.7 step 10).
                    let seq = backend.next_occupant_seq();
                    create_upgrade_transaction(vm, db, request_id, handle, old_version, seq);
                    return;
                }
                Err(e) => Err(e),
            }
        }
        OpenStepKind::Delete { name } => {
            match elidex_indexeddb::database::database_version(backend, name) {
                Ok(None) => Ok(JsValue::Undefined),
                Ok(Some(_)) => {
                    let stage = OpenStepStage::AwaitingBackend {
                        seq: backend.next_occupant_seq(),
                    };
                    if let Some(st) = vm.idb_request_states.get_mut(&request_id) {
                        st.open_step = Some(OpenStepEntry { stage, ..step });
                    }
                    return;
                }
                Err(e) => Err(e),
            }
        }
    };
    stage_open_outcome(vm, request_id, outcome);
}

fn take_open_step(vm: &mut VmInner, request_id: ObjectId) -> Option<OpenStepEntry> {
    vm.idb_request_states.get_mut(&request_id)?.open_step.take()
}

/// Queue the delivery of an open request's result (§4.3 `open()` step 5.3,
/// `deleteDatabase()` step 4.3).
fn stage_open_outcome(
    vm: &mut VmInner,
    request_id: ObjectId,
    outcome: Result<JsValue, BackendError>,
) {
    let outcome = match outcome {
        Ok(v) => DeferredOutcome::Success(v),
        Err(e) => DeferredOutcome::Error(value::backend_error_to_dom_exception(vm, &e)),
    };
    request::stage_outcome(vm, request_id, outcome);
}

/// Run the deletion that `request_id` reserved the backend for
/// (`PendingTask::IdbDeleteStep`, §5.3 steps 10 to 12).  Does nothing if the
/// request is gone or no longer waits (unbind, backend swap).
pub(crate) fn dispatch_idb_delete_step(vm: &mut VmInner, request_id: ObjectId) {
    let Some(backend) = vm.idb_backend.clone() else {
        return;
    };
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(request_id));
    let vm = &mut *scope;
    let Some(step) = take_open_step(vm, request_id) else {
        return;
    };
    let outcome = delete_database(vm, &backend, request_id, step.kind.name());
    stage_open_outcome(vm, request_id, outcome.map(|()| JsValue::Undefined));
}

/// Delete the database and tell other contexts.  The caller holds the backend.
pub(super) fn delete_database(
    vm: &mut VmInner,
    backend: &IdbBackend,
    request_id: ObjectId,
    name: &str,
) -> Result<(), BackendError> {
    let old_version = elidex_indexeddb::database::delete_step(backend, name)?;
    // §5.3 step 4 ends before the `versionchange` of step 6 when there is no
    // database, which has the version 0 here.
    // #11-idb-connection-queue
    // VM defect: a database at version 0 is not announced either.
    if old_version > 0 {
        enqueue_versionchange(vm, request_id, name, old_version, None);
    }
    Ok(())
}

/// `indexedDB.cmp(first, second)` → `-1` / `0` / `1` (§4.3).  Compares two
/// keys by the W3C key ordering (delegated to the backend `IdbKey: Ord`);
/// an invalid key throws `DataError`.
pub(crate) fn native_idb_cmp(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_idb_factory_this(ctx, this, "cmp")?;
    let first = value::require_arg(args, 0, "IDBFactory", "cmp", 2)?;
    let second = value::require_arg(args, 1, "IDBFactory", "cmp", 2)?;
    let a = value::js_to_idb_key(ctx, first)?;
    let b = value::js_to_idb_key(ctx, second)?;
    let n = match a.cmp(&b) {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => 0.0,
        std::cmp::Ordering::Greater => 1.0,
    };
    Ok(JsValue::Number(n))
}

/// `indexedDB.deleteDatabase(name)` → `IDBOpenDBRequest` (§4.3 / §5.3).
/// `#11-idb-connection-queue`
/// VM defect: this VM's own connections to the database get no `versionchange`,
/// and the deletion does not wait for them to close (§5.3 steps 5 to 9).
pub(crate) fn native_idb_delete_database(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_idb_factory_this(ctx, this, "deleteDatabase")?;
    let name = arg_name(ctx, args, "deleteDatabase")?;
    queue_open_request(ctx, OpenStepKind::Delete { name })
}

/// `indexedDB.databases()` → `Promise<sequence<IDBDatabaseInfo>>` (§4.3).
/// Resolves synchronously (the SQLite listing is immediate) with an array
/// of `{ name, version }` records.
pub(crate) fn native_idb_databases(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_idb_factory_this(ctx, this, "databases")?;
    // Backend-unavailable is surfaced as an error here too (a thrown
    // `TypeError`), identical to `open` / `deleteDatabase` and every other
    // entry point — resolving with an empty list would make a storage-init
    // failure indistinguishable from "no databases".
    let backend = ctx.vm.require_idb_backend()?;
    let promise = create_promise(ctx.vm);
    match elidex_indexeddb::database::list_databases(&backend) {
        Ok(list) => {
            let infos: Vec<JsValue> = list
                .iter()
                .map(|(name, version)| build_db_info(ctx.vm, name, *version))
                .collect();
            let arr = ctx.vm.create_array_object(infos);
            let _ = settle_promise(ctx.vm, promise, false, JsValue::Object(arr));
        }
        Err(e) => {
            let exc = value::backend_error_to_dom_exception(ctx.vm, &e);
            let _ = settle_promise(ctx.vm, promise, true, JsValue::Object(exc));
        }
    }
    Ok(JsValue::Object(promise))
}

/// Build an `IDBDatabaseInfo` (`{ name, version }`) plain object.
fn build_db_info(vm: &mut VmInner, name: &str, version: u64) -> JsValue {
    let id = vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.object_prototype,
        extensible: true,
    });
    let name_sid = vm.strings.intern(name);
    let name_key = vm.well_known.name;
    vm.define_shaped_property(
        id,
        PropertyKey::String(name_key),
        PropertyValue::Data(JsValue::String(name_sid)),
        PropertyAttrs::DATA,
    );
    let version_key = vm.strings.intern("version");
    #[allow(clippy::cast_precision_loss)]
    vm.define_shaped_property(
        id,
        PropertyKey::String(version_key),
        PropertyValue::Data(JsValue::Number(version as f64)),
        PropertyAttrs::DATA,
    );
    JsValue::Object(id)
}

/// Allocate the upgrade `IDBTransaction` (mode `versionchange`, §5.7).
/// Inactive from creation (§5.7 step 5); [`dispatch_idb_upgrade`] makes it
/// active for the `upgradeneeded` dispatch.  It waits its turn for the backend
/// like any other.
fn create_upgrade_transaction(
    vm: &mut VmInner,
    db: ObjectId,
    open_req: ObjectId,
    handle: elidex_indexeddb::IdbDatabaseHandle,
    old_version: u64,
    seq: u64,
) {
    let id = vm.alloc_object(Object {
        kind: ObjectKind::IdbTransaction,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.idb_transaction_prototype,
        extensible: true,
    });
    let waiting = IdbTransactionState::new_active(
        elidex_indexeddb::IdbTransactionMode::VersionChange,
        db,
        handle.name(),
        Vec::new(),
        seq,
    );
    vm.idb_transaction_states.insert(
        id,
        IdbTransactionState {
            state: IdbTxnState::Inactive,
            upgrade_request: Some(open_req),
            upgrade_handle: Some(handle),
            upgrade_old_version: old_version,
            ..waiting
        },
    );
    // Back-ref so `createObjectStore` / `deleteObjectStore` on the
    // IDBDatabase can reach the active upgrade transaction (§5.7).
    if let Some(dbs) = vm.idb_database_states.get_mut(&db) {
        dbs.upgrade_txn = Some(id);
    }
}

/// Drain step for
/// [`PendingTask::IdbUpgrade`](super::super::pending_tasks::PendingTask::IdbUpgrade) (§5.7 step 10): give the open
/// request its connection and upgrade transaction, fire `upgradeneeded` at
/// it, then run the transaction's post-dispatch lifecycle (set inactive →
/// commit if its request list is empty).  The COMMIT makes the new version
/// durable; its deferred task fires the open request's `success`.
///
/// Does nothing if the transaction is gone (unbind, backend swap) or
/// finished.
pub(crate) fn dispatch_idb_upgrade(vm: &mut VmInner, txn_id: ObjectId) {
    let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
        return;
    };
    if st.state == IdbTxnState::Finished {
        return;
    }
    let (Some(request_id), Some(db), Some(handle)) =
        (st.upgrade_request, st.db, &st.upgrade_handle)
    else {
        return;
    };
    let (old_version, new_version) = (st.upgrade_old_version, handle.version());
    // §5.7 step 10.4: set the transaction active.
    st.state = IdbTxnState::Active;
    // §5.7 steps 10.1 to 10.3: the request's result, transaction and done
    // flag, so that all three are readable inside the handler.
    if let Some(rs) = vm.idb_request_states.get_mut(&request_id) {
        rs.result = JsValue::Object(db);
        rs.transaction = Some(txn_id);
        rs.ready_state = super::IdbReadyState::Done;
    }
    let upgradeneeded_sid = vm.well_known.upgradeneeded;
    let mut ctx = NativeContext::new_call(vm);
    let res = fire_version_change_event(
        &mut ctx,
        request_id,
        upgradeneeded_sid,
        old_version,
        Some(new_version),
    );
    // §5.7 step 10.6: only if the transaction is still active.
    request::run_post_dispatch(&mut ctx, txn_id, &res, None);
}
