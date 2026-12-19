//! Owned request operations (prereq C plan D4).
//!
//! A [`RequestOperation`] is the backend-touching part of an `IDBRequest`'s
//! source operation, as owned data: the host builds one after the method's
//! synchronous steps (brand check, active / writable, key conversion, value
//! clone) and hands it to the request machinery, which runs
//! [`RequestOperation::execute`] (§5.6 step 5.2) and converts the owned
//! [`RequestResult`] into the request's outcome.  The `DataError` checks of
//! `add()` / `put()` have already run at the call site (they are what builds a
//! [`PutRecord`]); for `update()` and the iteration methods they run inside
//! `execute`, and [`RequestOperation::throws_synchronously`] says which
//! failures the method throws instead of delivering.  Keeping the operation as
//! data (rather than a backend call at the call site) is what lets a later
//! slice record it and run it when its transaction starts.
//!
//! `execute` is a thin dispatch onto the existing `ops::*` / `index::*` /
//! `cursor::*` algorithms; it adds no behaviour of its own.

use crate::backend::{BackendError, IdbBackend};
use crate::cursor::IdbCursorState;
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::ops::{self, PutRecord};
use crate::source::{KeyQuery, RecordSource};
use crate::{cursor, index};

/// The backend-touching part of one request, as owned data.
///
/// The cursor variants run against a cursor's [`IdbCursorState`], passed to
/// [`RequestOperation::execute`] (the cursor is owned by the host's cursor
/// object, not by the operation).
#[derive(Debug, Clone)]
pub enum RequestOperation {
    /// `IDBObjectStore.put()` (§4.5 add or put): §6.1 store a record into an
    /// object store, overwriting.
    Put {
        db_name: String,
        store_name: String,
        record: PutRecord,
    },
    /// `IDBObjectStore.add()` (§4.5 add or put): §6.1 store a record into an
    /// object store, `ConstraintError` on a duplicate key.
    Add {
        db_name: String,
        store_name: String,
        record: PutRecord,
    },
    /// `IDBObjectStore.get()` (§4.5) / `IDBIndex.get()` (§4.6): §6.2
    /// retrieve a value from an object store / §6.3 retrieve a referenced
    /// value from an index.
    Get {
        source: RecordSource,
        query: KeyQuery,
    },
    /// `IDBObjectStore.getKey()` (§4.5) / `IDBIndex.getKey()` (§4.6): §6.2
    /// retrieve a key from an object store / §6.3 retrieve a key from an
    /// index.
    GetKey {
        source: RecordSource,
        query: KeyQuery,
    },
    /// `IDBObjectStore.getAll()` (§4.5) / `IDBIndex.getAll()` (§4.6): §6.2
    /// retrieve multiple values from an object store / §6.3 retrieve multiple
    /// referenced values from an index.
    GetAll {
        source: RecordSource,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBObjectStore.getAllKeys()` (§4.5) / `IDBIndex.getAllKeys()` (§4.6):
    /// §6.2 retrieve multiple keys from an object store / §6.3 retrieve
    /// multiple keys from an index.
    GetAllKeys {
        source: RecordSource,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBObjectStore.delete()` (§4.5): §6.4 delete records from an object
    /// store.
    Delete {
        db_name: String,
        store_name: String,
        query: KeyQuery,
    },
    /// `IDBObjectStore.clear()` (§4.5): §6.6 clear an object store.
    Clear { db_name: String, store_name: String },
    /// `IDBObjectStore.count()` (§4.5) / `IDBIndex.count()` (§4.6): §6.5 count
    /// the records in a range.
    Count {
        source: RecordSource,
        range: Option<IdbKeyRange>,
    },
    /// `openCursor()` / `openKeyCursor()` (§4.5 / §4.6) step 7: §6.7 iterate a
    /// cursor run with an undefined position, on the unpositioned cursor made
    /// by step 6.
    CursorOpen,
    /// `IDBCursor.continue(key?)` (§4.9): §6.7 iterate a cursor.
    CursorContinue { key: Option<IdbKey> },
    /// `IDBCursor.advance(count)` (§4.9): §6.7 iterate a cursor, `count` times.
    CursorAdvance { count: u32 },
    /// `IDBCursor.continuePrimaryKey(key, primaryKey)` (§4.9): §6.7 iterate a
    /// cursor with a key and a primary key.
    CursorContinuePrimaryKey { key: IdbKey, primary_key: IdbKey },
    /// `IDBCursor.update(value)` (§4.9): §6.1 store a record into an object
    /// store, `value` (JSON) at the cursor's current record.
    CursorUpdate { value: String },
    /// `IDBCursor.delete()` (§4.9): §6.4 delete records from an object store,
    /// the cursor's current record.
    CursorDelete,
}

/// The owned result of [`RequestOperation::execute`].
#[derive(Debug, Clone, PartialEq)]
pub enum RequestResult {
    /// `put` / `add`: the stored record's key.
    StoredKey(IdbKey),
    /// `get` / `index.get`: the first matching record's value (JSON), if any.
    Value(Option<String>),
    /// `getKey` / `index.getKey`: the first matching record's key, if any.
    Key(Option<IdbKey>),
    /// `getAll` / `index.getAll`: the matching values (JSON).
    Values(Vec<String>),
    /// `getAllKeys` / `index.getAllKeys`: the matching keys.
    Keys(Vec<IdbKey>),
    /// `count` / `index.count`.
    Count(u64),
    /// `delete` / `clear` / `cursor.delete`: no result.
    Done,
    /// `cursor.update`: the write happened (the request's result is the
    /// cursor's primary key, which the host holds).
    Updated,
    /// A cursor open / iteration moved the cursor; the new position is read
    /// from the cursor state at delivery.
    CursorMoved,
}

impl RequestOperation {
    /// Run the operation against `backend` (§5.6 step 5.2: "perform the
    /// operation").  The cursor variants need the cursor's state in `cursor`; a
    /// cursor variant without one is an `Internal` error (a caller bug), and
    /// the other variants ignore it.
    ///
    /// # Errors
    ///
    /// Whatever the underlying `ops` / `index` / `cursor` algorithm returns.
    pub fn execute(
        &self,
        backend: &IdbBackend,
        cursor: Option<&mut IdbCursorState>,
    ) -> Result<RequestResult, BackendError> {
        match self {
            Self::Put {
                db_name,
                store_name,
                record,
            } => ops::put(backend, db_name, store_name, record).map(RequestResult::StoredKey),
            Self::Add {
                db_name,
                store_name,
                record,
            } => ops::add(backend, db_name, store_name, record).map(RequestResult::StoredKey),
            Self::Get { source, query } => read_value(backend, source, query),
            Self::GetKey { source, query } => read_key(backend, source, query),
            Self::GetAll {
                source,
                range,
                count,
            } => read_all_values(backend, source, range.as_ref(), *count),
            Self::GetAllKeys {
                source,
                range,
                count,
            } => read_all_keys(backend, source, range.as_ref(), *count),
            Self::Delete {
                db_name,
                store_name,
                query,
            } => ops::delete(backend, db_name, store_name, query).map(|()| RequestResult::Done),
            Self::Clear {
                db_name,
                store_name,
            } => ops::clear(backend, db_name, store_name).map(|()| RequestResult::Done),
            Self::Count { source, range } => count_records(backend, source, range.as_ref()),
            Self::CursorOpen => {
                let c = require_cursor(cursor)?;
                c.position_first(backend)
                    .map(|()| RequestResult::CursorMoved)
            }
            Self::CursorContinue { key } => {
                let c = require_cursor(cursor)?;
                cursor::continue_cursor(backend, c, key.as_ref())
                    .map(|()| RequestResult::CursorMoved)
            }
            Self::CursorAdvance { count } => {
                let c = require_cursor(cursor)?;
                cursor::advance(backend, c, *count).map(|()| RequestResult::CursorMoved)
            }
            Self::CursorContinuePrimaryKey { key, primary_key } => {
                let c = require_cursor(cursor)?;
                cursor::continue_primary_key(backend, c, key, primary_key)
                    .map(|()| RequestResult::CursorMoved)
            }
            Self::CursorUpdate { value } => {
                let c = require_cursor(cursor)?;
                cursor::update_current(backend, c, value).map(|()| RequestResult::Updated)
            }
            Self::CursorDelete => {
                let c = require_cursor(cursor)?;
                cursor::delete_current(backend, c).map(|()| RequestResult::Done)
            }
        }
    }

    /// Whether `err`, returned by [`Self::execute`] for this operation, is
    /// thrown by the method that issued it (no request is created) instead of
    /// being delivered as the request's `error` event.
    ///
    /// Per IndexedDB 3.0 §4.9 the method throws: the key / direction
    /// `DataError` and the source / direction `InvalidAccessError` checks of
    /// `continue()` / `advance()` / `continuePrimaryKey()`, and `update()`'s
    /// step 9 key mismatch (`DataError`).  Everything else is delivered
    /// through the request (§5.6 step 5.6.3).
    ///
    /// Two parts are NOT the spec; both are VM-defined departures kept
    /// unchanged by this slice and received by plan C-2 §5.3:
    ///
    /// 1. `InvalidStateError` for `update()` / `delete()` on a record already
    ///    deleted through the cursor is thrown.  The spec's `update()` creates a
    ///    new record there, and a second `delete()` is not an error.
    /// 2. A backend failure during `continue()` / `advance()` /
    ///    `continuePrimaryKey()` is thrown.  The spec delivers an operation's
    ///    failure as an `error` event, and a multi-step `advance()` may already
    ///    have moved the cursor when a later read fails.
    ///
    /// `add()` / `put()` never throw here: their `DataError` checks ran when
    /// the [`PutRecord`] was built.
    #[must_use]
    pub fn throws_synchronously(&self, err: &BackendError) -> bool {
        match self {
            Self::CursorUpdate { .. } => {
                matches!(
                    err,
                    BackendError::DataError(_) | BackendError::InvalidStateError(_)
                )
            }
            Self::CursorDelete => matches!(err, BackendError::InvalidStateError(_)),
            Self::CursorContinue { .. }
            | Self::CursorAdvance { .. }
            | Self::CursorContinuePrimaryKey { .. } => true,
            _ => false,
        }
    }
}

fn require_cursor(
    cursor: Option<&mut IdbCursorState>,
) -> Result<&mut IdbCursorState, BackendError> {
    cursor.ok_or_else(|| BackendError::Internal("cursor operation without a cursor state".into()))
}

/// `get` / `index.get`: a key reads that record, a range reads the first
/// record in it.
fn read_value(
    backend: &IdbBackend,
    source: &RecordSource,
    query: &KeyQuery,
) -> Result<RequestResult, BackendError> {
    match (source, query) {
        (
            RecordSource::ObjectStore {
                db_name,
                store_name,
            },
            KeyQuery::Key(k),
        ) => ops::get(backend, db_name, store_name, k).map(RequestResult::Value),
        (
            RecordSource::Index {
                db_name,
                store_name,
                index_name,
            },
            KeyQuery::Key(k),
        ) => {
            index::index_get(backend, db_name, store_name, index_name, k).map(RequestResult::Value)
        }
        (_, KeyQuery::Range(r)) => values(backend, source, Some(r), Some(1))
            .map(|v| RequestResult::Value(v.into_iter().next())),
    }
}

/// `getKey` / `index.getKey`.
fn read_key(
    backend: &IdbBackend,
    source: &RecordSource,
    query: &KeyQuery,
) -> Result<RequestResult, BackendError> {
    match (source, query) {
        (
            RecordSource::ObjectStore {
                db_name,
                store_name,
            },
            KeyQuery::Key(k),
        ) => ops::get_key(backend, db_name, store_name, k).map(RequestResult::Key),
        (
            RecordSource::Index {
                db_name,
                store_name,
                index_name,
            },
            KeyQuery::Key(k),
        ) => index::index_get_key(backend, db_name, store_name, index_name, k)
            .map(RequestResult::Key),
        (_, KeyQuery::Range(r)) => keys(backend, source, Some(r), Some(1))
            .map(|k| RequestResult::Key(k.into_iter().next())),
    }
}

/// `getAll` / `index.getAll`.
fn read_all_values(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<RequestResult, BackendError> {
    values(backend, source, range, count).map(RequestResult::Values)
}

/// `getAllKeys` / `index.getAllKeys`.
fn read_all_keys(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<RequestResult, BackendError> {
    keys(backend, source, range, count).map(RequestResult::Keys)
}

/// The values (JSON) of the records of `source` in `range`, in key order.
fn values(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<Vec<String>, BackendError> {
    let rows = match source {
        RecordSource::ObjectStore {
            db_name,
            store_name,
        } => ops::get_all(backend, db_name, store_name, range, count)?,
        RecordSource::Index {
            db_name,
            store_name,
            index_name,
        } => index::index_get_all(backend, db_name, store_name, index_name, range, count)?,
    };
    Ok(rows.into_iter().map(|(_, json)| json).collect())
}

/// The (primary) keys of the records of `source` in `range`, in key order.
fn keys(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    count: Option<u32>,
) -> Result<Vec<IdbKey>, BackendError> {
    match source {
        RecordSource::ObjectStore {
            db_name,
            store_name,
        } => ops::get_all_keys(backend, db_name, store_name, range, count),
        RecordSource::Index {
            db_name,
            store_name,
            index_name,
        } => index::index_get_all_keys(backend, db_name, store_name, index_name, range, count),
    }
}

/// `count` / `index.count`.
fn count_records(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
) -> Result<RequestResult, BackendError> {
    match source {
        RecordSource::ObjectStore {
            db_name,
            store_name,
        } => ops::count(backend, db_name, store_name, range),
        RecordSource::Index {
            db_name,
            store_name,
            index_name,
        } => index::index_count(backend, db_name, store_name, index_name, range),
    }
    .map(RequestResult::Count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor::CursorDirection;
    use crate::ops::{check_put_key_post, test_support};

    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "s", None, false).unwrap();
        b.create_object_store("db", "people", Some("id"), false)
            .unwrap();
        index::create_index(&b, "db", "people", "by_age", "age", false, false).unwrap();
        for i in 1..=3_i32 {
            let k = IdbKey::Number(f64::from(i));
            test_support::put(&b, "db", "s", Some(k), &format!(r#"{{"v":{i}}}"#)).unwrap();
            test_support::put(
                &b,
                "db",
                "people",
                None,
                &format!(r#"{{"id":{i},"age":{}}}"#, 10 * i),
            )
            .unwrap();
        }
        b
    }

    fn run(b: &IdbBackend, op: &RequestOperation) -> Result<RequestResult, BackendError> {
        op.execute(b, None)
    }

    fn store() -> RecordSource {
        RecordSource::ObjectStore {
            db_name: "db".into(),
            store_name: "s".into(),
        }
    }

    fn by_age() -> RecordSource {
        RecordSource::Index {
            db_name: "db".into(),
            store_name: "people".into(),
            index_name: "by_age".into(),
        }
    }

    fn k(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    /// A record for the out-of-line, no-generator store `s`.
    fn s_record(key: i32, value: &str) -> PutRecord {
        check_put_key_post(None, false, Some(k(key)), value.to_owned()).unwrap()
    }

    #[test]
    fn put_overwrites_and_add_refuses_an_existing_key() {
        let b = setup();
        let put = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""nine""#),
        };
        assert_eq!(run(&b, &put).unwrap(), RequestResult::StoredKey(k(9)));
        assert_eq!(
            ops::get(&b, "db", "s", &k(9)).unwrap().as_deref(),
            Some(r#""nine""#)
        );
        // Put over the existing key overwrites it ...
        let again = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""again""#),
        };
        assert_eq!(run(&b, &again).unwrap(), RequestResult::StoredKey(k(9)));
        assert_eq!(
            ops::get(&b, "db", "s", &k(9)).unwrap().as_deref(),
            Some(r#""again""#)
        );
        // ... and Add in its place fails.
        let add = RequestOperation::Add {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""third""#),
        };
        assert!(matches!(
            run(&b, &add),
            Err(BackendError::ConstraintError(_))
        ));
        assert_eq!(
            ops::get(&b, "db", "s", &k(9)).unwrap().as_deref(),
            Some(r#""again""#)
        );
    }

    #[test]
    fn store_reads_match_ops() {
        let b = setup();
        let range = || IdbKeyRange::bound(k(1), k(2), false, false).unwrap();
        let get = |query| RequestOperation::Get {
            source: store(),
            query,
        };
        assert_eq!(
            run(&b, &get(KeyQuery::Key(k(2)))).unwrap(),
            RequestResult::Value(Some(r#"{"v":2}"#.into()))
        );
        assert_eq!(
            run(&b, &get(KeyQuery::Range(range()))).unwrap(),
            RequestResult::Value(Some(r#"{"v":1}"#.into()))
        );
        assert_eq!(
            run(&b, &get(KeyQuery::Key(k(99)))).unwrap(),
            RequestResult::Value(None)
        );
        let get_key = |query| RequestOperation::GetKey {
            source: store(),
            query,
        };
        assert_eq!(
            run(&b, &get_key(KeyQuery::Key(k(2)))).unwrap(),
            RequestResult::Key(Some(k(2)))
        );
        assert_eq!(
            run(&b, &get_key(KeyQuery::Key(k(99)))).unwrap(),
            RequestResult::Key(None)
        );
        assert_eq!(
            run(&b, &get_key(KeyQuery::Range(range()))).unwrap(),
            RequestResult::Key(Some(k(1)))
        );
        let got = run(
            &b,
            &RequestOperation::GetAll {
                source: store(),
                range: Some(range()),
                count: None,
            },
        )
        .unwrap();
        assert_eq!(
            got,
            RequestResult::Values(vec![r#"{"v":1}"#.into(), r#"{"v":2}"#.into()])
        );
        let got = run(
            &b,
            &RequestOperation::GetAllKeys {
                source: store(),
                range: None,
                count: Some(2),
            },
        )
        .unwrap();
        assert_eq!(got, RequestResult::Keys(vec![k(1), k(2)]));
        let got = run(
            &b,
            &RequestOperation::Count {
                source: store(),
                range: None,
            },
        )
        .unwrap();
        assert_eq!(got, RequestResult::Count(3));
    }

    #[test]
    fn delete_by_key_by_range_and_clear_match_ops() {
        let b = setup();
        let del = |query| RequestOperation::Delete {
            db_name: "db".into(),
            store_name: "s".into(),
            query,
        };
        assert_eq!(
            run(&b, &del(KeyQuery::Key(k(3)))).unwrap(),
            RequestResult::Done
        );
        assert_eq!(
            ops::get_all_keys(&b, "db", "s", None, None).unwrap(),
            [k(1), k(2)]
        );
        let b = setup();
        let range = IdbKeyRange::bound(k(1), k(2), false, false).unwrap();
        assert_eq!(
            run(&b, &del(KeyQuery::Range(range))).unwrap(),
            RequestResult::Done
        );
        assert_eq!(
            ops::get_all_keys(&b, "db", "s", None, None).unwrap(),
            [k(3)]
        );
        let clear = RequestOperation::Clear {
            db_name: "db".into(),
            store_name: "s".into(),
        };
        assert_eq!(run(&b, &clear).unwrap(), RequestResult::Done);
        assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 0);
    }

    #[test]
    fn index_reads_match_index_fns() {
        let b = setup();
        let get = |query| RequestOperation::Get {
            source: by_age(),
            query,
        };
        assert_eq!(
            run(&b, &get(KeyQuery::Key(k(20)))).unwrap(),
            RequestResult::Value(Some(r#"{"id":2,"age":20}"#.into()))
        );
        let range = IdbKeyRange::lower_bound(k(20), false);
        assert_eq!(
            run(&b, &get(KeyQuery::Range(range))).unwrap(),
            RequestResult::Value(Some(r#"{"id":2,"age":20}"#.into()))
        );
        let get_key = |query| RequestOperation::GetKey {
            source: by_age(),
            query,
        };
        assert_eq!(
            run(&b, &get_key(KeyQuery::Key(k(30)))).unwrap(),
            RequestResult::Key(Some(k(3)))
        );
        // A range returns the PRIMARY key of the first record in it.
        let range = IdbKeyRange::lower_bound(k(20), false);
        assert_eq!(
            run(&b, &get_key(KeyQuery::Range(range))).unwrap(),
            RequestResult::Key(Some(k(2)))
        );
        let keys = run(
            &b,
            &RequestOperation::GetAllKeys {
                source: by_age(),
                range: None,
                count: None,
            },
        )
        .unwrap();
        assert_eq!(keys, RequestResult::Keys(vec![k(1), k(2), k(3)]));
        let n = run(
            &b,
            &RequestOperation::Count {
                source: by_age(),
                range: None,
            },
        )
        .unwrap();
        assert_eq!(n, RequestResult::Count(3));
        let range = IdbKeyRange::lower_bound(k(20), false);
        let vals = run(
            &b,
            &RequestOperation::GetAll {
                source: by_age(),
                range: Some(range),
                count: None,
            },
        )
        .unwrap();
        assert_eq!(
            vals,
            RequestResult::Values(vec![
                r#"{"id":2,"age":20}"#.into(),
                r#"{"id":3,"age":30}"#.into()
            ])
        );
        let limited = run(
            &b,
            &RequestOperation::GetAll {
                source: by_age(),
                range: None,
                count: Some(1),
            },
        )
        .unwrap();
        assert_eq!(
            limited,
            RequestResult::Values(vec![r#"{"id":1,"age":10}"#.into()])
        );
    }

    fn store_cursor() -> IdbCursorState {
        IdbCursorState::new(store(), None, CursorDirection::Next, false)
    }

    #[test]
    fn cursor_operations_match_cursor_fns() {
        let b = setup();
        let mut cur = store_cursor();
        // Cursor variants need a cursor state.
        assert!(matches!(
            run(&b, &RequestOperation::CursorOpen),
            Err(BackendError::Internal(_))
        ));
        assert_eq!(
            RequestOperation::CursorOpen
                .execute(&b, Some(&mut cur))
                .unwrap(),
            RequestResult::CursorMoved
        );
        assert_eq!(cur.current().unwrap().key, k(1));
        let cont = RequestOperation::CursorContinue { key: None };
        assert_eq!(
            cont.execute(&b, Some(&mut cur)).unwrap(),
            RequestResult::CursorMoved
        );
        assert_eq!(cur.current().unwrap().key, k(2));
        let adv = RequestOperation::CursorAdvance { count: 1 };
        adv.execute(&b, Some(&mut cur)).unwrap();
        assert_eq!(cur.current().unwrap().key, k(3));
        adv.execute(&b, Some(&mut cur)).unwrap();
        assert!(cur.current().is_none(), "exhausted");
        // A failing iteration surfaces the cursor fn's error.
        let zero = RequestOperation::CursorAdvance { count: 0 };
        assert!(matches!(
            zero.execute(&b, Some(&mut cur)),
            Err(BackendError::DataError(_))
        ));
    }

    #[test]
    fn cursor_advance_by_two_and_continue_to_a_key() {
        let b = setup();
        let mut cur = store_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        // Advance by 2 from key 1 skips key 2.
        RequestOperation::CursorAdvance { count: 2 }
            .execute(&b, Some(&mut cur))
            .unwrap();
        assert_eq!(cur.current().unwrap().key, k(3));
        // Continue to a target key skips the records before it.
        let mut cur = store_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        RequestOperation::CursorContinue { key: Some(k(3)) }
            .execute(&b, Some(&mut cur))
            .unwrap();
        assert_eq!(cur.current().unwrap().key, k(3));
    }

    #[test]
    fn cursor_open_on_a_missing_store_fails() {
        let b = setup();
        let mut cur = IdbCursorState::new(
            RecordSource::ObjectStore {
                db_name: "db".into(),
                store_name: "nope".into(),
            },
            None,
            CursorDirection::Next,
            false,
        );
        assert!(RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .is_err());
    }

    #[test]
    fn cursor_update_and_delete_match_cursor_fns() {
        let b = setup();
        let mut cur = store_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        let upd = RequestOperation::CursorUpdate {
            value: r#"{"v":100}"#.into(),
        };
        assert_eq!(
            upd.execute(&b, Some(&mut cur)).unwrap(),
            RequestResult::Updated
        );
        assert_eq!(
            ops::get(&b, "db", "s", &k(1)).unwrap().as_deref(),
            Some(r#"{"v":100}"#)
        );
        assert_eq!(
            RequestOperation::CursorDelete
                .execute(&b, Some(&mut cur))
                .unwrap(),
            RequestResult::Done
        );
        assert!(ops::get(&b, "db", "s", &k(1)).unwrap().is_none());
        // double delete / update after delete: InvalidStateError
        assert!(matches!(
            RequestOperation::CursorDelete.execute(&b, Some(&mut cur)),
            Err(BackendError::InvalidStateError(_))
        ));
        assert!(matches!(
            upd.execute(&b, Some(&mut cur)),
            Err(BackendError::InvalidStateError(_))
        ));
    }

    /// Several records share one index key; `continuePrimaryKey` jumps past a
    /// middle one.  A plain `continue()` or a seek by key alone would not land
    /// on `(10, pk 3)`.
    #[test]
    fn continue_primary_key_skips_a_middle_row_of_one_index_key() {
        let b = setup();
        b.create_object_store("db", "shared", Some("id"), false)
            .unwrap();
        index::create_index(&b, "db", "shared", "by_age", "age", false, false).unwrap();
        for (id, age) in [(1, 10), (2, 10), (3, 10), (4, 20)] {
            test_support::put(
                &b,
                "db",
                "shared",
                None,
                &format!(r#"{{"id":{id},"age":{age}}}"#),
            )
            .unwrap();
        }
        let new_cursor = || {
            IdbCursorState::new(
                RecordSource::Index {
                    db_name: "db".into(),
                    store_name: "shared".into(),
                    index_name: "by_age".into(),
                },
                None,
                CursorDirection::Next,
                true,
            )
        };
        let mut cur = new_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        assert_eq!(cur.current().unwrap().primary_key, k(1));
        let op = RequestOperation::CursorContinuePrimaryKey {
            key: k(10),
            primary_key: k(3),
        };
        assert_eq!(
            op.execute(&b, Some(&mut cur)).unwrap(),
            RequestResult::CursorMoved
        );
        let at = cur.current().unwrap();
        assert_eq!((at.key.clone(), at.primary_key.clone()), (k(10), k(3)));
        // A plain continue from the first row lands on pk 2 instead.
        let mut plain = new_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut plain))
            .unwrap();
        RequestOperation::CursorContinue { key: None }
            .execute(&b, Some(&mut plain))
            .unwrap();
        assert_eq!(plain.current().unwrap().primary_key, k(2));
    }

    #[test]
    fn throws_synchronously_table() {
        use BackendError as E;
        let data = || E::DataError("d".into());
        let state = || E::InvalidStateError("s".into());
        let access = || E::InvalidAccessError("a".into());
        let internal = || E::Internal("i".into());
        let record = || s_record(1, "1");
        let put = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            record: record(),
        };
        let add = RequestOperation::Add {
            db_name: "db".into(),
            store_name: "s".into(),
            record: record(),
        };
        let get = RequestOperation::Get {
            source: store(),
            query: KeyQuery::Key(k(1)),
        };
        let update = RequestOperation::CursorUpdate { value: "1".into() };
        let cont = RequestOperation::CursorContinue { key: None };
        let adv = RequestOperation::CursorAdvance { count: 1 };
        let cpk = RequestOperation::CursorContinuePrimaryKey {
            key: k(1),
            primary_key: k(1),
        };
        // (operation, error, thrown)
        let rows: Vec<(&RequestOperation, BackendError, bool)> = vec![
            (&put, data(), false),
            (&add, data(), false),
            (&get, internal(), false),
            (&get, data(), false),
            (&RequestOperation::CursorOpen, data(), false),
            (&RequestOperation::CursorOpen, internal(), false),
            (&update, data(), true),
            (&update, state(), true),
            (&update, internal(), false),
            (&RequestOperation::CursorDelete, state(), true),
            (&RequestOperation::CursorDelete, data(), false),
            (&RequestOperation::CursorDelete, internal(), false),
            (&cont, data(), true),
            (&cont, access(), true),
            (&cont, internal(), true),
            (&adv, data(), true),
            (&adv, internal(), true),
            (&cpk, access(), true),
            (&cpk, internal(), true),
        ];
        for (op, err, thrown) in rows {
            assert_eq!(op.throws_synchronously(&err), thrown, "{op:?} / {err:?}");
        }
    }
}
