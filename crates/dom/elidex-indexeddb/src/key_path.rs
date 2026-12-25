//! Key paths (W3C `IndexedDB` 3.0 §7): evaluate a path on a record, make the
//! result a key ([`crate::key_convert`]), check that a generated key could be
//! injected.
//!
//! The value is a record, so the own properties a path can reach are those the
//! record keeps.

use std::collections::HashSet;

use elidex_serialized_value::{Field, Node, NodeId, SerializedValue, StrId, Value};

use crate::key::IdbKey;
use crate::key_convert::{
    convert_entry, convert_value_to_multi_entry_key, number_key, Converted, RecordKeys,
};
use crate::put_key::InjectedKey;

/// The interface identifier of a Blob in a record.
pub const BLOB_INTERFACE: &str = "Blob";
/// The field of a Blob that holds its bytes.
pub const BLOB_BYTES_FIELD: &str = "bytes";
/// The field of a Blob that holds its type.
pub const BLOB_TYPE_FIELD: &str = "type";

/// A key path (§2.5): one string, or a list of strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyPath {
    String(String),
    List(Vec<String>),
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

/// What a key path yields from a record.
#[derive(Debug, Clone)]
pub enum Evaluated<'r> {
    Value(&'r Value<StrId>),
    /// A derived `length`, `size` or `lastIndex`, or a generated key.
    Number(f64),
    /// A derived `type`, or an Error's `message`.
    String(&'r [u16]),
    /// An object on the way to a generated key that the record does not hold,
    /// after this many names of its tail. It is no key.
    Partial(usize),
    /// The results of a list key path.
    List(Vec<Evaluated<'r>>),
}

/// An own property of a node.
pub(crate) enum Own<'r> {
    Value(&'r Value<StrId>),
    Number(f64),
    String(&'r [u16]),
}

/// Whether the units are those of `name`.
fn units_are(units: &[u16], name: &str) -> bool {
    units.iter().copied().eq(name.encode_utf16())
}

/// Whether the string `id` of the record is `name`.
fn text_is(record: &SerializedValue, id: StrId, name: &str) -> bool {
    record.text(id).is_some_and(|units| units_are(units, name))
}

/// The value of the property `name` in a node's list.
fn find<'r>(
    record: &SerializedValue,
    name: &str,
    mut list: impl Iterator<Item = (StrId, &'r Value<StrId>)>,
) -> Option<Own<'r>> {
    list.find(|&(id, _)| text_is(record, id, name))
        .map(|(_, value)| Own::Value(value))
}

/// The own property `name` of a node, as deserializing the record gives it.
#[allow(clippy::cast_precision_loss)] // lengths are far below 2^53
pub(crate) fn own_property<'r>(
    record: &'r SerializedValue,
    node: NodeId,
    name: &str,
) -> Option<Own<'r>> {
    match record.node(node)? {
        Node::Object { .. } => find(
            record,
            name,
            record.properties(node)?.iter().map(|(id, v)| (*id, v)),
        ),
        Node::Array { length, .. } if name == "length" => Some(Own::Number(f64::from(*length))),
        Node::Array { named, .. } => find(record, name, named.iter().map(|(id, v)| (*id, v))),
        Node::String(s) if name == "length" => Some(Own::Number(record.text(*s)?.len() as f64)),
        Node::RegExp { .. } if name == "lastIndex" => Some(Own::Number(0.0)),
        Node::Error { message, .. } if name == "message" => {
            record.text((*message)?).map(Own::String)
        }
        Node::Error { extra, .. } => find(record, name, extra.iter().map(|(id, _, v)| (*id, v))),
        _ => None,
    }
}

/// §7.1 step 4 for the derived properties of an Array and a Blob.
#[allow(clippy::cast_precision_loss)] // lengths are far below 2^53
fn special_property<'r>(
    record: &'r SerializedValue,
    node: NodeId,
    identifier: &str,
) -> Option<Evaluated<'r>> {
    match record.node(node)? {
        Node::Array { length, .. } if identifier == "length" => {
            Some(Evaluated::Number(f64::from(*length)))
        }
        Node::Platform { interface, fields } if text_is(record, *interface, BLOB_INTERFACE) => {
            let field = |name| {
                fields
                    .iter()
                    .find(|(id, _)| text_is(record, *id, name))
                    .map(|(_, field)| field)
            };
            match identifier {
                "size" => match field(BLOB_BYTES_FIELD)? {
                    Field::Bytes(bytes) => Some(Evaluated::Number(bytes.len() as f64)),
                    _ => None,
                },
                "type" => match field(BLOB_TYPE_FIELD)? {
                    Field::Value(Value::String(s)) => record.text(*s).map(Evaluated::String),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

/// §7.1 "evaluate a key path on a value"; `None` is failure.
#[must_use]
pub fn evaluate<'r>(
    record: &'r SerializedValue,
    value: &'r Value<StrId>,
    key_path: &KeyPath,
) -> Option<Evaluated<'r>> {
    evaluate_injected(record, value, key_path, None)
}

/// [`evaluate`], where the record dropped the generated key `injected`: the
/// path reads it as if the record held it.
fn evaluate_injected<'r>(
    record: &'r SerializedValue,
    value: &'r Value<StrId>,
    key_path: &KeyPath,
    injected: Option<&InjectedKey>,
) -> Option<Evaluated<'r>> {
    match key_path {
        KeyPath::String(path) => evaluate_string(record, value, path, injected),
        // Step 1.
        KeyPath::List(paths) => paths
            .iter()
            .map(|path| evaluate_string(record, value, path, injected))
            .collect::<Option<_>>()
            .map(Evaluated::List),
    }
}

#[allow(clippy::cast_precision_loss)] // lengths are far below 2^53
fn evaluate_string<'r>(
    record: &'r SerializedValue,
    value: &'r Value<StrId>,
    path: &str,
    injected: Option<&InjectedKey>,
) -> Option<Evaluated<'r>> {
    let mut current = Evaluated::Value(value);
    // Step 2.
    if path.is_empty() {
        return Some(current);
    }
    // Steps 3-4.
    for identifier in path.split('.') {
        current = match current {
            Evaluated::String(units) if identifier == "length" => {
                Evaluated::Number(units.len() as f64)
            }
            Evaluated::Value(Value::String(s)) if identifier == "length" => {
                Evaluated::Number(record.text(*s)?.len() as f64)
            }
            Evaluated::Value(Value::Node(node)) => step(record, *node, identifier, injected)?,
            Evaluated::Partial(names) => {
                let injected = injected?;
                if !units_are(injected.tail.get(names)?, identifier) {
                    return None;
                }
                enter(injected, names + 1)
            }
            _ => return None,
        };
    }
    Some(current)
}

/// One identifier read on an object.
fn step<'r>(
    record: &'r SerializedValue,
    node: NodeId,
    identifier: &str,
    injected: Option<&InjectedKey>,
) -> Option<Evaluated<'r>> {
    if let Some(derived) = special_property(record, node, identifier) {
        return Some(derived);
    }
    if let Some(injected) = injected {
        let first = injected.tail.first();
        if injected.holder == node && first.is_some_and(|name| units_are(name, identifier)) {
            return Some(enter(injected, 1));
        }
    }
    match own_property(record, node, identifier)? {
        Own::Value(Value::Undefined) => None,
        Own::Value(value) => Some(Evaluated::Value(value)),
        Own::Number(n) => Some(Evaluated::Number(n)),
        Own::String(units) => Some(Evaluated::String(units)),
    }
}

/// Where the first `names` names of the tail lead.
fn enter<'r>(injected: &InjectedKey, names: usize) -> Evaluated<'r> {
    if names == injected.tail.len() {
        Evaluated::Number(injected.key)
    } else {
        Evaluated::Partial(names)
    }
}

/// What a key path yielded, as a key (§7.4), or as a multiEntry key with
/// `multi_entry`.  Never yields [`KeyPathEval::Failure`].
#[must_use]
pub fn convert_to_key<'r>(
    record: &'r SerializedValue,
    input: &Evaluated<'r>,
    multi_entry: bool,
) -> KeyPathEval {
    let source = &mut RecordKeys(record);
    let converted = match input {
        Evaluated::Value(v) if multi_entry => convert_value_to_multi_entry_key(source, v),
        _ => convert_evaluated(source, input, &mut HashSet::new(), 0),
    };
    match converted {
        Converted::Key(key) => KeyPathEval::Key(key),
        Converted::InvalidValue | Converted::InvalidType => KeyPathEval::Invalid,
    }
}

/// §7.4 on one evaluation result.  The results of a list are converted as the
/// entries of one Array: one `seen` for all, one level of `depth`.
fn convert_evaluated<'r>(
    source: &mut RecordKeys<'r>,
    input: &Evaluated<'r>,
    seen: &mut HashSet<NodeId>,
    depth: usize,
) -> Converted {
    match input {
        Evaluated::Value(v) => {
            let Ok(converted) = convert_entry(source, *v, seen, depth);
            converted
        }
        Evaluated::Number(n) => number_key(*n),
        Evaluated::String(units) => Converted::Key(IdbKey::String(units.to_vec())),
        Evaluated::Partial(_) => Converted::InvalidType,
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

/// §7.1 "extract a key from a value using a key path".
#[must_use]
pub fn extract_key(
    record: &SerializedValue,
    value: &Value<StrId>,
    key_path: &KeyPath,
    multi_entry: bool,
) -> KeyPathEval {
    extract_key_injected(record, value, key_path, multi_entry, None)
}

/// [`extract_key`], with a generated key that the record dropped.
pub(crate) fn extract_key_injected(
    record: &SerializedValue,
    value: &Value<StrId>,
    key_path: &KeyPath,
    multi_entry: bool,
    injected: Option<&InjectedKey>,
) -> KeyPathEval {
    match evaluate_injected(record, value, key_path, injected) {
        Some(result) => convert_to_key(record, &result, multi_entry),
        None => KeyPathEval::Failure,
    }
}

/// §7.2 "check that a key could be injected into a value".
#[must_use]
pub fn could_inject(record: &SerializedValue, value: &Value<StrId>, key_path: &str) -> bool {
    let mut current = value;
    // Every identifier but the last one.
    let Some((parents, _)) = key_path.rsplit_once('.') else {
        return matches!(current, Value::Node(_));
    };
    for identifier in parents.split('.') {
        let Value::Node(node) = current else {
            return false;
        };
        match own_property(record, *node, identifier) {
            Some(Own::Value(property)) => current = property,
            // A derived property is no Object.
            Some(Own::Number(_) | Own::String(_)) => return false,
            None => return true,
        }
    }
    matches!(current, Value::Node(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_record::record;

    fn path(p: &str) -> KeyPath {
        KeyPath::String(p.to_owned())
    }

    fn extract(value: &str, p: &KeyPath, multi_entry: bool) -> KeyPathEval {
        let record = record(value);
        extract_key(&record, record.root(), p, multi_entry)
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
    fn nested(n: usize) -> String {
        format!("{}1{}", "[".repeat(n), "]".repeat(n))
    }

    #[test]
    fn extract_key_table() {
        use KeyPathEval::{Failure, Invalid};
        let cases = [
            (r#"{"a":{"b":{"c":7}}}"#, "a.b.c", key(n(7))),
            (r#"{"user":{"id":7}}"#, "user.id", key(n(7))),
            (r#"{"name":"bob"}"#, "id", Failure),
            (r#"{"a":1}"#, "a.b", Failure),
            (r#"{"a":null}"#, "a", Invalid),
            (r#""v""#, "", key(s("v"))),
            (r"{}", "", Invalid),
            (r"true", "", Invalid),
            (r#""abc""#, "length", key(n(3))),
            (r#"{"s":"abc"}"#, "s.length", key(n(3))),
            (r#""😀""#, "length", key(n(2))),
            (r"[]", "length", key(n(0))),
            (r#"{"s":"abc"}"#, "s.length.x", Failure),
            (r#"{"t":"ab"}"#, "t.length", key(n(2))),
            (
                r#"[1, ["a"]]"#,
                "",
                array(vec![n(1), IdbKey::Array(vec![s("a")])]),
            ),
            (r"[1, {}]", "", Invalid),
        ];
        for (value, p, expected) in cases {
            assert_eq!(extract(value, &path(p), false), expected, "{value} / {p}");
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
        let deep = format!(r#"{{"a":1,"b":{}}}"#, nested(64));
        let cases = [
            (r#"{"a":1,"b":"x"}"#, array(vec![n(1), s("x")])),
            (r#"{"a":1}"#, KeyPathEval::Failure),
            (r#"{"a":1,"b":{}}"#, KeyPathEval::Invalid),
            // Two equal Arrays are not one Array.
            (
                r#"{"a":[1],"b":[1]}"#,
                array(vec![IdbKey::Array(vec![n(1)]), IdbKey::Array(vec![n(1)])]),
            ),
            // The list is one level of depth.
            (deep.as_str(), KeyPathEval::Invalid),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(value, &list, false), expected, "{value}");
        }
        // §7.4 step 2: one Array found at two paths is in `seen`.
        let twice = KeyPath::List(vec!["a".into(), "a".into()]);
        let cases = [
            (r#"{"a":[1]}"#, KeyPathEval::Invalid),
            (r#"{"a":1}"#, array(vec![n(1), n(1)])),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(value, &twice, false), expected, "{value}");
        }
    }

    #[test]
    fn multi_entry_table() {
        let cases = [
            (r"[2, 1, 1, {}, null, 2]", array(vec![n(1), n(2)])),
            (r"[]", array(vec![])),
            (r#""x""#, key(s("x"))),
            (r"{}", KeyPathEval::Invalid),
            (
                r"[[1], [1], [2, {}]]",
                array(vec![IdbKey::Array(vec![n(1)])]),
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(extract(value, &path(""), true), expected, "{value}");
        }
    }

    #[test]
    fn could_inject_table() {
        let cases = [
            (r#"{"a":1}"#, "a.b", false),
            (r"{}", "a.b", true),
            (r#"{"a":{}}"#, "a.b", true),
            (r#"{"a":[]}"#, "a.b", true),
            (r#"{"a":[]}"#, "a.length.b", false),
            (r"{}", "id", true),
            (r#""v""#, "id", false),
        ];
        for (value, p, expected) in cases {
            let record = record(value);
            let got = could_inject(&record, record.root(), p);
            assert_eq!(got, expected, "{value} / {p}");
        }
    }
}
