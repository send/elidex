//! A number written into a record at a path.

use super::*;
use crate::{InjectError, Injected};

type Make = fn(&mut Pool) -> N;

fn inject(
    record: &mut SerializedValue,
    holder: NodeId,
    tail: &[&str],
    n: f64,
) -> Result<Injected, InjectError> {
    let tail: Vec<Vec<u16>> = tail.iter().map(|s| s.encode_utf16().collect()).collect();
    let tail: Vec<&[u16]> = tail.iter().map(Vec::as_slice).collect();
    let before = record.encode();
    let result = record.inject_number(holder, &tail, n);
    let bytes = record.encode();
    if result.is_err() {
        assert_eq!(bytes, before);
    }
    let decoded = SerializedValue::decode(&bytes).unwrap();
    assert_eq!(decoded.encode(), bytes);
    assert_eq!(dump_table(&decoded), dump_table(record));
    result
}

fn root_id(record: &SerializedValue) -> NodeId {
    node_id_of(record.root())
}

fn node_id_of(value: &Value<StrId>) -> NodeId {
    match value {
        Value::Node(id) => *id,
        _ => panic!("not a node"),
    }
}

/// An Object of the named values.
fn object_of(builder: &mut TestBuilder, pool: &mut Pool, props: Vec<(&str, V)>) -> N {
    let mut run = builder.open_props(props.len()).unwrap();
    for (name, value) in props {
        builder.push_prop(&mut run, pool.str(name), value).unwrap();
    }
    Node::Object { run: run.close() }
}

/// A record whose root, node 0, is what `make` gives.
fn record(make: impl FnOnce(&mut TestBuilder, &mut Pool) -> N) -> SerializedValue {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let root = builder.reserve().unwrap();
    let id = root.id();
    let node = make(&mut builder, &mut pool);
    builder.fill(root, node);
    pool.table(builder.finish(Value::Node(id)).unwrap())
        .unwrap()
}

fn object(props: Vec<(&str, V)>) -> SerializedValue {
    record(|builder, pool| object_of(builder, pool, props))
}

/// An Array of one `null` with the named values.
fn array(named: Vec<(&str, V)>) -> SerializedValue {
    record(|builder, pool| {
        let run = builder
            .open_elements(std::iter::once(Value::Null))
            .unwrap()
            .close();
        Node::Array {
            length: 1,
            run,
            rest: Vec::new(),
            named: named.into_iter().map(|(n, v)| (pool.str(n), v)).collect(),
        }
    })
}

fn error(name: ErrorName, message: Option<&str>, extra: &[(&str, u8, f64)]) -> SerializedValue {
    record(|_, pool| Node::Error {
        name,
        message: message.map(|m| pool.str(m)),
        extra: extra
            .iter()
            .map(|&(name, bits, n)| (pool.str(name), bits, number(n)))
            .collect(),
    })
}

/// Injects 7 at the root; the record reads as `expected`.
fn check(
    mut given: SerializedValue,
    tail: &[&str],
    result: Injected,
    expected: &SerializedValue,
) -> SerializedValue {
    let id = root_id(&given);
    assert_eq!(inject(&mut given, id, tail, 7.0), Ok(result));
    assert_eq!(dump_table(&given), dump_table(expected));
    given
}

/// `check`, and the record has the bytes of `expected`.
fn check_bytes(
    given: SerializedValue,
    tail: &[&str],
    result: Injected,
    expected: &SerializedValue,
) {
    assert_eq!(
        check(given, tail, result, expected).encode(),
        expected.encode()
    );
}

fn refused(mut record: SerializedValue, holder: NodeId, tail: &[&str]) {
    assert_eq!(
        inject(&mut record, holder, tail, 7.0),
        Err(InjectError::Occupied)
    );
}

#[test]
fn an_object_takes_a_new_name_or_fills_an_undefined() {
    let a = || ("a", number(1.0));
    check_bytes(
        object(vec![a()]),
        &["id"],
        Injected::Kept,
        &object(vec![a(), ("id", number(7.0))]),
    );
    let make = |v: V| object(vec![("id", v), ("b", number(2.0))]);
    check_bytes(
        make(Value::Undefined),
        &["id"],
        Injected::Kept,
        &make(number(7.0)),
    );
}

#[test]
fn missing_hops_are_new_objects() {
    let one = record(|builder, pool| {
        let hop = builder.reserve().unwrap();
        let id = hop.id();
        let node = object_of(builder, pool, vec![("id", number(7.0))]);
        builder.fill(hop, node);
        object_of(builder, pool, vec![("x", Value::Node(id))])
    });
    check(object(Vec::new()), &["x", "id"], Injected::Kept, &one);

    let two = record(|builder, pool| {
        let outer = builder.reserve().unwrap();
        let outer_id = outer.id();
        let inner = builder.reserve().unwrap();
        let inner_id = inner.id();
        let node = object_of(builder, pool, vec![("id", number(7.0))]);
        builder.fill(inner, node);
        let node = object_of(builder, pool, vec![("y", Value::Node(inner_id))]);
        builder.fill(outer, node);
        object_of(builder, pool, vec![("x", Value::Node(outer_id))])
    });
    check(object(Vec::new()), &["x", "y", "id"], Injected::Kept, &two);
}

#[test]
fn a_name_of_the_tail_is_entered_once() {
    let mut given = object(Vec::new());
    let id = root_id(&given);
    assert_eq!(
        inject(&mut given, id, &["a", "a", "a"], 7.0),
        Ok(Injected::Kept)
    );
    let mut at = id;
    for _ in 0..2 {
        at = node_id_of(&given.properties(at).unwrap()[0].1);
    }
    assert_eq!(
        given.properties(at).unwrap()[0].1,
        Value::Number(Num::new(7.0))
    );
}

#[test]
fn an_array_takes_a_named_property() {
    let k = || ("k", number(1.0));
    check_bytes(
        array(vec![k()]),
        &["id"],
        Injected::Kept,
        &array(vec![k(), ("id", number(7.0))]),
    );
    check_bytes(
        array(vec![("id", Value::Undefined), k()]),
        &["id"],
        Injected::Kept,
        &array(vec![("id", number(7.0)), k()]),
    );
    for tail in [&["length"][..], &["0"], &["9", "a"]] {
        refused(array(Vec::new()), NodeId(0), tail);
    }
}

#[test]
fn an_error_message_becomes_a_string() {
    for (tail, text) in [
        (&["message"][..], "7"),
        (&["message", "a"], "[object Object]"),
        (&["message", "a", "b"], "[object Object]"),
    ] {
        check_bytes(
            error(ErrorName::TypeError, None, &[]),
            tail,
            Injected::Dropped,
            &error(ErrorName::TypeError, Some(text), &[]),
        );
    }
    // The largest generated key is written in full.
    let mut given = error(ErrorName::Error, None, &[]);
    let n = 9_007_199_254_740_992.0;
    assert_eq!(
        inject(&mut given, NodeId(0), &["message"], n),
        Ok(Injected::Dropped)
    );
    let expected = error(ErrorName::Error, Some("9007199254740992"), &[]);
    assert_eq!(given.encode(), expected.encode());
}

#[test]
fn an_error_name_becomes_error() {
    for tail in [&["name"][..], &["name", "a"], &["name", "a", "b"]] {
        check_bytes(
            error(ErrorName::RangeError, Some("m"), &[]),
            tail,
            Injected::Dropped,
            &error(ErrorName::Error, Some("m"), &[]),
        );
    }
}

#[test]
fn a_new_error_property_takes_the_serializers_place() {
    for (given, new, at) in [
        (&["errors", "z"][..], "cause", 0),
        (&["cause", "z"], "errors", 1),
        (&["z"], "errors", 0),
        (&["cause", "errors"], "id", 2),
    ] {
        let mut extra: Vec<(&str, u8, f64)> = given.iter().map(|&name| (name, 5, 1.0)).collect();
        let record = error(ErrorName::Error, None, &extra);
        extra.insert(at, (new, 7, 7.0));
        check(
            record,
            &[new],
            Injected::Kept,
            &error(ErrorName::Error, None, &extra),
        );
    }
}

#[test]
fn an_error_property_is_filled_in_place_or_made_with_hops() {
    let make = |v: V, bits: u8| {
        record(|_, pool| Node::Error {
            name: ErrorName::Error,
            message: None,
            extra: vec![(pool.str("id"), bits, v), (pool.str("z"), 5, number(1.0))],
        })
    };
    check_bytes(
        make(Value::Undefined, 1),
        &["id"],
        Injected::Kept,
        &make(number(7.0), 7),
    );

    let mut given = error(ErrorName::Error, None, &[]);
    assert_eq!(
        inject(&mut given, NodeId(0), &["cause", "x", "y"], 7.0),
        Ok(Injected::Kept)
    );
    let Some(Node::Error { extra, .. }) = given.node(NodeId(0)) else {
        panic!("not an Error");
    };
    assert_eq!((extra.len(), extra[0].1), (1, 7));
    let hop = node_id_of(&extra[0].2);
    let inner = node_id_of(&given.properties(hop).unwrap()[0].1);
    assert_eq!(
        given.properties(inner).unwrap()[0].1,
        Value::Number(Num::new(7.0))
    );
}

#[test]
fn a_node_without_properties_keeps_nothing() {
    let nodes: [Make; 7] = [
        |_| Node::Date(Num::new(0.0)),
        |_| Node::Boolean(true),
        |pool| Node::String(pool.str("ab")),
        |_| Node::Map {
            entries: Vec::new(),
        },
        |_| Node::Set {
            entries: Vec::new(),
        },
        |_| Node::ArrayBuffer { bytes: vec![1] },
        |pool| Node::Platform {
            interface: pool.str("Blob"),
            fields: Vec::new(),
        },
    ];
    for node in nodes {
        for tail in [&["x"][..], &["x", "y"], &["x", "y", "z"]] {
            check_bytes(
                record(|_, pool| node(pool)),
                tail,
                Injected::Dropped,
                &record(|_, pool| node(pool)),
            );
        }
    }
}

#[test]
fn an_occupied_property_leaves_the_bytes() {
    let one = || ("id", number(1.0));
    refused(object(vec![one()]), NodeId(0), &["id"]);
    refused(object(vec![one()]), NodeId(0), &["id", "x"]);
    refused(array(vec![one()]), NodeId(0), &["id"]);
    refused(
        error(ErrorName::Error, Some("m"), &[]),
        NodeId(0),
        &["message"],
    );
    refused(
        error(ErrorName::Error, None, &[("id", 7, 1.0)]),
        NodeId(0),
        &["id"],
    );
    refused(object(Vec::new()), NodeId(0), &[]);
    refused(object(Vec::new()), NodeId(9), &["x"]);
}

/// The holder is not the last node and two properties name it: its run moves to
/// the end of the properties, and grows there the next time.
#[test]
fn a_shared_node_among_others_takes_the_property() {
    let make = |inner: &[&str]| {
        record(|builder, pool| {
            let shared = builder.reserve().unwrap();
            let id = shared.id();
            let props = inner.iter().map(|&name| (name, number(7.0))).collect();
            let node = object_of(builder, pool, props);
            builder.fill(shared, node);
            let other = fill_node(
                builder,
                Node::Set {
                    entries: Vec::new(),
                },
            );
            let props = vec![("p", Value::Node(id)), ("q", Value::Node(id)), ("s", other)];
            object_of(builder, pool, props)
        })
    };
    let mut given = make(&["a", "b"]);
    let shared = node_id_of(&given.properties(NodeId(0)).unwrap()[0].1);
    assert_eq!(inject(&mut given, shared, &["id"], 7.0), Ok(Injected::Kept));
    assert_eq!(dump_table(&given), dump_table(&make(&["a", "b", "id"])));

    let slots = given.props.len();
    assert_eq!(inject(&mut given, shared, &["c"], 7.0), Ok(Injected::Kept));
    assert_eq!(given.props.len(), slots + 1);
    assert_eq!(
        dump_table(&given),
        dump_table(&make(&["a", "b", "id", "c"]))
    );
}
