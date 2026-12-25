//! The validation of a record, one function for both forms.

use std::collections::HashSet;
use std::hash::Hash;
use std::marker::PhantomData;

use crate::value::{
    Field, Node, NodeId, Num, SerializedValue, Str, StrId, StringForm, StringHandle, Value,
    ViewKind,
};

/// The rule a record breaks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Invalid {
    /// A node id in a value or a view's `buffer` is not below the node count.
    NodeRange,
    /// A node is not reached from the root.
    Unreachable,
    /// A run is not inside its list.
    RunRange,
    /// An Array's run is longer than its `length`.
    RunLength,
    /// An Array's `rest` is not ascending, reaches `length`, or does not start
    /// past the index at which its run ends.
    RestOrder,
    /// A name comes twice in an Object's run, `named`, `extra` or `fields`.
    RepeatedName,
    /// `named` holds an array index or `length`.
    ArrayName,
    /// `extra` holds `name` or `message`.
    ExtraName,
    /// An attribute byte has a bit beyond the three.
    Attributes,
    /// A view's `buffer` is not an `ArrayBuffer` node with a lower id.
    ViewBuffer,
    /// A view reaches past the bytes of its buffer.
    ViewBounds,
    /// A typed array's offset or length is no multiple of the element size.
    ViewAlign,
    /// A Date is neither NaN nor a result of `TimeClip` (ECMA-262 §21.4.1.31).
    DateValue,
    /// A string id is not below the string count.
    StringRange,
    /// Nothing names a string of the table.
    UnusedString,
    /// Two strings of the table are equal.
    RepeatedString,
}

/// What the validation asks about the names of one form.
pub(crate) trait Names<S> {
    /// Called for every use of a name, before its text is asked for.
    fn used(&mut self, _name: S) -> Result<(), Invalid> {
        Ok(())
    }

    fn text(&self, name: S) -> &[u16];

    /// Called once every use has been seen.
    fn finish(&self) -> Result<(), Invalid> {
        Ok(())
    }
}

/// The names of a handle-form record: texts from the owner's pool.
struct Pool<'a, F> {
    text: F,
    of: PhantomData<&'a [u16]>,
}

impl<'a, H: StringHandle, F: Fn(H) -> &'a [u16]> Names<H> for Pool<'a, F> {
    fn text(&self, name: H) -> &[u16] {
        (self.text)(name)
    }
}

/// The names of a string-table record, which the table's own rules cover.
pub(crate) struct Table<'t> {
    strings: &'t [Str],
    used: Vec<bool>,
}

impl<'t> Table<'t> {
    pub(crate) fn new(strings: &'t [Str]) -> Self {
        Self {
            strings,
            used: vec![false; strings.len()],
        }
    }
}

impl Names<StrId> for Table<'_> {
    fn used(&mut self, name: StrId) -> Result<(), Invalid> {
        *self
            .used
            .get_mut(name.0 as usize)
            .ok_or(Invalid::StringRange)? = true;
        Ok(())
    }

    fn text(&self, name: StrId) -> &[u16] {
        self.strings.get(name.0 as usize).map_or(&[][..], |s| &**s)
    }

    fn finish(&self) -> Result<(), Invalid> {
        if !self.used.iter().all(|&used| used) {
            return Err(Invalid::UnusedString);
        }
        let mut seen = HashSet::with_capacity(self.strings.len());
        if !self.strings.iter().all(|s| seen.insert(s)) {
            return Err(Invalid::RepeatedString);
        }
        Ok(())
    }
}

impl<H: StringHandle> SerializedValue<H> {
    /// Validates a handle-form record.
    ///
    /// # Errors
    /// The rule that the record breaks.
    pub fn check<'a>(&self, text: impl Fn(H) -> &'a [u16]) -> Result<(), Invalid> {
        validate(
            self,
            &mut Pool {
                text,
                of: PhantomData,
            },
        )
    }
}

/// Validates a record in time linear in its size.
pub(crate) fn validate<S>(
    record: &SerializedValue<S>,
    names: &mut impl Names<S>,
) -> Result<(), Invalid>
where
    S: StringForm + Copy + Eq + Hash,
{
    check_runs(record)?;
    let count = record.nodes.len();
    let mut used = |part: Part<S>| match part {
        Part::Name(name) => names.used(name),
        Part::Node(id) if id.index() >= count => Err(Invalid::NodeRange),
        Part::Node(_) => Ok(()),
    };
    part_of(&record.root, &mut used)?;
    for node in &record.nodes {
        parts(record, node, &mut used)?;
    }
    check_reachable(record)?;
    for (index, node) in record.nodes.iter().enumerate() {
        check_node(record, index, node, names)?;
    }
    names.finish()
}

/// Every run is inside its list.
pub(crate) fn check_runs<S: StringForm>(record: &SerializedValue<S>) -> Result<(), Invalid> {
    for node in &record.nodes {
        let inside = match node {
            Node::Object { run } => run.slice(&record.props).is_some(),
            Node::Array { run, .. } => run.slice(&record.values).is_some(),
            _ => true,
        };
        if !inside {
            return Err(Invalid::RunRange);
        }
    }
    Ok(())
}

/// What a node names: a string or a node.
enum Part<S> {
    Name(S),
    Node(NodeId),
}

fn part_of<S: Copy>(
    value: &Value<S>,
    visit: &mut impl FnMut(Part<S>) -> Result<(), Invalid>,
) -> Result<(), Invalid> {
    match value {
        Value::String(name) => visit(Part::Name(*name)),
        Value::Node(id) => visit(Part::Node(*id)),
        _ => Ok(()),
    }
}

fn parts<S: StringForm + Copy>(
    record: &SerializedValue<S>,
    node: &Node<S>,
    visit: &mut impl FnMut(Part<S>) -> Result<(), Invalid>,
) -> Result<(), Invalid> {
    match node {
        Node::Object { run } => {
            for (name, value) in run.slice(&record.props).unwrap_or_default() {
                visit(Part::Name(*name))?;
                part_of(value, visit)?;
            }
        }
        Node::Array {
            run, rest, named, ..
        } => {
            for value in run.slice(&record.values).unwrap_or_default() {
                part_of(value, visit)?;
            }
            for (_, value) in rest {
                part_of(value, visit)?;
            }
            for (name, value) in named {
                visit(Part::Name(*name))?;
                part_of(value, visit)?;
            }
        }
        Node::String(name) => visit(Part::Name(*name))?,
        Node::RegExp { source, flags } => {
            visit(Part::Name(*source))?;
            visit(Part::Name(*flags))?;
        }
        Node::View { buffer, .. } => visit(Part::Node(*buffer))?,
        Node::Map { entries } => {
            for (key, value) in entries {
                part_of(key, visit)?;
                part_of(value, visit)?;
            }
        }
        Node::Set { entries } => {
            for value in entries {
                part_of(value, visit)?;
            }
        }
        Node::Error { message, extra, .. } => {
            if let Some(message) = message {
                visit(Part::Name(*message))?;
            }
            for (name, _, value) in extra {
                visit(Part::Name(*name))?;
                part_of(value, visit)?;
            }
        }
        Node::Platform { interface, fields } => {
            visit(Part::Name(*interface))?;
            for (name, field) in fields {
                visit(Part::Name(*name))?;
                if let Field::Value(value) = field {
                    part_of(value, visit)?;
                }
            }
        }
        Node::Boolean(_)
        | Node::Number(_)
        | Node::BigInt(_)
        | Node::Date(_)
        | Node::ArrayBuffer { .. } => {}
    }
    Ok(())
}

/// A work list over node ids; every node id is already known to be in range.
fn check_reachable<S: StringForm + Copy>(record: &SerializedValue<S>) -> Result<(), Invalid> {
    let mut seen = vec![false; record.nodes.len()];
    let mut work = Vec::new();
    let mut left = record.nodes.len();
    let mut reach = |part: Part<S>, work: &mut Vec<NodeId>| {
        if let Part::Node(id) = part {
            if let Some(seen) = seen.get_mut(id.index()).filter(|seen| !**seen) {
                *seen = true;
                left -= 1;
                work.push(id);
            }
        }
        Ok::<(), Invalid>(())
    };
    part_of(&record.root, &mut |part| reach(part, &mut work))?;
    while let Some(id) = work.pop() {
        if let Some(node) = record.nodes.get(id.index()) {
            parts(record, node, &mut |part| reach(part, &mut work))?;
        }
    }
    if left == 0 {
        Ok(())
    } else {
        Err(Invalid::Unreachable)
    }
}

/// The rules of one node.
fn check_node<S>(
    record: &SerializedValue<S>,
    index: usize,
    node: &Node<S>,
    names: &impl Names<S>,
) -> Result<(), Invalid>
where
    S: StringForm + Copy + Eq + Hash,
{
    match node {
        Node::Object { run } => {
            let props = run.slice(&record.props).unwrap_or_default();
            check_unique(props.iter().map(|(name, _)| *name))?;
        }
        Node::Array {
            length,
            run,
            rest,
            named,
        } => {
            if run.len > *length {
                return Err(Invalid::RunLength);
            }
            // The index at which the run ends is absent from the Array, or it
            // would be in the run.
            let mut floor = run.len;
            for &(index, _) in rest {
                if index <= floor || index >= *length {
                    return Err(Invalid::RestOrder);
                }
                floor = index;
            }
            check_unique(named.iter().map(|(name, _)| *name))?;
            for (name, _) in named {
                let text = names.text(*name);
                if is_array_index(text) || is(text, "length") {
                    return Err(Invalid::ArrayName);
                }
            }
        }
        Node::Error { extra, .. } => {
            check_unique(extra.iter().map(|(name, _, _)| *name))?;
            for &(name, attributes, _) in extra {
                let text = names.text(name);
                if is(text, "name") || is(text, "message") {
                    return Err(Invalid::ExtraName);
                }
                if attributes & !0b111 != 0 {
                    return Err(Invalid::Attributes);
                }
            }
        }
        Node::Platform { fields, .. } => check_unique(fields.iter().map(|(name, _)| *name))?,
        &Node::View {
            kind,
            buffer,
            byte_offset,
            byte_length,
        } => {
            let bytes = match record.nodes.get(buffer.index()) {
                Some(Node::ArrayBuffer { bytes }) if buffer.index() < index => bytes,
                _ => return Err(Invalid::ViewBuffer),
            };
            if byte_offset
                .checked_add(byte_length)
                .is_none_or(|end| end > bytes.len() as u64)
            {
                return Err(Invalid::ViewBounds);
            }
            if let ViewKind::TypedArray(element) = kind {
                let size = u64::from(element.bytes_per_element());
                if byte_offset % size != 0 || byte_length % size != 0 {
                    return Err(Invalid::ViewAlign);
                }
            }
        }
        Node::Date(time) => check_date(*time)?,
        _ => {}
    }
    Ok(())
}

/// Each name once. The set is fresh, so that its cost is that of this run.
fn check_unique<S: Eq + Hash>(names: impl ExactSizeIterator<Item = S>) -> Result<(), Invalid> {
    let mut seen = HashSet::with_capacity(names.len());
    for name in names {
        if !seen.insert(name) {
            return Err(Invalid::RepeatedName);
        }
    }
    Ok(())
}

fn check_date(time: Num) -> Result<(), Invalid> {
    let time = time.get();
    // `fract` of an infinity is NaN.
    let clipped = time.is_nan()
        || (time.fract() == 0.0
            && time.abs() <= 8.64e15
            && !(time == 0.0 && time.is_sign_negative()));
    if clipped {
        Ok(())
    } else {
        Err(Invalid::DateValue)
    }
}

fn is(text: &[u16], ascii: &str) -> bool {
    text.iter().copied().eq(ascii.encode_utf16())
}

/// An array index (ECMA-262 §6.1.7): the canonical decimal form of an integer
/// up to 2^32 - 2.
fn is_array_index(text: &[u16]) -> bool {
    if text.is_empty() || text.len() > 10 || (text.len() > 1 && text[0] == u16::from(b'0')) {
        return false;
    }
    text.iter()
        .try_fold(0_u64, |n, &unit| {
            let digit = char::from_u32(u32::from(unit))?.to_digit(10)?;
            Some(n * 10 + u64::from(digit))
        })
        .is_some_and(|n| n < u64::from(u32::MAX))
}
