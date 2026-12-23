//! Shared utilities for `IndexedDB` backend modules.

use crate::key::IdbKey;

/// Convert an `IdbKey` to a `serde_json::Value`.
pub(crate) fn idb_key_to_json(key: &IdbKey) -> serde_json::Value {
    match key {
        IdbKey::Number(v) | IdbKey::Date(v) => serde_json::Value::Number(
            serde_json::Number::from_f64(*v).unwrap_or_else(|| serde_json::Number::from(0)),
        ),
        IdbKey::String(s) => serde_json::Value::String(s.clone()),
        IdbKey::Array(items) => {
            serde_json::Value::Array(items.iter().map(idb_key_to_json).collect())
        }
    }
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
