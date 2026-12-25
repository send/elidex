//! The key of an `add()` / `put()` record (W3C `IndexedDB` 3.0 §4.5 "add or
//! put"): the `DataError` checks at the call site, and the resolution against
//! the key generator when the operation runs.

use elidex_serialized_value::{Injected, NodeId, SerializedValue, Value};

use crate::backend::{BackendError, IdbBackend};
use crate::key::IdbKey;
use crate::key_path::{could_inject, extract_key, own_property, KeyPath, KeyPathEval, Own};

/// A generated key and where §7.2 puts it: the names of `tail` under the node
/// `holder`, the last node on the key path that the record has.
#[derive(Debug)]
pub(crate) struct InjectedKey {
    pub(crate) holder: NodeId,
    pub(crate) tail: Vec<Box<[u16]>>,
    pub(crate) key: f64,
}

/// §7.2 "inject a key into a value using a key path", as far as where the key
/// goes: the record is not changed.  §7.2's check has passed for it.
fn inject_key(
    record: &SerializedValue,
    key_path: &str,
    key: f64,
) -> Result<InjectedKey, BackendError> {
    let failed = || BackendError::Internal("Failed to inject auto key into value".into());
    let &Value::Node(mut holder) = record.root() else {
        return Err(failed());
    };
    let mut names: Vec<&str> = key_path.split('.').collect();
    let mut hops = 0;
    while hops + 1 < names.len() {
        match own_property(record, holder, names[hops]) {
            Some(Own::Value(Value::Node(next))) => holder = *next,
            None => break,
            Some(_) => return Err(failed()),
        }
        hops += 1;
    }
    let tail = names
        .drain(hops..)
        .map(|name| name.encode_utf16().collect())
        .collect();
    Ok(InjectedKey { holder, tail, key })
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
#[derive(Debug)]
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
#[derive(Debug)]
pub struct CheckedPutKey {
    key: PutKey,
    key_path: Option<String>,
    auto_increment: bool,
}

impl CheckedPutKey {
    /// The record to write: this decision and the value it was made for.
    #[must_use]
    pub fn into_record(self, value: SerializedValue) -> PutRecord {
        PutRecord {
            value,
            key: self.key,
            key_path: self.key_path,
            auto_increment: self.auto_increment,
        }
    }
}

/// The value of an `add()` / `put()` with its checked key.  Only a
/// [`CheckedPutKey`] makes one, so the write API cannot be handed a combination
/// the synchronous `DataError` checks refuse.
#[derive(Debug)]
pub struct PutRecord {
    value: SerializedValue,
    key: PutKey,
    key_path: Option<String>,
    auto_increment: bool,
}

/// Run [`check_put_key_pre`] on the given metadata (steps 6 / 7), then §4.5
/// "add or put" step 11 for an in-line-key store on `value`, the clone.
///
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
    value: &SerializedValue,
) -> Result<CheckedPutKey, BackendError> {
    check_reading(key_path, auto_increment, key, |path| KeyPathReading {
        key: extract_key(
            value,
            value.root(),
            &KeyPath::String(path.to_owned()),
            false,
        ),
        could_inject: could_inject(value, value.root(), path),
    })
}

/// What the clone yields for the store's key path.
struct KeyPathReading {
    /// §4.5 "add or put" step 11.1.
    key: KeyPathEval,
    /// Step 11.4.2 (§7.2).
    could_inject: bool,
}

/// [`check_put_key_post`], given what the key path reads.
fn check_reading(
    key_path: Option<&str>,
    auto_increment: bool,
    key: Option<IdbKey>,
    evaluate: impl FnOnce(&str) -> KeyPathReading,
) -> Result<CheckedPutKey, BackendError> {
    check_put_key_pre(key_path, auto_increment, key.is_some())?;
    let key = match (key, key_path) {
        (Some(k), _) => PutKey::Explicit(k),
        (None, Some(path)) => inline_key(evaluate(path), auto_increment)?,
        (None, None) => PutKey::Generate,
    };
    Ok(CheckedPutKey {
        key,
        key_path: key_path.map(str::to_owned),
        auto_increment,
    })
}

/// §4.5 "add or put" step 11: the key of a value written to an in-line-key
/// store.
fn inline_key(reading: KeyPathReading, auto_increment: bool) -> Result<PutKey, BackendError> {
    let error = |message: &str| Err(BackendError::DataError(message.into()));
    match reading.key {
        KeyPathEval::Key(k) => Ok(PutKey::Inline(k)),
        KeyPathEval::Invalid => error("the key path yields an invalid key"),
        KeyPathEval::Failure if !auto_increment => {
            error("no key provided and store has no keyPath or autoIncrement")
        }
        KeyPathEval::Failure if !reading.could_inject => {
            error("a generated key cannot be injected into the value")
        }
        KeyPathEval::Failure => Ok(PutKey::Generate),
    }
}

/// What a put/add operation stores.
pub(crate) struct Resolved {
    pub(crate) key: IdbKey,
    pub(crate) value: SerializedValue,
    /// The generated key, where `value` does not hold it at the key path: the
    /// index keys are extracted as if it did (§6.1 step 5 reads the clone).
    pub(crate) injected: Option<InjectedKey>,
}

/// Resolve the key and the stored value of a put/add operation.
///
/// Priority: explicit key > key extracted from value via `key_path` > auto-increment.
///
/// The store's metadata is read first (a deleted store is `NotFoundError`),
/// and a `record` checked against different metadata is an `Internal` error.
/// Then the counter bump / generation / injection run.  The caller runs this in
/// the operation's savepoint (§2.11: a failed operation reverts the generator).
pub(crate) fn resolve_key(
    backend: &IdbBackend,
    db_name: &str,
    store_name: &str,
    record: PutRecord,
) -> Result<Resolved, BackendError> {
    let (key_path, auto_increment) = backend.get_store_meta(db_name, store_name)?;
    if key_path != record.key_path || auto_increment != record.auto_increment {
        return Err(BackendError::Internal(
            "the store's metadata changed after the record was checked".into(),
        ));
    }

    let mut value = record.value;
    let mut injected = None;
    let key = match record.key {
        PutKey::Explicit(key) | PutKey::Inline(key) => {
            if auto_increment {
                backend.maybe_bump_auto_key(db_name, store_name, &key)?;
            }
            key
        }
        PutKey::Generate => {
            let generated = backend.next_auto_key(db_name, store_name)?;
            if let Some(path) = &key_path {
                injected = write_key(&mut value, path, generated)?;
            }
            IdbKey::Number(generated)
        }
    };
    Ok(Resolved {
        key,
        value,
        injected,
    })
}

/// §6.1 step 1.1.3: write the generated key into the record.  Returns it where
/// the record dropped it.
fn write_key(
    value: &mut SerializedValue,
    key_path: &str,
    key: f64,
) -> Result<Option<InjectedKey>, BackendError> {
    let injected = inject_key(value, key_path, key)?;
    let tail: Vec<&[u16]> = injected.tail.iter().map(|name| &**name).collect();
    let written = value.inject_number(injected.holder, &tail, key);
    match written {
        Ok(Injected::Kept) => Ok(None),
        Ok(Injected::Dropped) => Ok(Some(injected)),
        Err(e) => Err(BackendError::Internal(format!(
            "Failed to inject auto key into value: {e:?}"
        ))),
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
        use KeyPathEval::{Failure, Invalid, Key};
        #[derive(Debug, PartialEq)]
        enum Outcome {
            Explicit,
            Inline,
            Generate,
            Refused,
        }
        use Outcome::{Explicit, Generate, Inline, Refused};
        let k = || IdbKey::Number(1.0);
        let id = Some("id");
        // (key path, auto increment, explicit key, evaluation, could inject)
        let cases = [
            (id, false, None, Key(k()), true, Inline),
            (id, true, None, Key(k()), true, Inline),
            (id, false, None, Failure, true, Refused), // 11.4.1
            (id, true, None, Failure, true, Generate),
            (id, true, None, Failure, false, Refused), // 11.4.2
            (id, false, None, Invalid, true, Refused), // 11.2
            (id, true, None, Invalid, true, Refused),  // 11.2, generator or not
            (id, false, None, Key(IdbKey::Date(0.0)), true, Inline),
            (id, true, None, Key(IdbKey::Binary(vec![1])), true, Inline),
            // Out-of-line stores evaluate nothing.
            (None, false, Some(k()), Failure, false, Explicit),
            (None, true, None, Failure, false, Generate),
            // pre runs inside post: steps 6 / 7
            (None, false, None, Key(k()), true, Refused),
            (id, false, Some(k()), Key(k()), true, Refused),
            (id, true, Some(k()), Failure, true, Refused),
        ];
        for (kp, auto, key, eval, could_inject, expected) in cases {
            let label = format!("post({kp:?}, {auto}, {key:?}, {eval:?}, {could_inject})");
            let got = match check_reading(kp, auto, key, |path| {
                assert_eq!(Some(path), kp);
                KeyPathReading {
                    key: eval,
                    could_inject,
                }
            }) {
                Ok(checked) => match checked.key {
                    PutKey::Explicit(_) => Explicit,
                    PutKey::Inline(_) => Inline,
                    PutKey::Generate => Generate,
                },
                Err(BackendError::DataError(_)) => Refused,
                Err(e) => panic!("{label}: {e:?}"),
            };
            assert_eq!(got, expected, "{label}");
        }
    }
}
