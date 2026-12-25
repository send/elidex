//! Shared utilities for `IndexedDB` backend modules.

use elidex_serialized_value::SerializedValue;
use rusqlite::types::ValueRef;

use crate::backend::BackendError;
use crate::key::IdbKey;

/// The record in the column `index` of `row`.  Every failure to read the column
/// is `NotReadableError` (§6.2 step 3); a failure of the statement is not one.
pub(crate) fn stored_value(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> Result<SerializedValue, BackendError> {
    let not_readable = |detail: String| {
        tracing::debug!("a stored value cannot be read: {detail}");
        BackendError::NotReadable("a stored value cannot be read".into())
    };
    let column = row
        .get_ref(index)
        .map_err(|e| not_readable(e.to_string()))?;
    let ValueRef::Blob(bytes) = column else {
        return Err(not_readable("the column is no BLOB".into()));
    };
    SerializedValue::decode(bytes).map_err(|e| not_readable(format!("{e:?}")))
}

/// A stored key.  One that cannot be read is an error here, never a record that
/// is missing from the result.
pub(crate) fn stored_key(bytes: &[u8]) -> Result<IdbKey, BackendError> {
    IdbKey::deserialize(bytes)
        .ok_or_else(|| BackendError::Internal("a stored key cannot be read".into()))
}

/// Build a data table name for an object store: `store_{db}_{name}`.
pub(crate) fn data_table_name(db_name: &str, store_name: &str) -> String {
    use elidex_storage_core::sanitize_sql_name;
    format!(
        "store_{}_{}",
        sanitize_sql_name(db_name),
        sanitize_sql_name(store_name)
    )
}

/// Build an index table name: `idx_{db}_{store}_{index}`.
pub(crate) fn index_table_name(db_name: &str, store_name: &str, index_name: &str) -> String {
    use elidex_storage_core::sanitize_sql_name;
    format!(
        "idx_{}_{}_{}",
        sanitize_sql_name(db_name),
        sanitize_sql_name(store_name),
        sanitize_sql_name(index_name)
    )
}
