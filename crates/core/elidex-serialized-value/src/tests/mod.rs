use std::fmt::Write as _;
use std::sync::Arc;

use static_assertions::{assert_impl_all, assert_not_impl_any};

use crate::check::validate_table;
use crate::{
    BigInt, BuildError, Builder, DecodeError, ElementKind, ErrorName, Field, Invalid, Node, NodeId,
    Num, Reserved, SerializedValue, StrId, StringForm, StringHandle, Value, ViewKind,
};

mod builder;
mod bytes;
mod corpus;
mod inject;
mod mutation;
mod record;
mod refusals;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
struct TestHandle(u32);

impl StringHandle for TestHandle {
    type BigInt = TestBigInt;
}

/// A place in the pool's BigInts.
#[derive(Clone, Copy, PartialEq, Debug)]
struct TestBigInt(usize);

assert_not_impl_any!(SerializedValue<TestHandle>: Send, Sync);

assert_impl_all!(SerializedValue: Send);

type Record = SerializedValue<TestHandle>;

type TestBuilder = Builder<TestHandle>;

type V = Value<TestHandle>;

type N = Node<TestHandle>;

/// The text of the default handle, which no record may show.
const RESERVED: &str = "reserved slot";

/// An interning pool: equal texts give equal handles. The BigInts are not interned.
struct Pool(Vec<Vec<u16>>, Vec<(bool, Vec<u8>)>);

impl Pool {
    fn new() -> Self {
        Self(vec![RESERVED.encode_utf16().collect()], Vec::new())
    }

    fn units(&mut self, units: &[u16]) -> TestHandle {
        let at = self.0.iter().position(|s| s == units).unwrap_or_else(|| {
            self.0.push(units.to_vec());
            self.0.len() - 1
        });
        TestHandle(u32::try_from(at).unwrap())
    }

    fn str(&mut self, s: &str) -> TestHandle {
        self.units(&s.encode_utf16().collect::<Vec<_>>())
    }

    fn text(&self, handle: TestHandle) -> &[u16] {
        &self.0[handle.0 as usize]
    }

    fn enter_bigint(&mut self, negative: bool, magnitude: &[u8]) -> TestBigInt {
        self.1.push((negative, magnitude.to_vec()));
        TestBigInt(self.1.len() - 1)
    }

    fn bigint(&self, handle: TestBigInt) -> BigInt {
        let (negative, magnitude) = &self.1[handle.0];
        BigInt::new(*negative, magnitude.clone())
    }

    fn table(&self, record: Record) -> Result<SerializedValue, Invalid> {
        record.into_table(|h| self.text(h), |n| self.bigint(n))
    }

    fn dump(&self, record: &Record) -> String {
        dump(record, &|h| self.text(h).to_vec(), &|n| {
            format!("{:?}", self.bigint(*n))
        })
    }
}

fn number(n: f64) -> V {
    Value::Number(Num::new(n))
}

/// The whole content of a record, with its strings read, in the order of ids.
#[allow(clippy::too_many_lines)] // one arm per node kind
fn dump<S: StringForm + Copy>(
    record: &SerializedValue<S>,
    text: &dyn Fn(S) -> Vec<u16>,
    bigint: &dyn Fn(&S::BigInt) -> String,
) -> String {
    let value = |v: &Value<S>| match v {
        Value::Undefined => "undefined".to_owned(),
        Value::Null => "null".to_owned(),
        Value::Boolean(b) => b.to_string(),
        Value::Number(n) => format!("{:x}", n.get().to_bits()),
        Value::BigInt(n) => bigint(n),
        Value::String(s) => format!("str{:?}", text(*s)),
        Value::Node(id) => format!("#{}", id.index()),
    };
    let named = |list: &[(S, Value<S>)]| {
        list.iter()
            .map(|(k, v)| format!("{:?}={};", text(*k), value(v)))
            .collect::<Vec<_>>()
            .concat()
    };
    let list = |list: &[Value<S>]| {
        list.iter()
            .map(|v| value(v) + ";")
            .collect::<Vec<_>>()
            .concat()
    };
    let mut out = format!("root {}\n", value(record.root()));
    for id in record.node_ids() {
        let body = match record.node(id).unwrap() {
            Node::Object { .. } => named(record.properties(id).unwrap()),
            Node::Array {
                length,
                rest,
                named: keys,
                ..
            } => format!(
                "length {length} run {} rest {} named {}",
                list(record.elements(id).unwrap()),
                rest.iter()
                    .map(|(i, v)| format!("{i}={};", value(v)))
                    .collect::<Vec<_>>()
                    .concat(),
                named(keys),
            ),
            Node::Boolean(b) => format!("boolean {b}"),
            Node::Number(n) => format!("number {:x}", n.get().to_bits()),
            Node::BigInt(n) => format!("bigint {}", bigint(n)),
            Node::String(s) => format!("string {:?}", text(*s)),
            Node::Date(n) => format!("date {:x}", n.get().to_bits()),
            Node::RegExp { source, flags } => {
                format!("regexp {:?} {:?}", text(*source), text(*flags))
            }
            Node::ArrayBuffer { bytes } => format!("buffer {bytes:?}"),
            Node::View {
                kind,
                buffer,
                byte_offset,
                byte_length,
            } => format!(
                "view {kind:?} #{} {byte_offset} {byte_length}",
                buffer.index()
            ),
            Node::Map { entries } => entries
                .iter()
                .map(|(k, v)| format!("{}=>{};", value(k), value(v)))
                .collect::<Vec<_>>()
                .concat(),
            Node::Set { entries } => format!("set {}", list(entries)),
            Node::Error {
                name,
                message,
                extra,
            } => format!(
                "{name:?} {:?} {}",
                message.map(text),
                extra
                    .iter()
                    .map(|(k, a, v)| format!("{:?}({a})={};", text(*k), value(v)))
                    .collect::<Vec<_>>()
                    .concat()
            ),
            Node::Platform { interface, fields } => format!(
                "{:?} {}",
                text(*interface),
                fields
                    .iter()
                    .map(|(k, f)| {
                        let f = match f {
                            Field::Value(v) => value(v),
                            Field::Bytes(b) => format!("bytes {b:?}"),
                            Field::Secret(b) => format!("secret {b:?}"),
                        };
                        format!("{:?}={f};", text(*k))
                    })
                    .collect::<Vec<_>>()
                    .concat()
            ),
        };
        writeln!(out, "#{} {body}", id.index()).unwrap();
    }
    out
}

fn dump_table(record: &SerializedValue) -> String {
    dump(record, &|id| record.text(id).unwrap().to_vec(), &|n| {
        format!("{n:?}", n = **n)
    })
}

/// Converts to the table form, through bytes, into another pool and to the table
/// form again, comparing the content each time.
fn round_trip(record: Record, pool: &Pool) -> SerializedValue {
    let before = pool.dump(&record);
    assert_eq!(record.check(|h| pool.text(h)), Ok(()));
    let table = pool.table(record).unwrap();
    assert_eq!(dump_table(&table), before);

    let bytes = table.encode();
    let decoded = SerializedValue::decode(&bytes).unwrap();
    assert_eq!(dump_table(&decoded), before);
    assert_eq!(decoded.encode(), bytes);

    let mut other = Pool::new();
    other.str("shifts every handle");
    let mut bigints = Pool::new();
    bigints.enter_bigint(false, &[]);
    let back = decoded
        .into_handles(
            |units| Ok::<_, ()>(other.units(units)),
            |n| Ok(bigints.enter_bigint(n.is_negative(), n.magnitude())),
        )
        .unwrap();
    other.1 = bigints.1;
    assert_eq!(other.dump(&back), before);
    let again = other.table(back).unwrap();
    assert_eq!(dump_table(&again), before);
    again
}

/// A record with one node, the root.
fn one(node: N) -> Record {
    let mut builder = TestBuilder::new();
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    builder.fill(reserved, node);
    builder.finish(Value::Node(id)).unwrap()
}

fn fill_object(builder: &mut TestBuilder, props: Vec<(TestHandle, V)>) -> V {
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    let mut run = builder.open_props(props.len()).unwrap();
    for (name, value) in props {
        builder.push_prop(&mut run, name, value).unwrap();
    }
    builder.fill(reserved, Node::Object { run: run.close() });
    Value::Node(id)
}

fn fill_node(builder: &mut TestBuilder, node: N) -> V {
    let reserved = builder.reserve().unwrap();
    let id = reserved.id();
    builder.fill(reserved, node);
    Value::Node(id)
}

/// A root Set of the given members.
fn finish_set(mut builder: TestBuilder, members: Vec<V>) -> Record {
    // The root is made last so that views may follow their buffers.
    let root = fill_node(&mut builder, Node::Set { entries: members });
    builder.finish(root).unwrap()
}

fn node_id(value: &V) -> NodeId {
    match value {
        Value::Node(id) => *id,
        _ => panic!("not a node"),
    }
}

fn view(kind: ViewKind, buffer: NodeId, byte_offset: u64, byte_length: u64) -> N {
    Node::View {
        kind,
        buffer,
        byte_offset,
        byte_length,
    }
}

fn accepted(make: impl Fn(&mut Pool) -> Record) {
    let mut pool = Pool::new();
    let record = make(&mut pool);
    round_trip(record, &pool);
}

fn array(length: u32, run_len: u32, rest: Vec<u32>, named: &[&str], pool: &mut Pool) -> Record {
    let mut builder = TestBuilder::new();
    let run = builder
        .open_elements((0..run_len).map(|_| Value::Null))
        .unwrap()
        .close();
    let node = Node::Array {
        length,
        run,
        rest: rest.into_iter().map(|i| (i, Value::Null)).collect(),
        named: named.iter().map(|n| (pool.str(n), Value::Null)).collect(),
    };
    let root = fill_node(&mut builder, node);
    builder.finish(root).unwrap()
}

fn error(extra: Vec<(&str, u8)>, pool: &mut Pool) -> Record {
    one(Node::Error {
        name: ErrorName::Error,
        message: None,
        extra: extra
            .into_iter()
            .map(|(name, attributes)| (pool.str(name), attributes, Value::Null))
            .collect(),
    })
}
