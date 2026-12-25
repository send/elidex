//! Key paths (W3C `IndexedDB` 3.0 §7): evaluate a path on a value, make the
//! result a key ([`crate::key_convert`]), check that a generated key could be
//! injected.
//!
//! The algorithms read a value only through [`KeyPathValue`], so the stored
//! JSON and a structured clone share them.

use std::collections::HashSet;
use std::convert::Infallible;
use std::hash::Hash;
use std::marker::PhantomData;

use serde_json::Value;

use crate::key::IdbKey;
use crate::key_convert::{
    convert_entry, convert_value_to_multi_entry_key, number_key, CloneSource, Converted, KeyInput,
    KeySource,
};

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

    /// Whether an Array has the element `index` (false for a hole).
    fn has_element(&mut self, v: Self::Value, index: u32) -> bool;

    /// The element `index` of an Array, which has it.
    fn element(&mut self, v: Self::Value, index: u32) -> Self::Value;

    /// The indices of the elements of an Array, holes left out.
    fn present_indices(&mut self, v: Self::Value) -> Vec<u32>;

    /// The identity of an Array, for the `seen` set of §7.4; `None` for any
    /// other value.
    fn identity(&mut self, v: Self::Value) -> Option<Self::Identity>;

    /// Whether the JSON storage form of a value is a JSON object.
    fn stored_as_object(&mut self, v: Self::Value) -> bool;

    /// The number of UTF-16 code units of a String.
    fn string_utf16_len(&mut self, v: Self::Value) -> usize;

    fn array_length(&mut self, v: Self::Value) -> u32;

    /// The code units of a String.
    fn string_key(&mut self, v: Self::Value) -> Vec<u16>;

    /// A copy of the bytes held by a buffer source; `None` when it is detached.
    fn binary_key(&mut self, v: Self::Value) -> Option<Vec<u8>>;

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
                (ValueKind::Array, "length") => {
                    Evaluated::Number(f64::from(reader.array_length(v)))
                }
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

/// What a key path yielded, as a key (§7.4), or as a multiEntry key with
/// `multi_entry`.  Never yields [`KeyPathEval::Failure`].
pub fn convert_to_key<R: KeyPathValue>(
    reader: &mut R,
    input: &Evaluated<R::Value>,
    multi_entry: bool,
) -> KeyPathEval {
    let source = &mut ReaderSource(reader);
    let converted = match input {
        Evaluated::Value(v) if multi_entry => convert_value_to_multi_entry_key(source, *v),
        _ => convert_evaluated(source, input, &mut HashSet::new(), 0),
    };
    match converted {
        Converted::Key(key) => KeyPathEval::Key(key),
        Converted::InvalidValue | Converted::InvalidType => KeyPathEval::Invalid,
    }
}

/// §7.4 on one evaluation result.  The results of a list are converted as the
/// entries of one Array: one `seen` for all, one level of `depth`.
fn convert_evaluated<R: KeyPathValue>(
    source: &mut ReaderSource<'_, R>,
    input: &Evaluated<R::Value>,
    seen: &mut HashSet<R::Identity>,
    depth: usize,
) -> Converted {
    match input {
        Evaluated::Value(v) => {
            let Ok(converted) = convert_entry(source, *v, seen, depth);
            converted
        }
        Evaluated::Number(n) => number_key(*n),
        Evaluated::String(s) => Converted::Key(IdbKey::string(s)),
        Evaluated::List(items) => {
            let mut keys = Vec::with_capacity(items.len());
            for item in items {
                let Converted::Key(key) = convert_evaluated(source, item, seen, depth + 1) else {
                    return Converted::InvalidValue;
                };
                keys.push(key);
            }
            Converted::Key(IdbKey::Array(keys))
        }
    }
}

/// A [`KeyPathValue`] reader as the source of §7.4.
struct ReaderSource<'r, R>(&'r mut R);

impl<R: KeyPathValue> KeySource for ReaderSource<'_, R> {
    type Value = R::Value;
    type Id = R::Identity;
    type Error = Infallible;

    fn kind(&mut self, v: R::Value) -> KeyInput<R::Identity> {
        match self.0.kind(v) {
            ValueKind::Number(n) => KeyInput::Number(n),
            ValueKind::Date(ms) => KeyInput::Date(ms),
            ValueKind::String => KeyInput::String(self.0.string_key(v)),
            ValueKind::Binary => KeyInput::Binary(self.0.binary_key(v)),
            ValueKind::Array => match self.0.identity(v) {
                Some(id) => KeyInput::Array {
                    id,
                    length: self.0.array_length(v),
                },
                None => KeyInput::Other,
            },
            ValueKind::Undefined
            | ValueKind::Blob
            | ValueKind::File
            | ValueKind::Object
            | ValueKind::Other => KeyInput::Other,
        }
    }

    fn has_own_index(&mut self, array: R::Value, index: u32) -> Result<bool, Infallible> {
        Ok(self.0.has_element(array, index))
    }

    fn get_index(&mut self, array: R::Value, index: u32) -> Result<R::Value, Infallible> {
        Ok(self.0.element(array, index))
    }
}

impl<R: KeyPathValue> CloneSource for ReaderSource<'_, R> {
    fn present_indices(&mut self, array: R::Value) -> Vec<u32> {
        self.0.present_indices(array)
    }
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
    /// The address of the node: two nodes with equal contents are two Arrays.
    /// So are the two nodes that JSON holds for one Array found twice in the
    /// clone, which is a defect against §7.4 step 2
    /// (`#11-idb-structured-clone-storage`).
    type Identity = *const Value;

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

    fn has_element(&mut self, v: &'a Value, index: u32) -> bool {
        index < self.array_length(v)
    }

    fn element(&mut self, v: &'a Value, index: u32) -> &'a Value {
        v.get(index as usize).unwrap_or(&Value::Null)
    }

    fn present_indices(&mut self, v: &'a Value) -> Vec<u32> {
        (0..self.array_length(v)).collect()
    }

    fn identity(&mut self, v: &'a Value) -> Option<*const Value> {
        v.is_array().then(|| std::ptr::from_ref(v))
    }

    fn stored_as_object(&mut self, v: &'a Value) -> bool {
        v.is_object()
    }

    fn string_utf16_len(&mut self, v: &'a Value) -> usize {
        v.as_str().map_or(0, |s| s.encode_utf16().count())
    }

    fn array_length(&mut self, v: &'a Value) -> u32 {
        v.as_array()
            .map_or(0, |items| u32::try_from(items.len()).unwrap_or(u32::MAX))
    }

    fn string_key(&mut self, v: &'a Value) -> Vec<u16> {
        v.as_str()
            .map_or_else(Vec::new, |s| s.encode_utf16().collect())
    }

    // The five below are called only for a `Binary`, `Blob` or `File` kind, and
    // `kind` above returns none of them (`grep -n 'ValueKind::' key_path.rs`).
    fn binary_key(&mut self, _: &'a Value) -> Option<Vec<u8>> {
        unreachable!("JSON holds no buffer")
    }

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
        IdbKey::string(s)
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
            // Two equal Arrays are not one Array.
            (
                json!({"a":[1],"b":[1]}),
                array(vec![IdbKey::Array(vec![n(1)]), IdbKey::Array(vec![n(1)])]),
            ),
            // The list is one level of depth.
            (json!({"a":1,"b":nested(64)}), KeyPathEval::Invalid),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(&value, &list, false), expected, "{value}");
        }
        // §7.4 step 2: one Array found at two paths is in `seen`.
        let twice = KeyPath::List(vec!["a".into(), "a".into()]);
        let cases = [
            (json!({"a":[1]}), KeyPathEval::Invalid),
            (json!({"a":1}), array(vec![n(1), n(1)])),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(&value, &twice, false), expected, "{value}");
        }
    }

    #[test]
    fn multi_entry_table() {
        let cases = [
            (json!([2, 1, 1, {}, null, 2]), array(vec![n(1), n(2)])),
            (json!([]), array(vec![])),
            (json!("x"), key(s("x"))),
            (json!({}), KeyPathEval::Invalid),
            (
                json!([[1], [1], [2, {}]]),
                array(vec![IdbKey::Array(vec![n(1)])]),
            ),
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
