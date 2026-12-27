//! CRUD operations on `IndexedDB` object stores.
//!
//! All operations work on serialized `IdbKey` BLOBs in `SQLite`,
//! preserving W3C key ordering via lexicographic byte comparison.

use elidex_serialized_value::SerializedValue;
use rusqlite::params;

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
pub use crate::put_key::{check_put_key_post, check_put_key_pre, CheckedPutKey, PutRecord};
use crate::put_key::{resolve_key, Resolved};
use crate::source::KeyQuery;

/// Store a record, replacing one with the same key.  Returns its key.
pub fn put(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    record: PutRecord,
) -> Result<IdbKey, BackendError> {
    store_record(backend, db_name, store_name, false, || {
        resolve_key(backend, db_name, store_name, record)
    })
}

/// Store a record (`ConstraintError` when its key exists).  Returns its key.
pub fn add(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    record: PutRecord,
) -> Result<IdbKey, BackendError> {
    store_record(backend, db_name, store_name, true, || {
        resolve_key(backend, db_name, store_name, record)
    })
}

/// Store `value` at the effective key of a cursor (`IDBCursor.update()`),
/// replacing the record there if it still exists.
///
/// The key generator needs no update (§6.1 step 1.2): the key is one of a record
/// that was stored, which has moved the generator past it.
pub(crate) fn put_at_cursor(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    key: &IdbKey,
    value: SerializedValue,
) -> Result<(), BackendError> {
    store_record(backend, db_name, store_name, false, || {
        Ok(Resolved {
            key: key.clone(),
            value,
            injected: None,
        })
    })
    .map(|_| ())
}

/// §6.1 "store a record into an object store", in one savepoint: `resolve`
/// (which may move the key generator), the record, and the store's indexes.
fn store_record(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    no_overwrite: bool,
    resolve: impl FnOnce() -> Result<Resolved, BackendError>,
) -> Result<IdbKey, BackendError> {
    let table = backend.data_table(db_name, store_name);
    let insert = if no_overwrite {
        "INSERT"
    } else {
        "INSERT OR REPLACE"
    };
    with_savepoint(backend, || {
        let Resolved {
            key,
            value,
            injected,
        } = resolve()?;
        // Sealing the `Secret` fields before values reach a disk is received by
        // `#11-idb-origin-backend-not-installed` (plan §4.4).
        backend
            .conn()
            .prepare_cached(&format!(
                "{insert} INTO [{table}] (key_data, value) VALUES (?1, ?2)"
            ))?
            .execute(params![key.serialize(), value.encode()])
            .map_err(|e| match e {
                rusqlite::Error::SqliteFailure(err, _)
                    if no_overwrite && err.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    BackendError::ConstraintError("Key already exists".into())
                }
                other => BackendError::from(other),
            })?;
        crate::index::update_indexes_for_put(
            backend,
            db_name,
            store_name,
            &key,
            &value,
            injected.as_ref(),
        )?;
        Ok(key)
    })
}

/// Run `body` inside a `SAVEPOINT`, so that everything one operation writes (the
/// key generator, records, index entries) is kept or reverted together: on
/// `Err` the savepoint is rolled back (§5.6 step 5.4 "revert all changes made by
/// operation"), on `Ok` it is released into the enclosing transaction.  Every
/// write path uses it: the transaction continues when the request's `error`
/// event is `preventDefault`'d.
pub(crate) fn with_savepoint<T>(
    backend: &IdbBackend,
    body: impl FnOnce() -> Result<T, BackendError>,
) -> Result<T, BackendError> {
    backend.conn().execute_batch("SAVEPOINT idb_op")?;
    match body() {
        Ok(result) => {
            backend.conn().execute_batch("RELEASE idb_op")?;
            Ok(result)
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
) -> Result<Option<SerializedValue>, BackendError> {
    let key_bytes = key.serialize();
    let table = backend.data_table(db_name, store_name);

    let mut select = backend
        .conn()
        .prepare(&format!("SELECT value FROM [{table}] WHERE key_data = ?1"))?;
    let row = select.query_row(params![key_bytes], |row| {
        Ok(crate::util::stored_value(row, 0))
    });
    crate::util::value_step(row.optional())?.transpose()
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
    result.map(|b| crate::util::stored_key(&b)).transpose()
}

/// Delete a single key or all keys in a range.
pub fn delete(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    query: &KeyQuery,
) -> Result<(), BackendError> {
    let table = backend.data_table(db_name, store_name);
    // Index removal + data delete are atomic (savepoint): the range variant
    // resolves the affected primary keys by reading the data table, so index
    // removal must run FIRST — and if the data delete then fails, the index
    // removal must roll back with it (both helpers no-op when the store has no
    // indexes).
    with_savepoint(backend, || {
        match query {
            KeyQuery::Key(key) => {
                crate::index::remove_indexes_for_delete(backend, db_name, store_name, key)?;
                let key_bytes = key.serialize();
                backend.conn().execute(
                    &format!("DELETE FROM [{table}] WHERE key_data = ?1"),
                    params![key_bytes],
                )?;
            }
            KeyQuery::Range(range) => {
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

/// Test-only raw writes: read the store's metadata, check the value against
/// it, write.  No production code uses these.  A value is a JSON literal.
#[cfg(test)]
pub(crate) mod test_support {
    use super::{check_put_key_post, BackendError, IdbBackend, IdbKey, PutRecord};
    use crate::test_record::{canonical, record as literal};
    use elidex_serialized_value::SerializedValue;

    /// [`check_put_key_post`] and the record of a value.
    pub(crate) fn record_of(
        key_path: Option<&str>,
        auto_increment: bool,
        key: Option<IdbKey>,
        value: SerializedValue,
    ) -> Result<PutRecord, BackendError> {
        let checked = check_put_key_post(key_path, auto_increment, key, &value)?;
        Ok(checked.into_record(value))
    }

    pub(crate) fn record(
        key_path: Option<&str>,
        auto_increment: bool,
        key: Option<IdbKey>,
        value: &str,
    ) -> Result<PutRecord, BackendError> {
        record_of(key_path, auto_increment, key, literal(value))
    }

    fn checked(
        b: &IdbBackend,
        db: &str,
        store: &str,
        key: Option<IdbKey>,
        value: SerializedValue,
    ) -> Result<PutRecord, BackendError> {
        let (key_path, auto_increment) = b.get_store_meta(db, store)?;
        record_of(key_path.as_deref(), auto_increment, key, value)
    }

    pub(crate) fn put_value(
        b: &IdbBackend,
        db: &str,
        store: &str,
        key: Option<IdbKey>,
        value: SerializedValue,
    ) -> Result<IdbKey, BackendError> {
        super::put(b, db, store, checked(b, db, store, key, value)?)
    }

    pub(crate) fn put(
        b: &IdbBackend,
        db: &str,
        store: &str,
        key: Option<IdbKey>,
        value: &str,
    ) -> Result<IdbKey, BackendError> {
        put_value(b, db, store, key, literal(value))
    }

    pub(crate) fn add(
        b: &IdbBackend,
        db: &str,
        store: &str,
        key: Option<IdbKey>,
        value: &str,
    ) -> Result<IdbKey, BackendError> {
        super::add(b, db, store, checked(b, db, store, key, literal(value))?)
    }

    /// The stored value of a record, in the form that compares.
    pub(crate) fn stored(b: &IdbBackend, db: &str, store: &str, key: &IdbKey) -> Option<Vec<u8>> {
        super::get(b, db, store, key)
            .unwrap()
            .map(|value| canonical(&value))
    }

    /// The keys of a store's records, in key order.
    pub(crate) fn keys(b: &IdbBackend, db: &str, store: &str) -> Vec<IdbKey> {
        let source = crate::source::RecordSource::ObjectStore {
            db_name: db.to_owned(),
            store_name: store.to_owned(),
        };
        let next = crate::cursor::CursorDirection::Next;
        crate::retrieve::retrieve_multiple_items(b, &source, None, next, None, false)
            .unwrap()
            .into_iter()
            .map(|record| record.primary_key)
            .collect()
    }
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
    use super::test_support::{self, add, put, record, stored};
    use super::*;
    use crate::test_record::bytes;
    use crate::IdbBackend;

    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b
    }

    #[test]
    fn explicit_key_on_an_inline_store_with_a_generator_is_refused_before_the_counter_moves() {
        let b = setup();
        b.create_object_store("db", "s", Some("id"), true).unwrap();
        let err = put(&b, "db", "s", Some(IdbKey::Number(50.0)), r#"{"x":1}"#);
        assert!(matches!(err, Err(BackendError::DataError(_))));
        // The refused call did not bump the generator: the next key is 1.
        let k = put(&b, "db", "s", None, r#"{"x":1}"#).unwrap();
        assert_eq!(k, IdbKey::Number(1.0));
    }

    #[test]
    fn a_record_checked_against_other_metadata_is_refused() {
        let b = setup();
        b.create_object_store("db", "s", Some("id"), false).unwrap();
        // Checked against an out-of-line store, written to an in-line one.
        let rec = record(None, false, Some(IdbKey::Number(1.0)), "1").unwrap();
        assert!(matches!(
            super::put(&b, "db", "s", rec),
            Err(BackendError::Internal(_))
        ));
        let rec = record(None, false, Some(IdbKey::Number(1.0)), "1").unwrap();
        assert!(matches!(
            super::add(&b, "db", "s", rec),
            Err(BackendError::Internal(_))
        ));
        // Same key path, different generator flag.
        let rec = record(Some("id"), true, None, r#"{"x":1}"#).unwrap();
        assert!(matches!(
            super::put(&b, "db", "s", rec),
            Err(BackendError::Internal(_))
        ));
        assert_eq!(count(&b, "db", "s", None).unwrap(), 0);
        // A deleted store is still NotFoundError (metadata is read first).
        let rec = record(None, false, Some(IdbKey::Number(1.0)), "1").unwrap();
        assert!(matches!(
            super::put(&b, "db", "gone", rec),
            Err(BackendError::NotFoundError(_))
        ));
    }

    /// §2.11: "if the operation fails and the operation is reverted, the
    /// current number is reverted".
    #[test]
    fn a_failed_write_restores_the_key_generator() {
        type Write =
            fn(&IdbBackend, &str, &str, Option<IdbKey>, &str) -> Result<IdbKey, BackendError>;
        for write in [add as Write, put] {
            for key in [None, Some(IdbKey::Number(50.0))] {
                let b = setup();
                b.create_object_store("db", "s", None, true).unwrap();
                crate::index::create_index(&b, "db", "s", "u", "u", true, false).unwrap();
                add(&b, "db", "s", None, r#"{"u":1}"#).unwrap();
                let err = write(&b, "db", "s", key, r#"{"u":1}"#);
                assert!(matches!(err, Err(BackendError::ConstraintError(_))));
                let next = add(&b, "db", "s", None, r#"{"u":2}"#).unwrap();
                assert_eq!(next, IdbKey::Number(2.0));
            }
        }
    }

    #[test]
    fn put_and_get_explicit_key() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#"{"name":"alice"}"#).unwrap();

        assert_eq!(
            stored(&b, "db", "s", &key),
            Some(bytes(r#"{"name":"alice"}"#))
        );
    }

    #[test]
    fn put_overwrites_existing() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#""v1""#).unwrap();
        put(&b, "db", "s", Some(key.clone()), r#""v2""#).unwrap();

        assert_eq!(stored(&b, "db", "s", &key), Some(bytes(r#""v2""#)));
    }

    #[test]
    fn add_duplicate_fails() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::string("k");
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

        assert_eq!(
            stored(&b, "db", "s", &IdbKey::Number(1.0)),
            Some(bytes(r#"{"name":"eve","id":1}"#))
        );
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
    fn delete_single_key() {
        let b = setup();
        b.create_object_store("db", "s", None, false).unwrap();

        let key = IdbKey::Number(1.0);
        put(&b, "db", "s", Some(key.clone()), r#""v""#).unwrap();
        assert!(get(&b, "db", "s", &key).unwrap().is_some());

        delete(&b, "db", "s", &KeyQuery::Key(key.clone())).unwrap();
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
        delete(&b, "db", "s", &KeyQuery::Range(range)).unwrap();

        let remaining = test_support::keys(&b, "db", "s");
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
        delete(&b, "db", "users", &KeyQuery::Key(IdbKey::Number(1.0))).unwrap();
        assert_eq!(
            crate::index::index_count(&b, "db", "users", "by_name", None).unwrap(),
            1
        );
        assert!(
            crate::index::index_get(&b, "db", "users", "by_name", &IdbKey::string("alice"))
                .unwrap()
                .is_none()
        );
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
        assert!(test_support::keys(&b, "db", "users").is_empty());
    }
}
