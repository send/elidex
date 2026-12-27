//! The bytes of a string-table record, version 1.
//!
//! In order: the version byte; the string table (a count, then per string a count
//! of UTF-16 code units and the units, little-endian); the node count; the root
//! value; the nodes by id. An integer is an unsigned LEB128, a Number 8
//! little-endian bytes, a string its [`StrId`] as an integer, a list a count and
//! then its items. The decoder accepts only what the encoder writes, so
//! `decode(b) == Ok(r)` implies `r.encode() == b`.

use std::marker::PhantomData;
use std::sync::Arc;

use crate::check::{validate_table, Invalid};
use crate::value::{
    BigInt, ElementKind, ErrorName, Field, Node, NodeId, Num, Run, SerializedValue, StrId, Strings,
    Value, ViewKind,
};

const VERSION: u8 = 1;

// Tags of a value. A wrapper object has the tag of its primitive.
const UNDEFINED: u8 = 0;
const NULL: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const NUMBER: u8 = 4;
const BIGINT: u8 = 5;
const NEGATIVE_BIGINT: u8 = 6;
const STRING: u8 = 7;
const NODE: u8 = 8;
// Tags of a field beside those of a value.
const BYTES: u8 = 9;
const SECRET: u8 = 10;
// Tags of a node beside those of the wrappers.
const OBJECT: u8 = 0;
const ARRAY: u8 = 1;
const DATE: u8 = 8;
const REGEXP: u8 = 9;
const ARRAY_BUFFER: u8 = 10;
const VIEW: u8 = 11;
const MAP: u8 = 12;
const SET: u8 = 13;
const ERROR: u8 = 14;
const PLATFORM: u8 = 15;

/// By the kind byte of a view.
const VIEW_KINDS: [ViewKind; 12] = [
    ViewKind::DataView,
    ViewKind::TypedArray(ElementKind::Int8),
    ViewKind::TypedArray(ElementKind::Uint8),
    ViewKind::TypedArray(ElementKind::Uint8Clamped),
    ViewKind::TypedArray(ElementKind::Int16),
    ViewKind::TypedArray(ElementKind::Uint16),
    ViewKind::TypedArray(ElementKind::Int32),
    ViewKind::TypedArray(ElementKind::Uint32),
    ViewKind::TypedArray(ElementKind::Float32),
    ViewKind::TypedArray(ElementKind::Float64),
    ViewKind::TypedArray(ElementKind::BigInt64),
    ViewKind::TypedArray(ElementKind::BigUint64),
];

/// By the name byte of an error.
const ERROR_NAMES: [ErrorName; 7] = [
    ErrorName::Error,
    ErrorName::EvalError,
    ErrorName::RangeError,
    ErrorName::ReferenceError,
    ErrorName::SyntaxError,
    ErrorName::TypeError,
    ErrorName::UriError,
];

/// Why bytes are no record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The input ends early, or has a count that the bytes left cannot hold.
    Truncated,
    /// Bytes follow the last node.
    TrailingBytes,
    /// The version byte is not one this decoder reads.
    UnknownVersion,
    /// An unknown tag, view kind, error name or option byte.
    UnknownTag,
    /// An integer is written longer than it needs.
    NotMinimal,
    /// An integer or a count does not fit its field.
    TooLarge,
    /// A NaN or a BigInt that is not in the record's normal form.
    NotNormal,
    /// The record that the bytes hold breaks a rule of the validation.
    Invalid(Invalid),
}

impl SerializedValue<StrId> {
    /// The bytes of the record.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Encoder(vec![VERSION]);
        out.count(self.strings.len());
        for string in self.strings.iter() {
            out.count(string.len());
            out.0
                .extend(string.iter().flat_map(|unit| unit.to_le_bytes()));
        }
        out.count(self.nodes.len());
        out.value(&self.root);
        for node in &self.nodes {
            out.node(self, node);
        }
        out.0
    }

    /// Reads a record from bytes that need not be trusted: the memory it takes
    /// is bounded by a multiple of their length.
    ///
    /// # Errors
    /// What the bytes have that [`Self::encode`] never writes.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut input = Decoder(bytes);
        if input.byte()? != VERSION {
            return Err(DecodeError::UnknownVersion);
        }
        let count = input.count(1)?;
        fits_u32(count)?;
        let mut strings = Strings::with_capacity(count);
        for _ in 0..count {
            input.string(&mut strings)?;
        }
        // Every node takes a byte at least.
        let count = input.count(1)?;
        fits_u32(count)?;
        let root = input.value()?;
        let mut record = SerializedValue {
            root,
            strings,
            nodes: Vec::with_capacity(count),
            props: Vec::new(),
            values: Vec::new(),
        };
        for _ in 0..count {
            let node = input.node(&mut record.props, &mut record.values)?;
            record.nodes.push(node);
        }
        if !input.0.is_empty() {
            return Err(DecodeError::TrailingBytes);
        }
        validate_table(&record).map_err(DecodeError::Invalid)?;
        Ok(record)
    }
}

struct Encoder(Vec<u8>);

impl Encoder {
    fn byte(&mut self, byte: u8) {
        self.0.push(byte);
    }

    fn int(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.byte(n.to_le_bytes()[0] | 0x80);
            n >>= 7;
        }
        self.byte(n.to_le_bytes()[0]);
    }

    fn count(&mut self, n: usize) {
        self.int(n as u64);
    }

    fn str(&mut self, id: StrId) {
        self.int(id.0.into());
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.count(bytes.len());
        self.0.extend_from_slice(bytes);
    }

    fn list<T>(&mut self, items: &[T], mut item: impl FnMut(&mut Self, &T)) {
        self.count(items.len());
        for each in items {
            item(self, each);
        }
    }

    fn boolean(&mut self, b: bool) {
        self.byte(if b { TRUE } else { FALSE });
    }

    fn num(&mut self, n: Num) {
        self.0.extend_from_slice(&n.get().to_bits().to_le_bytes());
    }

    fn number(&mut self, n: Num) {
        self.byte(NUMBER);
        self.num(n);
    }

    fn bigint(&mut self, n: &BigInt) {
        self.byte(if n.is_negative() {
            NEGATIVE_BIGINT
        } else {
            BIGINT
        });
        self.bytes(n.magnitude());
    }

    fn string(&mut self, id: StrId) {
        self.byte(STRING);
        self.str(id);
    }

    fn value(&mut self, value: &Value<StrId>) {
        match value {
            Value::Undefined => self.byte(UNDEFINED),
            Value::Null => self.byte(NULL),
            Value::Boolean(b) => self.boolean(*b),
            Value::Number(n) => self.number(*n),
            Value::BigInt(n) => self.bigint(n),
            Value::String(id) => self.string(*id),
            Value::Node(id) => {
                self.byte(NODE);
                self.int(id.0.into());
            }
        }
    }

    fn named(&mut self, list: &[(StrId, Value<StrId>)]) {
        self.list(list, |out, (name, value)| {
            out.str(*name);
            out.value(value);
        });
    }

    #[allow(clippy::too_many_lines)] // one arm per node kind
    fn node(&mut self, record: &SerializedValue, node: &Node<StrId>) {
        match node {
            Node::Object { run } => {
                self.byte(OBJECT);
                // A record's runs are inside their lists.
                self.named(run.slice(&record.props).unwrap_or_default());
            }
            Node::Array {
                length,
                run,
                rest,
                named,
            } => {
                self.byte(ARRAY);
                self.int((*length).into());
                self.list(run.slice(&record.values).unwrap_or_default(), Self::value);
                self.list(rest, |out, (index, value)| {
                    out.int((*index).into());
                    out.value(value);
                });
                self.named(named);
            }
            Node::Boolean(b) => self.boolean(*b),
            Node::Number(n) => self.number(*n),
            Node::BigInt(n) => self.bigint(n),
            Node::String(id) => self.string(*id),
            Node::Date(time) => {
                self.byte(DATE);
                self.num(*time);
            }
            Node::RegExp { source, flags } => {
                self.byte(REGEXP);
                self.str(*source);
                self.str(*flags);
            }
            Node::ArrayBuffer { bytes } => {
                self.byte(ARRAY_BUFFER);
                self.bytes(bytes);
            }
            Node::View {
                kind,
                buffer,
                byte_offset,
                byte_length,
            } => {
                self.byte(VIEW);
                self.byte(match kind {
                    ViewKind::DataView => 0,
                    ViewKind::TypedArray(element) => *element as u8 + 1,
                });
                self.int(buffer.0.into());
                self.int(*byte_offset);
                self.int(*byte_length);
            }
            Node::Map { entries } => {
                self.byte(MAP);
                self.list(entries, |out, (key, value)| {
                    out.value(key);
                    out.value(value);
                });
            }
            Node::Set { entries } => {
                self.byte(SET);
                self.list(entries, Self::value);
            }
            Node::Error {
                name,
                message,
                extra,
            } => {
                self.byte(ERROR);
                self.byte(*name as u8);
                self.byte(message.is_some().into());
                if let Some(message) = message {
                    self.str(*message);
                }
                self.list(extra, |out, (name, attributes, value)| {
                    out.str(*name);
                    out.byte(*attributes);
                    out.value(value);
                });
            }
            Node::Platform { interface, fields } => {
                self.byte(PLATFORM);
                self.str(*interface);
                self.list(fields, |out, (name, field)| {
                    out.str(*name);
                    match field {
                        Field::Value(value) => out.value(value),
                        Field::Bytes(bytes) => {
                            out.byte(BYTES);
                            out.bytes(bytes);
                        }
                        Field::Secret(bytes) => {
                            out.byte(SECRET);
                            out.bytes(bytes);
                        }
                    }
                });
            }
        }
    }
}

fn fits_u32(n: usize) -> Result<u32, DecodeError> {
    u32::try_from(n).map_err(|_| DecodeError::TooLarge)
}

/// The input that is left.
struct Decoder<'a>(&'a [u8]);

impl<'a> Decoder<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(DecodeError::Truncated)?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let (head, tail) = self.0.split_first_chunk().ok_or(DecodeError::Truncated)?;
        self.0 = tail;
        Ok(*head)
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        self.array().map(|[byte]| byte)
    }

    fn int(&mut self) -> Result<u64, DecodeError> {
        let mut n = 0;
        let mut shift = 0_u32;
        let mut overflow = false;
        loop {
            let byte = self.byte()?;
            let bits = u64::from(byte & 0x7f);
            match bits.checked_shl(shift) {
                Some(high) if high >> shift == bits => n |= high,
                _ => overflow |= bits != 0,
            }
            if byte & 0x80 == 0 {
                return if byte == 0 && shift != 0 {
                    Err(DecodeError::NotMinimal)
                } else if overflow {
                    Err(DecodeError::TooLarge)
                } else {
                    Ok(n)
                };
            }
            shift = shift.saturating_add(7);
        }
    }

    fn int32(&mut self) -> Result<u32, DecodeError> {
        u32::try_from(self.int()?).map_err(|_| DecodeError::TooLarge)
    }

    /// A count of items that take `least` bytes each at least. Nothing is
    /// allocated for a count before this has passed it.
    fn count(&mut self, least: usize) -> Result<usize, DecodeError> {
        let count = self.int()?;
        usize::try_from(count)
            .ok()
            .filter(|&count| count <= self.0.len() / least)
            .ok_or(DecodeError::Truncated)
    }

    fn list<T>(
        &mut self,
        least: usize,
        mut item: impl FnMut(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        let count = self.count(least)?;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            items.push(item(self)?);
        }
        Ok(items)
    }

    /// A list that is appended to a shared one, as the run that holds it.
    fn run<T, K>(
        &mut self,
        shared: &mut Vec<T>,
        least: usize,
        mut item: impl FnMut(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Run<K>, DecodeError> {
        let count = self.count(least)?;
        let start = fits_u32(shared.len())?;
        shared.reserve(count);
        for _ in 0..count {
            shared.push(item(self)?);
        }
        let end = fits_u32(shared.len())?;
        Ok(Run {
            start,
            len: end - start,
            of: PhantomData,
        })
    }

    fn bytes(&mut self) -> Result<&'a [u8], DecodeError> {
        let count = self.count(1)?;
        self.take(count)
    }

    fn string(&mut self, table: &mut Strings) -> Result<(), DecodeError> {
        let count = self.count(2)?;
        let units = self.take(count.checked_mul(2).ok_or(DecodeError::Truncated)?)?;
        let (pairs, _) = units.as_chunks();
        table.push(pairs.iter().map(|&pair| u16::from_le_bytes(pair)));
        Ok(())
    }

    fn str(&mut self) -> Result<StrId, DecodeError> {
        self.int32().map(StrId)
    }

    fn node_id(&mut self) -> Result<NodeId, DecodeError> {
        self.int32().map(NodeId)
    }

    // The constructors bring their input to the normal form; input that they
    // change was not in it.
    fn num(&mut self) -> Result<Num, DecodeError> {
        let bits = u64::from_le_bytes(self.array()?);
        let n = Num::new(f64::from_bits(bits));
        if n.get().to_bits() == bits {
            Ok(n)
        } else {
            Err(DecodeError::NotNormal)
        }
    }

    fn bigint(&mut self, negative: bool) -> Result<Box<BigInt>, DecodeError> {
        let magnitude = self.bytes()?;
        let n = BigInt::new(negative, magnitude.to_vec());
        if n.is_negative() == negative && n.magnitude().len() == magnitude.len() {
            Ok(Box::new(n))
        } else {
            Err(DecodeError::NotNormal)
        }
    }

    fn value(&mut self) -> Result<Value<StrId>, DecodeError> {
        let tag = self.byte()?;
        self.value_of(tag)
    }

    fn value_of(&mut self, tag: u8) -> Result<Value<StrId>, DecodeError> {
        Ok(match tag {
            UNDEFINED => Value::Undefined,
            NULL => Value::Null,
            FALSE => Value::Boolean(false),
            TRUE => Value::Boolean(true),
            NUMBER => Value::Number(self.num()?),
            BIGINT | NEGATIVE_BIGINT => Value::BigInt(self.bigint(tag == NEGATIVE_BIGINT)?),
            STRING => Value::String(self.str()?),
            NODE => Value::Node(self.node_id()?),
            _ => return Err(DecodeError::UnknownTag),
        })
    }

    fn field(&mut self) -> Result<Field<StrId>, DecodeError> {
        Ok(match self.byte()? {
            BYTES => Field::Bytes(Arc::from(self.bytes()?)),
            SECRET => Field::Secret(Box::from(self.bytes()?)),
            tag => Field::Value(self.value_of(tag)?),
        })
    }

    fn named(&mut self) -> Result<(StrId, Value<StrId>), DecodeError> {
        Ok((self.str()?, self.value()?))
    }

    fn node(
        &mut self,
        props: &mut Vec<(StrId, Value<StrId>)>,
        values: &mut Vec<Value<StrId>>,
    ) -> Result<Node<StrId>, DecodeError> {
        let tag = self.byte()?;
        Ok(match tag {
            OBJECT => Node::Object {
                run: self.run(props, 2, Self::named)?,
            },
            ARRAY => Node::Array {
                length: self.int32()?,
                run: self.run(values, 1, Self::value)?,
                rest: self.list(2, |input| Ok((input.int32()?, input.value()?)))?,
                named: self.list(2, Self::named)?,
            },
            FALSE | TRUE => Node::Boolean(tag == TRUE),
            NUMBER => Node::Number(self.num()?),
            BIGINT | NEGATIVE_BIGINT => Node::BigInt(self.bigint(tag == NEGATIVE_BIGINT)?),
            STRING => Node::String(self.str()?),
            DATE => Node::Date(self.num()?),
            REGEXP => Node::RegExp {
                source: self.str()?,
                flags: self.str()?,
            },
            ARRAY_BUFFER => Node::ArrayBuffer {
                bytes: self.bytes()?.to_vec(),
            },
            VIEW => Node::View {
                kind: *VIEW_KINDS
                    .get(usize::from(self.byte()?))
                    .ok_or(DecodeError::UnknownTag)?,
                buffer: self.node_id()?,
                byte_offset: self.int()?,
                byte_length: self.int()?,
            },
            MAP => Node::Map {
                entries: self.list(2, |input| Ok((input.value()?, input.value()?)))?,
            },
            SET => Node::Set {
                entries: self.list(1, Self::value)?,
            },
            ERROR => Node::Error {
                name: *ERROR_NAMES
                    .get(usize::from(self.byte()?))
                    .ok_or(DecodeError::UnknownTag)?,
                message: match self.byte()? {
                    0 => None,
                    1 => Some(self.str()?),
                    _ => return Err(DecodeError::UnknownTag),
                },
                extra: self.list(3, |input| Ok((input.str()?, input.byte()?, input.value()?)))?,
            },
            PLATFORM => Node::Platform {
                interface: self.str()?,
                fields: self.list(2, |input| Ok((input.str()?, input.field()?)))?,
            },
            _ => return Err(DecodeError::UnknownTag),
        })
    }
}
