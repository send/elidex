//! `IndexedDB` cursor implementation.
//!
//! Cursors iterate over object store or index records in key order.
//! State is tracked externally (in the JS bridge) via `IdbCursorState`.

use elidex_serialized_value::SerializedValue;

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::ops;
use crate::retrieve::{select_records, Record, Start};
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

    pub(crate) fn order_clause(self) -> &'static str {
        if self.is_forward() {
            "ASC"
        } else {
            "DESC"
        }
    }
}

/// Cursor state — tracks position, direction, and whether the cursor is exhausted.
pub struct IdbCursorState {
    source: RecordSource,
    direction: CursorDirection,
    range: Option<IdbKeyRange>,
    key_only: bool,
    current: Option<Record>,
}

impl IdbCursorState {
    /// Returns the entry the cursor moved to, or `None` if it is unpositioned or
    /// exhausted.  The entry stays when its record is changed or deleted.
    pub fn current(&self) -> Option<&Record> {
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
            current: Some(Record {
                key,
                primary_key,
                value: None,
            }),
            ..Self::new(source, None, direction, true)
        }
    }

    /// The value of the current record.  The entry gives it up once.
    pub fn take_value(&mut self) -> Option<SerializedValue> {
        self.current.as_mut()?.value.take()
    }

    /// Position the cursor on its first record in range and direction order
    /// (or leave it exhausted when there is none) — the operation of
    /// `openCursor()` / `openKeyCursor()` step 7, §6.7 "iterate a cursor" run
    /// with an undefined position.  Both store and index cursors share the row fetch of
    /// `advance_one` from "no current record".
    pub fn position_first(&mut self, backend: &IdbBackend) -> Result<(), BackendError> {
        self.current = None;
        let with_value = !self.key_only;
        advance_one(backend, self, None, with_value)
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
    for step in 1..=count {
        // Only the record at which the cursor stops has its value read.
        let with_value = step == count && !state.key_only;
        advance_one(backend, state, None, with_value)?;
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
    let with_value = !state.key_only;
    advance_one(backend, state, target_key, with_value)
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
        advance_one(backend, state, None, false)?;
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

    read_current_value(backend, state)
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
    new_value: SerializedValue,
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

/// Read the value of the record at which a cursor with a value stopped, where
/// the steps that reached it did not.
fn read_current_value(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
) -> Result<(), BackendError> {
    if state.key_only {
        return Ok(());
    }
    let Some(entry) = &mut state.current else {
        return Ok(());
    };
    let (db_name, store_name) = state.source.db_and_store();
    // An index entry whose record is gone: the value cannot be read.
    let value = ops::get(backend, db_name, store_name, &entry.primary_key)?
        .ok_or_else(|| BackendError::NotReadable("a stored value cannot be read".into()))?;
    entry.value = Some(value);
    Ok(())
}

fn advance_one(
    backend: &IdbBackend,
    state: &mut IdbCursorState,
    target_key: Option<&IdbKey>,
    with_value: bool,
) -> Result<(), BackendError> {
    let start = match target_key {
        Some(key) => Some(Start {
            key,
            primary_key: None,
            inclusive: true,
        }),
        // "Iterate a cursor" step 9.1: the unique directions compare only the
        // record's key with the position, so they leave the whole key behind.
        None => state.current.as_ref().map(|at| Start {
            key: &at.key,
            primary_key: (!state.direction.is_unique()).then_some(&at.primary_key),
            inclusive: false,
        }),
    };
    let records = select_records(
        backend,
        &state.source,
        state.range.as_ref(),
        state.direction,
        start,
        Some(1),
        with_value,
    )?;
    state.current = records.into_iter().next();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index;
    use crate::ops::test_support::stored;
    use crate::test_record::{bytes, canonical, record};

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
        update_current(&b, &cur, record(r#"{"val":999}"#)).unwrap();

        assert_eq!(
            stored(&b, "db", "items", &IdbKey::Number(1.0)),
            Some(bytes(r#"{"val":999}"#))
        );
    }

    /// §4.9 update step 10 and its NOTE: "if the record has been deleted since
    /// the cursor moved to it, a new record will be created".
    #[test]
    fn cursor_update_after_delete_creates_a_record() {
        let b = setup();
        let cur = open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        delete_current(&b, &cur).unwrap();
        update_current(&b, &cur, record(r#""new""#)).unwrap();
        assert_eq!(
            stored(&b, "db", "items", &IdbKey::Number(1.0)),
            Some(bytes(r#""new""#))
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
        let table = crate::util::index_table_name("db", "items", "z");
        b.conn()
            .execute_batch(&format!("DROP TABLE [{table}]"))
            .unwrap();
        (b, cur)
    }

    fn assert_first_record_unchanged(b: &IdbBackend) {
        let one = IdbKey::Number(1.0);
        assert_eq!(stored(b, "db", "items", &one), Some(bytes(r#"{"val":1}"#)));
        assert_eq!(
            index::index_get_key(b, "db", "items", "a", &one).unwrap(),
            Some(one)
        );
    }

    /// §5.6 step 5.4: "revert all changes made by operation".
    #[test]
    fn a_failed_cursor_update_changes_nothing() {
        let (b, cur) = setup_failing_index();
        update_current(&b, &cur, record(r#"{"val":999}"#)).unwrap_err();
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
            ops::test_support::put(&b, "db", "users", None, &val).unwrap();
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
            ops::test_support::put(&b, "db", "items", None, &val).unwrap();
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
        assert_eq!(entry.key, IdbKey::string(tag));
        assert_eq!(entry.primary_key, IdbKey::Number(f64::from(id)));
        assert_eq!(
            entry.value.as_ref().map(canonical),
            Some(bytes(&format!(r#"{{"id":{id},"tag":"{tag}"}}"#)))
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
            continue_cursor(&b, &mut cur, Some(&IdbKey::string("b"))).unwrap();
            assert_at(&cur, "b", 4);
        }
    }

    /// Make the value of each record in `ids` unreadable: one byte is no record.
    fn corrupt(b: &IdbBackend, store: &str, ids: &[i32]) {
        let table = b.data_table("db", store);
        for &id in ids {
            let key = IdbKey::Number(f64::from(id)).serialize();
            let changed = b
                .conn()
                .execute(
                    &format!("UPDATE [{table}] SET value = X'00' WHERE key_data = ?1"),
                    [key],
                )
                .unwrap();
            assert_eq!(changed, 1);
        }
    }

    #[test]
    fn advance_does_not_read_the_records_it_passes() {
        let b = setup();
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        corrupt(&b, "items", &[2, 3]);
        advance(&b, &mut cur, 3).unwrap();
        assert_eq!(
            cur.current().unwrap().value.as_ref().map(canonical),
            Some(bytes(r#"{"val":4}"#))
        );
        // Control: the value at which the cursor stops is read.
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, false).unwrap();
        advance(&b, &mut cur, 1).unwrap_err();
    }

    #[test]
    fn a_key_cursor_reads_no_value() {
        let b = setup();
        corrupt(&b, "items", &[1, 2, 3, 4, 5]);
        let mut cur =
            open_store_cursor(&b, "db", "items", None, CursorDirection::Next, true).unwrap();
        continue_cursor(&b, &mut cur, None).unwrap();
        continue_cursor(&b, &mut cur, Some(&IdbKey::Number(4.0))).unwrap();
        advance(&b, &mut cur, 1).unwrap();
        assert_eq!(cur.current().unwrap().key, IdbKey::Number(5.0));
        assert!(cur.current().unwrap().value.is_none());

        let index = setup_duplicate_index_keys();
        corrupt(&index, "items", &[1, 2, 3, 4, 5, 6]);
        let source = RecordSource::Index {
            db_name: "db".into(),
            store_name: "items".into(),
            index_name: "by_tag".into(),
        };
        let mut cur = IdbCursorState::new(source, None, CursorDirection::Next, true);
        cur.position_first(&index).unwrap();
        continue_primary_key(&index, &mut cur, &IdbKey::string("c"), &IdbKey::Number(6.0)).unwrap();
        assert!(cur.current().unwrap().value.is_none());
    }

    #[test]
    fn continue_primary_key_reads_the_value_where_it_stops() {
        let b = setup_duplicate_index_keys();
        let mut cur = open_tag_cursor(&b, CursorDirection::Next);
        corrupt(&b, "items", &[2, 3, 4]);
        continue_primary_key(&b, &mut cur, &IdbKey::string("c"), &IdbKey::Number(5.0)).unwrap();
        assert_at(&cur, "c", 5);
        // Control: it is read, so a corrupt one fails.
        let mut cur = open_tag_cursor(&b, CursorDirection::Next);
        continue_primary_key(&b, &mut cur, &IdbKey::string("b"), &IdbKey::Number(4.0)).unwrap_err();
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
