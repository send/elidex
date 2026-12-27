//! The record's types and the functions that read it.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::Range;
use std::sync::Arc;

/// A serialized value: a root and a flat table of nodes.
///
/// `S` names a string. With the default [`StrId`] the record holds its own string
/// table and its BigInts; with a [`StringHandle`] it names both in pools of its owner.
#[derive(Debug)]
pub struct SerializedValue<S: StringForm = StrId> {
    pub(crate) root: Value<S>,
    pub(crate) strings: S::Table,
    pub(crate) nodes: Vec<Node<S>>,
    pub(crate) props: Vec<(S, Value<S>)>,
    pub(crate) values: Vec<Value<S>>,
}

/// The id of a node of one record.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(pub(crate) u32);

impl NodeId {
    /// The position of the node in its record.
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A Number in the record's normal form: every NaN is one bit pattern.
/// Equality is by bits, so `-0` differs from `0`.
#[derive(Clone, Copy, Debug)]
pub struct Num(f64);

impl Num {
    #[must_use]
    pub fn new(n: f64) -> Self {
        Self(if n.is_nan() {
            f64::from_bits(0x7ff8_0000_0000_0000)
        } else {
            n
        })
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for Num {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for Num {}

impl Hash for Num {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

/// A range of one of the record's shared lists.
#[derive(Debug)]
pub struct Run<T> {
    pub(crate) start: u32,
    pub(crate) len: u32,
    pub(crate) of: PhantomData<T>,
}

impl<T> Run<T> {
    fn range(&self) -> Option<Range<usize>> {
        let start = self.start as usize;
        start.checked_add(self.len as usize).map(|end| start..end)
    }

    /// The run's items, where it is inside `list`.
    pub(crate) fn slice<'a, I>(&self, list: &'a [I]) -> Option<&'a [I]> {
        list.get(self.range()?)
    }

    pub(crate) fn slice_mut<'a, I>(&self, list: &'a mut [I]) -> Option<&'a mut [I]> {
        list.get_mut(self.range()?)
    }
}

/// Marks a [`Run`] of an Object's properties.
#[derive(Debug)]
pub enum Prop {}

/// Marks a [`Run`] of an Array's leading elements.
#[derive(Debug)]
pub enum Elem {}

/// An index of the string table.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StrId(pub(crate) u32);

/// The string table: the UTF-16 code units of every string, one after the other,
/// and where each string ends.
#[derive(Debug, Default)]
pub struct Strings {
    units: Vec<u16>,
    ends: Vec<usize>,
}

impl Strings {
    /// Room for `count` strings of any length.
    pub(crate) fn with_capacity(count: usize) -> Self {
        Self {
            units: Vec::new(),
            ends: Vec::with_capacity(count),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.ends.len()
    }

    pub(crate) fn push(&mut self, units: impl IntoIterator<Item = u16>) {
        self.units.extend(units);
        self.ends.push(self.units.len());
    }

    pub(crate) fn get(&self, index: usize) -> Option<&[u16]> {
        let end = *self.ends.get(index)?;
        let start = index.checked_sub(1).map_or(0, |before| self.ends[before]);
        self.units.get(start..end)
    }

    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = &[u16]> + Clone {
        (0..self.len()).map(|index| self.get(index).unwrap_or_default())
    }
}

/// A BigInt: a sign and little-endian magnitude bytes, with no zero byte at the
/// most significant end. Zero has no bytes and no sign.
#[derive(PartialEq, Debug)]
pub struct BigInt {
    negative: bool,
    magnitude: Vec<u8>,
}

impl BigInt {
    /// Brings a sign and a little-endian magnitude to the normal form.
    #[must_use]
    pub fn new(negative: bool, mut magnitude: Vec<u8>) -> Self {
        while magnitude.last() == Some(&0) {
            magnitude.pop();
        }
        Self {
            negative: negative && !magnitude.is_empty(),
            magnitude,
        }
    }

    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    #[must_use]
    pub fn magnitude(&self) -> &[u8] {
        &self.magnitude
    }
}

/// A value: a primitive, or the id of a node.
#[derive(PartialEq, Debug)]
pub enum Value<S: StringForm> {
    Undefined,
    Null,
    Boolean(bool),
    Number(Num),
    BigInt(S::BigInt),
    String(S),
    Node(NodeId),
}

const _: () = assert!(std::mem::size_of::<Value<StrId>>() <= 16);

/// An object of the serialized graph.
#[derive(Debug)]
pub enum Node<S: StringForm> {
    Object {
        run: Run<Prop>,
    },
    Array {
        length: u32,
        run: Run<Elem>,
        rest: Vec<(u32, Value<S>)>,
        named: Vec<(S, Value<S>)>,
    },
    /// A Boolean wrapper object; the three variants after it are wrappers too.
    Boolean(bool),
    Number(Num),
    BigInt(S::BigInt),
    String(S),
    Date(Num),
    RegExp {
        source: S,
        flags: S,
    },
    ArrayBuffer {
        bytes: Vec<u8>,
    },
    View {
        kind: ViewKind,
        buffer: NodeId,
        byte_offset: u64,
        byte_length: u64,
    },
    Map {
        entries: Vec<(Value<S>, Value<S>)>,
    },
    Set {
        entries: Vec<Value<S>>,
    },
    Error {
        name: ErrorName,
        message: Option<S>,
        /// Name, attribute bits (1 writable, 2 enumerable, 4 configurable) and value.
        extra: Vec<(S, u8, Value<S>)>,
    },
    Platform {
        interface: S,
        fields: Vec<(S, Field<S>)>,
    },
}

/// A field of a platform object.
#[derive(PartialEq)]
pub enum Field<S: StringForm> {
    Value(Value<S>),
    Bytes(Arc<[u8]>),
    /// Bytes that must be sealed before they reach a disk, and that `Debug` never
    /// prints.
    Secret(Box<[u8]>),
}

impl<S: StringForm + fmt::Debug> fmt::Debug for Field<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => f.debug_tuple("Value").field(value).finish(),
            Self::Bytes(bytes) => f.debug_tuple("Bytes").field(bytes).finish(),
            Self::Secret(_) => f.write_str("Secret(..)"),
        }
    }
}

/// The names an error is serialized under (HTML §2.7.4
/// `StructuredSerializeInternal` step 18.2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ErrorName {
    Error,
    EvalError,
    RangeError,
    ReferenceError,
    SyntaxError,
    TypeError,
    UriError,
}

/// The typed-array kinds (ECMA-262 §23.2, Table 71), less Float16Array
/// (`#11-vm-float16array-global`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ElementKind {
    Int8,
    Uint8,
    Uint8Clamped,
    Int16,
    Uint16,
    Int32,
    Uint32,
    Float32,
    Float64,
    BigInt64,
    BigUint64,
}

impl ElementKind {
    /// The Element Size of ECMA-262 §23.2, Table 71.
    #[must_use]
    pub const fn bytes_per_element(self) -> u8 {
        match self {
            Self::Int8 | Self::Uint8 | Self::Uint8Clamped => 1,
            Self::Int16 | Self::Uint16 => 2,
            Self::Int32 | Self::Uint32 | Self::Float32 => 4,
            Self::Float64 | Self::BigInt64 | Self::BigUint64 => 8,
        }
    }
}

/// What kind of view a [`Node::View`] is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ViewKind {
    DataView,
    TypedArray(ElementKind),
}

/// What names a string in a record, and what a BigInt is beside it.
pub trait StringForm {
    /// What stands for a BigInt, in a value and in a wrapper object.
    type BigInt: PartialEq + fmt::Debug;
    /// What the record keeps beside its nodes to give the names their texts.
    type Table;
}

impl StringForm for StrId {
    // The box keeps a `Value` at 16 bytes.
    type BigInt = Box<BigInt>;
    type Table = Strings;
}

/// A string of a pool that the record's owner holds.
///
/// Two handles are equal if and only if their texts are. The default fills a
/// reserved slot, which no reader sees.
pub trait StringHandle: Copy + Eq + Hash + Default {
    /// A BigInt of a pool that the record's owner holds. Unlike the strings', two
    /// handles may stand for one number.
    type BigInt: Copy + PartialEq + fmt::Debug;
}

// The marker takes `Send` and `Sync` from every handle-form record, whatever
// the handle is: a handle means nothing outside its pool.
impl<H: StringHandle> StringForm for H {
    type BigInt = H::BigInt;
    type Table = PhantomData<*const ()>;
}

/// Reading. No function panics; a wrong id or kind gives `None`.
impl<S: StringForm> SerializedValue<S> {
    #[must_use]
    pub fn root(&self) -> &Value<S> {
        &self.root
    }

    /// Every node's id, in ascending order.
    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> {
        (0..u32::try_from(self.nodes.len()).unwrap_or(u32::MAX)).map(NodeId)
    }

    #[must_use]
    pub fn node(&self, id: NodeId) -> Option<&Node<S>> {
        self.nodes.get(id.index())
    }

    /// The properties of an Object.
    #[must_use]
    pub fn properties(&self, id: NodeId) -> Option<&[(S, Value<S>)]> {
        match self.node(id)? {
            Node::Object { run } => run.slice(&self.props),
            _ => None,
        }
    }

    /// The elements of an Array from index 0 up to its first absent one; the
    /// present indices after it are in the node's `rest`.
    #[must_use]
    pub fn elements(&self, id: NodeId) -> Option<&[Value<S>]> {
        match self.node(id)? {
            Node::Array { run, .. } => run.slice(&self.values),
            _ => None,
        }
    }
}

impl<H: StringHandle> SerializedValue<H> {
    /// Moves the bytes of an `ArrayBuffer` node out of the record.
    pub fn take_bytes(&mut self, id: NodeId) -> Option<Vec<u8>> {
        match self.nodes.get_mut(id.index())? {
            Node::ArrayBuffer { bytes } => Some(std::mem::take(bytes)),
            _ => None,
        }
    }
}

impl SerializedValue<StrId> {
    /// The code units of a string of the table.
    #[must_use]
    pub fn text(&self, id: StrId) -> Option<&[u16]> {
        self.strings.get(id.0 as usize)
    }
}
