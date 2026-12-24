//! `IndexedDB` cursor implementation.
//!
//! Cursors iterate over object store or index records in key order.
//! State is tracked externally (in the JS bridge) via `IdbCursorState`.

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::ops;
use crate::source::{KeyQuery, RecordSource};

/// Cursor iteration direction (W3C `IndexedDB` 3.0 §2.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorDirection {
    /// Iterate in ascending key order.
    Next,
    /// Ascending, skip duplicate index keys.
    NextUnique,
    /// Iterate in descending key order.
    Prev,
    /// Descending, skip duplicate index keys.
    PrevUnique,
}

impl CursorDirection {
    /// Parse from JS string value.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "next" => Some(Self::Next),
            "nextunique" => Some(Self::NextUnique),
            "prev" => Some(Self::Prev),
            "prevunique" => Some(Self::PrevUnique),
            _ => None,
        }
    }

    pub(crate) fn is_forward(self) -> bool {
        matches!(self, Self::Next | Self::NextUnique)
    }

    pub(crate) fn is_unique(self) -> bool {
        matches!(self, Self::NextUnique | Self::PrevUnique)
    }

    fn order_clause(self) -> &'static str {
        if self.is_forward() {
            "ASC"
        } else {
            "DESC"
        }
    }
}

/// A single cursor position entry.
#[derive(Debug, Clone)]
pub struct CursorEntry {
    /// The key at the current position (index key for index cursors).
    pub key: IdbKey,
    /// The primary key (same as `key` for object store cursors).
    pub primary_key: IdbKey,
    /// The record value (only for value cursors, `None` for key-only cursors).
    pub value: Option<String>,
}

/// Cursor state — tracks position, direction, and whether the cursor is exhausted.
pub struct IdbCursorState {
    source: RecordSource,
    direction: CursorDirection,
    range: Option<IdbKeyRange>,
    key_only: bool,
    current: Option<CursorEntry>,
}

impl IdbCursorState {
    /// Returns the entry the cursor moved to, or `None` if it is unpositioned or
    /// exhausted.  The entry stays when its record is changed or deleted.
    pub fn current(&self) -> Option<&CursorEntry> {
        self.current.as_ref()
    }

    /// Returns the direction.
    pub fn direction(&self) -> CursorDirection {
        self.direction
    }

    /// Returns the source.
    pub fn source(&self) -> &RecordSource {
        &self.source
    }

    /// Returns whether this is a key-only cursor.
    pub fn is_key_only(&self) -> bool {
        self.key_only
    }

    /// Build an unpositioned cursor over `source`: the cursor creation of
    /// W3C `IndexedDB` 3.0 §4.5 (store) / §4.6 (index) `openCursor()` /
    /// `openKeyCursor()` step 6 (its source, range, direction and key-only
    /// flag; the cursor has no position yet).  It holds no record until
    /// [`Self::position_first`] runs (the position is a backend read).
    #[must_use]
    pub fn new(
        source: RecordSource,
        range: Option<IdbKeyRange>,
        direction: CursorDirection,
        key_only: bool,
    ) -> Self {
        Self {
            source,
            direction,
            range,
            key_only,
            current: None,
        }
    }

    /// A cursor over `source` at (`key`, `primary_key`), for the checks' tables.
    #[cfg(test)]
    pub(crate) fn positioned(
        source: RecordSource,
        direction: CursorDirection,
        key: IdbKey,
        primary_key: IdbKey,
    ) -> Self {
        Self {
            current: Some(CursorEntry {
                key,
                primary_key,
                value: None,
            }),
            ..Self::new(source, None, direction, true)
        }
    }

    /// Position the cursor on its first record in range and direction order
    /// (or leave it exhausted when there is none) — the operation of
    /// `openCursor()` / `openKeyCursor()` step 7, §6.7 "iterate a cursor" run
    /// with an undefined position.  Both store and index cursors share the row fetch of
    /// `advance_one` from "no current record".
    pub fn position_first(&mut self, backend: &IdbBackend) -> Result<(), BackendError> {
        self.current = None;
        advance_one(backend, self, None)
    }
}

/// Advance the cursor by `count` positions.
///
/// The caller has checked `count` with
/// [`advance_count_is_valid`](crate::cursor_checks::advance_count_is_valid).
pub fn advance(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
    count: u32,
) -> Result<(), BackendError> {
    for _ in 0..count {
        advance_one(backend, state, None)?;
        if state.current.is_none() {
            break;
        }
    }
    Ok(())
}

/// Continue the cursor to the next position, optionally to a specific key.
///
/// The caller has checked `target_key` with
/// [`check_continue_key`](crate::cursor_checks::check_continue_key).
pub fn continue_cursor(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
    target_key: Option<&IdbKey>,
) -> Result<(), BackendError> {
    advance_one(backend, state, target_key)
}

/// Continue the cursor to a specific (index key, primary key) position.
///
/// W3C `IndexedDB` §4.9 `continuePrimaryKey(key, primaryKey)`.  The caller has
/// checked the cursor with
/// [`check_continue_primary_key_source`](crate::cursor_checks::check_continue_primary_key_source)
/// and the keys with
/// [`check_continue_primary_key`](crate::cursor_checks::check_continue_primary_key).
pub fn continue_primary_key(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
    key: &IdbKey,
    primary_key: &IdbKey,
) -> Result<(), BackendError> {
    // Stepwise advance using full (key, primaryKey) ordering to avoid
    // skipping entries when multiple rows share the same index key.
    let forward = state.direction.is_forward();
    loop {
        advance_one(backend, state, None)?;
        let Some(entry) = &state.current else { break };
        let at_or_past = if forward {
            entry.key > *key || (entry.key == *key && entry.primary_key >= *primary_key)
        } else {
            entry.key < *key || (entry.key == *key && entry.primary_key <= *primary_key)
        };
        if at_or_past {
            break;
        }
    }

    Ok(())
}

/// `IDBCursor.update()` (§4.9) step 10: store `new_value` at the cursor's
/// effective key.  "If the record has been deleted since the cursor moved to it,
/// a new record will be created" (its NOTE).
///
/// Only valid for readwrite cursors on object stores (not key-only).  The
/// caller has checked an in-line key with
/// [`check_cursor_update_key`](crate::cursor_checks::check_cursor_update_key).
pub fn update_current(
    backend: &IdbBackend,
    state: &IdbCursorState,
    new_value: &str,
) -> Result<(), BackendError> {
    let key = effective_key(state)?;
    let (db_name, store_name) = state.source.db_and_store();
    ops::put_at_cursor(backend, db_name, store_name, key, new_value)
}

/// `IDBCursor.delete()` (§4.9) step 7: §6.4 delete records at the cursor's
/// effective key, which succeeds when the record is already gone.
pub fn delete_current(backend: &IdbBackend, state: &IdbCursorState) -> Result<(), BackendError> {
    let key = effective_key(state)?.clone();
    let (db_name, store_name) = state.source.db_and_store();
    ops::delete(backend, db_name, store_name, &KeyQuery::Key(key))
}

// -- Internal helpers --

/// The cursor's effective key.  The host's got value flag keeps `update()` and
/// `delete()` from a cursor without a position.
fn effective_key(state: &IdbCursorState) -> Result<&IdbKey, BackendError> {
    state
        .current
        .as_ref()
        .map(|entry| &entry.primary_key)
        .ok_or_else(|| BackendError::InvalidStateError("cursor has no current value".into()))
}

fn advance_one(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
    target_key: Option<&IdbKey>,
) -> Result<(), BackendError> {
    let (after, after_pk) = if let Some(target) = target_key {
        (Some(target.clone()), None)
    } else {
        // "Iterate a cursor" step 9.1: the unique directions compare only the
        // record's key with the position, so they leave the whole key behind.
        let key = state.current.as_ref().map(|e| e.key.clone());
        let pk = state
            .current
            .as_ref()
            .filter(|_| !state.direction.is_unique())
            .map(|e| e.primary_key.clone());
        (key, pk)
    };

    let rows = match &state.source {
        RecordSource::ObjectStore {
            db_name,
            store_name,
        } => {
            if target_key.is_some() {
                fetch_store_rows_from(
                    backend,
                    db_name,
                    store_name,
                    state.range.as_ref(),
                    state.direction,
                    1,
                    after.as_ref(),
                    true,
                )?
            } else {
                fetch_store_rows(
                    backend,
                    db_name,
                    store_name,
                    state.range.as_ref(),
                    state.direction,
                    1,
                    after.as_ref(),
                )?
            }
        }
        RecordSource::Index {
            db_name,
            store_name,
            index_name,
        } => {
            if target_key.is_some() {
                fetch_index_rows_from(
                    backend,
                    db_name,
                    store_name,
                    index_name,
                    state.range.as_ref(),
                    state.direction,
                    1,
                    after.as_ref(),
                    None, // targeted continue uses key-only boundary
                    true,
                )?
            } else {
                fetch_index_rows(
                    backend,
                    db_name,
                    store_name,
                    index_name,
                    state.range.as_ref(),
                    state.direction,
                    1,
                    after.as_ref(),
                    after_pk.as_ref(),
                )?
            }
        }
    };

    state.current = rows.into_iter().next();
    Ok(())
}

/// Fetch rows from an object store with optional "after" boundary (exclusive).
fn fetch_store_rows(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    limit: u32,
    after: Option<&IdbKey>,
) -> Result<Vec<CursorEntry>, BackendError> {
    fetch_store_rows_from(
        backend, db_name, store_name, range, direction, limit, after, false,
    )
}

#[allow(clippy::too_many_arguments)]
fn fetch_store_rows_from(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    limit: u32,
    after: Option<&IdbKey>,
    inclusive: bool,
) -> Result<Vec<CursorEntry>, BackendError> {
    let table = backend.data_table(db_name, store_name);
    let order = direction.order_clause();

    let mut conditions = Vec::new();
    let mut params: Vec<Vec<u8>> = Vec::new();

    // Range conditions
    if let Some(r) = range {
        let (clause, rp) = r.to_sql_clause("key_data");
        if clause != "1=1" {
            conditions.push(clause);
            params.extend(rp);
        }
    }

    // After-cursor condition
    if let Some(after_key) = after {
        let op = if inclusive {
            if direction.is_forward() {
                ">="
            } else {
                "<="
            }
        } else if direction.is_forward() {
            ">"
        } else {
            "<"
        };
        conditions.push(format!("key_data {op} ?"));
        params.push(after_key.serialize());
    }

    let where_clause = if conditions.is_empty() {
        "1=1".to_owned()
    } else {
        conditions.join(" AND ")
    };

    let sql = format!(
        "SELECT key_data, value FROM [{table}] WHERE {where_clause} ORDER BY key_data {order} LIMIT {limit}"
    );

    let mut stmt = backend.conn().prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();

    let rows = stmt
        .query_map(param_refs.as_slice(), |row| {
            let kb: Vec<u8> = row.get(0)?;
            let val: String = row.get(1)?;
            Ok((kb, val))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut entries = Vec::new();
    for (kb, val) in rows {
        if let Some(key) = IdbKey::deserialize(&kb) {
            entries.push(CursorEntry {
                key: key.clone(),
                primary_key: key,
                value: Some(val),
            });
        }
    }
    Ok(entries)
}

/// Fetch rows from an index with optional "after" boundary (exclusive).
#[allow(clippy::too_many_arguments)]
fn fetch_index_rows(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    index_name: &str,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    limit: u32,
    after: Option<&IdbKey>,
    after_pk: Option<&IdbKey>,
) -> Result<Vec<CursorEntry>, BackendError> {
    fetch_index_rows_from(
        backend, db_name, store_name, index_name, range, direction, limit, after, after_pk, false,
    )
}

#[allow(clippy::too_many_arguments)]
fn fetch_index_rows_from(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    index_name: &str,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    limit: u32,
    after: Option<&IdbKey>,
    after_pk: Option<&IdbKey>,
    inclusive: bool,
) -> Result<Vec<CursorEntry>, BackendError> {
    let idx_table = crate::index::index_table_name_for(db_name, store_name, index_name);
    let data_table = backend.data_table(db_name, store_name);
    let order = direction.order_clause();

    let mut conditions = Vec::new();
    let mut params: Vec<Vec<u8>> = Vec::new();

    if let Some(r) = range {
        let (clause, rp) = r.to_sql_clause("i.index_key");
        if clause != "1=1" {
            conditions.push(clause);
            params.extend(rp);
        }
    }

    if let Some(after_key) = after {
        let key_bytes = after_key.serialize();
        if let Some(pk) = after_pk {
            // Composite (index_key, primary_key) boundary for non-unique cursors.
            // (key > ?) OR (key = ? AND pk > ?)  [forward, exclusive]
            // (key > ?) OR (key = ? AND pk >= ?) [forward, inclusive]
            let (strict_op, pk_op) = if direction.is_forward() {
                (">", if inclusive { ">=" } else { ">" })
            } else {
                ("<", if inclusive { "<=" } else { "<" })
            };
            conditions.push(format!(
                "(i.index_key {strict_op} ? OR (i.index_key = ? AND i.primary_key {pk_op} ?))"
            ));
            params.push(key_bytes.clone());
            params.push(key_bytes);
            params.push(pk.serialize());
        } else {
            // Key-only boundary (unique cursors or targeted continue)
            let op = if inclusive {
                if direction.is_forward() {
                    ">="
                } else {
                    "<="
                }
            } else if direction.is_forward() {
                ">"
            } else {
                "<"
            };
            conditions.push(format!("i.index_key {op} ?"));
            params.push(key_bytes);
        }
    }

    let where_clause = if conditions.is_empty() {
        "1=1".to_owned()
    } else {
        conditions.join(" AND ")
    };

    let sql = if direction.is_unique() {
        // "Iterate a cursor" step 9.1: both unique directions find the first
        // record of an index key, the one with the lowest primary key.
        format!(
            "SELECT u.index_key, u.primary_key, d.value \
             FROM ( \
               SELECT i.index_key, MIN(i.primary_key) AS primary_key \
               FROM [{idx_table}] i \
               WHERE {where_clause} \
               GROUP BY i.index_key \
               ORDER BY i.index_key {order} \
               LIMIT {limit} \
             ) u \
             JOIN [{data_table}] d ON u.primary_key = d.key_data \
             ORDER BY u.index_key {order}"
        )
    } else {
        format!(
            "SELECT i.index_key, i.primary_key, d.value \
             FROM [{idx_table}] i \
             JOIN [{data_table}] d ON i.primary_key = d.key_data \
             WHERE {where_clause} \
             ORDER BY i.index_key {order}, i.primary_key {order} \
             LIMIT {limit}"
        )
    };

    let mut stmt = backend.conn().prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();

    let rows = stmt
        .query_map(param_refs.as_slice(), |row| {
            let ik: Vec<u8> = row.get(0)?;
            let pk: Vec<u8> = row.get(1)?;
            let val: String = row.get(2)?;
            Ok((ik, pk, val))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut entries = Vec::new();
    for (ik, pk, val) in rows {
        if let (Some(index_key), Some(primary_key)) =
            (IdbKey::deserialize(&ik), IdbKey::deserialize(&pk))
        {
            entries.push(CursorEntry {
                key: index_key,
                primary_key,
                value: Some(val),
            });
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index;

    fn open_store_cursor(
        b: &IdbBackend,
        db: &str,
        store: &str,
        range: Option<IdbKeyRange>,
        direction: CursorDirection,
        key_only: bool,
    ) -> Result<IdbCursorState, BackendError> {
        let source = RecordSource::ObjectStore {
            db_name: db.to_owned(),
            store_name: store.to_owned(),
        };
        let mut c = IdbCursorState::new(source, range, direction, key_only);
        c.position_first(b)?;
        Ok(c)
    }

    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "items", None, false).unwrap();
        for i in 1..=5 {
            #[allow(clippy::cast_precision_loss)]
            ops::test_support::put(
                &b,
                "db",
                "items",
                Some(IdbKey::Number(f64::from(i))),
                &format!(r#"{{"val":{i}}}"#),
            )
            .unwrap();
        }
        b
    }

    #[test]
    fn cursor_forward_iteration() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        let mut keys = Vec::new();
        while let Some(entry) = cur.current() {
            keys.push(entry.key.clone());
            continue_cursor(&b, &mut cur, None).unwrap();
        }
        assert_eq!(
            keys,
            vec![
                IdbKey::Number(1.0),
                IdbKey::Number(2.0),
                IdbKey::Number(3.0),
                IdbKey::Number(4.0),
                IdbKey::Number(5.0),
            ]
        );
    }

    #[test]
    fn cursor_reverse_iteration() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Prev, false).unwrap();

        let mut keys = Vec::new();
        while let Some(entry) = cur.current() {
            keys.push(entry.key.clone());
            continue_cursor(&b, &mut cur, None).unwrap();
        }
        assert_eq!(
            keys,
            vec![
                IdbKey::Number(5.0),
                IdbKey::Number(4.0),
                IdbKey::Number(3.0),
                IdbKey::Number(2.0),
                IdbKey::Number(1.0),
            ]
        );
    }

    #[test]
    fn cursor_with_range() {
        let b = setup();
        let range =
            IdbKeyRange::bound(IdbKey::Number(2.0), IdbKey::Number(4.0), false, false).unwrap();
        let mut cur =
            open_store_cursor(&b, "db", "items", Some(range), CursorDirection::Next, false)
                .unwrap();

        let mut keys = Vec::new();
        while let Some(entry) = cur.current() {
            keys.push(entry.key.clone());
            continue_cursor(&b, &mut cur, None).unwrap();
        }
        assert_eq!(
            keys,
            vec![
                IdbKey::Number(2.0),
                IdbKey::Number(3.0),
                IdbKey::Number(4.0),
            ]
        );
    }

    #[test]
    fn cursor_advance() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        advance(&b, &mut cur, 3).unwrap();
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(4.0));
    }

    #[test]
    fn continue_with_target_key() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        assert_eq!(cur.current().unwrap().key, IdbKey::Number(1.0));
        continue_cursor(&b, &mut cur, Some(&IdbKey::Number(4.0))).unwrap();
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(4.0));
    }

    #[test]
    fn cursor_delete_current() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        // Position at key 1.0
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(1.0));

        delete_current(&b, &cur).unwrap();
        // The position does not change (§4.9 delete steps 7-8).
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(1.0));

        // Continue should go to 2.0
        continue_cursor(&b, &mut cur, None).unwrap();
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(2.0));

        // Verify 1.0 is actually deleted
        assert!(ops::get(&b, "db", "items", &IdbKey::Number(1.0))
            .unwrap()
            .is_none());
    }

    /// §4.9 delete steps 7-8 run §6.4 "delete records", which succeeds when
    /// there is no record.
    #[test]
    fn cursor_double_delete_succeeds() {
        let b = setup();
        let cur = open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        delete_current(&b, &cur).unwrap();
        delete_current(&b, &cur).unwrap();
        assert_eq!(ops::count(&b, "db", "items", None).unwrap(), 4);
    }

    #[test]
    fn cursor_update_current() {
        let b = setup();
        let cur = open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        assert_eq!(cur.current().unwrap().key, IdbKey::Number(1.0));
        update_current(&b, &cur, r#"{"val":999}"#).unwrap();

        let val = ops::get(&b, "db", "items", &IdbKey::Number(1.0))
            .unwrap()
            .unwrap();
        assert_eq!(val, r#"{"val":999}"#);
    }

    /// §4.9 update step 10 and its NOTE: "if the record has been deleted since
    /// the cursor moved to it, a new record will be created".
    #[test]
    fn cursor_update_after_delete_creates_a_record() {
        let b = setup();
        let cur = open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        delete_current(&b, &cur).unwrap();
        update_current(&b, &cur, r#""new""#).unwrap();
        assert_eq!(
            ops::get(&b, "db", "items", &IdbKey::Number(1.0)).unwrap(),
            Some(r#""new""#.to_owned())
        );
    }

    /// A store with the indexes `a` and `z` on `n`, a record, and a cursor on
    /// it.  `z`'s table is dropped, so index maintenance fails after `a`.
    fn setup_failing_index() -> (IdbBackend, IdbCursorState) {
        let b = setup();
        for name in ["a", "z"] {
            index::create_index(&b, "db", "items", name, "val", false, false).unwrap();
        }
        let cur = open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        let table = index::index_table_name_for("db", "items", "z");
        b.conn()
            .execute_batch(&format!("DROP TABLE [{table}]"))
            .unwrap();
        (b, cur)
    }

    fn assert_first_record_unchanged(b: &IdbBackend) {
        let one = IdbKey::Number(1.0);
        assert_eq!(
            ops::get(b, "db", "items", &one).unwrap().as_deref(),
            Some(r#"{"val":1}"#)
        );
        assert_eq!(
            index::index_get_key(b, "db", "items", "a", &one).unwrap(),
            Some(one)
        );
    }

    /// §5.6 step 5.4: "revert all changes made by operation".
    #[test]
    fn a_failed_cursor_update_changes_nothing() {
        let (b, cur) = setup_failing_index();
        update_current(&b, &cur, r#"{"val":999}"#).unwrap_err();
        assert_first_record_unchanged(&b);
    }

    #[test]
    fn a_failed_cursor_delete_changes_nothing() {
        let (b, cur) = setup_failing_index();
        delete_current(&b, &cur).unwrap_err();
        assert_first_record_unchanged(&b);
    }

    #[test]
    fn cursor_exhaustion() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();

        // Advance past all items
        advance(&b, &mut cur, 10).unwrap();
        assert!(cur.current().is_none());
    }

    #[test]
    fn index_cursor_forward() {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "users", Some("id"), false)
            .unwrap();
        index::create_index(&b, "db", "users", "by_age", "age", false, false).unwrap();

        for (id, age) in [(1.0, 30.0), (2.0, 20.0), (3.0, 25.0)] {
            let val = format!(r#"{{"id":{id},"age":{age}}}"#);
            let key = ops::test_support::put(&b, "db", "users", None, &val).unwrap();
            index::update_indexes_for_put(&b, "db", "users", &key, &val).unwrap();
        }

        let mut cur = IdbCursorState::new(
            RecordSource::Index {
                db_name: "db".into(),
                store_name: "users".into(),
                index_name: "by_age".into(),
            },
            None,
            CursorDirection::Next,
            false,
        );
        assert!(
            cur.current().is_none(),
            "unpositioned before position_first"
        );
        cur.position_first(&b).unwrap();

        let mut ages = Vec::new();
        while let Some(entry) = cur.current() {
            ages.push(entry.key.clone());
            continue_cursor(&b, &mut cur, None).unwrap();
        }
        // Should be ordered by age (index key)
        assert_eq!(
            ages,
            vec![
                IdbKey::Number(20.0),
                IdbKey::Number(25.0),
                IdbKey::Number(30.0),
            ]
        );
    }

    /// Index keys "a" (primary keys 1, 2, 3), "b" (4) and "c" (5, 6).
    fn setup_duplicate_index_keys() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "items", Some("id"), false)
            .unwrap();
        index::create_index(&b, "db", "items", "by_tag", "tag", false, false).unwrap();
        for (id, tag) in [(1, "a"), (2, "a"), (3, "a"), (4, "b"), (5, "c"), (6, "c")] {
            let val = format!(r#"{{"id":{id},"tag":"{tag}"}}"#);
            let key = ops::test_support::put(&b, "db", "items", None, &val).unwrap();
            index::update_indexes_for_put(&b, "db", "items", &key, &val).unwrap();
        }
        b
    }

    fn open_tag_cursor(b: &IdbBackend, direction: CursorDirection) -> IdbCursorState {
        let source = RecordSource::Index {
            db_name: "db".into(),
            store_name: "items".into(),
            index_name: "by_tag".into(),
        };
        let mut c = IdbCursorState::new(source, None, direction, false);
        c.position_first(b).unwrap();
        c
    }

    /// The entry the cursor is at is the record `id` with the index key `tag`.
    fn assert_at(cur: &IdbCursorState, tag: &str, id: i32) {
        let entry = cur.current().unwrap();
        assert_eq!(entry.key, IdbKey::String(tag.into()));
        assert_eq!(entry.primary_key, IdbKey::Number(f64::from(id)));
        assert_eq!(
            entry.value.as_deref(),
            Some(format!(r#"{{"id":{id},"tag":"{tag}"}}"#).as_str())
        );
    }

    #[test]
    fn unique_cursors_visit_the_first_record_of_each_index_key() {
        let b = setup_duplicate_index_keys();
        for (direction, records) in [
            (CursorDirection::NextUnique, [("a", 1), ("b", 4), ("c", 5)]),
            (CursorDirection::PrevUnique, [("c", 5), ("b", 4), ("a", 1)]),
        ] {
            let mut cur = open_tag_cursor(&b, direction);
            for (tag, id) in records {
                assert_at(&cur, tag, id);
                continue_cursor(&b, &mut cur, None).unwrap();
            }
            assert!(cur.current().is_none());

            let mut cur = open_tag_cursor(&b, direction);
            advance(&b, &mut cur, 2).unwrap();
            let (tag, id) = records[2];
            assert_at(&cur, tag, id);
            advance(&b, &mut cur, 2).unwrap();
            assert!(cur.current().is_none());

            let mut cur = open_tag_cursor(&b, direction);
            continue_cursor(&b, &mut cur, Some(&IdbKey::String("b".into()))).unwrap();
            assert_at(&cur, "b", 4);
        }
    }

    #[test]
    fn empty_store_cursor() {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "empty", None, false).unwrap();

        let cur = open_store_cursor(&b, "db", "empty", None, CursorDirection::Next, false).unwrap();
        assert!(cur.current().is_none());
    }
}
