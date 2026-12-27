//! `IndexedDB` storage backend for elidex.
//!
//! Implements the W3C `IndexedDB` API 3.0 data model: keys, key ranges,
//! object stores, indexes, cursors, and transactions — backed by `SQLite`
//! via `elidex-storage-core`.
//!
//! Connection lifecycle is managed by `OriginStorageManager` from
//! `elidex-storage-core`. `IdbBackend` receives a `SqliteConnection`
//! and applies IDB-specific schema.

mod backend;
pub mod cursor;
pub mod cursor_checks;
pub mod database;
pub mod index;
mod key;
pub mod key_convert;
pub mod key_path;
mod key_range;
pub mod ops;
mod put_key;
mod request_op;
mod retrieve;
pub mod scheduling;
mod source;
#[cfg(test)]
mod test_record;
#[cfg(test)]
mod tests_record;
mod transaction;
pub(crate) mod util;

pub use backend::{BackendError, IdbBackend};
pub use database::{HeadDecision, IdbDatabaseHandle};
pub use index::IndexMeta;
pub use key::IdbKey;
pub use key_range::IdbKeyRange;
pub use ops::PutRecord;
pub use request_op::{RequestOperation, RequestResult, RetrievalKind};
pub use retrieve::{retrieve_multiple_items, Record};
pub use source::{KeyQuery, RecordSource, SourceId};
pub use transaction::{IdbTransaction, IdbTransactionMode, TransactionState};
pub use util::sort_names;
