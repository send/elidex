//! IDBObjectStore record operations (W3C IndexedDB §4.5 / §6.1–§6.6).
//!
//! Each method brand-checks the receiver, validates the owning
//! transaction's state (§2.7.1 `TransactionInactiveError` /
//! `ReadOnlyError`), marshals the key / value, builds the backend operation
//! as an owned `RequestOperation`, and hands it to `request::issue`
//! (§5.6) — the result is delivered via a database task, never inline.
//!
//! `createIndex` / `deleteIndex` / `index` (→ [`super::index`]) and
//! `openCursor` / `openKeyCursor` (→ [`super::cursor`]) live here too (D-20b);
//! they delegate the index-handle / cursor algorithms to those modules.

#![cfg(feature = "engine")]

use super::super::super::shape;
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, VmError,
};
use super::super::super::VmInner;
use super::value::{self, JsCloneValue, Query};
use super::{cursor, index, request, txn, IdbTxnState};
use crate::lexer::{is_id_continue, is_id_start};
use elidex_indexeddb::key_path::{could_inject, extract_key, storage_can_inject, KeyPath};
use elidex_indexeddb::ops::KeyPathReading;
use elidex_indexeddb::{RecordSource, RequestOperation};

/// Allocate an `IDBObjectStore` wrapper bound to `txn` (§4.5).
pub(crate) fn create_object_store_wrapper(
    vm: &mut VmInner,
    db_name: &str,
    store_name: &str,
    txn: ObjectId,
) -> ObjectId {
    let id = vm.alloc_object(Object {
        kind: ObjectKind::IdbObjectStore,
        storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
        prototype: vm.idb_object_store_prototype,
        extensible: true,
    });
    vm.idb_object_store_states.insert(
        id,
        super::IdbObjectStoreState {
            db_name: db_name.to_string(),
            store_name: store_name.to_string(),
            transaction: Some(txn),
            ..Default::default()
        },
    );
    id
}

/// Brand-check that `this` is an `IDBObjectStore`.
fn require_store_this(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<ObjectId, VmError> {
    if let JsValue::Object(id) = this {
        if matches!(ctx.vm.get_object(id).kind, ObjectKind::IdbObjectStore) {
            return Ok(id);
        }
    }
    Err(VmError::type_error(format!(
        "IDBObjectStore.prototype.{method} called on non-IDBObjectStore"
    )))
}

/// `(db_name, store_name, transaction_id)` for a store wrapper.
fn store_ctx(
    ctx: &NativeContext<'_>,
    store_id: ObjectId,
) -> Result<(String, String, ObjectId), VmError> {
    let st = ctx
        .vm
        .idb_object_store_states
        .get(&store_id)
        .ok_or_else(|| VmError::type_error("IDBObjectStore state missing"))?;
    let txn = st
        .transaction
        .ok_or_else(|| VmError::type_error("IDBObjectStore has no transaction"))?;
    Ok((st.db_name.clone(), st.store_name.clone(), txn))
}

/// §2.7.1: requests may only be issued while the transaction is `Active`.
/// Shared across `IDBObjectStore` / `IDBIndex` / `IDBCursor`, so the message is
/// interface-agnostic (only the operation name) — the spec-meaningful part is
/// the `TransactionInactiveError` DOMException name.
pub(super) fn require_active(
    ctx: &mut NativeContext<'_>,
    txn: ObjectId,
    method: &str,
) -> Result<(), VmError> {
    let active = matches!(
        ctx.vm.idb_transaction_states.get(&txn).map(|s| s.state),
        Some(IdbTxnState::Active)
    );
    if active {
        Ok(())
    } else {
        Err(value::dom_exc(
            ctx,
            "TransactionInactiveError",
            format!("the transaction is not active (operation '{method}')"),
        ))
    }
}

/// §4.5: write operations require a `readwrite` / `versionchange` mode.
/// Shared across `IDBObjectStore` / `IDBCursor`, so the message is
/// interface-agnostic (only the operation name); the `ReadOnlyError`
/// DOMException name is the spec-meaningful part.
pub(super) fn require_writable(
    ctx: &mut NativeContext<'_>,
    txn: ObjectId,
    method: &str,
) -> Result<(), VmError> {
    let writable = matches!(
        ctx.vm.idb_transaction_states.get(&txn).map(|s| s.mode),
        Some(
            elidex_indexeddb::IdbTransactionMode::ReadWrite
                | elidex_indexeddb::IdbTransactionMode::VersionChange
        )
    );
    if writable {
        Ok(())
    } else {
        Err(value::dom_exc(
            ctx,
            "ReadOnlyError",
            format!("the transaction is read-only (operation '{method}')"),
        ))
    }
}

/// §5.11 clone with the transaction-inactive guard: the transaction is set
/// inactive for the duration of the structured clone so script that the clone
/// step can run (a getter) cannot issue a request against it.  The caller holds
/// a stack scope for the clone ([`value::clone_for_storage`]).
pub(super) fn clone_value_guarded(
    ctx: &mut NativeContext<'_>,
    txn: ObjectId,
    value: JsValue,
) -> Result<JsValue, VmError> {
    let prev = ctx.vm.idb_transaction_states.get(&txn).map(|s| s.state);
    if let Some(s) = ctx.vm.idb_transaction_states.get_mut(&txn) {
        s.state = IdbTxnState::Inactive;
    }
    let result = value::clone_for_storage(ctx.vm, value);
    // Restore the pre-clone state ONLY if the clone left the txn inactive
    // (i.e. untouched). A getter that called
    // `txn.abort()` while inactive already moved the txn to Finished and rolled
    // back its backend handle — blindly restoring `prev` would resurrect a
    // dead transaction.  The caller re-checks `require_active` after this.
    if let Some(p) = prev {
        if let Some(s) = ctx.vm.idb_transaction_states.get_mut(&txn) {
            if s.state == IdbTxnState::Inactive {
                s.state = p;
            }
        }
    }
    result
}

// ---------------------------------------------------------------------------
// Readonly accessors (W3C IDB §4.5).  Metadata is read on demand from the
// backend so it never drifts from the schema (plan §2.3).
// ---------------------------------------------------------------------------

/// `(db_name, store_name)` for a store wrapper accessor.
fn store_meta_ctx(
    ctx: &NativeContext<'_>,
    store_id: ObjectId,
) -> Result<(String, String), VmError> {
    let st = ctx
        .vm
        .idb_object_store_states
        .get(&store_id)
        .ok_or_else(|| VmError::type_error("IDBObjectStore state missing"))?;
    Ok((st.db_name.clone(), st.store_name.clone()))
}

/// `store.name` (§4.5).
pub(crate) fn native_os_get_name(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_store_this(ctx, this, "name")?;
    let (_, store) = store_meta_ctx(ctx, id)?;
    Ok(JsValue::String(ctx.vm.strings.intern(&store)))
}

/// `store.keyPath` (§4.5) — the key path string, or `null` for an
/// out-of-line-key store.  (Array key paths are not yet supported, plan §1.)
pub(crate) fn native_os_get_key_path(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_store_this(ctx, this, "keyPath")?;
    let (db, store) = store_meta_ctx(ctx, id)?;
    let backend = ctx.vm.require_idb_backend()?;
    let (key_path, _) = backend
        .get_store_meta(&db, &store)
        .map_err(|e| value::backend_error_as_throw(ctx, &e))?;
    Ok(key_path.map_or(JsValue::Null, |kp| {
        JsValue::String(ctx.vm.strings.intern(&kp))
    }))
}

/// `store.autoIncrement` (§4.5).
pub(crate) fn native_os_get_auto_increment(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_store_this(ctx, this, "autoIncrement")?;
    let (db, store) = store_meta_ctx(ctx, id)?;
    let backend = ctx.vm.require_idb_backend()?;
    let (_, auto_increment) = backend
        .get_store_meta(&db, &store)
        .map_err(|e| value::backend_error_as_throw(ctx, &e))?;
    Ok(JsValue::Boolean(auto_increment))
}

/// `store.indexNames` (§4.5).  Sorted `Array<string>` (no `DOMStringList`).
pub(crate) fn native_os_get_index_names(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_store_this(ctx, this, "indexNames")?;
    let (db, store) = store_meta_ctx(ctx, id)?;
    let backend = ctx.vm.require_idb_backend()?;
    let mut names = backend.list_index_names(&db, &store).unwrap_or_default();
    names.sort();
    let elems: Vec<JsValue> = names
        .iter()
        .map(|n| JsValue::String(ctx.vm.strings.intern(n)))
        .collect();
    Ok(JsValue::Object(ctx.vm.create_array_object(elems)))
}

/// `store.transaction` → the owning `IDBTransaction` (§4.5).
pub(crate) fn native_os_get_transaction(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let id = require_store_this(ctx, this, "transaction")?;
    let txn = ctx
        .vm
        .idb_object_store_states
        .get(&id)
        .and_then(|s| s.transaction);
    Ok(txn.map_or(JsValue::Null, JsValue::Object))
}

/// Shared `add` / `put` (§4.5 add or put; the record itself is stored by §6.1
/// store a record).  `is_add` rejects duplicate keys with `ConstraintError`;
/// `put` overwrites.
fn add_or_put(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    is_add: bool,
) -> Result<JsValue, VmError> {
    let method = if is_add { "add" } else { "put" };
    let store_id = require_store_this(ctx, this, method)?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, method)?;
    require_writable(ctx, txn, method)?;
    // WebIDL: the value argument is required (the key, arg 1, is optional) —
    // a missing value is a TypeError, not an `undefined` value to clone.
    value::require_arg(args, 0, "IDBObjectStore", method, 1)?;
    let key_arg = args.get(1).copied().filter(|k| *k != JsValue::Undefined);
    // §4.5 add or put steps 6-7: the `DataError`s that need neither the key's
    // value nor the clone come first, so a refused add()/put() runs no getter.
    let backend = ctx.vm.require_idb_backend()?;
    let (key_path, auto_increment) = backend
        .get_store_meta(&db, &store)
        .map_err(|e| value::backend_error_as_throw(ctx, &e))?;
    elidex_indexeddb::ops::check_put_key_pre(
        key_path.as_deref(),
        auto_increment,
        key_arg.is_some(),
    )
    .map_err(|e| value::backend_error_as_throw(ctx, &e))?;
    // Step 8: convert the key.
    let key = key_arg.map(|k| value::js_to_idb_key(ctx, k)).transpose()?;
    // An indexed key getter can abort the transaction before cloning.
    require_active(ctx, txn, method)?;
    // Step 10: clone the value (txn inactive during the clone, §5.11).  The
    // scope keeps the clone alive until it is stored.
    let mut roots = ctx.vm.push_stack_scope();
    let ctx = &mut NativeContext::new_call(&mut roots);
    let value = args.first().copied().unwrap_or(JsValue::Undefined);
    let clone = clone_value_guarded(ctx, txn, value)?;
    // The clone may have run user JS that aborted / finished the txn; the
    // transaction must still be active to take the write.
    require_active(ctx, txn, method)?;
    // The store's metadata is read AGAIN: the clone can run script (a
    // getter), and `deleteDatabase` deletes at once on the same
    // backend today (VM-defined: the spec's delete waits for the connection,
    // §5.3; plan C-3 removes this route), so the metadata read before the
    // clone may be gone or changed.  A failed read wins over any key check and
    // is delivered as the request's error (as the write would have failed
    // when run); its uncancelled error event aborts the transaction, which
    // also rolls back the deletion that caused it.
    let (key_path, auto_increment) = match backend.get_store_meta(&db, &store) {
        Ok(meta) => meta,
        Err(e) => {
            return Ok(JsValue::Object(request::failed_request(
                ctx,
                Some(store_id),
                Some(txn),
                &e,
            )));
        }
    };
    // Step 11, on the clone: an invalid in-line key, or one the value can
    // neither supply nor take from the generator, is a DataError thrown
    // SYNCHRONOUSLY, before the request exists, decided on that fresh metadata
    // (which also re-runs steps 6-7).  Only operational failures
    // (`ConstraintError` duplicate key, backend errors) are delivered through
    // the request.
    let checked = elidex_indexeddb::ops::check_put_key_post(
        key_path.as_deref(),
        auto_increment,
        key,
        |path| {
            let reader = &mut JsCloneValue(ctx.vm);
            KeyPathReading {
                key: extract_key(reader, clone, &KeyPath::String(path.to_owned()), false),
                could_inject: could_inject(reader, clone, path),
                storage_can_inject: storage_can_inject(reader, clone, path),
            }
        },
    )
    .map_err(|e| value::backend_error_as_throw(ctx, &e))?;
    // The storage form's own limits (VM-defined) come after the spec's steps.
    let json = value::clone_to_json(ctx, clone)?;
    let record = checked.into_record(json).ok_or_else(|| {
        value::reject_unstorable(
            ctx,
            "a Date or binary key, or a generated key in an Array or primitive wrapper",
        )
    })?;
    let op = if is_add {
        RequestOperation::Add {
            db_name: db,
            store_name: store,
            record,
        }
    } else {
        RequestOperation::Put {
            db_name: db,
            store_name: store,
            record,
        }
    };
    request::issue(ctx, store_id, txn, &op)
}

pub(crate) fn native_os_add(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    add_or_put(ctx, this, args, true)
}

pub(crate) fn native_os_put(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    add_or_put(ctx, this, args, false)
}

/// `get(query)` (§6.2): single-key → first matching record; range → first
/// record in range.
pub(crate) fn native_os_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "get")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "get")?;
    let arg = value::require_arg(args, 0, "IDBObjectStore", "get", 1)?;
    let query = value::js_to_query(ctx, arg)?;
    let op = RequestOperation::Get {
        source: RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        query,
    };
    request::issue(ctx, store_id, txn, &op)
}

/// `getKey(query)` (§6.2): the primary key of the first matching record.
pub(crate) fn native_os_get_key(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "getKey")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "getKey")?;
    let arg = value::require_arg(args, 0, "IDBObjectStore", "getKey", 1)?;
    let query = value::js_to_query(ctx, arg)?;
    let op = RequestOperation::GetKey {
        source: RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        query,
    };
    request::issue(ctx, store_id, txn, &op)
}

/// Optional range argument for `getAll` / `getAllKeys` / `count`.
pub(super) fn optional_range(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
) -> Result<Option<elidex_indexeddb::IdbKeyRange>, VmError> {
    match arg {
        // §4.5: the `query` arg is optional — OMITTED or an explicit `undefined`
        // means "no query" (all records).  A supplied `null` is a value, not an
        // omission: it goes through key conversion and fails with `DataError`
        // (so `store.getAll(null)` throws, not returns everything).
        None | Some(JsValue::Undefined) => Ok(None),
        Some(v) => match value::js_to_query(ctx, v)? {
            Query::Range(r) => Ok(Some(r)),
            Query::Key(k) => Ok(Some(elidex_indexeddb::IdbKeyRange::only(k))),
        },
    }
}

/// Optional `count` argument for `getAll` / `getAllKeys` (§4.5).  The WebIDL
/// type is `unsigned long` (ECMAScript ToUint32 — so a negative argument wraps
/// rather than meaning "none"), and §6.2 step 1 maps a count of `0` (or an
/// absent argument) to infinity, i.e. "all records" → no backend `LIMIT`.
pub(super) fn optional_count(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
) -> Result<Option<u32>, VmError> {
    match arg {
        None | Some(JsValue::Undefined) => Ok(None),
        Some(v) => {
            let n = super::super::super::coerce::to_uint32(ctx.vm, v)?;
            Ok(if n == 0 { None } else { Some(n) })
        }
    }
}

pub(crate) fn native_os_get_all(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "getAll")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "getAll")?;
    let range = optional_range(ctx, args.first().copied())?;
    let count = optional_count(ctx, args.get(1).copied())?;
    let op = RequestOperation::GetAll {
        source: RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        range,
        count,
    };
    request::issue(ctx, store_id, txn, &op)
}

pub(crate) fn native_os_get_all_keys(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "getAllKeys")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "getAllKeys")?;
    let range = optional_range(ctx, args.first().copied())?;
    let count = optional_count(ctx, args.get(1).copied())?;
    let op = RequestOperation::GetAllKeys {
        source: RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        range,
        count,
    };
    request::issue(ctx, store_id, txn, &op)
}

/// `delete(query)` (§6.4): key or range.
pub(crate) fn native_os_delete(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "delete")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "delete")?;
    require_writable(ctx, txn, "delete")?;
    let arg = value::require_arg(args, 0, "IDBObjectStore", "delete", 1)?;
    let query = value::js_to_query(ctx, arg)?;
    let op = RequestOperation::Delete {
        db_name: db,
        store_name: store,
        query,
    };
    request::issue(ctx, store_id, txn, &op)
}

/// `clear()` (§6.6).
pub(crate) fn native_os_clear(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "clear")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "clear")?;
    require_writable(ctx, txn, "clear")?;
    let op = RequestOperation::Clear {
        db_name: db,
        store_name: store,
    };
    request::issue(ctx, store_id, txn, &op)
}

/// `count(query?)` (§6.5).
pub(crate) fn native_os_count(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "count")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, "count")?;
    let range = optional_range(ctx, args.first().copied())?;
    let op = RequestOperation::Count {
        source: RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        range,
    };
    request::issue(ctx, store_id, txn, &op)
}

// ---------------------------------------------------------------------------
// Cursors + indexes (W3C IDB §4.5) — ship with IDBCursor / IDBIndex in D-20b.
// ---------------------------------------------------------------------------

/// §4.5: throw `InvalidStateError` if the store has been deleted (its backend
/// schema row is gone) — the cursor/index openers must not run a backend op
/// against a dropped store (which would surface a raw `UnknownError`).
fn require_store_live(
    ctx: &mut NativeContext<'_>,
    db: &str,
    store: &str,
    method: &str,
) -> Result<(), VmError> {
    let backend = ctx.vm.require_idb_backend()?;
    match backend.get_store_meta(db, store) {
        Ok(_) => Ok(()),
        // A `NotFoundError` is the store-deleted case (→ InvalidStateError); any
        // other backend error is a real failure and must surface as itself.
        Err(e) => Err(value::deleted_or_throw(
            ctx,
            &e,
            &format!("IDBObjectStore.{method}: the object store has been deleted"),
        )),
    }
}

/// Shared `openCursor` / `openKeyCursor` over an object store (§4.5).
fn open_cursor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    key_only: bool,
) -> Result<JsValue, VmError> {
    let method = if key_only {
        "openKeyCursor"
    } else {
        "openCursor"
    };
    let store_id = require_store_this(ctx, this, method)?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    require_active(ctx, txn, method)?;
    require_store_live(ctx, &db, &store, method)?;
    let range = optional_range(ctx, args.first().copied())?;
    let direction = cursor::parse_direction(ctx, args.get(1).copied())?;
    let state = elidex_indexeddb::cursor::IdbCursorState::new(
        RecordSource::ObjectStore {
            db_name: db,
            store_name: store,
        },
        range,
        direction,
        key_only,
    );
    cursor::create_cursor(ctx, store_id, txn, state)
}

/// `store.openCursor(query?, direction?)` → `IDBRequest` (§4.5).
pub(crate) fn native_os_open_cursor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    open_cursor(ctx, this, args, false)
}

/// `store.openKeyCursor(query?, direction?)` → `IDBRequest` (§4.5).
pub(crate) fn native_os_open_key_cursor(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    open_cursor(ctx, this, args, true)
}

/// `store.index(name)` → `IDBIndex` (§4.5).  Same-instance per store handle.
pub(crate) fn native_os_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "index")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    // §4.5 index(): a FINISHED transaction throws (but an inactive one does
    // not — `index()` only vends a handle, it issues no request).
    if matches!(
        ctx.vm.idb_transaction_states.get(&txn).map(|s| s.state),
        Some(IdbTxnState::Finished)
    ) {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBObjectStore.index: the transaction has finished",
        ));
    }
    require_store_live(ctx, &db, &store, "index")?;
    let name_arg = value::require_arg(args, 0, "IDBObjectStore", "index", 1)?;
    let name_sid = ctx.to_string_val(name_arg)?;
    let name = ctx.get_utf8(name_sid);
    let backend = ctx.vm.require_idb_backend()?;
    // §4.5 index(): a missing index is a `NotFoundError`; a real backend error
    // (e.g. `Internal` → `UnknownError`) must surface as itself, not be masked
    // as "no such index".
    match elidex_indexeddb::index::get_index_meta(&backend, &db, &store, &name) {
        Ok(_) => {}
        Err(elidex_indexeddb::BackendError::NotFoundError(_)) => {
            return Err(value::dom_exc(
                ctx,
                "NotFoundError",
                format!("IDBObjectStore.index: no index named '{name}'"),
            ));
        }
        Err(e) => return Err(value::backend_error_as_throw(ctx, &e)),
    }
    Ok(JsValue::Object(index::get_or_create_index_handle(
        ctx.vm, store_id, &db, &store, &name,
    )))
}

/// An index `keyPath` argument: a single key path string, or a sequence
/// (compound) key path (`#11-idb-compound-index-keypath`, rejected in v1).
enum IndexKeyPath {
    Str(String),
    Sequence,
}

/// WebIDL `(DOMString or sequence<DOMString>)` classification of the
/// `createIndex` keyPath argument.  ToString conversion runs here (binding
/// time); the spec grammar / multiEntry throws are deferred to the algorithm.
fn parse_index_key_path(
    ctx: &mut NativeContext<'_>,
    arg: JsValue,
) -> Result<IndexKeyPath, VmError> {
    if let JsValue::Object(id) = arg {
        if matches!(ctx.get_object(id).kind, ObjectKind::Array { .. }) {
            return Ok(IndexKeyPath::Sequence);
        }
    }
    let sid = ctx.to_string_val(arg)?;
    Ok(IndexKeyPath::Str(ctx.get_utf8(sid)))
}

/// Parse `createIndex` options `{ unique?, multiEntry? }` → `(unique, multi)`.
fn parse_index_options(
    ctx: &mut NativeContext<'_>,
    arg: Option<JsValue>,
) -> Result<(bool, bool), VmError> {
    let Some(JsValue::Object(opts)) = arg else {
        return Ok((false, false));
    };
    let unique_key = PropertyKey::String(ctx.vm.strings.intern("unique"));
    let unique_val = ctx.get_property_value(opts, unique_key)?;
    let unique = ctx.to_boolean(unique_val);
    let multi_key = PropertyKey::String(ctx.vm.strings.intern("multiEntry"));
    let multi_val = ctx.get_property_value(opts, multi_key)?;
    let multi_entry = ctx.to_boolean(multi_val);
    Ok((unique, multi_entry))
}

/// `store.createIndex(name, keyPath, options?)` → `IDBIndex` (§4.5).
/// Upgrade-only; spec-ordered synchronous throws (plan §5 DR-4), with a
/// populate / quota failure aborting the transaction asynchronously.
pub(crate) fn native_os_create_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "createIndex")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    // WebIDL argument conversion (binding time, before the algorithm steps).
    let name_arg = value::require_arg(args, 0, "IDBObjectStore", "createIndex", 2)?;
    let key_path_arg = value::require_arg(args, 1, "IDBObjectStore", "createIndex", 2)?;
    let name = {
        let sid = ctx.to_string_val(name_arg)?;
        ctx.get_utf8(sid)
    };
    let key_path = parse_index_key_path(ctx, key_path_arg)?;
    let (unique, multi_entry) = parse_index_options(ctx, args.get(2).copied())?;
    // step 3: only a versionchange (upgrade) transaction may create an index.
    let is_upgrade = matches!(
        ctx.vm.idb_transaction_states.get(&txn).map(|s| s.mode),
        Some(elidex_indexeddb::IdbTransactionMode::VersionChange)
    );
    if !is_upgrade {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBObjectStore.createIndex: not a versionchange transaction",
        ));
    }
    // step 4: store deleted.
    require_store_live(ctx, &db, &store, "createIndex")?;
    // step 5: transaction inactive.
    require_active(ctx, txn, "createIndex")?;
    // step 6: duplicate index name (host-side, so a real populate-uniqueness
    // failure below is distinguishable → async-abort, not this sync throw).
    // A metadata-query failure surfaces as the real backend error rather than
    // being masked as "no existing indexes".
    let backend = ctx.vm.require_idb_backend()?;
    let existing = match backend.list_index_names(&db, &store) {
        Ok(names) => names,
        Err(e) => return Err(value::backend_error_as_throw(ctx, &e)),
    };
    if existing.iter().any(|n| n == &name) {
        return Err(value::dom_exc(
            ctx,
            "ConstraintError",
            format!("IDBObjectStore.createIndex: an index named '{name}' already exists"),
        ));
    }
    // steps 7 + 10: keyPath grammar (SyntaxError) / sequence (InvalidAccessError
    // when multiEntry, else unsupported compound → NotSupportedError, matching
    // createObjectStore; tracked by `#11-idb-compound-index-keypath`).
    let key_path = match key_path {
        IndexKeyPath::Sequence => {
            return Err(value::dom_exc(
                ctx,
                if multi_entry {
                    "InvalidAccessError"
                } else {
                    "NotSupportedError"
                },
                "IDBObjectStore.createIndex: array (compound) key paths are not supported",
            ));
        }
        IndexKeyPath::Str(s) => {
            if !elidex_indexeddb::index::is_valid_key_path(&s, is_id_start, is_id_continue) {
                return Err(value::dom_exc(
                    ctx,
                    "SyntaxError",
                    format!("IDBObjectStore.createIndex: '{s}' is not a valid key path"),
                ));
            }
            s
        }
    };
    match elidex_indexeddb::index::create_index(
        &backend,
        &db,
        &store,
        &name,
        &key_path,
        unique,
        multi_entry,
    ) {
        Ok(()) => Ok(JsValue::Object(index::get_or_create_index_handle(
            ctx.vm, store_id, &db, &store, &name,
        ))),
        // DR-4: a populate-uniqueness / quota failure (dup already excluded)
        // has no synchronous-throw mandate.  Per §4.5, still return the IDBIndex
        // handle, then abort the upgrade transaction (deferred `abort` event +
        // rollback) — the index creation was already rolled back backend-side,
        // so the returned handle is detached (NOT cached).
        Err(e) => {
            let exc = value::backend_error_to_dom_exception(ctx.vm, &e);
            let handle = index::alloc_index_handle(ctx.vm, store_id, &db, &store, &name);
            txn::abort_transaction(ctx.vm, txn, Some(exc));
            Ok(JsValue::Object(handle))
        }
    }
}

/// `store.deleteIndex(name)` (§4.5) — upgrade-only, synchronous.
pub(crate) fn native_os_delete_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let store_id = require_store_this(ctx, this, "deleteIndex")?;
    let (db, store, txn) = store_ctx(ctx, store_id)?;
    let is_upgrade = matches!(
        ctx.vm.idb_transaction_states.get(&txn).map(|s| s.mode),
        Some(elidex_indexeddb::IdbTransactionMode::VersionChange)
    );
    if !is_upgrade {
        return Err(value::dom_exc(
            ctx,
            "InvalidStateError",
            "IDBObjectStore.deleteIndex: not a versionchange transaction",
        ));
    }
    require_store_live(ctx, &db, &store, "deleteIndex")?;
    require_active(ctx, txn, "deleteIndex")?;
    let name_arg = value::require_arg(args, 0, "IDBObjectStore", "deleteIndex", 1)?;
    let name_sid = ctx.to_string_val(name_arg)?;
    let name = ctx.get_utf8(name_sid);
    let backend = ctx.vm.require_idb_backend()?;
    match elidex_indexeddb::index::delete_index(&backend, &db, &store, &name) {
        Ok(()) => {
            // Drop the cached handle so a later `index(name)` (re-created) does
            // not alias the deleted index's wrapper.
            if let Some(s) = ctx.vm.idb_object_store_states.get_mut(&store_id) {
                s.index_handles.remove(&name);
            }
            Ok(JsValue::Undefined)
        }
        Err(e) => Err(value::backend_error_as_throw(ctx, &e)),
    }
}
