//! The source of a record read or a cursor, and the key-or-range query shape.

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

impl RecordSource {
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
