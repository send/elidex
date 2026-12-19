//! Owned request operations (prereq C plan D4).
//!
//! A [`RequestOperation`] is the backend-touching part of an `IDBRequest`'s
//! source operation, as owned data: the host builds one after the method's
//! synchronous steps (brand check, active / writable, key conversion, value
//! clone, `DataError` checks) and hands it to the request machinery, which
//! runs [`RequestOperation::execute`] and converts the owned
//! [`RequestResult`] into the request's outcome.  Keeping the operation as
//! data (rather than a backend call at the call site) is what lets a later
//! slice record it and run it when its transaction starts.
//!
//! `execute` is a thin dispatch onto the existing `ops::*` / `index::*` /
//! `cursor::*` algorithms; it adds no behaviour of its own.

use crate::backend::{BackendError, IdbBackend};
use crate::cursor::IdbCursorState;
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::ops::{self, DeleteTarget};
use crate::{cursor, index};

/// A `get` / `getKey` style query argument: a single key or a key range
/// (W3C `IndexedDB` 3.0 §4.5 / §4.6 methods accepting a key or `IDBKeyRange`).
#[derive(Debug, Clone)]
pub enum KeyQuery {
    Key(IdbKey),
    Range(IdbKeyRange),
}

/// The backend-touching part of one request, as owned data.
///
/// The cursor variants run against a cursor's [`IdbCursorState`], passed to
/// [`RequestOperation::execute`] (the cursor is owned by the host's cursor
/// object, not by the operation).
#[derive(Debug, Clone)]
pub enum RequestOperation {
    /// `IDBObjectStore.put` (§4.5 add or put, overwriting).
    Put {
        db_name: String,
        store_name: String,
        key: Option<IdbKey>,
        value: String,
    },
    /// `IDBObjectStore.add` (§4.5 add or put, `ConstraintError` on duplicate).
    Add {
        db_name: String,
        store_name: String,
        key: Option<IdbKey>,
        value: String,
    },
    /// `IDBObjectStore.get`.
    Get {
        db_name: String,
        store_name: String,
        query: KeyQuery,
    },
    /// `IDBObjectStore.getKey`.
    GetKey {
        db_name: String,
        store_name: String,
        query: KeyQuery,
    },
    /// `IDBObjectStore.getAll`.
    GetAll {
        db_name: String,
        store_name: String,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBObjectStore.getAllKeys`.
    GetAllKeys {
        db_name: String,
        store_name: String,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBObjectStore.delete`.
    Delete {
        db_name: String,
        store_name: String,
        target: DeleteTarget,
    },
    /// `IDBObjectStore.clear`.
    Clear { db_name: String, store_name: String },
    /// `IDBObjectStore.count`.
    Count {
        db_name: String,
        store_name: String,
        range: Option<IdbKeyRange>,
    },
    /// `IDBIndex.get`.
    IndexGet {
        db_name: String,
        store_name: String,
        index_name: String,
        query: KeyQuery,
    },
    /// `IDBIndex.getKey`.
    IndexGetKey {
        db_name: String,
        store_name: String,
        index_name: String,
        query: KeyQuery,
    },
    /// `IDBIndex.getAll`.
    IndexGetAll {
        db_name: String,
        store_name: String,
        index_name: String,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBIndex.getAllKeys`.
    IndexGetAllKeys {
        db_name: String,
        store_name: String,
        index_name: String,
        range: Option<IdbKeyRange>,
        count: Option<u32>,
    },
    /// `IDBIndex.count`.
    IndexCount {
        db_name: String,
        store_name: String,
        index_name: String,
        range: Option<IdbKeyRange>,
    },
    /// `openCursor` / `openKeyCursor` (§6.7 open a cursor): position the
    /// unpositioned cursor on its first record.
    CursorOpen,
    /// `IDBCursor.continue(key?)` (§6.7 iterate a cursor).
    CursorContinue { key: Option<IdbKey> },
    /// `IDBCursor.advance(count)` (§6.7 iterate a cursor).
    CursorAdvance { count: u32 },
    /// `IDBCursor.continuePrimaryKey(key, primaryKey)` (§6.7 iterate a cursor).
    CursorContinuePrimaryKey { key: IdbKey, primary_key: IdbKey },
    /// `IDBCursor.update(value)` (§4.9): write `value` (JSON) at the
    /// cursor's current record.
    CursorUpdate { value: String },
    /// `IDBCursor.delete()` (§4.9): delete the cursor's current record.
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
    /// Run the operation against `backend`.  The cursor variants need the
    /// cursor's state in `cursor`; a cursor variant without one is an
    /// `Internal` error (a caller bug), and the other variants ignore it.
    ///
    /// # Errors
    ///
    /// Whatever the underlying `ops` / `index` / `cursor` algorithm returns.
    #[allow(clippy::too_many_lines)] // a flat dispatch, one arm per operation; splitting would need unreachable arms
    pub fn execute(
        &self,
        backend: &IdbBackend,
        cursor: Option<&mut IdbCursorState>,
    ) -> Result<RequestResult, BackendError> {
        match self {
            Self::Put {
                db_name,
                store_name,
                key,
                value,
            } => ops::put(backend, db_name, store_name, key.clone(), value)
                .map(RequestResult::StoredKey),
            Self::Add {
                db_name,
                store_name,
                key,
                value,
            } => ops::add(backend, db_name, store_name, key.clone(), value)
                .map(RequestResult::StoredKey),
            Self::Get {
                db_name,
                store_name,
                query,
            } => match query {
                KeyQuery::Key(k) => {
                    ops::get(backend, db_name, store_name, k).map(RequestResult::Value)
                }
                KeyQuery::Range(r) => ops::get_all(backend, db_name, store_name, Some(r), Some(1))
                    .map(|rows| {
                        RequestResult::Value(rows.into_iter().next().map(|(_, json)| json))
                    }),
            },
            Self::GetKey {
                db_name,
                store_name,
                query,
            } => match query {
                KeyQuery::Key(k) => {
                    ops::get_key(backend, db_name, store_name, k).map(RequestResult::Key)
                }
                KeyQuery::Range(r) => {
                    ops::get_all_keys(backend, db_name, store_name, Some(r), Some(1))
                        .map(|keys| RequestResult::Key(keys.into_iter().next()))
                }
            },
            Self::GetAll {
                db_name,
                store_name,
                range,
                count,
            } => ops::get_all(backend, db_name, store_name, range.as_ref(), *count).map(|rows| {
                RequestResult::Values(rows.into_iter().map(|(_, json)| json).collect())
            }),
            Self::GetAllKeys {
                db_name,
                store_name,
                range,
                count,
            } => ops::get_all_keys(backend, db_name, store_name, range.as_ref(), *count)
                .map(RequestResult::Keys),
            Self::Delete {
                db_name,
                store_name,
                target,
            } => ops::delete(backend, db_name, store_name, target).map(|()| RequestResult::Done),
            Self::Clear {
                db_name,
                store_name,
            } => ops::clear(backend, db_name, store_name).map(|()| RequestResult::Done),
            Self::Count {
                db_name,
                store_name,
                range,
            } => ops::count(backend, db_name, store_name, range.as_ref()).map(RequestResult::Count),
            Self::IndexGet {
                db_name,
                store_name,
                index_name,
                query,
            } => match query {
                KeyQuery::Key(k) => index::index_get(backend, db_name, store_name, index_name, k)
                    .map(RequestResult::Value),
                KeyQuery::Range(r) => {
                    index::index_get_all(backend, db_name, store_name, index_name, Some(r), Some(1))
                        .map(|rows| {
                            RequestResult::Value(rows.into_iter().next().map(|(_, json)| json))
                        })
                }
            },
            Self::IndexGetKey {
                db_name,
                store_name,
                index_name,
                query,
            } => match query {
                KeyQuery::Key(k) => {
                    index::index_get_key(backend, db_name, store_name, index_name, k)
                        .map(RequestResult::Key)
                }
                KeyQuery::Range(r) => index::index_get_all_keys(
                    backend,
                    db_name,
                    store_name,
                    index_name,
                    Some(r),
                    Some(1),
                )
                .map(|keys| RequestResult::Key(keys.into_iter().next())),
            },
            Self::IndexGetAll {
                db_name,
                store_name,
                index_name,
                range,
                count,
            } => index::index_get_all(
                backend,
                db_name,
                store_name,
                index_name,
                range.as_ref(),
                *count,
            )
            .map(|rows| RequestResult::Values(rows.into_iter().map(|(_, json)| json).collect())),
            Self::IndexGetAllKeys {
                db_name,
                store_name,
                index_name,
                range,
                count,
            } => index::index_get_all_keys(
                backend,
                db_name,
                store_name,
                index_name,
                range.as_ref(),
                *count,
            )
            .map(RequestResult::Keys),
            Self::IndexCount {
                db_name,
                store_name,
                index_name,
                range,
            } => index::index_count(backend, db_name, store_name, index_name, range.as_ref())
                .map(RequestResult::Count),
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
}

fn require_cursor(
    cursor: Option<&mut IdbCursorState>,
) -> Result<&mut IdbCursorState, BackendError> {
    cursor.ok_or_else(|| BackendError::Internal("cursor operation without a cursor state".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor::{CursorDirection, CursorSource};

    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "s", None, false).unwrap();
        b.create_object_store("db", "people", Some("id"), false)
            .unwrap();
        index::create_index(&b, "db", "people", "by_age", "age", false, false).unwrap();
        for i in 1..=3_i32 {
            let k = IdbKey::Number(f64::from(i));
            ops::put(&b, "db", "s", Some(k), &format!(r#"{{"v":{i}}}"#)).unwrap();
            ops::put(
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

    fn s_op(f: impl FnOnce(String, String) -> RequestOperation) -> RequestOperation {
        f("db".into(), "s".into())
    }

    fn k(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    #[test]
    fn put_and_add_match_ops() {
        let b = setup();
        let put = RequestOperation::Put {
            db_name: "db".into(),
            store_name: "s".into(),
            key: Some(k(9)),
            value: r#""nine""#.into(),
        };
        assert_eq!(run(&b, &put).unwrap(), RequestResult::StoredKey(k(9)));
        assert_eq!(
            ops::get(&b, "db", "s", &k(9)).unwrap().as_deref(),
            Some(r#""nine""#)
        );
        let add = RequestOperation::Add {
            db_name: "db".into(),
            store_name: "s".into(),
            key: Some(k(9)),
            value: r#""again""#.into(),
        };
        assert!(matches!(
            run(&b, &add),
            Err(BackendError::ConstraintError(_))
        ));
    }

    #[test]
    fn store_reads_match_ops() {
        let b = setup();
        let range = || IdbKeyRange::bound(k(1), k(2), false, false).unwrap();
        // get: key and range forms
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::Get {
                db_name: d,
                store_name: s,
                query: KeyQuery::Key(k(2)),
            }),
        )
        .unwrap();
        assert_eq!(
            got,
            RequestResult::Value(ops::get(&b, "db", "s", &k(2)).unwrap())
        );
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::Get {
                db_name: d,
                store_name: s,
                query: KeyQuery::Range(range()),
            }),
        )
        .unwrap();
        assert_eq!(got, RequestResult::Value(Some(r#"{"v":1}"#.into())));
        // get on a miss
        let miss = run(
            &b,
            &s_op(|d, s| RequestOperation::Get {
                db_name: d,
                store_name: s,
                query: KeyQuery::Key(k(99)),
            }),
        )
        .unwrap();
        assert_eq!(miss, RequestResult::Value(None));
        // getKey
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::GetKey {
                db_name: d,
                store_name: s,
                query: KeyQuery::Range(range()),
            }),
        )
        .unwrap();
        assert_eq!(got, RequestResult::Key(Some(k(1))));
        // getAll / getAllKeys / count
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::GetAll {
                db_name: d,
                store_name: s,
                range: Some(range()),
                count: None,
            }),
        )
        .unwrap();
        assert_eq!(
            got,
            RequestResult::Values(vec![r#"{"v":1}"#.into(), r#"{"v":2}"#.into()])
        );
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::GetAllKeys {
                db_name: d,
                store_name: s,
                range: None,
                count: Some(2),
            }),
        )
        .unwrap();
        assert_eq!(got, RequestResult::Keys(vec![k(1), k(2)]));
        let got = run(
            &b,
            &s_op(|d, s| RequestOperation::Count {
                db_name: d,
                store_name: s,
                range: None,
            }),
        )
        .unwrap();
        assert_eq!(got, RequestResult::Count(3));
    }

    #[test]
    fn delete_and_clear_match_ops() {
        let b = setup();
        let del = s_op(|d, s| RequestOperation::Delete {
            db_name: d,
            store_name: s,
            target: DeleteTarget::Key(k(1)),
        });
        assert_eq!(run(&b, &del).unwrap(), RequestResult::Done);
        assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 2);
        let clear = s_op(|d, s| RequestOperation::Clear {
            db_name: d,
            store_name: s,
        });
        assert_eq!(run(&b, &clear).unwrap(), RequestResult::Done);
        assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 0);
    }

    #[test]
    fn index_reads_match_index_fns() {
        let b = setup();
        let mk = |q: KeyQuery| RequestOperation::IndexGet {
            db_name: "db".into(),
            store_name: "people".into(),
            index_name: "by_age".into(),
            query: q,
        };
        let got = run(&b, &mk(KeyQuery::Key(k(20)))).unwrap();
        assert_eq!(
            got,
            RequestResult::Value(index::index_get(&b, "db", "people", "by_age", &k(20)).unwrap())
        );
        let range = IdbKeyRange::lower_bound(k(20), false);
        let got = run(&b, &mk(KeyQuery::Range(range))).unwrap();
        assert_eq!(
            got,
            RequestResult::Value(Some(r#"{"id":2,"age":20}"#.into()))
        );
        let keys = run(
            &b,
            &RequestOperation::IndexGetAllKeys {
                db_name: "db".into(),
                store_name: "people".into(),
                index_name: "by_age".into(),
                range: None,
                count: None,
            },
        )
        .unwrap();
        assert_eq!(keys, RequestResult::Keys(vec![k(1), k(2), k(3)]));
        let key = run(
            &b,
            &RequestOperation::IndexGetKey {
                db_name: "db".into(),
                store_name: "people".into(),
                index_name: "by_age".into(),
                query: KeyQuery::Key(k(30)),
            },
        )
        .unwrap();
        assert_eq!(key, RequestResult::Key(Some(k(3))));
        let n = run(
            &b,
            &RequestOperation::IndexCount {
                db_name: "db".into(),
                store_name: "people".into(),
                index_name: "by_age".into(),
                range: None,
            },
        )
        .unwrap();
        assert_eq!(n, RequestResult::Count(3));
        let vals = run(
            &b,
            &RequestOperation::IndexGetAll {
                db_name: "db".into(),
                store_name: "people".into(),
                index_name: "by_age".into(),
                range: None,
                count: Some(1),
            },
        )
        .unwrap();
        assert!(matches!(vals, RequestResult::Values(v) if v.len() == 1));
    }

    fn store_cursor(b: &IdbBackend, key_only: bool) -> IdbCursorState {
        let _ = b;
        IdbCursorState::new(
            CursorSource::ObjectStore {
                db_name: "db".into(),
                store_name: "s".into(),
            },
            None,
            CursorDirection::Next,
            key_only,
        )
    }

    #[test]
    fn cursor_operations_match_cursor_fns() {
        let b = setup();
        let mut cur = store_cursor(&b, false);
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
    fn cursor_update_and_delete_match_cursor_fns() {
        let b = setup();
        let mut cur = store_cursor(&b, false);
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

    #[test]
    fn continue_primary_key_matches_cursor_fn() {
        let b = setup();
        let mut cur = IdbCursorState::new(
            CursorSource::Index {
                db_name: "db".into(),
                store_name: "people".into(),
                index_name: "by_age".into(),
            },
            None,
            CursorDirection::Next,
            true,
        );
        RequestOperation::CursorOpen
            .execute(&b, Some(&mut cur))
            .unwrap();
        let op = RequestOperation::CursorContinuePrimaryKey {
            key: k(20),
            primary_key: k(2),
        };
        assert_eq!(
            op.execute(&b, Some(&mut cur)).unwrap(),
            RequestResult::CursorMoved
        );
        assert_eq!(cur.current().unwrap().primary_key, k(2));
    }
}
