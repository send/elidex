//! "Convert a value to a key" (W3C `IndexedDB` 3.0 §7.4), written once for the
//! two things it is applied to: a key argument, a live value whose Array
//! elements can be getters, and a value that a key path found in a clone.  A
//! [`KeySource`] answers what a value is and what an Array holds; every branch
//! of the algorithm is here.

use std::collections::HashSet;
use std::convert::Infallible;
use std::hash::Hash;

use elidex_serialized_value::{Node, NodeId, SerializedValue, StrId, Value};

use crate::key::{IdbKey, MAX_KEY_DEPTH};

/// Read access to the values that [`convert_value_to_key`] converts.
pub trait KeySource {
    type Value: Copy;
    /// What tells one Array object from another, for the `seen` set.  No two
    /// Arrays read in one conversion may share an id.
    type Id: Eq + Hash;
    /// What a getter can throw.
    type Error;

    fn kind(&mut self, v: Self::Value) -> KeyInput<Self::Id>;

    /// HasOwnProperty(`array`, `index`).
    ///
    /// # Errors
    ///
    /// An abrupt completion, which ends the conversion.
    fn has_own_index(&mut self, array: Self::Value, index: u32) -> Result<bool, Self::Error>;

    /// Get(`array`, `index`).
    ///
    /// # Errors
    ///
    /// As [`KeySource::has_own_index`].
    fn get_index(&mut self, array: Self::Value, index: u32) -> Result<Self::Value, Self::Error>;
}

/// The branches of §7.4 step 3, each with what the branch needs.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyInput<Id> {
    Number(f64),
    /// The `[[DateValue]]` of a Date.
    Date(f64),
    /// The code units of a String.
    String(Vec<u16>),
    /// A copy of the bytes held by a buffer source; `None` when it is detached.
    Binary(Option<Vec<u8>>),
    /// An Array and its `length`, an own data property: reading it runs no
    /// script.
    Array {
        id: Id,
        length: u32,
    },
    Other,
}

/// The result of §7.4.
#[derive(Debug, Clone, PartialEq)]
pub enum Converted {
    Key(IdbKey),
    InvalidValue,
    InvalidType,
}

/// §7.4 "convert a value to a key", without a `seen` set.
///
/// # Errors
///
/// What a getter of an Array threw, unchanged.
pub fn convert_value_to_key<S: KeySource>(
    source: &mut S,
    value: S::Value,
) -> Result<Converted, S::Error> {
    convert_entry(source, value, &mut HashSet::new(), 0)
}

/// §7.4 "convert a value to a key" with `seen`; `depth` counts the enclosing
/// arrays.
pub(crate) fn convert_entry<S: KeySource>(
    source: &mut S,
    value: S::Value,
    seen: &mut HashSet<S::Id>,
    depth: usize,
) -> Result<Converted, S::Error> {
    let input = source.kind(value);
    convert_input(source, value, input, seen, depth)
}

/// [`convert_entry`] for a `value` that `source` said is `input`.
fn convert_input<S: KeySource>(
    source: &mut S,
    value: S::Value,
    input: KeyInput<S::Id>,
    seen: &mut HashSet<S::Id>,
    depth: usize,
) -> Result<Converted, S::Error> {
    Ok(match input {
        KeyInput::Number(n) => number_key(n),
        KeyInput::Date(ms) if ms.is_nan() => Converted::InvalidValue,
        KeyInput::Date(ms) => Converted::Key(IdbKey::Date(ms)),
        KeyInput::String(units) => Converted::Key(IdbKey::String(units)),
        KeyInput::Binary(None) => Converted::InvalidValue,
        KeyInput::Binary(Some(bytes)) => Converted::Key(IdbKey::Binary(bytes)),
        KeyInput::Array { id, length } => {
            // Step 2, and the maximum depth, which is VM-defined.
            if seen.contains(&id) || depth >= MAX_KEY_DEPTH {
                return Ok(Converted::InvalidValue);
            }
            seen.insert(id);
            let mut keys = Vec::new();
            for index in 0..length {
                if !source.has_own_index(value, index)? {
                    return Ok(Converted::InvalidValue);
                }
                let entry = source.get_index(value, index)?;
                let Converted::Key(key) = convert_entry(source, entry, seen, depth + 1)? else {
                    return Ok(Converted::InvalidValue);
                };
                keys.push(key);
            }
            Converted::Key(IdbKey::Array(keys))
        }
        KeyInput::Other => Converted::InvalidType,
    })
}

/// §7.4 step 3 for a Number.
pub(crate) fn number_key(n: f64) -> Converted {
    if n.is_nan() {
        Converted::InvalidValue
    } else {
        Converted::Key(IdbKey::Number(n))
    }
}

/// §7.4 "convert a value to a multiEntry key": of an Array, the entries that
/// are keys, without duplicates.
pub(crate) fn convert_value_to_multi_entry_key<'r>(
    source: &mut RecordKeys<'r>,
    value: &'r Value<StrId>,
) -> Converted {
    let id = match source.kind(value) {
        KeyInput::Array { id, .. } => id,
        input => {
            let Ok(converted) = convert_input(source, value, input, &mut HashSet::new(), 0);
            return converted;
        }
    };
    let mut seen = HashSet::from([id]);
    let mut keys = Vec::new();
    for index in source.present_indices(value) {
        let Ok(entry) = source.get_index(value, index);
        let Ok(converted) = convert_entry(source, entry, &mut seen, 1);
        if let Converted::Key(key) = converted {
            keys.push(key);
        }
    }
    // The order of a record's index keys is not observable.
    keys.sort();
    keys.dedup();
    Converted::Key(IdbKey::Array(keys))
}

/// The values of a record as a source of §7.4.  It has no getters.
pub(crate) struct RecordKeys<'r>(pub(crate) &'r SerializedValue);

impl<'r> RecordKeys<'r> {
    /// The element `index` of an Array, `None` for a hole or for no Array.
    fn element(&self, array: &'r Value<StrId>, index: u32) -> Option<&'r Value<StrId>> {
        let Value::Node(id) = array else {
            return None;
        };
        let Some(Node::Array { rest, .. }) = self.0.node(*id) else {
            return None;
        };
        let leading = self.0.elements(*id)?;
        leading.get(index as usize).or_else(|| {
            // `rest` is in ascending order of its indices.
            let at = rest.binary_search_by_key(&index, |(at, _)| *at).ok()?;
            rest.get(at).map(|(_, value)| value)
        })
    }

    /// The indices that an Array has, so that a sparse one costs its entries and
    /// not its length.  §7.4 gets a hole of a multiEntry Array too, and that
    /// finds nothing: the user agent defines the realm of the clone (§4.5), here
    /// one whose `Array.prototype` has no elements.
    fn present_indices(&self, array: &'r Value<StrId>) -> Vec<u32> {
        let Value::Node(id) = array else {
            return Vec::new();
        };
        let Some(Node::Array { rest, .. }) = self.0.node(*id) else {
            return Vec::new();
        };
        let leading = self.0.elements(*id).map_or(0, <[_]>::len);
        (0..u32::try_from(leading).unwrap_or(u32::MAX))
            .chain(rest.iter().map(|(index, _)| *index))
            .collect()
    }

    /// The bytes that a view of an `ArrayBuffer` node covers.
    fn viewed(&self, buffer: NodeId, offset: u64, length: u64) -> Option<Vec<u8>> {
        let Node::ArrayBuffer { bytes } = self.0.node(buffer)? else {
            return None;
        };
        let start = usize::try_from(offset).ok()?;
        let end = start.checked_add(usize::try_from(length).ok()?)?;
        bytes.get(start..end).map(<[u8]>::to_vec)
    }
}

impl<'r> KeySource for RecordKeys<'r> {
    type Value = &'r Value<StrId>;
    type Id = NodeId;
    type Error = Infallible;

    fn kind(&mut self, v: Self::Value) -> KeyInput<NodeId> {
        let id = match v {
            Value::Number(n) => return KeyInput::Number(n.get()),
            Value::String(s) => {
                return self
                    .0
                    .text(*s)
                    .map_or(KeyInput::Other, |units| KeyInput::String(units.to_vec()))
            }
            Value::Node(id) => *id,
            _ => return KeyInput::Other,
        };
        match self.0.node(id) {
            Some(Node::Date(ms)) => KeyInput::Date(ms.get()),
            Some(Node::ArrayBuffer { bytes }) => KeyInput::Binary(Some(bytes.clone())),
            Some(Node::View {
                buffer,
                byte_offset,
                byte_length,
                ..
            }) => KeyInput::Binary(self.viewed(*buffer, *byte_offset, *byte_length)),
            Some(Node::Array { length, .. }) => KeyInput::Array {
                id,
                length: *length,
            },
            _ => KeyInput::Other,
        }
    }

    fn has_own_index(&mut self, array: Self::Value, index: u32) -> Result<bool, Infallible> {
        Ok(self.element(array, index).is_some())
    }

    fn get_index(&mut self, array: Self::Value, index: u32) -> Result<Self::Value, Infallible> {
        Ok(self.element(array, index).unwrap_or(&Value::Undefined))
    }
}
