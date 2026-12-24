//! The source of a record read or a cursor, and the key-or-range query shape.

use rusqlite::{params, OptionalExtension};

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_range::IdbKeyRange;

/// Where records are read from: an object store or one of its indexes
/// (W3C `IndexedDB` 3.0 §2.10 cursor source; the same two shapes are the
/// source of `get` / `getAll` / `count` on `IDBObjectStore` §4.5 and
/// `IDBIndex` §4.6).
#[derive(Debug, Clone)]
pub enum RecordSource {
    ObjectStore {
        db_name: String,
        store_name: String,
    },
    Index {
        db_name: String,
        store_name: String,
        index_name: String,
    },
}

/// Which object store or index a source is, where its names say only what it is
/// called: one created after another was deleted can have the names of that one.
///
/// It is a random number in the row of the store or index, so it exists as long
/// as they do: an aborted upgrade that brings the row back brings it back too.
/// A counter would be rolled back with the row, and give out a number again.
/// The number is unique, so drawing one in use fails the creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceId(i64);

impl RecordSource {
    /// The store or index that has the source's names now, or `NotFoundError`.
    pub fn id(&self, backend: &IdbBackend) -> Result<SourceId, BackendError> {
        let conn = backend.conn();
        // Cached, because every request runs one of these twice.
        let id = match self {
            Self::ObjectStore { db_name, store_name } => conn
                .prepare_cached("SELECT id FROM _idb_stores WHERE db_name = ?1 AND store_name = ?2")?
                .query_row(params![db_name, store_name], |row| row.get(0)),
            Self::Index { db_name, store_name, index_name } => conn
                .prepare_cached(
                    "SELECT id FROM _idb_indexes WHERE db_name = ?1 AND store_name = ?2 AND index_name = ?3",
                )?
                .query_row(params![db_name, store_name, index_name], |row| row.get(0)),
        };
        id.optional()?
            .map(SourceId)
            .ok_or_else(|| BackendError::NotFoundError(format!("{self} not found")))
    }

    /// `NotFoundError` unless the store or index with the source's names is `id`.
    /// The deletion of a store deletes its indexes.
    pub fn require(&self, backend: &IdbBackend, id: Option<SourceId>) -> Result<(), BackendError> {
        if Some(self.id(backend)?) == id {
            return Ok(());
        }
        Err(BackendError::NotFoundError(format!("{self} was deleted")))
    }

    #[must_use]
    pub fn db_and_store(&self) -> (&str, &str) {
        match self {
            Self::ObjectStore {
                db_name,
                store_name,
            }
            | Self::Index {
                db_name,
                store_name,
                ..
            } => (db_name.as_str(), store_name.as_str()),
        }
    }
}

impl std::fmt::Display for RecordSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ObjectStore { store_name, .. } => write!(f, "Object store '{store_name}'"),
            Self::Index {
                store_name,
                index_name,
                ..
            } => write!(f, "Index '{index_name}' on store '{store_name}'"),
        }
    }
}

/// A key-or-range query argument: a single key or a key range (W3C
/// `IndexedDB` 3.0 §4.5 / §4.6 methods accepting a key or `IDBKeyRange`:
/// `get`, `getKey`, `delete`).
#[derive(Debug, Clone)]
pub enum KeyQuery {
    Key(IdbKey),
    Range(IdbKeyRange),
}

impl KeyQuery {
    /// The key range: for a single key, the range containing only it.
    pub fn into_range(self) -> IdbKeyRange {
        match self {
            Self::Key(key) => IdbKeyRange::only(key),
            Self::Range(range) => range,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index;

    fn source(index_name: Option<&str>) -> RecordSource {
        let (db_name, store_name) = ("db".to_owned(), "s".to_owned());
        match index_name {
            None => RecordSource::ObjectStore {
                db_name,
                store_name,
            },
            Some(name) => RecordSource::Index {
                db_name,
                store_name,
                index_name: name.to_owned(),
            },
        }
    }

    #[test]
    fn a_source_of_the_same_names_has_another_id_and_a_rollback_restores_the_first() {
        let b = IdbBackend::open_in_memory().unwrap();
        let create = || {
            b.create_object_store("db", "s", None, false).unwrap();
            index::create_index(&b, "db", "s", "i", "t", false, false).unwrap();
        };
        create();
        for source in [source(None), source(Some("i"))] {
            let first = Some(source.id(&b).unwrap());
            source.require(&b, first).unwrap();
            b.conn().execute_batch("BEGIN").unwrap();
            b.delete_object_store("db", "s").unwrap();
            assert!(source.require(&b, first).is_err());
            create();
            assert!(source.require(&b, first).is_err());
            b.conn().execute_batch("ROLLBACK").unwrap();
            source.require(&b, first).unwrap();
        }
    }
}
