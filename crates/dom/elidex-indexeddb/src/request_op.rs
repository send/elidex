//! Owned request operations (prereq C plan D4).
//!
//! A [`RequestOperation`] is the backend-touching part of an `IDBRequest`'s
//! source operation, as owned data: the host builds one after the method's
//! synchronous steps (brand check, active / writable, key conversion, value
//! clone) and hands it to the request machinery, which runs
//! [`RequestOperation::execute`] (§5.6 step 5.2) and converts the owned
//! [`RequestResult`], or the error, into the request's outcome (§5.6 steps 5.3
//! to 5.6).  Everything a method throws for has been checked at the call site
//! (`ops`, [`cursor_checks`](crate::cursor_checks)), so an error of `execute` is
//! never thrown.  Keeping the operation as data (rather than a backend call at
//! the call site) lets the host record it and run it when its transaction
//! starts.
//!
//! `execute` is a thin dispatch onto the existing `ops::*` / `index::*` /
//! `cursor::*` / `retrieve` algorithms; it adds no behaviour of its own.

use elidex_serialized_value::SerializedValue;

use crate::backend::{BackendError, IdbBackend};
use crate::cursor::{CursorDirection, IdbCursorState};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::ops::{self, PutRecord};
use crate::retrieve::{retrieve_multiple_items, Record};
use crate::source::{KeyQuery, RecordSource};
use crate::{cursor, index};

/// What a "retrieve multiple items" request yields for each record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetrievalKind {
    /// `getAllKeys()`: the record's key in the object store.
    Key,
    /// `getAll()`: the record's value.
    Value,
    /// `getAllRecords()`: key, primary key and value.
    Record,
}

/// The backend-touching part of one request, as owned data.
///
/// The cursor variants run against a cursor's [`IdbCursorState`], passed to
/// [`RequestOperation::execute`] (the cursor is owned by the host's cursor
/// object, not by the operation).
#[derive(Debug)]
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
    /// `getAll()` / `getAllKeys()` / `getAllRecords()` on an object store or
    /// an index: "retrieve multiple items".
    GetAll {
        source: RecordSource,
        kind: RetrievalKind,
        range: Option<IdbKeyRange>,
        direction: CursorDirection,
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
    /// store, `value` at the cursor's current record.
    CursorUpdate { value: SerializedValue },
    /// `IDBCursor.delete()` (§4.9): §6.4 delete records from an object store,
    /// the cursor's current record.
    CursorDelete,
}

/// The owned result of [`RequestOperation::execute`].
#[derive(Debug)]
pub enum RequestResult {
    /// `put` / `add`: the stored record's key.
    StoredKey(IdbKey),
    /// `get` / `index.get`: the first matching record's value, if any.
    Value(Option<SerializedValue>),
    /// `getKey` / `index.getKey`: the first matching record's key, if any.
    Key(Option<IdbKey>),
    /// [`RetrievalKind::Value`]: the values.
    Values(Vec<SerializedValue>),
    /// [`RetrievalKind::Key`]: the primary keys.
    Keys(Vec<IdbKey>),
    /// [`RetrievalKind::Record`]: the records, each with its value.
    Records(Vec<Record>),
    /// `count` / `index.count`.
    Count(u64),
    /// `delete` / `clear` / `cursor.delete`: no result.
    Done,
    /// `cursor.update`: the write happened (the request's result is the
    /// cursor's primary key, which the host holds).
    Updated,
    /// A cursor open / iteration moved the cursor; the new position is read
    /// from the cursor state when the operation has run.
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
        self,
        backend: &IdbBackend,
        cursor: Option<&mut IdbCursorState>,
    ) -> Result<RequestResult, BackendError> {
        match self {
            Self::Put {
                db_name,
                store_name,
                record,
            } => ops::put(backend, &db_name, &store_name, record).map(RequestResult::StoredKey),
            Self::Add {
                db_name,
                store_name,
                record,
            } => ops::add(backend, &db_name, &store_name, record).map(RequestResult::StoredKey),
            Self::Get { source, query } => read_value(backend, &source, &query),
            Self::GetKey { source, query } => read_key(backend, &source, &query),
            Self::GetAll {
                source,
                kind,
                range,
                direction,
                count,
            } => read_multiple(backend, &source, kind, range.as_ref(), direction, count),
            Self::Delete {
                db_name,
                store_name,
                query,
            } => ops::delete(backend, &db_name, &store_name, &query).map(|()| RequestResult::Done),
            Self::Clear {
                db_name,
                store_name,
            } => ops::clear(backend, &db_name, &store_name).map(|()| RequestResult::Done),
            Self::Count { source, range } => count_records(backend, &source, range.as_ref()),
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
                cursor::advance(backend, c, count).map(|()| RequestResult::CursorMoved)
            }
            Self::CursorContinuePrimaryKey { key, primary_key } => {
                let c = require_cursor(cursor)?;
                cursor::continue_primary_key(backend, c, &key, &primary_key)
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
        (_, KeyQuery::Range(r)) => first_in_range(backend, source, r, true)
            .map(|record| RequestResult::Value(record.and_then(|r| r.value))),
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
        (_, KeyQuery::Range(r)) => first_in_range(backend, source, r, false)
            .map(|record| RequestResult::Key(record.map(|r| r.primary_key))),
    }
}

/// The first record of `source` in `range`, for `get` / `getKey` with a range.
fn first_in_range(
    backend: &IdbBackend,
    source: &RecordSource,
    range: &IdbKeyRange,
    with_value: bool,
) -> Result<Option<Record>, BackendError> {
    let records = retrieve_multiple_items(
        backend,
        source,
        Some(range),
        CursorDirection::Next,
        Some(1),
        with_value,
    )?;
    Ok(records.into_iter().next())
}

fn read_multiple(
    backend: &IdbBackend,
    source: &RecordSource,
    kind: RetrievalKind,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    count: Option<u32>,
) -> Result<RequestResult, BackendError> {
    let with_value = kind != RetrievalKind::Key;
    let records = retrieve_multiple_items(backend, source, range, direction, count, with_value)?;
    Ok(match kind {
        // For an index this is the index record's value.
        RetrievalKind::Key => {
            RequestResult::Keys(records.into_iter().map(|r| r.primary_key).collect())
        }
        RetrievalKind::Value => {
            RequestResult::Values(records.into_iter().filter_map(|r| r.value).collect())
        }
        RetrievalKind::Record => RequestResult::Records(records),
    })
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
    use crate::ops::test_support::{self, stored};
    use crate::test_record::{bytes, canonical, record};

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

    /// A [`RequestResult`] with its values in the form that compares.
    #[derive(Debug, PartialEq)]
    enum Shown {
        StoredKey(IdbKey),
        Value(Option<Vec<u8>>),
        Key(Option<IdbKey>),
        Values(Vec<Vec<u8>>),
        Keys(Vec<IdbKey>),
        Count(u64),
        Done,
        Updated,
        CursorMoved,
    }

    fn show(result: RequestResult) -> Shown {
        match result {
            RequestResult::StoredKey(key) => Shown::StoredKey(key),
            RequestResult::Value(value) => Shown::Value(value.map(|v| canonical(&v))),
            RequestResult::Key(key) => Shown::Key(key),
            RequestResult::Values(values) => Shown::Values(values.iter().map(canonical).collect()),
            RequestResult::Keys(keys) => Shown::Keys(keys),
            RequestResult::Records(_) => panic!("no test reads records"),
            RequestResult::Count(n) => Shown::Count(n),
            RequestResult::Done => Shown::Done,
            RequestResult::Updated => Shown::Updated,
            RequestResult::CursorMoved => Shown::CursorMoved,
        }
    }

    fn run(b: &IdbBackend, op: RequestOperation) -> Result<Shown, BackendError> {
        op.execute(b, None).map(show)
    }

    fn step(
        b: &IdbBackend,
        cur: &mut IdbCursorState,
        op: RequestOperation,
    ) -> Result<Shown, BackendError> {
        op.execute(b, Some(cur)).map(show)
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

    fn get_all(
        source: RecordSource,
        kind: RetrievalKind,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    ) -> RequestOperation {
        RequestOperation::GetAll {
            source,
            kind,
            range,
            direction: CursorDirection::Next,
            count,
        }
    }

    fn k(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    /// A record for the out-of-line, no-generator store `s`.
    fn s_record(key: i32, value: &str) -> PutRecord {
        test_support::record(None, false, Some(k(key)), value).unwrap()
    }

    #[test]
    fn put_overwrites_and_add_refuses_an_existing_key() {
        let b = setup();
        let put = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""nine""#),
        };
        assert_eq!(run(&b, put).unwrap(), Shown::StoredKey(k(9)));
        assert_eq!(stored(&b, "db", "s", &k(9)), Some(bytes(r#""nine""#)));
        // Put over the existing key overwrites it ...
        let again = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""again""#),
        };
        assert_eq!(run(&b, again).unwrap(), Shown::StoredKey(k(9)));
        assert_eq!(stored(&b, "db", "s", &k(9)), Some(bytes(r#""again""#)));
        // ... and Add in its place fails.
        let add = RequestOperation::Add {
            db_name: "db".into(),
            store_name: "s".into(),
            record: s_record(9, r#""third""#),
        };
        assert!(matches!(
            run(&b, add),
            Err(BackendError::ConstraintError(_))
        ));
        assert_eq!(stored(&b, "db", "s", &k(9)), Some(bytes(r#""again""#)));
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
            run(&b, get(KeyQuery::Key(k(2)))).unwrap(),
            Shown::Value(Some(bytes(r#"{"v":2}"#)))
        );
        assert_eq!(
            run(&b, get(KeyQuery::Range(range()))).unwrap(),
            Shown::Value(Some(bytes(r#"{"v":1}"#)))
        );
        assert_eq!(
            run(&b, get(KeyQuery::Key(k(99)))).unwrap(),
            Shown::Value(None)
        );
        let get_key = |query| RequestOperation::GetKey {
            source: store(),
            query,
        };
        assert_eq!(
            run(&b, get_key(KeyQuery::Key(k(2)))).unwrap(),
            Shown::Key(Some(k(2)))
        );
        assert_eq!(
            run(&b, get_key(KeyQuery::Key(k(99)))).unwrap(),
            Shown::Key(None)
        );
        assert_eq!(
            run(&b, get_key(KeyQuery::Range(range()))).unwrap(),
            Shown::Key(Some(k(1)))
        );
        let got = run(
            &b,
            get_all(store(), RetrievalKind::Value, Some(range()), None),
        )
        .unwrap();
        assert_eq!(
            got,
            Shown::Values(vec![bytes(r#"{"v":1}"#), bytes(r#"{"v":2}"#)])
        );
        let got = run(&b, get_all(store(), RetrievalKind::Key, None, Some(2))).unwrap();
        assert_eq!(got, Shown::Keys(vec![k(1), k(2)]));
        let got = run(
            &b,
            RequestOperation::Count {
                source: store(),
                range: None,
            },
        )
        .unwrap();
        assert_eq!(got, Shown::Count(3));
    }

    #[test]
    fn delete_by_key_by_range_and_clear_match_ops() {
        let b = setup();
        let del = |query| RequestOperation::Delete {
            db_name: "db".into(),
            store_name: "s".into(),
            query,
        };
        assert_eq!(run(&b, del(KeyQuery::Key(k(3)))).unwrap(), Shown::Done);
        assert_eq!(test_support::keys(&b, "db", "s"), [k(1), k(2)]);
        let b = setup();
        let range = IdbKeyRange::bound(k(1), k(2), false, false).unwrap();
        assert_eq!(run(&b, del(KeyQuery::Range(range))).unwrap(), Shown::Done);
        assert_eq!(test_support::keys(&b, "db", "s"), [k(3)]);
        let clear = RequestOperation::Clear {
            db_name: "db".into(),
            store_name: "s".into(),
        };
        assert_eq!(run(&b, clear).unwrap(), Shown::Done);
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
            run(&b, get(KeyQuery::Key(k(20)))).unwrap(),
            Shown::Value(Some(bytes(r#"{"id":2,"age":20}"#)))
        );
        let range = IdbKeyRange::lower_bound(k(20), false);
        assert_eq!(
            run(&b, get(KeyQuery::Range(range))).unwrap(),
            Shown::Value(Some(bytes(r#"{"id":2,"age":20}"#)))
        );
        let get_key = |query| RequestOperation::GetKey {
            source: by_age(),
            query,
        };
        assert_eq!(
            run(&b, get_key(KeyQuery::Key(k(30)))).unwrap(),
            Shown::Key(Some(k(3)))
        );
        // A range returns the PRIMARY key of the first record in it.
        let range = IdbKeyRange::lower_bound(k(20), false);
        assert_eq!(
            run(&b, get_key(KeyQuery::Range(range))).unwrap(),
            Shown::Key(Some(k(2)))
        );
        let keys = run(&b, get_all(by_age(), RetrievalKind::Key, None, None)).unwrap();
        assert_eq!(keys, Shown::Keys(vec![k(1), k(2), k(3)]));
        let n = run(
            &b,
            RequestOperation::Count {
                source: by_age(),
                range: None,
            },
        )
        .unwrap();
        assert_eq!(n, Shown::Count(3));
        let range = IdbKeyRange::lower_bound(k(20), false);
        let vals = run(
            &b,
            get_all(by_age(), RetrievalKind::Value, Some(range), None),
        )
        .unwrap();
        assert_eq!(
            vals,
            Shown::Values(vec![
                bytes(r#"{"id":2,"age":20}"#),
                bytes(r#"{"id":3,"age":30}"#)
            ])
        );
        let limited = run(&b, get_all(by_age(), RetrievalKind::Value, None, Some(1))).unwrap();
        assert_eq!(limited, Shown::Values(vec![bytes(r#"{"id":1,"age":10}"#)]));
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
            run(&b, RequestOperation::CursorOpen),
            Err(BackendError::Internal(_))
        ));
        assert_eq!(
            step(&b, &mut cur, RequestOperation::CursorOpen).unwrap(),
            Shown::CursorMoved
        );
        assert_eq!(cur.current().unwrap().key, k(1));
        let cont = || RequestOperation::CursorContinue { key: None };
        assert_eq!(step(&b, &mut cur, cont()).unwrap(), Shown::CursorMoved);
        assert_eq!(cur.current().unwrap().key, k(2));
        let adv = || RequestOperation::CursorAdvance { count: 1 };
        step(&b, &mut cur, adv()).unwrap();
        assert_eq!(cur.current().unwrap().key, k(3));
        step(&b, &mut cur, adv()).unwrap();
        assert!(cur.current().is_none(), "exhausted");
        // A failing iteration surfaces the cursor fn's error.
        let mut cur = store_cursor();
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        b.delete_object_store("db", "s").unwrap();
        assert!(step(&b, &mut cur, cont()).is_err());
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
        let upd = || RequestOperation::CursorUpdate {
            value: record(r#"{"v":100}"#),
        };
        assert_eq!(step(&b, &mut cur, upd()).unwrap(), Shown::Updated);
        assert_eq!(stored(&b, "db", "s", &k(1)), Some(bytes(r#"{"v":100}"#)));
        assert_eq!(
            step(&b, &mut cur, RequestOperation::CursorDelete).unwrap(),
            Shown::Done
        );
        assert!(ops::get(&b, "db", "s", &k(1)).unwrap().is_none());
        // The record is gone: a second delete() succeeds (§6.4), and update()
        // creates a record (§4.9 update's NOTE).
        assert_eq!(
            step(&b, &mut cur, RequestOperation::CursorDelete).unwrap(),
            Shown::Done
        );
        assert_eq!(step(&b, &mut cur, upd()).unwrap(), Shown::Updated);
        assert_eq!(stored(&b, "db", "s", &k(1)), Some(bytes(r#"{"v":100}"#)));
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
        assert_eq!(step(&b, &mut cur, op).unwrap(), Shown::CursorMoved);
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
}
