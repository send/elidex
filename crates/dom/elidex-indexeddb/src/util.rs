//! Shared utilities for `IndexedDB` backend modules.

use elidex_serialized_value::SerializedValue;
use rusqlite::types::ValueRef;

use crate::backend::BackendError;
use crate::key::IdbKey;

/// `NotReadableError` for a stored value: §6.2 step 3 of "retrieve a value from
/// an object store", and VM-defined for the other reads and for a record that
/// does not decode.
fn not_readable(detail: &str) -> BackendError {
    tracing::debug!("a stored value cannot be read: {detail}");
    BackendError::NotReadable("a stored value cannot be read".into())
}

/// The result of a step of a statement that selects the value column.  `SQLite`
/// reads the column while it steps, so an error of the step is a failure to read
/// the value.  A failure to prepare the statement is not one.
pub(crate) fn value_step<T>(step: rusqlite::Result<T>) -> Result<T, BackendError> {
    step.map_err(|e| not_readable(&e.to_string()))
}

/// The record in the column `index` of `row`.  Every failure to read the column
/// is [`not_readable`].
pub(crate) fn stored_value(
    row: &rusqlite::Row<'_>,
    index: usize,
) -> Result<SerializedValue, BackendError> {
    let column = value_step(row.get_ref(index))?;
    let ValueRef::Blob(bytes) = column else {
        return Err(not_readable("the column is no BLOB"));
    };
    SerializedValue::decode(bytes).map_err(|e| not_readable(&format!("{e:?}")))
}

/// Sort names as "create a sorted name list" (§2) does, with the code unit less
/// than algorithm. It is not the order of `str`, which puts a character from
/// U+E000 to U+FFFF before one that UTF-16 writes as a surrogate pair.
pub fn sort_names(names: &mut [String]) {
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// The value in the first row of `select`, whose one column is the value column;
/// `None` without a row.
pub(crate) fn first_value(
    select: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> Result<Option<SerializedValue>, BackendError> {
    let mut rows = select.query(params)?;
    value_step(rows.next())?
        .map(|row| stored_value(row, 0))
        .transpose()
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
