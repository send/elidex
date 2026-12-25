//! The checks of the `IDBCursor` methods (W3C `IndexedDB` 3.0 §4.9) that the
//! method throws for, run at the call site before the request is touched.  Each
//! is the only place of its steps; the caller runs them in the order of the
//! method's steps, between the checks of its own state (transaction, deleted
//! source, got value flag) and the conversion of the keys.

use std::cmp::Ordering;

use crate::backend::BackendError;
use crate::cursor::IdbCursorState;
use crate::key::IdbKey;
use crate::key_path::KeyPathEval;
use crate::source::RecordSource;

/// §4.9 `advance()` step 1: a `count` of 0 is a `TypeError`, which the caller
/// throws ([`BackendError`] has none).
#[must_use]
pub fn advance_count_is_valid(count: u32) -> bool {
    count != 0
}

/// §4.9 `continue()` steps 5.4 and 5.5: a given `key` lies beyond the cursor's
/// position in its direction.
///
/// # Errors
///
/// `DataError` otherwise.
pub fn check_continue_key(cursor: &IdbCursorState, key: &IdbKey) -> Result<(), BackendError> {
    let Some(at) = cursor.current() else {
        return Ok(());
    };
    if key.cmp(&at.key) == beyond(cursor) {
        Ok(())
    } else {
        Err(BackendError::DataError(
            "the key is not beyond the cursor's position in its direction".into(),
        ))
    }
}

/// §4.9 `continuePrimaryKey()` steps 4 and 5: the source is an index and the
/// direction is `next` or `prev`.
///
/// # Errors
///
/// `InvalidAccessError` otherwise.
pub fn check_continue_primary_key_source(cursor: &IdbCursorState) -> Result<(), BackendError> {
    if !matches!(cursor.source(), RecordSource::Index { .. }) {
        return Err(BackendError::InvalidAccessError(
            "continuePrimaryKey is only valid on index cursors".into(),
        ));
    }
    if cursor.direction().is_unique() {
        return Err(BackendError::InvalidAccessError(
            "continuePrimaryKey is not valid with a unique direction".into(),
        ));
    }
    Ok(())
}

/// §4.9 `continuePrimaryKey()` steps 13 to 16: (`key`, `primary_key`) lies
/// beyond the cursor's position and object store position in its direction.
///
/// # Errors
///
/// `DataError` otherwise.
pub fn check_continue_primary_key(
    cursor: &IdbCursorState,
    key: &IdbKey,
    primary_key: &IdbKey,
) -> Result<(), BackendError> {
    let Some(at) = cursor.current() else {
        return Ok(());
    };
    let order = key
        .cmp(&at.key)
        .then_with(|| primary_key.cmp(&at.primary_key));
    if order == beyond(cursor) {
        Ok(())
    } else {
        Err(BackendError::DataError(
            "the keys are not beyond the cursor's position in its direction".into(),
        ))
    }
}

/// How a key that the cursor has yet to reach compares with its position.
fn beyond(cursor: &IdbCursorState) -> Ordering {
    if cursor.direction().is_forward() {
        Ordering::Greater
    } else {
        Ordering::Less
    }
}

/// §4.9 `update()` step 9.2, for a cursor whose effective object store uses
/// in-line keys: `key` is what its key path yields from the clone.
///
/// # Errors
///
/// `DataError` when `key` is a failure, invalid, or not `effective_key`.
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
    use crate::cursor::CursorDirection::{self, Next, NextUnique, Prev, PrevUnique};

    fn k(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    fn store() -> RecordSource {
        RecordSource::ObjectStore {
            db_name: "db".into(),
            store_name: "s".into(),
        }
    }

    fn index() -> RecordSource {
        RecordSource::Index {
            db_name: "db".into(),
            store_name: "s".into(),
            index_name: "i".into(),
        }
    }

    /// An index cursor at (5, 5).
    fn at_five(direction: CursorDirection) -> IdbCursorState {
        IdbCursorState::positioned(index(), direction, k(5), k(5))
    }

    #[test]
    fn advance_count_table() {
        assert!(!advance_count_is_valid(0));
        assert!(advance_count_is_valid(1));
        assert!(advance_count_is_valid(u32::MAX));
    }

    #[test]
    fn check_continue_key_table() {
        for (direction, below, above) in [
            (Next, false, true),
            (NextUnique, false, true),
            (Prev, true, false),
            (PrevUnique, true, false),
        ] {
            for (key, valid) in [(4, below), (5, false), (6, above)] {
                let got = check_continue_key(&at_five(direction), &k(key));
                match got {
                    Ok(()) => assert!(valid, "{direction:?} {key}"),
                    Err(BackendError::DataError(_)) => assert!(!valid, "{direction:?} {key}"),
                    Err(e) => panic!("{direction:?} {key}: {e:?}"),
                }
            }
        }
    }

    #[test]
    fn check_continue_primary_key_source_table() {
        for (source, direction, valid) in [
            (index(), Next, true),
            (index(), Prev, true),
            (index(), NextUnique, false),
            (index(), PrevUnique, false),
            (store(), Next, false),
            (store(), Prev, false),
        ] {
            let label = format!("{source:?} {direction:?}");
            let cursor = IdbCursorState::new(source, None, direction, false);
            match check_continue_primary_key_source(&cursor) {
                Ok(()) => assert!(valid, "{label}"),
                Err(BackendError::InvalidAccessError(_)) => assert!(!valid, "{label}"),
                Err(e) => panic!("{label}: {e:?}"),
            }
        }
    }

    #[test]
    fn check_continue_primary_key_table() {
        // (key, primary key, valid for `next`, valid for `prev`)
        for (key, primary_key, next, prev) in [
            (4, 4, false, true),
            (4, 6, false, true),
            (5, 4, false, true),
            (5, 5, false, false),
            (5, 6, true, false),
            (6, 4, true, false),
            (6, 6, true, false),
        ] {
            for (direction, valid) in [(Next, next), (Prev, prev)] {
                let cursor = at_five(direction);
                let label = format!("{direction:?} ({key}, {primary_key})");
                match check_continue_primary_key(&cursor, &k(key), &k(primary_key)) {
                    Ok(()) => assert!(valid, "{label}"),
                    Err(BackendError::DataError(_)) => assert!(!valid, "{label}"),
                    Err(e) => panic!("{label}: {e:?}"),
                }
            }
        }
    }

    #[test]
    fn check_cursor_update_key_table() {
        use KeyPathEval::{Failure, Invalid, Key};
        let effective = IdbKey::Number(1.0);
        for same in [
            effective.clone(),
            IdbKey::Date(1.0),
            IdbKey::Binary(vec![1]),
        ] {
            assert!(check_cursor_update_key(&Key(same.clone()), &same).is_ok());
        }
        for key in [
            Failure,
            Invalid,
            Key(IdbKey::Number(2.0)),
            Key(IdbKey::Date(1.0)),
            Key(IdbKey::Binary(vec![1])),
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
