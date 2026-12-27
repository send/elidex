//! Reading records in the order of a direction: the one query behind cursor
//! iteration and "retrieve multiple items".

use elidex_serialized_value::SerializedValue;

use crate::backend::{BackendError, IdbBackend};
use crate::cursor::CursorDirection;
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;
use crate::source::RecordSource;

/// One record read from an object store or an index.
#[derive(Debug)]
pub struct Record {
    /// The record's key (the index key for an index).
    pub key: IdbKey,
    /// The key of the record in the object store (`key` for a store).
    pub primary_key: IdbKey,
    /// The stored value, `None` when it was not asked for.
    pub value: Option<SerializedValue>,
}

/// Where a read starts, in the order of its direction.
#[derive(Clone, Copy)]
pub(crate) struct Start<'a> {
    pub(crate) key: &'a IdbKey,
    /// Orders the records of one index key; ignored for an object store.
    pub(crate) primary_key: Option<&'a IdbKey>,
    /// Whether a record at the start itself is read.
    pub(crate) inclusive: bool,
}

/// "Retrieve multiple items" from an object store or an index (W3C `IndexedDB`
/// 3.0): the records in `range`, at most `count` of them, where an absent or 0
/// `count` is no limit (step 1).
///
/// The spec's "last count of" the store's records does not say in which order
/// they are returned; the order here follows the definition of a cursor's
/// direction (`prev` starts at the end and the keys decrease).  So `count` takes
/// from the end of `range` for the two reverse directions.  For
/// an index, `prevunique` gives the last `count` index keys, each with its
/// lowest primary key.  Step 3 of "retrieve multiple items from an index", read
/// literally, skips the first record, so this follows the cursor definition
/// ("iterate a cursor").
///
/// # Errors
///
/// A backend error.
pub fn retrieve_multiple_items(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    count: Option<u32>,
    with_value: bool,
) -> Result<Vec<Record>, BackendError> {
    let limit = count.filter(|&c| c != 0);
    select_records(backend, source, range, direction, None, limit, with_value)
}

/// The records of `source` in `range` from `start` on, in `direction` order.  A
/// unique direction over an index reads one record per index key, the one with
/// the lowest primary key; object store keys are unique already.
pub(crate) fn select_records(
    backend: &IdbBackend,
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    start: Option<Start<'_>>,
    limit: Option<u32>,
    with_value: bool,
) -> Result<Vec<Record>, BackendError> {
    let order = direction.order_clause();
    let limit = limit.map_or_else(String::new, |n| format!(" LIMIT {n}"));
    let (where_clause, params) = conditions(source, range, direction, start);

    // Each query yields (key, primary key, value or NULL).
    let sql = match source {
        RecordSource::ObjectStore {
            db_name,
            store_name,
        } => {
            let table = backend.data_table(db_name, store_name);
            let value = if with_value { "value" } else { "NULL" };
            format!(
                "SELECT key_data, key_data, {value} FROM [{table}] \
                 WHERE {where_clause} ORDER BY key_data {order}{limit}"
            )
        }
        RecordSource::Index {
            db_name,
            store_name,
            index_name,
        } => {
            let index = crate::util::index_table_name(db_name, store_name, index_name);
            let data = backend.data_table(db_name, store_name);
            // LEFT JOIN: an entry whose record is gone reads NULL, which is no
            // value and fails the read; it is not skipped.
            if direction.is_unique() {
                let keys = format!(
                    "SELECT i.index_key, MIN(i.primary_key) AS primary_key \
                     FROM [{index}] i WHERE {where_clause} \
                     GROUP BY i.index_key ORDER BY i.index_key {order}{limit}"
                );
                if with_value {
                    format!(
                        "SELECT u.index_key, u.primary_key, d.value FROM ({keys}) u \
                         LEFT JOIN [{data}] d ON u.primary_key = d.key_data \
                         ORDER BY u.index_key {order}"
                    )
                } else {
                    format!(
                        "SELECT index_key, primary_key, NULL FROM ({keys}) \
                         ORDER BY index_key {order}"
                    )
                }
            } else {
                let (value, join) = if with_value {
                    (
                        "d.value",
                        format!("LEFT JOIN [{data}] d ON i.primary_key = d.key_data"),
                    )
                } else {
                    ("NULL", String::new())
                };
                format!(
                    "SELECT i.index_key, i.primary_key, {value} FROM [{index}] i {join} \
                     WHERE {where_clause} \
                     ORDER BY i.index_key {order}, i.primary_key {order}{limit}"
                )
            }
        }
    };

    let mut stmt = backend.conn().prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = params
        .iter()
        .map(|p| p as &dyn rusqlite::types::ToSql)
        .collect();
    let mut rows = stmt.query(param_refs.as_slice())?;
    let mut records = Vec::new();
    // Only a step that reads the value column can fail to read a value.
    while let Some(row) = match rows.next() {
        step if with_value => crate::util::value_step(step)?,
        step => step?,
    } {
        records.push(Record {
            key: key_column(row, 0)?,
            primary_key: key_column(row, 1)?,
            value: with_value
                .then(|| crate::util::stored_value(row, 2))
                .transpose()?,
        });
    }
    Ok(records)
}

/// The key in the column `index` of `row`.
fn key_column(row: &rusqlite::Row<'_>, index: usize) -> Result<IdbKey, BackendError> {
    let bytes = row
        .get_ref(index)?
        .as_blob()
        .map_err(rusqlite::Error::from)?;
    crate::util::stored_key(bytes)
}

/// The `WHERE` clause and its parameters for `range` and `start`.
fn conditions(
    source: &RecordSource,
    range: Option<&IdbKeyRange>,
    direction: CursorDirection,
    start: Option<Start<'_>>,
) -> (String, Vec<Vec<u8>>) {
    let key_column = match source {
        RecordSource::ObjectStore { .. } => "key_data",
        RecordSource::Index { .. } => "i.index_key",
    };

    let mut conditions = Vec::new();
    let mut params: Vec<Vec<u8>> = Vec::new();
    if let Some(r) = range {
        let (clause, range_params) = r.to_sql_clause(key_column);
        if clause != "1=1" {
            conditions.push(clause);
            params.extend(range_params);
        }
    }
    if let Some(start) = start {
        let beyond = if direction.is_forward() { ">" } else { "<" };
        let equal = if start.inclusive { "=" } else { "" };
        let key = start.key.serialize();
        if let (RecordSource::Index { .. }, Some(primary_key)) = (source, start.primary_key) {
            conditions.push(format!(
                "({key_column} {beyond} ? \
                 OR ({key_column} = ? AND i.primary_key {beyond}{equal} ?))"
            ));
            params.push(key.clone());
            params.push(key);
            params.push(primary_key.serialize());
        } else {
            conditions.push(format!("{key_column} {beyond}{equal} ?"));
            params.push(key);
        }
    }
    let where_clause = if conditions.is_empty() {
        "1=1".to_owned()
    } else {
        conditions.join(" AND ")
    };
    (where_clause, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_record::{bytes, canonical};
    use crate::{index, ops};

    use CursorDirection::{Next, NextUnique, Prev, PrevUnique};

    /// A key that cannot be read is an error, not a record that is missing.
    #[test]
    fn a_record_whose_key_cannot_be_read_is_an_error() {
        let b = setup();
        let bad = [0x03_u8, 0x00];
        let data = b.data_table("db", "s");
        let by_tag_table = crate::util::index_table_name("db", "s", "by_tag");
        for sql in [
            format!("UPDATE [{data}] SET key_data = ?1 WHERE rowid = 3"),
            format!("UPDATE [{by_tag_table}] SET primary_key = ?1 WHERE rowid = 3"),
        ] {
            assert_eq!(b.conn().execute(&sql, [&bad[..]]).unwrap(), 1);
        }
        for source in [store(), by_tag()] {
            let got = select_records(&b, &source, None, Next, None, None, false);
            assert!(matches!(got, Err(BackendError::Internal(_))));
        }
        let got = index::index_get_key(&b, "db", "s", "by_tag", &IdbKey::string("b"));
        assert!(matches!(got, Err(BackendError::Internal(_))));
    }

    /// Records 1 to 5, with the index keys "a" (1, 2), "b" (3) and "c" (4, 5).
    fn setup() -> IdbBackend {
        let b = IdbBackend::open_in_memory().unwrap();
        b.set_version("db", 1).unwrap();
        b.create_object_store("db", "s", Some("id"), false).unwrap();
        index::create_index(&b, "db", "s", "by_tag", "tag", false, false).unwrap();
        for (id, tag) in [(1, "a"), (2, "a"), (3, "b"), (4, "c"), (5, "c")] {
            ops::test_support::put(&b, "db", "s", None, &json(id, tag)).unwrap();
        }
        b
    }

    fn json(id: i32, tag: &str) -> String {
        format!(r#"{{"id":{id},"tag":"{tag}"}}"#)
    }

    fn number(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    fn tag_of(id: i32) -> &'static str {
        ["a", "a", "b", "c", "c"][usize::try_from(id - 1).unwrap()]
    }

    fn store() -> RecordSource {
        RecordSource::ObjectStore {
            db_name: "db".into(),
            store_name: "s".into(),
        }
    }

    fn by_tag() -> RecordSource {
        RecordSource::Index {
            db_name: "db".into(),
            store_name: "s".into(),
            index_name: "by_tag".into(),
        }
    }

    #[test]
    fn each_direction_and_count_over_a_store_and_an_index() {
        let b = setup();
        let store_cases: [(CursorDirection, &[i32]); 4] = [
            (Next, &[1, 2, 3, 4, 5]),
            (NextUnique, &[1, 2, 3, 4, 5]),
            (Prev, &[5, 4, 3, 2, 1]),
            (PrevUnique, &[5, 4, 3, 2, 1]),
        ];
        let index_cases: [(CursorDirection, &[i32]); 4] = [
            (Next, &[1, 2, 3, 4, 5]),
            (NextUnique, &[1, 3, 4]),
            (Prev, &[5, 4, 3, 2, 1]),
            (PrevUnique, &[4, 3, 1]),
        ];
        for (source, cases, is_index) in
            [(store(), store_cases, false), (by_tag(), index_cases, true)]
        {
            for (direction, ids) in cases {
                for count in [None, Some(0), Some(2), Some(9)] {
                    for with_value in [true, false] {
                        let got = retrieve_multiple_items(
                            &b, &source, None, direction, count, with_value,
                        )
                        .unwrap();
                        let taken = match count {
                            Some(n) if n != 0 => ids.len().min(n as usize),
                            _ => ids.len(),
                        };
                        let want: Vec<_> = ids[..taken]
                            .iter()
                            .map(|&id| {
                                let key = if is_index {
                                    IdbKey::string(tag_of(id))
                                } else {
                                    number(id)
                                };
                                let value = with_value.then(|| bytes(&json(id, tag_of(id))));
                                (key, number(id), value)
                            })
                            .collect();
                        let got: Vec<_> = got
                            .into_iter()
                            .map(|r| (r.key, r.primary_key, r.value.map(|v| canonical(&v))))
                            .collect();
                        assert_eq!(got, want, "{direction:?} {count:?} {with_value}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_range_limits_the_records() {
        let b = setup();
        let range = IdbKeyRange::bound(number(2), number(4), false, false).unwrap();
        let ids = |direction, count| {
            retrieve_multiple_items(&b, &store(), Some(&range), direction, count, false)
                .unwrap()
                .into_iter()
                .map(|r| r.primary_key)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(Next, None), [number(2), number(3), number(4)]);
        assert_eq!(ids(Prev, Some(2)), [number(4), number(3)]);

        let tags = IdbKeyRange::upper_bound(IdbKey::string("b"), false);
        let got = retrieve_multiple_items(&b, &by_tag(), Some(&tags), PrevUnique, None, false)
            .unwrap()
            .into_iter()
            .map(|r| r.primary_key)
            .collect::<Vec<_>>();
        assert_eq!(got, [number(3), number(1)]);
    }
}
