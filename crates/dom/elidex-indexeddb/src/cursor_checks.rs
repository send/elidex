//! The checks of the `IDBCursor` methods (W3C `IndexedDB` 3.0 §4.9) that the
//! method throws for, run at the call site before the request is touched.

use crate::backend::BackendError;
use crate::key::IdbKey;
use crate::key_path::KeyPathEval;

/// §4.9 `update()` step 9.2, for a cursor whose effective object store uses
/// in-line keys: `key` is what its key path yields from the clone.
///
/// # Errors
///
/// `DataError` when `key` is a failure, invalid, or not `effective_key`.  A
/// binary key never equals one: [`IdbKey`] cannot hold it.
pub fn check_cursor_update_key(
    key: &KeyPathEval,
    effective_key: &IdbKey,
) -> Result<(), BackendError> {
    match key {
        KeyPathEval::Key(key) if key == effective_key => Ok(()),
        _ => Err(BackendError::DataError(
            "the value's key does not match the cursor's record".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_cursor_update_key_table() {
        use KeyPathEval::{Failure, Invalid, Key, Unsupported};
        let effective = IdbKey::Number(1.0);
        assert!(check_cursor_update_key(&Key(effective.clone()), &effective).is_ok());
        for key in [
            Failure,
            Invalid,
            Unsupported,
            Key(IdbKey::Number(2.0)),
            Key(IdbKey::Date(1.0)),
        ] {
            assert!(
                matches!(
                    check_cursor_update_key(&key, &effective),
                    Err(BackendError::DataError(_))
                ),
                "{key:?}"
            );
        }
    }
}
