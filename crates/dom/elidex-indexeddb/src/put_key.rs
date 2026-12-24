//! The key of an `add()` / `put()` record (W3C `IndexedDB` 3.0 §4.5 "add or
//! put"): the `DataError` checks at the call site, and the resolution against
//! the key generator when the operation runs.

use std::borrow::Cow;

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_path::KeyPathEval;
use crate::util;

/// Inject a key into a JSON value at the given key path.
///
/// Creates intermediate objects as needed. Returns the modified JSON string.
fn inject_key_into_value(
    value: &str,
    key_path: &str,
    key: &IdbKey,
) -> Result<String, BackendError> {
    let mut parsed = util::parse_stored_value(value, "key injection")?;
    let failed = || BackendError::Internal("Failed to inject auto key into value".into());
    set_path(&mut parsed, key_path, util::idb_key_to_json(key)).ok_or_else(failed)?;
    serde_json::to_string(&parsed).map_err(|_| failed())
}

fn set_path(val: &mut serde_json::Value, path: &str, new_val: serde_json::Value) -> Option<()> {
    let segments: Vec<&str> = path.split('.').collect();
    let mut current = val;
    for &seg in &segments[..segments.len() - 1] {
        if !current.is_object() {
            return None;
        }
        let obj = current.as_object_mut()?;
        if !obj.contains_key(seg) {
            obj.insert(
                seg.to_owned(),
                serde_json::Value::Object(serde_json::Map::default()),
            );
        }
        current = obj.get_mut(seg)?;
    }
    let obj = current.as_object_mut()?;
    obj.insert(segments.last()?.to_string(), new_val);
    Some(())
}

/// W3C `IndexedDB` 3.0 §4.5 "add or put" steps 6-7: the key / key-generator
/// `DataError`s that need neither the value nor the backend.  `key_path` and
/// `auto_increment` are the store's metadata (read at the call site);
/// `has_key` is whether the call supplied an explicit key.
///
/// The caller runs this BEFORE cloning the value, so a rejected `add()` /
/// `put()` never runs the script that the clone step can run (a getter).
///
/// # Errors
///
/// `DataError` for step 6 (a key was given to an in-line-key store) or step 7
/// (no key given to an out-of-line-key store without a generator).
pub fn check_put_key_pre(
    key_path: Option<&str>,
    auto_increment: bool,
    has_key: bool,
) -> Result<(), BackendError> {
    if has_key && key_path.is_some() {
        return Err(BackendError::DataError(
            "an explicit key cannot be supplied to an object store using in-line keys".into(),
        ));
    }
    if !has_key && key_path.is_none() && !auto_increment {
        return Err(BackendError::DataError(
            "a key is required for an object store using out-of-line keys without a key generator"
                .into(),
        ));
    }
    Ok(())
}

/// How a [`PutRecord`] gets its key.
#[derive(Debug, Clone)]
enum PutKey {
    /// The call supplied the key (out-of-line-key store).
    Explicit(IdbKey),
    /// The store's key path yielded this key from the value.
    Inline(IdbKey),
    /// The store's key generator supplies the key (and injects it when the
    /// store has a key path).
    Generate,
}

/// The key decision of an `add()` / `put()` (§4.5 "add or put" steps 6, 7 and
/// 11) and the store metadata it was made against.  [`check_put_key_post`] is
/// the only constructor.
#[derive(Debug, Clone)]
pub struct CheckedPutKey {
    /// `None` for an in-line key that cannot be stored (VM-defined): a binary
    /// key or one holding a Date (`#11-idb-binary-key`), or a generated key the
    /// storage form cannot take at the key path
    /// (`#11-idb-structured-clone-storage`).
    key: Option<PutKey>,
    key_path: Option<String>,
    auto_increment: bool,
}

impl CheckedPutKey {
    /// The record to write: this decision and the JSON storage form of the
    /// value it was made for.  `None` for a key that cannot be stored.
    #[must_use]
    pub fn into_record(self, value: String) -> Option<PutRecord> {
        Some(PutRecord {
            value,
            key: self.key?,
            key_path: self.key_path,
            auto_increment: self.auto_increment,
        })
    }
}

/// The JSON storage form of an `add()` / `put()` value with its checked key.
/// Only a [`CheckedPutKey`] makes one, so the write API cannot be handed a
/// combination the synchronous `DataError` checks refuse.
#[derive(Debug, Clone)]
pub struct PutRecord {
    pub(crate) value: String,
    key: PutKey,
    key_path: Option<String>,
    auto_increment: bool,
}

/// What the clone yields for the store's key path.
#[derive(Debug, Clone)]
pub struct KeyPathReading {
    /// §4.5 "add or put" step 11.1.
    pub key: KeyPathEval,
    /// Step 11.4.2 (§7.2).
    pub could_inject: bool,
    /// [`crate::key_path::storage_can_inject`], the storage form's own limit.
    pub storage_can_inject: bool,
}

/// Run [`check_put_key_pre`] on the given metadata (steps 6 / 7), then §4.5
/// "add or put" step 11 for an in-line-key store.
///
/// `evaluate` reads the clone with the store's key path.
/// The caller runs this after the clone and the post-clone active re-check, on
/// metadata read before the clone (for steps 6 and 7), before the request is
/// created, so the error is thrown synchronously.  Backend-free.
///
/// # Errors
///
/// `DataError` for steps 6 / 7 (see [`check_put_key_pre`]), when the key path
/// yields an invalid key (11.2), or when it yields nothing and the store has no
/// generator (11.4.1) or the generated key could not be injected (11.4.2).
pub fn check_put_key_post(
    key_path: Option<&str>,
    auto_increment: bool,
    key: Option<IdbKey>,
    evaluate: impl FnOnce(&str) -> KeyPathReading,
) -> Result<CheckedPutKey, BackendError> {
    check_put_key_pre(key_path, auto_increment, key.is_some())?;
    let key = match (key, key_path) {
        (Some(k), _) => Some(PutKey::Explicit(k)),
        (None, Some(path)) => inline_key(evaluate(path), auto_increment)?,
        (None, None) => Some(PutKey::Generate),
    };
    Ok(CheckedPutKey {
        key,
        key_path: key_path.map(str::to_owned),
        auto_increment,
    })
}

/// §4.5 "add or put" step 11: the key of a value written to an in-line-key
/// store, `None` when it cannot be stored (see [`CheckedPutKey`]).
fn inline_key(
    reading: KeyPathReading,
    auto_increment: bool,
) -> Result<Option<PutKey>, BackendError> {
    let error = |message: &str| Err(BackendError::DataError(message.into()));
    match reading.key {
        KeyPathEval::Key(k) if holds_date(&k) => Ok(None),
        KeyPathEval::Key(k) => Ok(Some(PutKey::Inline(k))),
        KeyPathEval::Invalid => error("the key path yields an invalid key"),
        KeyPathEval::Failure if !auto_increment => {
            error("no key provided and store has no keyPath or autoIncrement")
        }
        KeyPathEval::Failure if !reading.could_inject => {
            error("a generated key cannot be injected into the value")
        }
        KeyPathEval::Failure if !reading.storage_can_inject => Ok(None),
        KeyPathEval::Failure => Ok(Some(PutKey::Generate)),
        KeyPathEval::Unsupported => Ok(None),
    }
}

fn holds_date(key: &IdbKey) -> bool {
    match key {
        IdbKey::Date(_) => true,
        IdbKey::Array(items) => items.iter().any(holds_date),
        IdbKey::Number(_) | IdbKey::String(_) => false,
    }
}

/// Resolve the key and the stored value of a put/add operation.
///
/// Priority: explicit key > key extracted from value via `key_path` > auto-increment.
///
/// The store's metadata is read first (a deleted store is `NotFoundError`),
/// and a `record` checked against different metadata is an `Internal` error.
/// Then the counter bump / generation / injection run.  The caller runs this in
/// the operation's savepoint (§2.11: a failed operation reverts the generator).
pub(crate) fn resolve_key<'a>(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    record: &'a PutRecord,
) -> Result<(IdbKey, Cow<'a, str>), BackendError> {
    let (key_path, auto_increment) = backend.get_store_meta(db_name, store_name)?;
    if key_path != record.key_path || auto_increment != record.auto_increment {
        return Err(BackendError::Internal(
            "the store's metadata changed after the record was checked".into(),
        ));
    }

    match &record.key {
        PutKey::Explicit(key) | PutKey::Inline(key) => {
            if auto_increment {
                backend.maybe_bump_auto_key(db_name, store_name, key)?;
            }
            Ok((key.clone(), Cow::Borrowed(&record.value)))
        }
        PutKey::Generate => {
            let key = backend.next_auto_key(db_name, store_name)?;
            // If key_path exists, inject auto key into value
            if let Some(kp) = &key_path {
                let new_value = inject_key_into_value(&record.value, kp, &key)?;
                return Ok((key, Cow::Owned(new_value)));
            }
            Ok((key, Cow::Borrowed(&record.value)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_put_key_pre_table() {
        // (key_path, auto_increment, has_key) -> is_err
        let cases: [(Option<&str>, bool, bool, bool); 8] = [
            (None, false, true, false),        // out-of-line, key given
            (None, false, false, true),        // step 7: no key, no generator
            (None, true, false, false),        // generator supplies the key
            (None, true, true, false),         // key given, generator present
            (Some("id"), false, false, false), // in-line, key from the value
            (Some("id"), false, true, true),   // step 6: key to in-line store
            (Some("id"), true, false, false),
            (Some("id"), true, true, true), // step 6 even with a generator
        ];
        for (kp, auto, has_key, is_err) in cases {
            let r = check_put_key_pre(kp, auto, has_key);
            assert_eq!(r.is_err(), is_err, "pre({kp:?}, {auto}, {has_key})");
            if let Err(e) = r {
                assert!(matches!(e, BackendError::DataError(_)));
            }
        }
    }

    #[test]
    fn check_put_key_post_table() {
        use KeyPathEval::{Failure, Invalid, Key, Unsupported};
        #[derive(Debug, PartialEq)]
        enum Outcome {
            Explicit,
            Inline,
            Generate,
            Unstorable,
            Refused,
        }
        use Outcome::{Explicit, Generate, Inline, Refused, Unstorable};
        let k = || IdbKey::Number(1.0);
        let date = || IdbKey::Date(0.0);
        let id = Some("id");
        // (key path, auto increment, explicit key, evaluation, could inject)
        let mut cases = vec![
            (id, false, None, Key(k()), true, Inline),
            (id, true, None, Key(k()), true, Inline),
            (id, false, None, Failure, true, Refused), // 11.4.1
            (id, true, None, Failure, true, Generate),
            (id, true, None, Failure, false, Refused), // 11.4.2
            (id, false, None, Invalid, true, Refused), // 11.2
            (id, true, None, Invalid, true, Refused),  // 11.2, generator or not
            // Valid keys that cannot be stored: not a DataError.
            (id, false, None, Unsupported, true, Unstorable),
            (id, true, None, Unsupported, true, Unstorable),
            (id, false, None, Key(date()), true, Unstorable),
            (
                id,
                false,
                None,
                Key(IdbKey::Array(vec![k(), IdbKey::Array(vec![date()])])),
                true,
                Unstorable,
            ),
            // Out-of-line stores evaluate nothing.
            (None, false, Some(k()), Failure, false, Explicit),
            (None, true, None, Failure, false, Generate),
            // pre runs inside post: steps 6 / 7
            (None, false, None, Key(k()), true, Refused),
            (id, false, Some(k()), Key(k()), true, Refused),
            (id, true, Some(k()), Failure, true, Refused),
        ];
        let mut cases: Vec<_> = cases
            .drain(..)
            .map(|(kp, auto, key, eval, could, expected)| {
                (kp, auto, key, eval, could, true, expected)
            })
            .collect();
        // The storage form cannot take the generated key; §7.2 could.
        cases.push((id, true, None, Failure, true, false, Unstorable));
        for (kp, auto, key, eval, could_inject, storable, expected) in cases {
            let label = format!("post({kp:?}, {auto}, {key:?}, {eval:?}, {could_inject})");
            let got = match check_put_key_post(kp, auto, key, |path| {
                assert_eq!(Some(path), kp);
                KeyPathReading {
                    key: eval,
                    could_inject,
                    storage_can_inject: storable,
                }
            }) {
                Ok(checked) => match checked.into_record("1".into()).map(|r| r.key) {
                    Some(PutKey::Explicit(_)) => Explicit,
                    Some(PutKey::Inline(_)) => Inline,
                    Some(PutKey::Generate) => Generate,
                    None => Unstorable,
                },
                Err(BackendError::DataError(_)) => Refused,
                Err(e) => panic!("{label}: {e:?}"),
            };
            assert_eq!(got, expected, "{label}");
        }
    }
}
