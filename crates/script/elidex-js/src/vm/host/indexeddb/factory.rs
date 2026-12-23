//! IDBFactory — the `indexedDB` global (W3C IndexedDB §4.3) + the
//! database open / upgrade orchestration (§5.1 / §5.7).
//!
//! `open` / `deleteDatabase` return an `IDBOpenDBRequest` immediately and
//! queue result delivery in their respective §4.3 algorithms (open step 5.3
//! and deleteDatabase step 4.3). `databases` returns a Promise and `cmp` compares keys.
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
use super::super::pending_tasks::PendingTask;
use super::{
    database, fire_version_change_event, request, value, DeferredOutcome, IdbTransactionState,
    IdbTxnState,
};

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
/// callers are the spec's two fire sites: an open needing an upgrade
/// (`new_version = Some`) and `deleteDatabase` (`new_version = None`).
fn enqueue_versionchange(
    vm: &mut VmInner,
    request_id: ObjectId,
    db_name: &str,
    old_version: u64,
    new_version: Option<u64>,
) {
    // The owning storage-key origin, captured HERE at enqueue (IndexedDB is
    // origin-partitioned; the shell routes `versionchange` to same-origin
    // contexts only). Uses the shared `storage_origin_key` derivation (the same
    // key localStorage broadcasts under) — an opaque document keeps its
    // identity-preserving per-VM sentinel, NOT a lossy `"null"` that would
    // collapse distinct opaque origins and cross-broadcast between unrelated
    // sandboxed/`data:` contexts. Inferring the origin at drain would also
    // mislocate it across a navigation or a sandbox/opaque override.
    let origin = vm.storage_origin_key();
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
/// §5.1).  Synchronous backend probe; result (or upgrade) delivered async.
#[allow(clippy::too_many_lines)] // the §5.1 Success/UpgradeNeeded/Error branch set is one coherent algorithm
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
    let backend = ctx.vm.require_idb_backend()?;
    let req = request::create_request(ctx.vm, None, None, true);
    match elidex_indexeddb::database::open_database(&backend, &name, version) {
        Ok(elidex_indexeddb::IdbOpenResult::Success(handle)) => {
            let db = database::create_database_wrapper(ctx.vm, handle.name(), handle.version());
            request::stage_outcome(
                ctx.vm,
                None,
                None,
                DeferredOutcome::Success(JsValue::Object(db)),
                Some(req),
            );
        }
        Ok(elidex_indexeddb::IdbOpenResult::UpgradeNeeded {
            handle,
            old_version,
            new_version,
        }) => {
            let db = database::create_database_wrapper(ctx.vm, handle.name(), handle.version());
            match elidex_indexeddb::IdbTransaction::begin(
                backend.conn(),
                &name,
                Vec::new(),
                elidex_indexeddb::IdbTransactionMode::VersionChange,
            ) {
                Ok(vtxn) => {
                    // First fire site: an open that needs an upgrade must
                    // fire `versionchange` at OTHER contexts' open
                    // connections (see [`enqueue_versionchange`]).  Enqueued
                    // only AFTER the upgrade transaction actually began — a
                    // failed begin rolls the upgrade back (`abort_upgrade`,
                    // the Err arm), and a broadcast for an upgrade that
                    // never happened must not stay queued.
                    enqueue_versionchange(ctx.vm, req, &name, old_version, Some(new_version));
                    // The request shows neither the connection nor the
                    // transaction until the queued task (§5.7 step 10).
                    let txn_id = create_upgrade_transaction(
                        ctx.vm,
                        db,
                        &name,
                        vtxn,
                        req,
                        handle,
                        old_version,
                    );
                    ctx.vm.queue_task(PendingTask::IdbUpgrade {
                        txn_id,
                        old_version,
                        new_version,
                    });
                }
                Err(e) => {
                    // `open_database` already wrote the bumped version (or
                    // created the database); if starting the versionchange
                    // transaction fails (e.g. another transaction is open on
                    // the single connection), roll that metadata back to
                    // `old_version` so the failed open does not leave the
                    // database at the requested version (§5.8 abort-upgrade
                    // version reset).
                    let _ =
                        elidex_indexeddb::database::abort_upgrade(&backend, &handle, old_version);
                    let exc = value::backend_error_to_dom_exception(ctx.vm, &e);
                    request::stage_outcome(
                        ctx.vm,
                        None,
                        None,
                        DeferredOutcome::Error(exc),
                        Some(req),
                    );
                }
            }
        }
        Err(e) => {
            let exc = value::backend_error_to_dom_exception(ctx.vm, &e);
            request::stage_outcome(ctx.vm, None, None, DeferredOutcome::Error(exc), Some(req));
        }
    }
    Ok(JsValue::Object(req))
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
/// Cross-connection `versionchange` / `blocked` fan-out is deferred to
/// `#11-idb-connection-queue` (single-VM scope = no other connections).
pub(crate) fn native_idb_delete_database(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    require_idb_factory_this(ctx, this, "deleteDatabase")?;
    let name = arg_name(ctx, args, "deleteDatabase")?;
    let backend = ctx.vm.require_idb_backend()?;
    let req = request::create_request(ctx.vm, None, None, true);
    match elidex_indexeddb::database::delete_database(&backend, &name) {
        Ok(old_version) => {
            // Second fire site (the open-upgrade branch's twin): a deletion
            // fires `versionchange` with newVersion = null (IndexedDB-3 §5.3
            // *delete a database* step 6).  Existence-gated: step 4 returns
            // 0 for a nonexistent database BEFORE the step-6 fire, so
            // deleting nothing broadcasts nothing (`old_version == 0` ⇔
            // absent — spec-correct where boa enqueued unconditionally).
            if old_version > 0 {
                enqueue_versionchange(ctx.vm, req, &name, old_version, None);
            }
            request::stage_outcome(
                ctx.vm,
                None,
                None,
                DeferredOutcome::Success(JsValue::Undefined),
                Some(req),
            );
        }
        Err(e) => {
            let exc = value::backend_error_to_dom_exception(ctx.vm, &e);
            request::stage_outcome(ctx.vm, None, None, DeferredOutcome::Error(exc), Some(req));
        }
    }
    Ok(JsValue::Object(req))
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
/// active for the `upgradeneeded` dispatch.
fn create_upgrade_transaction(
    vm: &mut VmInner,
    db: ObjectId,
    db_name: &str,
    vtxn: elidex_indexeddb::IdbTransaction,
    open_req: ObjectId,
    handle: elidex_indexeddb::IdbDatabaseHandle,
    old_version: u64,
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
            state: IdbTxnState::Inactive,
            upgrade_request: Some(open_req),
            upgrade_handle: Some(handle),
            upgrade_old_version: old_version,
            ..IdbTransactionState::new_active(
                elidex_indexeddb::IdbTransactionMode::VersionChange,
                db,
                db_name,
                Vec::new(),
                vtxn,
            )
        },
    );
    // Back-ref so `createObjectStore` / `deleteObjectStore` on the
    // IDBDatabase can reach the active upgrade transaction (§5.7).
    if let Some(dbs) = vm.idb_database_states.get_mut(&db) {
        dbs.upgrade_txn = Some(id);
    }
    id
}

/// Drain step for [`PendingTask::IdbUpgrade`] (§5.7 step 10): give the open
/// request its connection and upgrade transaction, fire `upgradeneeded` at
/// it, then run the transaction's post-dispatch lifecycle (set inactive →
/// commit if its request list is empty).  The commit's deferred task
/// finalizes the version bump + fires the open request's `success`.
///
/// Does nothing if the transaction is gone (unbind, backend swap) or
/// finished.
pub(crate) fn dispatch_idb_upgrade(
    vm: &mut VmInner,
    txn_id: ObjectId,
    old_version: u64,
    new_version: u64,
) {
    let Some(st) = vm.idb_transaction_states.get_mut(&txn_id) else {
        return;
    };
    if st.state == IdbTxnState::Finished {
        return;
    }
    let (Some(request_id), Some(db)) = (st.upgrade_request, st.db) else {
        return;
    };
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
