//! CRUD operations on `IndexedDB` object stores.
//!
//! All operations work on serialized `IdbKey` BLOBs in `SQLite`,
//! preserving W3C key ordering via lexicographic byte comparison.

use rusqlite::params;

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;

use crate::util;

/// Extract a key from a JSON value using a dot-separated key path.
///
/// Returns `None` if the path doesn't resolve to a valid IDB key type.
pub fn extract_key_from_value(value: &str, key_path: &str) -> Option<IdbKey> {
    let parsed: serde_json::Value = serde_json::from_str(value).ok()?;
    let resolved = util::resolve_path(&parsed, key_path)?;
    util::json_to_idb_key(resolved)
}

/// Inject a key into a JSON value at the given key path.
///
/// Creates intermediate objects as needed. Returns the modified JSON string.
pub fn inject_key_into_value(value: &str, key_path: &str, key: &IdbKey) -> Option<String> {
    let mut parsed: serde_json::Value = serde_json::from_str(value).ok()?;
    let key_json = util::idb_key_to_json(key);
    set_path(&mut parsed, key_path, key_json)?;
    serde_json::to_string(&parsed).ok()
}

fn set_path(val: &mut serde_json::Value, path: &str, new_val: serde_json::Value) -> Option<()> {
    let segments: Vec<&str> = path.split('.').collect();
    let mut current = val;
    for &seg in &segments[..segments.len() - 1] {
        if !current.is_object() {
            return None;
        }
        let obj = current.as_object_mut()?;
        if !obj.contains_key(seg) {
            obj.insert(
                seg.to_owned(),
                serde_json::Value::Object(serde_json::Map::default()),
            );
        }
        current = obj.get_mut(seg)?;
    }
    let obj = current.as_object_mut()?;
    obj.insert(segments.last()?.to_string(), new_val);
    Some(())
}

/// W3C `IndexedDB` 3.0 §4.5 "add or put" steps 6-7: the key / key-generator
/// `DataError`s that need neither the value nor the backend.  `key_path` and
/// `auto_increment` are the store's metadata (read at the call site);
/// `has_key` is whether the call supplied an explicit key.
///
/// The caller runs this BEFORE cloning the value, so a rejected `add()` /
/// `put()` never runs the value's `toJSON` / getters.
///
/// # Errors
///
/// `DataError` for step 6 (a key was given to an in-line-key store) or step 7
/// (no key given to an out-of-line-key store without a generator).
pub fn check_put_key_pre(
    key_path: Option<&str>,
    auto_increment: bool,
    has_key: bool,
) -> Result<(), BackendError> {
    if has_key && key_path.is_some() {
        return Err(BackendError::DataError(
            "an explicit key cannot be supplied to an object store using in-line keys".into(),
        ));
    }
    if !has_key && key_path.is_none() && !auto_increment {
        return Err(BackendError::DataError(
            "a key is required for an object store using out-of-line keys without a key generator"
                .into(),
        ));
    }
    Ok(())
}

/// §4.5 "add or put" step 11.4.1: an in-line-key store without a generator
/// whose key path yields no key from the value is a `DataError`.
///
/// `value` is the JSON storage form of the cloned value; the key path is
/// evaluated on it with [`extract_key_from_value`] (the same evaluation
/// [`resolve_key`] runs).  The caller runs this after the clone and the
/// post-clone active re-check, before the request is created, so the error is
/// thrown synchronously.  Backend-free; steps 11.2 / 11.4.2 are not covered
/// here.
///
/// # Errors
///
/// `DataError` when `key_path` is set, there is no explicit key, the store has
/// no generator, and the key path does not resolve to a valid key.
pub fn check_put_key_post(
    key_path: Option<&str>,
    auto_increment: bool,
    has_key: bool,
    value: &str,
) -> Result<(), BackendError> {
    if has_key || auto_increment {
        return Ok(());
    }
    match key_path {
        Some(kp) if extract_key_from_value(value, kp).is_none() => Err(BackendError::DataError(
            "no key provided and store has no keyPath or autoIncrement".into(),
        )),
        _ => Ok(()),
    }
}

/// Resolve the effective key for a put/add operation.
///
/// Priority: explicit key > key extracted from value via `key_path` > auto-increment.
///
/// The `DataError` checks of §4.5 steps 6-7 and 11.4.1 are not made here: the
/// caller runs [`check_put_key_pre`] / [`check_put_key_post`] first (they are
/// synchronous throws, decided before the request exists).  A call that skips
/// them and reaches the end without a key gets an `Internal` error.
pub fn resolve_key(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    explicit_key: Option<IdbKey>,
    value: &str,
) -> Result<(IdbKey, Option<String>), BackendError> {
    let (key_path, auto_increment) = backend.get_store_meta(db_name, store_name)?;

    // 1. Explicit key provided
    if let Some(key) = explicit_key {
        // If auto-increment, bump the counter
        if auto_increment {
            backend.maybe_bump_auto_key(db_name, store_name, &key)?;
        }
        return Ok((key, None));
    }

    // 2. Extract key from value via key_path
    if let Some(kp) = &key_path {
        if let Some(key) = extract_key_from_value(value, kp) {
            if auto_increment {
                backend.maybe_bump_auto_key(db_name, store_name, &key)?;
            }
            return Ok((key, None));
        }
        // key_path set but key not found in value — fall through to auto-increment
    }

    // 3. Auto-increment
    if auto_increment {
        let key = backend.next_auto_key(db_name, store_name)?;
        // If key_path exists, inject auto key into value
        if let Some(kp) = &key_path {
            let new_value = inject_key_into_value(value, kp, &key).ok_or_else(|| {
                BackendError::Internal("Failed to inject auto key into value".into())
            })?;
            return Ok((key, Some(new_value)));
        }
        return Ok((key, None));
    }

    Err(BackendError::Internal(
        "no key resolved: check_put_key_pre / check_put_key_post were not run".into(),
    ))
}

/// INSERT OR REPLACE a record. Returns the inserted key.
pub fn put(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    key: Option<IdbKey>,
    value: &str,
) -> Result<IdbKey, BackendError> {
    let (resolved_key, new_value) = resolve_key(backend, db_name, store_name, key, value)?;
    let final_value = new_value.as_deref().unwrap_or(value);
    let key_bytes = resolved_key.serialize();
    let table = backend.data_table(db_name, store_name);

    write_and_index(
        backend,
        db_name,
        store_name,
        &resolved_key,
        final_value,
        || {
            backend
                .conn()
                .execute(
                    &format!("INSERT OR REPLACE INTO [{table}] (key_data, value) VALUES (?1, ?2)"),
                    params![key_bytes, final_value],
                )
                .map(|_| ())
                .map_err(BackendError::from)
        },
    )?;

    Ok(resolved_key)
}

/// INSERT a record (fails on duplicate key with `ConstraintError`). Returns the inserted key.
pub fn add(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    key: Option<IdbKey>,
    value: &str,
) -> Result<IdbKey, BackendError> {
    let (resolved_key, new_value) = resolve_key(backend, db_name, store_name, key, value)?;
    let final_value = new_value.as_deref().unwrap_or(value);
    let key_bytes = resolved_key.serialize();
    let table = backend.data_table(db_name, store_name);

    write_and_index(
        backend,
        db_name,
        store_name,
        &resolved_key,
        final_value,
        || {
            backend
                .conn()
                .execute(
                    &format!("INSERT INTO [{table}] (key_data, value) VALUES (?1, ?2)"),
                    params![key_bytes, final_value],
                )
                .map(|_| ())
                .map_err(|e| match e {
                    rusqlite::Error::SqliteFailure(err, _)
                        if err.code == rusqlite::ErrorCode::ConstraintViolation =>
                    {
                        BackendError::ConstraintError("Key already exists".into())
                    }
                    other => BackendError::from(other),
                })
        },
    )?;

    Ok(resolved_key)
}

/// Run a single data-table write (`do_write`) then refresh the store's
/// secondary indexes for `(pk, value)`, atomically: a unique-index violation
/// (or the data write itself failing) rolls the whole thing back via a
/// `SAVEPOINT`, so a caught / `preventDefault`'d `ConstraintError` never leaves
/// an orphan record or a stale index entry.  The index refresh is a no-op (one
/// metadata probe) when the store has no indexes.
fn write_and_index(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    pk: &IdbKey,
    value: &str,
    do_write: impl FnOnce() -> Result<(), BackendError>,
) -> Result<(), BackendError> {
    with_savepoint(backend, || {
        do_write()?;
        crate::index::update_indexes_for_put(backend, db_name, store_name, pk, value)
    })
}

/// Run `body` inside a `SAVEPOINT` so a data mutation and its secondary-index
/// maintenance commit or roll back together: on `Err`, the savepoint is rolled
/// back (no orphan record / stale index entry) and the error propagated; on
/// `Ok`, released into the enclosing transaction.  Used by every write path
/// (add / put / delete / clear) — index consistency must hold even when the
/// resulting request's error event is `preventDefault`'d and the transaction
/// continues.
fn with_savepoint(
    backend: &IdbBackend,
    body: impl FnOnce() -> Result<(), BackendError>,
) -> Result<(), BackendError> {
    backend.conn().execute_batch("SAVEPOINT idb_op")?;
    match body() {
        Ok(()) => {
            backend.conn().execute_batch("RELEASE idb_op")?;
            Ok(())
        }
        Err(e) => {
            let _ = backend.conn().execute_batch("ROLLBACK TO idb_op");
            let _ = backend.conn().execute_batch("RELEASE idb_op");
            Err(e)
        }
    }
}

/// Get a value by exact key.
pub fn get(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    key: &IdbKey,
) -> Result<Option<String>, BackendError> {
    let key_bytes = key.serialize();
    let table = backend.data_table(db_name, store_name);

    let result: Option<String> = backend
        .conn()
        .query_row(
            &format!("SELECT value FROM [{table}] WHERE key_data = ?1"),
            params![key_bytes],
            |row| row.get(0),
        )
        .optional()?;
    Ok(result)
}

/// Check if a key exists (returns the key itself if found).
pub fn get_key(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    key: &IdbKey,
) -> Result<Option<IdbKey>, BackendError> {
    let key_bytes = key.serialize();
    let table = backend.data_table(db_name, store_name);

    let result: Option<Vec<u8>> = backend
        .conn()
        .query_row(
            &format!("SELECT key_data FROM [{table}] WHERE key_data = ?1"),
            params![key_bytes],
            |row| row.get(0),
        )
        .optional()?;
    Ok(result.and_then(|b| IdbKey::deserialize(&b)))
}

/// Get all records matching a key range, with optional count limit.
pub fn get_all(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<Vec<(IdbKey, String)>, BackendError> {
    let table = backend.data_table(db_name, store_name);
    let (where_clause, where_params) = range_to_where(range);
    let limit_clause = count.map_or_else(String::new, |c| format!(" LIMIT {c}"));

    let sql = format!(
        "SELECT key_data, value FROM [{table}] WHERE {where_clause} ORDER BY key_data ASC{limit_clause}"
    );

    let mut stmt = backend.conn().prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = where_params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();

    let rows = stmt
        .query_map(param_refs.as_slice(), |row| {
            let key_bytes: Vec<u8> = row.get(0)?;
            let value: String = row.get(1)?;
            Ok((key_bytes, value))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut results = Vec::with_capacity(rows.len());
    for (kb, val) in rows {
        if let Some(key) = IdbKey::deserialize(&kb) {
            results.push((key, val));
        }
    }
    Ok(results)
}

/// Get all keys matching a key range, with optional count limit.
pub fn get_all_keys(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<Vec<IdbKey>, BackendError> {
    let table = backend.data_table(db_name, store_name);
    let (where_clause, where_params) = range_to_where(range);
    let limit_clause = count.map_or_else(String::new, |c| format!(" LIMIT {c}"));

    let sql = format!(
        "SELECT key_data FROM [{table}] WHERE {where_clause} ORDER BY key_data ASC{limit_clause}"
    );

    let mut stmt = backend.conn().prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = where_params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();

    let rows = stmt
        .query_map(param_refs.as_slice(), |row| {
            let key_bytes: Vec<u8> = row.get(0)?;
            Ok(key_bytes)
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(rows
        .into_iter()
        .filter_map(|kb| IdbKey::deserialize(&kb))
        .collect())
}

/// Delete a single key or all keys in a range.
pub fn delete(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    target: &DeleteTarget,
) -> Result<(), BackendError> {
    let table = backend.data_table(db_name, store_name);
    // Index removal + data delete are atomic (savepoint): the range variant
    // resolves the affected primary keys by reading the data table, so index
    // removal must run FIRST — and if the data delete then fails, the index
    // removal must roll back with it (both helpers no-op when the store has no
    // indexes).
    with_savepoint(backend, || {
        match target {
            DeleteTarget::Key(key) => {
                crate::index::remove_indexes_for_delete(backend, db_name, store_name, key)?;
                let key_bytes = key.serialize();
                backend.conn().execute(
                    &format!("DELETE FROM [{table}] WHERE key_data = ?1"),
                    params![key_bytes],
                )?;
            }
            DeleteTarget::Range(range) => {
                crate::index::remove_indexes_for_range(backend, db_name, store_name, range)?;
                let (where_clause, where_params) = range.to_sql_clause("key_data");
                let param_refs: Vec<&dyn rusqlite::types::ToSql> = where_params
                    .iter()
                    .map(|p| p as &dyn rusqlite::types::ToSql)
                    .collect();
                backend.conn().execute(
                    &format!("DELETE FROM [{table}] WHERE {where_clause}"),
                    param_refs.as_slice(),
                )?;
            }
        }
        Ok(())
    })
}

/// Clear all records from an object store (and all its index entries) — atomic
/// so a failed data clear rolls the index clear back with it.
pub fn clear(backend: &IdbBackend, db_name: &str, store_name: &str) -> Result<(), BackendError> {
    let table = backend.data_table(db_name, store_name);
    with_savepoint(backend, || {
        crate::index::clear_indexes(backend, db_name, store_name)?;
        backend
            .conn()
            .execute(&format!("DELETE FROM [{table}]"), [])
            .map(|_| ())
            .map_err(BackendError::from)
    })
}

/// Count records matching a key range (or all if `None`).
pub fn count(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    range: Option<&IdbKeyRange>,
) -> Result<u64, BackendError> {
    let table = backend.data_table(db_name, store_name);
    let (where_clause, where_params) = range_to_where(range);

    let sql = format!("SELECT COUNT(*) FROM [{table}] WHERE {where_clause}");
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = where_params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();

    let n: i64 = backend
        .conn()
        .query_row(&sql, param_refs.as_slice(), |row| row.get(0))?;
    #[allow(clippy::cast_sign_loss)]
    Ok(n as u64)
}

/// Target for a delete operation: a single key or a key range.
#[derive(Debug, Clone)]
pub enum DeleteTarget {
    Key(IdbKey),
    Range(IdbKeyRange),
}

/// Convert an optional key range to a SQL WHERE clause + params.
fn range_to_where(range: Option<&IdbKeyRange>) -> (String, Vec<Vec<u8>>) {
    range.map_or_else(
        || ("1=1".to_owned(), Vec::new()),
        |r| r.to_sql_clause("key_data"),
    )
}

use rusqlite::OptionalExtension;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IdbBackend;

    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b
    }

    #[test]
    fn check_put_key_pre_table() {
        // (key_path, auto_increment, has_key) -> is_err
        let cases: [(Option<&str>, bool, bool, bool); 8] = [
            (None, false, true, false),        // out-of-line, key given
            (None, false, false, true),        // step 7: no key, no generator
            (None, true, false, false),        // generator supplies the key
            (None, true, true, false),         // key given, generator present
            (Some("id"), false, false, false), // in-line, key from the value
            (Some("id"), false, true, true),   // step 6: key to in-line store
            (Some("id"), true, false, false),
            (Some("id"), true, true, true), // step 6 even with a generator
        ];
        for (kp, auto, has_key, is_err) in cases {
            let r = check_put_key_pre(kp, auto, has_key);
            assert_eq!(r.is_err(), is_err, "pre({kp:?}, {auto}, {has_key})");
            if let Err(e) = r {
                assert!(matches!(e, BackendError::DataError(_)));
            }
        }
    }

    #[test]
    fn check_put_key_post_table() {
        // (key_path, auto_increment, has_key, value) -> is_err
        let cases: [(Option<&str>, bool, bool, &str, bool); 8] = [
            (Some("id"), false, false, r#"{"id":1}"#, false),
            (Some("id"), false, false, r#"{"x":1}"#, true), // 11.4.1
            (Some("id"), false, false, r#"{"id":{}}"#, true), // base: invalid == failure
            (Some("id"), false, false, r#"{"id":null}"#, true),
            (Some("id"), true, false, r#"{"x":1}"#, false), // generator injects
            (None, false, false, r#"{"x":1}"#, false),      // pre owns this case
            (None, false, true, r#"{"x":1}"#, false),
            (Some("a.b"), false, false, r#"{"a":{"b":"k"}}"#, false),
        ];
        for (kp, auto, has_key, value, is_err) in cases {
            let r = check_put_key_post(kp, auto, has_key, value);
            assert_eq!(
                r.is_err(),
                is_err,
                "post({kp:?}, {auto}, {has_key}, {value})"
            );
            if let Err(e) = r {
                assert!(matches!(e, BackendError::DataError(_)));
            }
        }
    }

    #[test]
    fn check_put_key_post_agrees_with_resolve_key() {
        // The extraction `check_put_key_post` runs is the one `resolve_key`
        // runs: whenever post passes with no generator, the put resolves.
        let b = setup();
        b.create_object_store("db", "s", Some("id"), false).unwrap();
        for value in [r#"{"id":7}"#, r#"{"id":"k"}"#] {
            assert!(check_put_key_post(Some("id"), false, false, value).is_ok());
            assert!(resolve_key(&b, "db", "s", None, value).is_ok());
        }
        let missing = r#"{"x":1}"#;
        assert!(check_put_key_post(Some("id"), false, false, missing).is_err());
    }

    #[test]
    fn put_and_get_explicit_key() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#"{"name":"alice"}"#).unwrap();

        let val = get(&b, "db", "s", &key).unwrap();
        assert_eq!(val.as_deref(), Some(r#"{"name":"alice"}"#));
    }

    #[test]
    fn put_overwrites_existing() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#""v1""#).unwrap();
        put(&b, "db", "s", Some(key.clone()), r#""v2""#).unwrap();

        let val = get(&b, "db", "s", &key).unwrap();
        assert_eq!(val.as_deref(), Some(r#""v2""#));
    }

    #[test]
    fn add_duplicate_fails() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::String("k".into());
        add(&b, "db", "s", Some(key.clone()), r#""v1""#).unwrap();
        let err = add(&b, "db", "s", Some(key), r#""v2""#);
        assert!(matches!(err, Err(BackendError::ConstraintError(_))));
    }

    #[test]
    fn auto_increment_put() {
        let b = setup();
        b.create_object_store("db", "s", None, true).unwrap();

        let k1 = put(&b, "db", "s", None, r#""a""#).unwrap();
        let k2 = put(&b, "db", "s", None, r#""b""#).unwrap();
        let k3 = put(&b, "db", "s", None, r#""c""#).unwrap();

        assert_eq!(k1, IdbKey::Number(1.0));
        assert_eq!(k2, IdbKey::Number(2.0));
        assert_eq!(k3, IdbKey::Number(3.0));
    }

    #[test]
    fn key_path_extraction() {
        let b = setup();
        b.create_object_store("db", "s", Some("id"), false).unwrap();

        let k = put(&b, "db", "s", None, r#"{"id":42,"name":"bob"}"#).unwrap();
        assert_eq!(k, IdbKey::Number(42.0));

        let val = get(&b, "db", "s", &IdbKey::Number(42.0)).unwrap();
        assert!(val.is_some());
    }

    #[test]
    fn key_path_auto_increment_injection() {
        let b = setup();
        b.create_object_store("db", "s", Some("id"), true).unwrap();

        // No "id" in value — auto-increment should inject it
        let k = put(&b, "db", "s", None, r#"{"name":"eve"}"#).unwrap();
        assert_eq!(k, IdbKey::Number(1.0));

        let val = get(&b, "db", "s", &IdbKey::Number(1.0)).unwrap().unwrap();
        assert!(val.contains(r#""id":1"#) || val.contains(r#""id":1.0"#));
    }

    #[test]
    fn get_key_exists_and_missing() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#""x""#).unwrap();

        assert!(get_key(&b, "db", "s", &key).unwrap().is_some());
        assert!(get_key(&b, "db", "s", &IdbKey::Number(999.0))
            .unwrap()
            .is_none());
    }

    #[test]
    fn get_all_with_range_and_count() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        for i in 1..=10 {
            #[allow(clippy::cast_precision_loss)]
            put(
                &b,
                "db",
                "s",
                Some(IdbKey::Number(f64::from(i))),
                &format!(r#""{i}""#),
            )
            .unwrap();
        }

        // All records
        let all = get_all(&b, "db", "s", None, None).unwrap();
        assert_eq!(all.len(), 10);

        // Range [3, 7]
        let range =
            IdbKeyRange::bound(IdbKey::Number(3.0), IdbKey::Number(7.0), false, false).unwrap();
        let subset = get_all(&b, "db", "s", Some(&range), None).unwrap();
        assert_eq!(subset.len(), 5);

        // With count limit
        let limited = get_all(&b, "db", "s", Some(&range), Some(2)).unwrap();
        assert_eq!(limited.len(), 2);
    }

    #[test]
    fn get_all_keys_ordered() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        put(&b, "db", "s", Some(IdbKey::Number(3.0)), r#""c""#).unwrap();
        put(&b, "db", "s", Some(IdbKey::Number(1.0)), r#""a""#).unwrap();
        put(&b, "db", "s", Some(IdbKey::Number(2.0)), r#""b""#).unwrap();

        let keys = get_all_keys(&b, "db", "s", None, None).unwrap();
        assert_eq!(
            keys,
            vec![
                IdbKey::Number(1.0),
                IdbKey::Number(2.0),
                IdbKey::Number(3.0),
            ]
        );
    }

    #[test]
    fn delete_single_key() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#""v""#).unwrap();
        assert!(get(&b, "db", "s", &key).unwrap().is_some());

        delete(&b, "db", "s", &DeleteTarget::Key(key.clone())).unwrap();
        assert!(get(&b, "db", "s", &key).unwrap().is_none());
    }

    #[test]
    fn delete_range() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        for i in 1..=5 {
            #[allow(clippy::cast_precision_loss)]
            put(
                &b,
                "db",
                "s",
                Some(IdbKey::Number(f64::from(i))),
                &format!(r#""{i}""#),
            )
            .unwrap();
        }

        let range =
            IdbKeyRange::bound(IdbKey::Number(2.0), IdbKey::Number(4.0), false, false).unwrap();
        delete(&b, "db", "s", &DeleteTarget::Range(range)).unwrap();

        let remaining = get_all_keys(&b, "db", "s", None, None).unwrap();
        assert_eq!(remaining, vec![IdbKey::Number(1.0), IdbKey::Number(5.0)]);
    }

    #[test]
    fn clear_store() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        put(&b, "db", "s", Some(IdbKey::Number(1.0)), r#""a""#).unwrap();
        put(&b, "db", "s", Some(IdbKey::Number(2.0)), r#""b""#).unwrap();

        clear(&b, "db", "s").unwrap();
        assert_eq!(count(&b, "db", "s", None).unwrap(), 0);
    }

    #[test]
    fn count_with_range() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        for i in 1..=5 {
            #[allow(clippy::cast_precision_loss)]
            put(
                &b,
                "db",
                "s",
                Some(IdbKey::Number(f64::from(i))),
                &format!(r#""{i}""#),
            )
            .unwrap();
        }

        assert_eq!(count(&b, "db", "s", None).unwrap(), 5);

        let range = IdbKeyRange::lower_bound(IdbKey::Number(3.0), false);
        assert_eq!(count(&b, "db", "s", Some(&range)).unwrap(), 3);
    }

    #[test]
    fn extract_key_nested_path() {
        let key = extract_key_from_value(r#"{"user":{"id":7}}"#, "user.id");
        assert_eq!(key, Some(IdbKey::Number(7.0)));
    }

    #[test]
    fn extract_key_missing_path() {
        let key = extract_key_from_value(r#"{"name":"bob"}"#, "id");
        assert!(key.is_none());
    }

    #[test]
    fn delete_maintains_index_consistency() {
        let b = setup();
        b.create_object_store("db", "users", Some("id"), false)
            .unwrap();
        crate::index::create_index(&b, "db", "users", "by_name", "name", false, false).unwrap();
        // ops::put maintains the index; ops::delete must remove the entry for
        // the deleted record (atomically — savepoint, so it never leaves a
        // stale entry).
        put(&b, "db", "users", None, r#"{"id":1,"name":"alice"}"#).unwrap();
        put(&b, "db", "users", None, r#"{"id":2,"name":"bob"}"#).unwrap();
        assert_eq!(
            crate::index::index_count(&b, "db", "users", "by_name", None).unwrap(),
            2
        );
        delete(&b, "db", "users", &DeleteTarget::Key(IdbKey::Number(1.0))).unwrap();
        assert_eq!(
            crate::index::index_count(&b, "db", "users", "by_name", None).unwrap(),
            1
        );
        assert!(crate::index::index_get(
            &b,
            "db",
            "users",
            "by_name",
            &IdbKey::String("alice".into())
        )
        .unwrap()
        .is_none());
    }

    #[test]
    fn clear_maintains_index_consistency() {
        let b = setup();
        b.create_object_store("db", "users", Some("id"), false)
            .unwrap();
        crate::index::create_index(&b, "db", "users", "by_name", "name", false, false).unwrap();
        put(&b, "db", "users", None, r#"{"id":1,"name":"alice"}"#).unwrap();
        put(&b, "db", "users", None, r#"{"id":2,"name":"bob"}"#).unwrap();
        clear(&b, "db", "users").unwrap();
        assert_eq!(
            crate::index::index_count(&b, "db", "users", "by_name", None).unwrap(),
            0
        );
        assert!(get_all(&b, "db", "users", None, None).unwrap().is_empty());
    }
}
