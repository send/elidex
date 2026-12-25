use std::fmt::Write as _;
use std::sync::Arc;

use static_assertions::{assert_impl_all, assert_not_impl_any};

use crate::check::{validate, Table};
use crate::{
    BigInt, BuildError, Builder, ElementKind, ErrorName, Field, Invalid, Node, NodeId, Num,
    SerializedValue, StrId, StringForm, StringHandle, Value, ViewKind,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
struct TestHandle(u32);
impl StringHandle for TestHandle {}

assert_not_impl_any!(SerializedValue<TestHandle>: Send, Sync);
assert_impl_all!(SerializedValue: Send);

type Record = SerializedValue<TestHandle>;
type TestBuilder = Builder<TestHandle>;
type V = Value<TestHandle>;
type N = Node<TestHandle>;

/// The text of the default handle, which no record may show.
const RESERVED: &str = "reserved slot";

/// An interning pool: equal texts give equal handles.
struct Pool(Vec<Vec<u16>>);

impl Pool {
    fn new() -> Self {
        Self(vec![RESERVED.encode_utf16().collect()])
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
}

fn number(n: f64) -> V {
    Value::Number(Num::new(n))
}

/// The whole content of a record, with its strings read, in the order of ids.
#[allow(clippy::too_many_lines)] // one arm per node kind
fn dump<S: StringForm + Copy>(record: &SerializedValue<S>, text: &dyn Fn(S) -> Vec<u16>) -> String {
    let value = |v: &Value<S>| match v {
        Value::Undefined => "undefined".to_owned(),
        Value::Null => "null".to_owned(),
        Value::Boolean(b) => b.to_string(),
        Value::Number(n) => format!("{:x}", n.get().to_bits()),
        Value::BigInt(n) => format!("{n:?}"),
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
            Node::BigInt(n) => format!("bigint {n:?}"),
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
    dump(record, &|id| record.text(id).unwrap().to_vec())
}

/// Converts to the table form, back into another pool and to the table form
/// again, comparing the content each time.
fn round_trip(record: Record, pool: &Pool) -> SerializedValue {
    let before = dump(&record, &|h| pool.text(h).to_vec());
    assert_eq!(record.check(|h| pool.text(h)), Ok(()));
    let table = record.into_table(|h| pool.text(h)).unwrap();
    assert_eq!(dump_table(&table), before);

    let mut other = Pool::new();
    other.str("shifts every handle");
    let back = table
        .into_handles(|units| Ok::<_, ()>(other.units(units)))
        .unwrap();
    assert_eq!(dump(&back, &|h| other.text(h).to_vec()), before);
    let again = back.into_table(|h| other.text(h)).unwrap();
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

#[test]
fn numbers_and_bigints_have_one_normal_form() {
    assert_eq!(
        Num::new(f64::from_bits(0x7ff8_0000_0000_0001)),
        Num::new(f64::NAN)
    );
    assert_eq!(Num::new(-f64::NAN).get().to_bits(), 0x7ff8_0000_0000_0000);
    assert_ne!(Num::new(-0.0), Num::new(0.0));
    let padded = BigInt::new(true, vec![5, 0, 0]);
    assert_eq!((padded.is_negative(), padded.magnitude()), (true, &[5][..]));
    for zero in [BigInt::new(false, vec![0]), BigInt::new(true, vec![0, 0])] {
        assert_eq!(zero, BigInt::new(false, Vec::new()));
    }
}

#[test]
fn ordinary_object_round_trips_cycles_sharing_surrogates_and_numbers() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let root = builder.reserve().unwrap();
    let root_id = root.id();
    let shared = fill_object(&mut builder, Vec::new());
    let shared_id = node_id(&shared);
    let lone = pool.units(&[0xd800]);
    let values = vec![
        Value::Node(root_id),
        shared,
        Value::Node(shared_id),
        number(-0.0),
        number(f64::NAN),
        number(f64::from_bits(0xfff8_0000_0000_0007)),
        Value::BigInt(Box::new(BigInt::new(true, vec![1, 0]))),
        Value::BigInt(Box::new(BigInt::new(true, vec![0]))),
        Value::String(lone),
        Value::Undefined,
        Value::Null,
        Value::Boolean(true),
    ];
    let mut run = builder.open_props(values.len() + 1).unwrap();
    for (i, value) in values.into_iter().enumerate() {
        let name = pool.str(&format!("p{i}"));
        builder.push_prop(&mut run, name, value).unwrap();
    }
    builder.push_prop(&mut run, lone, Value::Null).unwrap();
    builder.fill(root, Node::Object { run: run.close() });
    let record = builder.finish(Value::Node(root_id)).unwrap();

    let table = round_trip(record, &pool);
    let props = table.properties(root_id).unwrap();
    assert_eq!(props[0].1, Value::Node(root_id));
    assert_eq!(props[1].1, props[2].1);
    assert_eq!(props[3].1, Value::Number(Num::new(-0.0)));
    assert_eq!(props[4].1, props[5].1);
    assert_eq!(
        props[6].1,
        Value::BigInt(Box::new(BigInt::new(true, vec![1])))
    );
    assert_eq!(
        props[7].1,
        Value::BigInt(Box::new(BigInt::new(false, vec![])))
    );
    assert_eq!(table.text(props[12].0), Some(&[0xd800_u16][..]));
}

#[test]
fn array_round_trips_holes_and_named_properties() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let mut arrays = Vec::new();
    // A hole at the start, in the middle and at the end.
    for (length, run_len, rest) in [(3, 0_u32, vec![1, 2]), (4, 1, vec![2, 3]), (5, 2, vec![])] {
        let mut run = builder
            .open_elements((0..run_len).map(|i| number(f64::from(i))))
            .unwrap();
        builder.grow(&mut run, 1).unwrap();
        assert_eq!(run.len(), run_len as usize);
        let named = vec![(pool.str("extra"), Value::Boolean(true))];
        let rest = rest
            .into_iter()
            .map(|i| (i, number(f64::from(i))))
            .collect();
        arrays.push(fill_node(
            &mut builder,
            Node::Array {
                length,
                run: run.close(),
                rest,
                named,
            },
        ));
    }
    let ids: Vec<NodeId> = arrays.iter().map(node_id).collect();
    let table = round_trip(finish_set(builder, arrays), &pool);
    let lengths: Vec<usize> = ids
        .iter()
        .map(|&id| table.elements(id).unwrap().len())
        .collect();
    assert_eq!(lengths, [0, 1, 2]);
}

#[test]
fn grow_moves_a_run_that_is_not_the_last() {
    let pool = Pool::new();
    let mut builder = TestBuilder::new();
    let mut first = builder.open_elements([number(1.0)].into_iter()).unwrap();
    let second = builder.open_elements([number(9.0)].into_iter()).unwrap();
    builder.grow(&mut first, 1).unwrap();
    builder.push_element(&mut first, number(2.0)).unwrap();
    assert_eq!(
        builder.push_element(&mut first, number(3.0)),
        Err(BuildError::TooLarge)
    );
    // Now the last: it grows in place.
    builder.grow(&mut first, 1).unwrap();
    builder.push_element(&mut first, number(3.0)).unwrap();
    let arrays = [first.close(), second.close()].map(|run| {
        fill_node(
            &mut builder,
            Node::Array {
                length: 3,
                run,
                rest: Vec::new(),
                named: Vec::new(),
            },
        )
    });
    let ids = [node_id(&arrays[0]), node_id(&arrays[1])];
    let table = round_trip(finish_set(builder, arrays.into()), &pool);
    let value = |n: f64| Value::<StrId>::Number(Num::new(n));
    assert_eq!(
        table.elements(ids[0]).unwrap(),
        [value(1.0), value(2.0), value(3.0)]
    );
    assert_eq!(table.elements(ids[1]).unwrap(), [value(9.0)]);
}

#[test]
fn collections_keep_the_identity_of_keys_and_entries() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let key = fill_object(&mut builder, Vec::new());
    let id = node_id(&key);
    let text = Value::String(pool.str("v"));
    let map = fill_node(
        &mut builder,
        Node::Map {
            entries: vec![(key, text), (number(1.0), Value::Node(id))],
        },
    );
    let set = fill_node(
        &mut builder,
        Node::Set {
            entries: vec![Value::Node(id), Value::Null],
        },
    );
    round_trip(finish_set(builder, vec![map, set]), &pool);
}

#[test]
fn regexp_round_trips() {
    let mut pool = Pool::new();
    let record = one(Node::RegExp {
        source: pool.str("a+"),
        flags: pool.str("g"),
    });
    round_trip(record, &pool);
}

#[test]
fn errors_round_trip_name_message_and_extra() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let cause = fill_object(&mut builder, Vec::new());
    let full = fill_node(
        &mut builder,
        Node::Error {
            name: ErrorName::TypeError,
            message: Some(pool.str("bad")),
            extra: vec![(pool.str("cause"), 0b111, cause)],
        },
    );
    let bare = fill_node(
        &mut builder,
        Node::Error {
            name: ErrorName::Error,
            message: None,
            extra: Vec::new(),
        },
    );
    round_trip(finish_set(builder, vec![full, bare]), &pool);
}

#[test]
fn the_four_wrappers_round_trip() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let nodes = [
        Node::Boolean(false),
        Node::Number(Num::new(-0.0)),
        Node::BigInt(BigInt::new(true, vec![7])),
        Node::String(pool.units(&[0xdc00, 0x61])),
    ];
    let members = nodes.map(|node| fill_node(&mut builder, node));
    round_trip(finish_set(builder, members.into()), &pool);
}

#[test]
fn dates_round_trip() {
    let pool = Pool::new();
    let mut builder = TestBuilder::new();
    let members = [f64::NAN, 0.0, -1.0, 8.64e15, -8.64e15]
        .map(|t| fill_node(&mut builder, Node::Date(Num::new(t))));
    round_trip(finish_set(builder, members.into()), &pool);
}

#[test]
fn array_buffers_round_trip_and_give_up_their_bytes() {
    let pool = Pool::new();
    let bytes = vec![1, 2, 3];
    round_trip(one(Node::ArrayBuffer { bytes }), &pool);

    let mut record = one(Node::ArrayBuffer { bytes: vec![1, 2] });
    let id = record.node_ids().next().unwrap();
    assert_eq!(record.take_bytes(id), Some(vec![1, 2]));
    assert_eq!(record.take_bytes(id), Some(Vec::new()));
}

fn view(kind: ViewKind, buffer: NodeId, byte_offset: u64, byte_length: u64) -> N {
    Node::View {
        kind,
        buffer,
        byte_offset,
        byte_length,
    }
}

#[test]
fn two_views_share_one_buffer() {
    let pool = Pool::new();
    let mut builder = TestBuilder::new();
    let buffer = fill_node(&mut builder, Node::ArrayBuffer { bytes: vec![0; 8] });
    let id = node_id(&buffer);
    let words = fill_node(
        &mut builder,
        view(ViewKind::TypedArray(ElementKind::Uint16), id, 2, 6),
    );
    // A DataView has no alignment.
    let data = fill_node(&mut builder, view(ViewKind::DataView, id, 1, 3));
    round_trip(finish_set(builder, vec![buffer, words, data]), &pool);
}

#[test]
fn platform_objects_round_trip_their_fields() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let usages = fill_object(&mut builder, Vec::new());
    let blob = fill_node(
        &mut builder,
        Node::Platform {
            interface: pool.str("Blob"),
            fields: vec![(pool.str("bytes"), Field::Bytes(Arc::from([1_u8, 2])))],
        },
    );
    let key = fill_node(
        &mut builder,
        Node::Platform {
            interface: pool.str("CryptoKey"),
            fields: vec![
                (pool.str("handle"), Field::Secret(Box::from([3_u8]))),
                (pool.str("usages"), Field::Value(usages)),
            ],
        },
    );
    round_trip(finish_set(builder, vec![blob, key]), &pool);
}

#[test]
fn a_deep_chain_round_trips() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let next = pool.str("next");
    let mut value = Value::Null;
    for _ in 0..2000 {
        value = fill_object(&mut builder, vec![(next, value)]);
    }
    let record = builder.finish(value).unwrap();
    assert_eq!(round_trip(record, &pool).node_ids().count(), 2000);
}

#[test]
fn a_string_is_held_once_and_numbered_by_first_use() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let (last, name) = (pool.str("last"), pool.str("name"));
    let members: Vec<V> = (0..5)
        .map(|_| fill_object(&mut builder, vec![(name, Value::String(name))]))
        .collect();
    let tail = fill_object(&mut builder, vec![(last, Value::Null)]);
    let mut members = members;
    members.insert(0, tail);
    let table = finish_set(builder, members)
        .into_table(|h| pool.text(h))
        .unwrap();
    assert_eq!(table.strings.len(), 2);
    // Node order, not the order of reference or of the pool.
    assert_eq!(table.text(StrId(0)), Some(pool.text(name)));
    assert_eq!(table.text(StrId(1)), Some(pool.text(last)));
}

#[test]
fn the_root_string_is_numbered_first() {
    let mut pool = Pool::new();
    let builder = TestBuilder::new();
    let record = builder.finish(Value::String(pool.str("root"))).unwrap();
    let table = round_trip(record, &pool);
    assert_eq!(table.root(), &Value::String(StrId(0)));
}

#[test]
fn a_run_slot_left_unfilled_puts_no_string_in_the_table() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let root = builder.reserve().unwrap();
    let id = root.id();
    let mut run = builder.open_props(3).unwrap();
    let a = pool.str("a");
    builder.push_prop(&mut run, a, Value::Null).unwrap();
    builder.fill(root, Node::Object { run: run.close() });
    let table = round_trip(builder.finish(Value::Node(id)).unwrap(), &pool);
    assert_eq!(table.strings.len(), 1);
    assert_eq!(table.properties(id).unwrap().len(), 1);
}

/// Asserts that both `check` and `into_table` refuse the record.
fn refused(make: impl Fn(&mut Pool) -> Record, rule: Invalid) {
    let mut pool = Pool::new();
    let record = make(&mut pool);
    assert_eq!(record.check(|h| pool.text(h)), Err(rule));
    let mut pool = Pool::new();
    let record = make(&mut pool);
    assert_eq!(record.into_table(|h| pool.text(h)).err(), Some(rule));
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

#[test]
fn node_range_is_refused() {
    let past_the_end = |_: &mut Pool| {
        one(Node::Set {
            entries: vec![Value::Node(NodeId(1))],
        })
    };
    refused(past_the_end, Invalid::NodeRange);
    refused(
        |_| one(view(ViewKind::DataView, NodeId(1), 0, 0)),
        Invalid::NodeRange,
    );
    refused(
        |_| TestBuilder::new().finish(Value::Node(NodeId(0))).unwrap(),
        Invalid::NodeRange,
    );
}

#[test]
fn unreachable_is_refused() {
    refused(
        |_| {
            let mut builder = TestBuilder::new();
            fill_object(&mut builder, Vec::new());
            builder.finish(Value::Null).unwrap()
        },
        Invalid::Unreachable,
    );
    // Two nodes that name each other and nothing names.
    refused(
        |_| {
            let mut builder = TestBuilder::new();
            let root = fill_object(&mut builder, Vec::new());
            for other in [2, 1] {
                fill_node(
                    &mut builder,
                    Node::Set {
                        entries: vec![Value::Node(NodeId(other))],
                    },
                );
            }
            builder.finish(root).unwrap()
        },
        Invalid::Unreachable,
    );
}

#[test]
fn run_range_is_refused() {
    refused(
        |pool| {
            let mut record = array(1, 1, vec![], &[], pool);
            record.values.clear();
            record
        },
        Invalid::RunRange,
    );
    refused(
        |pool| {
            let mut builder = TestBuilder::new();
            let root = fill_object(&mut builder, vec![(pool.str("a"), Value::Null)]);
            let mut record = builder.finish(root).unwrap();
            record.props.clear();
            record
        },
        Invalid::RunRange,
    );
}

#[test]
fn run_length_is_refused() {
    refused(|p| array(1, 2, vec![], &[], p), Invalid::RunLength);
}

#[test]
fn rest_order_is_refused() {
    for (run_len, rest) in [
        (0, vec![2, 1]),
        (0, vec![2, 2]),
        (0, vec![5]),
        (2, vec![2]),
        (2, vec![1]),
        (0, vec![0]),
    ] {
        refused(
            |p| array(5, run_len, rest.clone(), &[], p),
            Invalid::RestOrder,
        );
    }
    accepted(|p| array(5, 2, vec![3, 4], &[], p));
}

#[test]
fn repeated_name_is_refused_in_each_list() {
    refused(
        |pool| {
            let mut builder = TestBuilder::new();
            let a = pool.str("a");
            let root = fill_object(&mut builder, vec![(a, Value::Null), (a, Value::Null)]);
            builder.finish(root).unwrap()
        },
        Invalid::RepeatedName,
    );
    refused(
        |p| array(0, 0, vec![], &["a", "a"], p),
        Invalid::RepeatedName,
    );
    refused(
        |p| error(vec![("a", 0), ("a", 0)], p),
        Invalid::RepeatedName,
    );
    refused(
        |pool| {
            let a = pool.str("a");
            let fields = vec![
                (a, Field::Value(Value::Null)),
                (a, Field::Value(Value::Null)),
            ];
            one(Node::Platform {
                interface: pool.str("I"),
                fields,
            })
        },
        Invalid::RepeatedName,
    );
    // The same name in two objects is one name each.
    accepted(|pool| {
        let mut builder = TestBuilder::new();
        let a = pool.str("a");
        let members = [0, 1].map(|_| fill_object(&mut builder, vec![(a, Value::Null)]));
        finish_set(builder, members.into())
    });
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

#[test]
fn array_name_is_refused() {
    for name in ["0", "17", "4294967294", "length"] {
        refused(|p| array(0, 0, vec![], &[name], p), Invalid::ArrayName);
    }
    for name in ["4294967295", "01", "-0", "1.5", "", "lengths"] {
        accepted(|p| array(0, 0, vec![], &[name], p));
    }
}

#[test]
fn extra_name_is_refused() {
    for name in ["name", "message"] {
        refused(|p| error(vec![(name, 0)], p), Invalid::ExtraName);
    }
}

#[test]
fn attributes_are_refused() {
    refused(|p| error(vec![("cause", 8)], p), Invalid::Attributes);
    accepted(|p| error(vec![("cause", 7)], p));
}

/// A buffer of `len` bytes and a view of it, the view as the root.
fn viewed(len: usize, kind: ViewKind, byte_offset: u64, byte_length: u64) -> Record {
    let mut builder = TestBuilder::new();
    let buffer = fill_node(
        &mut builder,
        Node::ArrayBuffer {
            bytes: vec![0; len],
        },
    );
    let root = fill_node(
        &mut builder,
        view(kind, node_id(&buffer), byte_offset, byte_length),
    );
    builder.finish(root).unwrap()
}

#[test]
fn view_buffer_is_refused() {
    // Not a buffer.
    refused(
        |_| {
            let mut builder = TestBuilder::new();
            let object = fill_object(&mut builder, Vec::new());
            let root = fill_node(
                &mut builder,
                view(ViewKind::DataView, node_id(&object), 0, 0),
            );
            builder.finish(root).unwrap()
        },
        Invalid::ViewBuffer,
    );
    // A buffer with a higher id.
    refused(
        |_| {
            let mut builder = TestBuilder::new();
            let root = fill_node(&mut builder, view(ViewKind::DataView, NodeId(1), 0, 0));
            fill_node(&mut builder, Node::ArrayBuffer { bytes: Vec::new() });
            builder.finish(root).unwrap()
        },
        Invalid::ViewBuffer,
    );
}

#[test]
fn view_bounds_are_refused() {
    let data = ViewKind::DataView;
    refused(|_| viewed(4, data, 2, 3), Invalid::ViewBounds);
    refused(|_| viewed(4, data, 5, 0), Invalid::ViewBounds);
    refused(|_| viewed(4, data, u64::MAX, 1), Invalid::ViewBounds);
    accepted(|_| viewed(4, data, 4, 0));
}

#[test]
fn view_alignment_is_refused_for_typed_arrays_only() {
    let words = ViewKind::TypedArray(ElementKind::Uint32);
    refused(|_| viewed(16, words, 2, 4), Invalid::ViewAlign);
    refused(|_| viewed(16, words, 4, 6), Invalid::ViewAlign);
    accepted(|_| viewed(16, ViewKind::DataView, 2, 4));
    accepted(|_| viewed(16, ViewKind::DataView, 4, 6));
}

#[test]
fn date_value_is_refused() {
    for time in [1.5, 1e300, -0.0, f64::INFINITY, 8.64e15 + 2.0] {
        refused(|_| one(Node::Date(Num::new(time))), Invalid::DateValue);
    }
}

/// A table-form record that names `root` and holds `strings`.
fn table_record(root: Value<StrId>, strings: &[&str]) -> SerializedValue {
    SerializedValue {
        root,
        strings: strings.iter().map(|s| s.encode_utf16().collect()).collect(),
        nodes: Vec::new(),
        props: Vec::new(),
        values: Vec::new(),
    }
}

fn validate_table(record: &SerializedValue) -> Result<(), Invalid> {
    validate(record, &mut Table::new(&record.strings))
}

#[test]
fn the_rules_of_the_table_form_are_refused() {
    let first = || Value::String(StrId(0));
    assert_eq!(validate_table(&table_record(first(), &["a"])), Ok(()));
    let past_the_end = table_record(Value::String(StrId(1)), &["a"]);
    assert_eq!(validate_table(&past_the_end), Err(Invalid::StringRange));
    let unused = table_record(first(), &["a", "b"]);
    assert_eq!(validate_table(&unused), Err(Invalid::UnusedString));

    let mut repeated = table_record(Value::Node(NodeId(0)), &["a", "a"]);
    repeated.nodes.push(Node::RegExp {
        source: StrId(0),
        flags: StrId(1),
    });
    assert_eq!(validate_table(&repeated), Err(Invalid::RepeatedString));
}

#[test]
fn a_reserved_node_left_unfilled_is_refused() {
    let mut builder = TestBuilder::new();
    let _left = builder.reserve().unwrap();
    assert_eq!(
        builder.finish(Value::Null).err(),
        Some(BuildError::Unfilled)
    );
}

#[test]
fn a_run_takes_no_more_than_its_slots_and_fits_u32() {
    let mut builder = TestBuilder::new();
    let mut run = builder.open_props(0).unwrap();
    assert_eq!(
        builder.push_prop(&mut run, TestHandle(0), Value::Null),
        Err(BuildError::TooLarge)
    );
    let too_many = usize::try_from(u64::from(u32::MAX) + 1).unwrap_or(usize::MAX);
    assert_eq!(
        builder.open_props(too_many).err(),
        Some(BuildError::TooLarge)
    );
    let mut elements = builder.open_elements([Value::Null].into_iter()).unwrap();
    assert_eq!(
        builder.grow(&mut elements, usize::MAX),
        Err(BuildError::TooLarge)
    );
}

#[test]
fn an_error_of_enter_leaves_into_handles() {
    let mut pool = Pool::new();
    let table = one(Node::String(pool.str("a")))
        .into_table(|h| pool.text(h))
        .unwrap();
    let result = table.into_handles::<TestHandle, _>(|_| Err("full"));
    assert_eq!(result.err(), Some("full"));
}

#[test]
fn a_wrong_id_or_kind_reads_as_none() {
    let mut record = one(Node::Boolean(true));
    let id = record.node_ids().next().unwrap();
    let past = NodeId(1);
    assert!(record.node(past).is_none());
    for wrong in [id, past] {
        assert!(record.properties(wrong).is_none());
        assert!(record.elements(wrong).is_none());
        assert!(record.take_bytes(wrong).is_none());
    }
    let pool = Pool::new();
    let table = record.into_table(|h| pool.text(h)).unwrap();
    assert!(table.text(StrId(0)).is_none());
}

#[test]
fn debug_text_of_a_secret_holds_none_of_its_bytes() {
    let secret: Box<[u8]> = Box::from([201_u8, 202, 203]);
    let record = one(Node::Platform {
        interface: TestHandle(1),
        fields: vec![(TestHandle(2), Field::Secret(secret))],
    });
    let text = format!("{record:?}");
    assert!(text.contains("Secret(..)"), "{text}");
    for byte in ["201", "202", "203"] {
        assert!(!text.contains(byte), "{text}");
    }
}
