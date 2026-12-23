//! Key paths (W3C `IndexedDB` 3.0 §7): evaluate a path on a value, convert the
//! result to a key, check that a generated key could be injected.
//!
//! The algorithms read a value only through [`KeyPathValue`], so the stored
//! JSON and a structured clone share them.

use std::collections::HashSet;
use std::convert::Infallible;
use std::hash::Hash;
use std::marker::PhantomData;

use serde_json::Value;

use crate::key::{IdbKey, MAX_KEY_DEPTH};

/// A key path (§2.5): one string, or a list of strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyPath {
    String(String),
    List(Vec<String>),
}

/// What a value is, as far as §7.1 and §7.4 distinguish.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueKind {
    Undefined,
    Number(f64),
    String,
    /// The `[[DateValue]]` of a Date.
    Date(f64),
    /// A buffer source.
    Binary,
    Array,
    Blob,
    File,
    /// Any other Object.
    Object,
    /// Any other primitive (null, boolean, `BigInt`, ...).
    Other,
}

/// Read access to a value.  Implementations never write and never run script:
/// the values hold no accessors (§7.1 NOTE).
pub trait KeyPathValue {
    type Value: Copy;
    /// What tells one Array object from another.
    type Identity: Eq + Hash;

    fn kind(&mut self, v: Self::Value) -> ValueKind;

    /// The own property `name` of an Object (`None` when it has none).
    fn own_property(&mut self, v: Self::Value, name: &str) -> Option<Self::Value>;

    /// The element `index` of an Array (`None` for a hole).
    fn element(&mut self, v: Self::Value, index: usize) -> Option<Self::Value>;

    /// The identity of an Array, for the `seen` set of §7.4; `None` when the
    /// values cannot hold a shared or cyclic Array.
    fn identity(&mut self, v: Self::Value) -> Option<Self::Identity>;

    /// Whether the JSON storage form of a value is a JSON object.
    fn stored_as_object(&mut self, v: Self::Value) -> bool;

    /// The number of UTF-16 code units of a String.
    fn string_utf16_len(&mut self, v: Self::Value) -> usize;

    fn array_length(&mut self, v: Self::Value) -> usize;

    /// A String as UTF-8; `None` when it holds an unpaired surrogate.
    fn string_key(&mut self, v: Self::Value) -> Option<String>;

    fn blob_size(&mut self, v: Self::Value) -> f64;
    fn blob_type(&mut self, v: Self::Value) -> String;
    fn file_name(&mut self, v: Self::Value) -> String;
    fn file_last_modified(&mut self, v: Self::Value) -> f64;
}

/// The result of §7.1 "extract a key from a value using a key path".
#[derive(Debug, Clone, PartialEq)]
pub enum KeyPathEval {
    /// The path yields no value.
    Failure,
    /// The path yields a value that is not a key.
    Invalid,
    /// The path yields a binary key, which [`IdbKey`] cannot hold yet
    /// (VM-defined; `#11-idb-binary-key`).
    Unsupported,
    Key(IdbKey),
}

/// What a key path yields from a value.
#[derive(Debug, Clone)]
pub enum Evaluated<V> {
    Value(V),
    /// A derived `length`, `size` or `lastModified`.
    Number(f64),
    /// A derived `type` or `name`.
    String(String),
    /// The results of a list key path.
    List(Vec<Evaluated<V>>),
}

/// §7.1 "evaluate a key path on a value"; `None` is failure.
pub fn evaluate<R: KeyPathValue>(
    reader: &mut R,
    value: R::Value,
    key_path: &KeyPath,
) -> Option<Evaluated<R::Value>> {
    match key_path {
        KeyPath::String(path) => evaluate_string(reader, value, path),
        // Step 1.
        KeyPath::List(paths) => paths
            .iter()
            .map(|path| evaluate_string(reader, value, path))
            .collect::<Option<_>>()
            .map(Evaluated::List),
    }
}

#[allow(clippy::cast_precision_loss)] // lengths are far below 2^53
fn evaluate_string<R: KeyPathValue>(
    reader: &mut R,
    value: R::Value,
    path: &str,
) -> Option<Evaluated<R::Value>> {
    let mut current = Evaluated::Value(value);
    // Step 2.
    if path.is_empty() {
        return Some(current);
    }
    // Steps 3-4.
    for identifier in path.split('.') {
        current = match current {
            Evaluated::String(s) if identifier == "length" => {
                Evaluated::Number(s.encode_utf16().count() as f64)
            }
            Evaluated::Value(v) => match (reader.kind(v), identifier) {
                (ValueKind::String, "length") => {
                    Evaluated::Number(reader.string_utf16_len(v) as f64)
                }
                (ValueKind::Array, "length") => Evaluated::Number(reader.array_length(v) as f64),
                (ValueKind::Blob | ValueKind::File, "size") => {
                    Evaluated::Number(reader.blob_size(v))
                }
                (ValueKind::Blob | ValueKind::File, "type") => {
                    Evaluated::String(reader.blob_type(v))
                }
                (ValueKind::File, "name") => Evaluated::String(reader.file_name(v)),
                (ValueKind::File, "lastModified") => {
                    Evaluated::Number(reader.file_last_modified(v))
                }
                (kind, _) if is_object(kind) => {
                    let property = reader.own_property(v, identifier)?;
                    if reader.kind(property) == ValueKind::Undefined {
                        return None;
                    }
                    Evaluated::Value(property)
                }
                _ => return None,
            },
            _ => return None,
        };
    }
    Some(current)
}

fn is_object(kind: ValueKind) -> bool {
    matches!(
        kind,
        ValueKind::Date(_)
            | ValueKind::Binary
            | ValueKind::Array
            | ValueKind::Blob
            | ValueKind::File
            | ValueKind::Object
    )
}

/// §7.4 "convert a value to a key", or "to a multiEntry key" with
/// `multi_entry`.  Never yields [`KeyPathEval::Failure`].
pub fn convert_to_key<R: KeyPathValue>(
    reader: &mut R,
    input: &Evaluated<R::Value>,
    multi_entry: bool,
) -> KeyPathEval {
    match input {
        Evaluated::Value(v) if multi_entry && reader.kind(*v) == ValueKind::Array => {
            convert_multi_entry(reader, *v)
        }
        _ => convert(reader, input, &mut HashSet::new(), 0),
    }
}

/// The conversion of one value; `depth` counts the enclosing arrays.
fn convert<R: KeyPathValue>(
    reader: &mut R,
    input: &Evaluated<R::Value>,
    seen: &mut HashSet<R::Identity>,
    depth: usize,
) -> KeyPathEval {
    match input {
        Evaluated::Number(n) => number_key(*n),
        Evaluated::String(s) => KeyPathEval::Key(IdbKey::String(s.clone())),
        // The maximum depth is VM-defined.
        Evaluated::List(_) if depth >= MAX_KEY_DEPTH => KeyPathEval::Invalid,
        Evaluated::List(items) => {
            array_key(items.iter().map(|i| convert(reader, i, seen, depth + 1)))
        }
        Evaluated::Value(v) => match reader.kind(*v) {
            ValueKind::Number(n) => number_key(n),
            ValueKind::Date(ms) if !ms.is_nan() => KeyPathEval::Key(IdbKey::Date(ms)),
            // Not representable as UTF-8 is VM-defined invalid.
            ValueKind::String => reader.string_key(*v).map_or(KeyPathEval::Invalid, |s| {
                KeyPathEval::Key(IdbKey::String(s))
            }),
            ValueKind::Binary => KeyPathEval::Unsupported,
            ValueKind::Array => {
                if depth >= MAX_KEY_DEPTH || reader.identity(*v).is_some_and(|id| !seen.insert(id))
                {
                    return KeyPathEval::Invalid;
                }
                let len = reader.array_length(*v);
                array_key((0..len).map(|i| {
                    // A hole is invalid.
                    match reader.element(*v, i) {
                        Some(entry) => convert(reader, &Evaluated::Value(entry), seen, depth + 1),
                        None => KeyPathEval::Invalid,
                    }
                }))
            }
            _ => KeyPathEval::Invalid,
        },
    }
}

fn number_key(n: f64) -> KeyPathEval {
    if n.is_nan() {
        KeyPathEval::Invalid
    } else {
        KeyPathEval::Key(IdbKey::Number(n))
    }
}

/// The array key of the converted entries.  Stops at the first invalid one;
/// otherwise any unsupported entry makes the whole key unsupported.
fn array_key(entries: impl Iterator<Item = KeyPathEval>) -> KeyPathEval {
    let mut keys = Vec::new();
    let mut unsupported = false;
    for entry in entries {
        match entry {
            KeyPathEval::Key(key) => keys.push(key),
            KeyPathEval::Unsupported => unsupported = true,
            KeyPathEval::Failure | KeyPathEval::Invalid => return KeyPathEval::Invalid,
        }
    }
    if unsupported {
        KeyPathEval::Unsupported
    } else {
        KeyPathEval::Key(IdbKey::Array(keys))
    }
}

/// §7.4 "convert a value to a multiEntry key" for an Array: entries that are
/// not keys are skipped, and so are duplicates.
fn convert_multi_entry<R: KeyPathValue>(reader: &mut R, array: R::Value) -> KeyPathEval {
    let mut seen: HashSet<_> = reader.identity(array).into_iter().collect();
    let mut keys = Vec::new();
    for i in 0..reader.array_length(array) {
        let Some(entry) = reader.element(array, i) else {
            continue;
        };
        if let KeyPathEval::Key(key) = convert(reader, &Evaluated::Value(entry), &mut seen, 1) {
            keys.push(key);
        }
    }
    // The order of a record's index keys is not observable.
    keys.sort();
    keys.dedup();
    KeyPathEval::Key(IdbKey::Array(keys))
}

/// §7.1 "extract a key from a value using a key path".
pub fn extract_key<R: KeyPathValue>(
    reader: &mut R,
    value: R::Value,
    key_path: &KeyPath,
    multi_entry: bool,
) -> KeyPathEval {
    match evaluate(reader, value, key_path) {
        Some(result) => convert_to_key(reader, &result, multi_entry),
        None => KeyPathEval::Failure,
    }
}

/// §7.2 "check that a key could be injected into a value".
pub fn could_inject<R: KeyPathValue>(reader: &mut R, value: R::Value, key_path: &str) -> bool {
    let mut current = value;
    // Every identifier but the last one.
    let Some((parents, _)) = key_path.rsplit_once('.') else {
        return is_object(reader.kind(current));
    };
    for identifier in parents.split('.') {
        let kind = reader.kind(current);
        // An Array's own `length` is a Number, which the next check refuses.
        if !is_object(kind) || (kind == ValueKind::Array && identifier == "length") {
            return false;
        }
        match reader.own_property(current, identifier) {
            Some(property) => current = property,
            None => return true,
        }
    }
    is_object(reader.kind(current))
}

/// Whether the JSON storage form can take a key at `key_path`: every value the
/// path goes through, and the one the key is written into, is stored as a JSON
/// object.  A missing segment is created as a plain object.
///
/// §7.2 also lets a key be injected into an Array, or into or beneath a
/// primitive wrapper.  Refusing those is a limit of the JSON storage form and a
/// defect against the specification (`#11-idb-structured-clone-storage`).
pub fn storage_can_inject<R: KeyPathValue>(
    reader: &mut R,
    value: R::Value,
    key_path: &str,
) -> bool {
    let mut current = value;
    for identifier in key_path.split('.') {
        if !reader.stored_as_object(current) {
            return false;
        }
        match reader.own_property(current, identifier) {
            Some(property) => current = property,
            None => return true,
        }
    }
    true
}

/// [`KeyPathValue`] over the JSON storage form, which holds no Date, binary,
/// Blob or File.
#[derive(Debug, Default)]
pub(crate) struct JsonReader<'a>(PhantomData<&'a Value>);

impl<'a> KeyPathValue for JsonReader<'a> {
    type Value = &'a Value;
    type Identity = Infallible;

    fn kind(&mut self, v: &'a Value) -> ValueKind {
        match v {
            Value::Number(n) => n.as_f64().map_or(ValueKind::Other, ValueKind::Number),
            Value::String(_) => ValueKind::String,
            Value::Array(_) => ValueKind::Array,
            Value::Object(_) => ValueKind::Object,
            Value::Null | Value::Bool(_) => ValueKind::Other,
        }
    }

    fn own_property(&mut self, v: &'a Value, name: &str) -> Option<&'a Value> {
        v.as_object()?.get(name)
    }

    fn element(&mut self, v: &'a Value, index: usize) -> Option<&'a Value> {
        v.as_array()?.get(index)
    }

    fn identity(&mut self, _: &'a Value) -> Option<Infallible> {
        None
    }

    fn stored_as_object(&mut self, v: &'a Value) -> bool {
        v.is_object()
    }

    fn string_utf16_len(&mut self, v: &'a Value) -> usize {
        v.as_str().map_or(0, |s| s.encode_utf16().count())
    }

    fn array_length(&mut self, v: &'a Value) -> usize {
        v.as_array().map_or(0, Vec::len)
    }

    fn string_key(&mut self, v: &'a Value) -> Option<String> {
        v.as_str().map(str::to_owned)
    }

    // The four below are called only for a `Blob` or `File` kind, and `kind`
    // above returns neither (`grep -n 'ValueKind::' key_path.rs`).
    fn blob_size(&mut self, _: &'a Value) -> f64 {
        unreachable!("JSON holds no Blob")
    }

    fn blob_type(&mut self, _: &'a Value) -> String {
        unreachable!("JSON holds no Blob")
    }

    fn file_name(&mut self, _: &'a Value) -> String {
        unreachable!("JSON holds no File")
    }

    fn file_last_modified(&mut self, _: &'a Value) -> f64 {
        unreachable!("JSON holds no File")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn path(p: &str) -> KeyPath {
        KeyPath::String(p.to_owned())
    }

    fn extract(value: &Value, p: &KeyPath, multi_entry: bool) -> KeyPathEval {
        extract_key(&mut JsonReader::default(), value, p, multi_entry)
    }

    fn n(n: i32) -> IdbKey {
        IdbKey::Number(f64::from(n))
    }

    fn s(s: &str) -> IdbKey {
        IdbKey::String(s.to_owned())
    }

    fn key(k: IdbKey) -> KeyPathEval {
        KeyPathEval::Key(k)
    }

    fn array(keys: Vec<IdbKey>) -> KeyPathEval {
        KeyPathEval::Key(IdbKey::Array(keys))
    }

    /// `n` arrays around a number.
    fn nested(n: usize) -> Value {
        (0..n).fold(json!(1), |inner, _| json!([inner]))
    }

    #[test]
    fn extract_key_table() {
        use KeyPathEval::{Failure, Invalid};
        let cases = [
            (json!({"a":{"b":{"c":7}}}), "a.b.c", key(n(7))),
            (json!({"user":{"id":7}}), "user.id", key(n(7))),
            (json!({"name":"bob"}), "id", Failure),
            (json!({"a":1}), "a.b", Failure),
            (json!({"a":null}), "a", Invalid),
            (json!("v"), "", key(s("v"))),
            (json!({}), "", Invalid),
            (json!(true), "", Invalid),
            (json!("abc"), "length", key(n(3))),
            (json!({"s":"abc"}), "s.length", key(n(3))),
            (json!("😀"), "length", key(n(2))),
            (json!([]), "length", key(n(0))),
            (json!({"s":"abc"}), "s.length.x", Failure),
            // A String wrapper is stored as its primitive.
            (json!({"t":"ab"}), "t.length", key(n(2))),
            (
                json!([1, ["a"]]),
                "",
                array(vec![n(1), IdbKey::Array(vec![s("a")])]),
            ),
            (json!([1, {}]), "", Invalid),
        ];
        for (value, p, expected) in cases {
            assert_eq!(extract(&value, &path(p), false), expected, "{value} / {p}");
        }
        assert!(matches!(
            extract(&nested(64), &path(""), false),
            KeyPathEval::Key(_)
        ));
        assert_eq!(extract(&nested(65), &path(""), false), Invalid);
    }

    #[test]
    fn list_key_path_table() {
        let list = KeyPath::List(vec!["a".into(), "b".into()]);
        let cases = [
            (json!({"a":1,"b":"x"}), array(vec![n(1), s("x")])),
            (json!({"a":1}), KeyPathEval::Failure),
            (json!({"a":1,"b":{}}), KeyPathEval::Invalid),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(&value, &list, false), expected, "{value}");
        }
    }

    #[test]
    fn multi_entry_table() {
        let cases = [
            (json!([2, 1, 1, {}, null, 2]), array(vec![n(1), n(2)])),
            (json!([]), array(vec![])),
            (json!("x"), key(s("x"))),
            (json!({}), KeyPathEval::Invalid),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(&value, &path(""), true), expected, "{value}");
        }
    }

    #[test]
    fn could_inject_table() {
        let cases = [
            (json!({"a":1}), "a.b", false),
            (json!({}), "a.b", true),
            (json!({"a":{}}), "a.b", true),
            (json!({"a":[]}), "a.b", true),
            (json!({"a":[]}), "a.length.b", false),
            (json!({}), "id", true),
            (json!("v"), "id", false),
        ];
        for (value, p, expected) in cases {
            let got = could_inject(&mut JsonReader::default(), &value, p);
            assert_eq!(got, expected, "{value} / {p}");
        }
    }
}
