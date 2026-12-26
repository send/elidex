//! The byte format and what the decoder refuses.

use super::*;

fn string_table(strings: &[&[u16]]) -> crate::value::Strings {
    let mut table = crate::value::Strings::default();
    for string in strings {
        table.push(string.iter().copied());
    }
    table
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// A string-table record as given, validated or not.
fn table(root: Value<StrId>, strings: &[&str], nodes: Vec<Node<StrId>>) -> SerializedValue {
    SerializedValue {
        root,
        strings: {
            let strings: Vec<_> = strings.iter().map(|s| units(s)).collect();
            string_table(&strings.iter().map(Vec::as_slice).collect::<Vec<_>>())
        },
        nodes,
        props: Vec::new(),
        values: Vec::new(),
    }
}

fn root_node(nodes: Vec<Node<StrId>>, strings: &[&str]) -> SerializedValue {
    table(Value::Node(NodeId(0)), strings, nodes)
}

fn run<T>(start: u32, len: u32) -> crate::value::Run<T> {
    crate::value::Run {
        start,
        len,
        of: std::marker::PhantomData,
    }
}

fn at(n: u32) -> Value<StrId> {
    Value::Node(NodeId(n))
}

/// A record with a node of every kind and a value of every tag.
fn every_kind() -> SerializedValue {
    let (a, odd, empty) = (StrId(0), StrId(1), StrId(2));
    let bigint = |negative, magnitude: &[u8]| Box::new(BigInt::new(negative, magnitude.to_vec()));
    let one_point = || Num::new(1.0);
    let view = |kind, byte_offset| Node::View {
        kind,
        buffer: NodeId(0),
        byte_offset,
        byte_length: 2,
    };
    let nodes = vec![
        Node::ArrayBuffer {
            bytes: vec![1, 2, 3, 4],
        },
        Node::Object { run: run(0, 3) },
        Node::Array {
            length: 300,
            run: run(0, 2),
            rest: vec![(200, Value::BigInt(bigint(false, &[5])))],
            named: vec![(a, Value::BigInt(bigint(true, &[1, 2])))],
        },
        Node::Boolean(false),
        Node::Boolean(true),
        Node::Number(one_point()),
        Node::BigInt(bigint(false, &[])),
        Node::BigInt(bigint(true, &[9])),
        Node::String(odd),
        Node::Date(one_point()),
        Node::RegExp {
            source: a,
            flags: empty,
        },
        view(ViewKind::DataView, 1),
        view(ViewKind::TypedArray(ElementKind::Uint16), 2),
        Node::Map {
            entries: vec![(Value::String(a), at(1))],
        },
        Node::Set {
            entries: (1..14).chain(15..18).map(at).collect(),
        },
        Node::Error {
            name: ErrorName::TypeError,
            message: Some(a),
            extra: vec![(odd, 5, at(0))],
        },
        Node::Error {
            name: ErrorName::Error,
            message: None,
            extra: Vec::new(),
        },
        Node::Platform {
            interface: empty,
            fields: vec![
                (a, Field::Value(Value::Number(one_point()))),
                (odd, Field::Bytes(Arc::from([7_u8]))),
                (empty, Field::Secret(Box::from([8_u8, 9]))),
            ],
        },
    ];
    SerializedValue {
        root: at(14),
        strings: string_table(&[&[0x61], &[0xd800, 0x62], &[]]),
        nodes,
        props: vec![
            (a, Value::Undefined),
            (odd, Value::Null),
            (empty, Value::Boolean(false)),
        ],
        values: vec![Value::Boolean(true), Value::Number(one_point())],
    }
}

/// Version 1 of the format. A change here is a change of the format.
#[test]
#[allow(clippy::too_many_lines)] // the whole format in one place
fn every_kind_has_fixed_bytes() {
    // 1.0 as eight little-endian bytes.
    const ONE: [u8; 8] = [0, 0, 0, 0, 0, 0, 0xf0, 0x3f];
    let parts: &[&[u8]] = &[
        &[1],
        // Three strings.
        &[3, 1, 0x61, 0, 2, 0, 0xd8, 0x62, 0, 0],
        // The node count and the root.
        &[18, 8, 14],
        &[10, 4, 1, 2, 3, 4],
        &[0, 3, 0, 0, 1, 1, 2, 2],
        // Array of length 300: the run, `rest` at 200, `named`.
        &[1, 0xac, 0x02, 2, 3, 4],
        &ONE,
        &[1, 0xc8, 0x01, 5, 1, 5, 1, 0, 6, 2, 1, 2],
        &[2, 3, 4],
        &ONE,
        &[5, 0, 6, 1, 9, 7, 1, 8],
        &ONE,
        &[9, 0, 2],
        &[11, 0, 0, 1, 2],
        &[11, 5, 0, 2, 2],
        &[12, 1, 7, 0, 8, 1],
        &[13, 16, 8, 1, 8, 2, 8, 3, 8, 4, 8, 5, 8, 6, 8, 7, 8, 8],
        &[8, 9, 8, 10, 8, 11, 8, 12, 8, 13, 8, 15, 8, 16, 8, 17],
        &[14, 5, 1, 0, 1, 1, 5, 8, 0],
        &[14, 0, 0, 0],
        &[15, 2, 3, 0, 4],
        &ONE,
        &[1, 9, 1, 7, 2, 10, 2, 8, 9],
    ];
    let bytes = parts.concat();
    let record = every_kind();
    assert_eq!(record.encode(), bytes);
    let decoded = SerializedValue::decode(&bytes).unwrap();
    assert_eq!(dump_table(&decoded), dump_table(&record));
    assert_eq!(decoded.encode(), bytes);
    for end in 0..bytes.len() {
        assert_eq!(
            SerializedValue::decode(&bytes[..end]).err(),
            Some(DecodeError::Truncated)
        );
    }
}

fn invalid(record: &SerializedValue, rule: Invalid) {
    assert_eq!(
        SerializedValue::decode(&record.encode()).err(),
        Some(DecodeError::Invalid(rule))
    );
}

fn array_node(length: u32, rest: &[u32], named: Vec<(StrId, Value<StrId>)>) -> Node<StrId> {
    Node::Array {
        length,
        run: run(0, 0),
        rest: rest.iter().map(|&i| (i, Value::Null)).collect(),
        named,
    }
}

fn error_node(extra: Vec<(StrId, u8, Value<StrId>)>) -> Node<StrId> {
    Node::Error {
        name: ErrorName::Error,
        message: None,
        extra,
    }
}

/// `RunRange` has no bytes: a run is written inside its node.
#[test]
#[allow(clippy::too_many_lines)] // one case per rule
fn each_rule_of_the_validation_refuses_bytes() {
    let buffer = || Node::ArrayBuffer { bytes: vec![0; 16] };
    invalid(&table(at(0), &[], Vec::new()), Invalid::NodeRange);
    invalid(
        &table(Value::Null, &[], vec![Node::Boolean(true)]),
        Invalid::Unreachable,
    );
    let longer = Node::Array {
        length: 0,
        run: run(0, 1),
        rest: Vec::new(),
        named: Vec::new(),
    };
    let mut long = root_node(vec![longer], &[]);
    long.values.push(Value::Null);
    invalid(&long, Invalid::RunLength);
    invalid(
        &root_node(vec![array_node(5, &[2, 1], Vec::new())], &[]),
        Invalid::RestOrder,
    );
    let twice = vec![(StrId(0), Value::Null), (StrId(0), Value::Null)];
    invalid(
        &root_node(vec![array_node(0, &[], twice)], &["a"]),
        Invalid::RepeatedName,
    );
    let named = vec![(StrId(0), Value::Null)];
    invalid(
        &root_node(vec![array_node(0, &[], named)], &["length"]),
        Invalid::ArrayName,
    );
    invalid(
        &root_node(
            vec![error_node(vec![(StrId(0), 0, Value::Null)])],
            &["name"],
        ),
        Invalid::ExtraName,
    );
    invalid(
        &root_node(vec![error_node(vec![(StrId(0), 8, Value::Null)])], &["a"]),
        Invalid::Attributes,
    );

    // A buffer and, as the root, a view of the node `of`.
    let viewed = |kind, of, byte_offset, byte_length| {
        let view = Node::View {
            kind,
            buffer: NodeId(of),
            byte_offset,
            byte_length,
        };
        table(at(1), &[], vec![buffer(), view])
    };
    let (data, words) = (
        ViewKind::DataView,
        ViewKind::TypedArray(ElementKind::Uint32),
    );
    let set = Node::Set {
        entries: Vec::new(),
    };
    let no_buffer = Node::View {
        kind: data,
        buffer: NodeId(0),
        byte_offset: 0,
        byte_length: 0,
    };
    invalid(
        &table(at(1), &[], vec![set, no_buffer]),
        Invalid::ViewBuffer,
    );
    invalid(&viewed(data, 2, 0, 0), Invalid::NodeRange);
    let higher = Node::View {
        kind: data,
        buffer: NodeId(1),
        byte_offset: 0,
        byte_length: 0,
    };
    invalid(&root_node(vec![higher, buffer()], &[]), Invalid::ViewBuffer);
    invalid(&viewed(data, 0, 16, 1), Invalid::ViewBounds);
    // The integers of a view take all of `u64`.
    invalid(&viewed(data, 0, u64::MAX, 1), Invalid::ViewBounds);
    invalid(&viewed(words, 0, 2, 4), Invalid::ViewAlign);
    invalid(&viewed(words, 0, 4, 6), Invalid::ViewAlign);
    for odd in [viewed(data, 0, 2, 4), viewed(data, 0, 4, 6)] {
        assert!(SerializedValue::decode(&odd.encode()).is_ok());
    }
    for time in [1.5, 1e300, -0.0] {
        invalid(
            &root_node(vec![Node::Date(Num::new(time))], &[]),
            Invalid::DateValue,
        );
    }
    invalid(
        &table(Value::String(StrId(1)), &["a"], Vec::new()),
        Invalid::StringRange,
    );
    invalid(
        &table(Value::Null, &["a"], Vec::new()),
        Invalid::UnusedString,
    );
    let both = Node::RegExp {
        source: StrId(0),
        flags: StrId(1),
    };
    invalid(&root_node(vec![both], &["a", "a"]), Invalid::RepeatedString);
}

/// The bytes of a record with no string, `nodes` nodes and the given rest.
fn body(nodes: u8, rest: &[u8]) -> Vec<u8> {
    [&[1, 0, nodes][..], rest].concat()
}

/// A root that is node 0, and that node.
fn node(bytes: &[u8]) -> Vec<u8> {
    body(1, &[&[8, 0][..], bytes].concat())
}

fn refuses(bytes: &[u8], error: DecodeError) {
    assert_eq!(
        SerializedValue::decode(bytes).err(),
        Some(error),
        "{bytes:?}"
    );
}

#[test]
#[allow(clippy::too_many_lines)] // one case per refusal
fn what_the_encoder_never_writes_is_refused() {
    use DecodeError::{NotMinimal, NotNormal, TooLarge, TrailingBytes, Truncated, UnknownTag};

    // 2^32 - 1, and 2^32, which is past a `u32` field.
    const MAX: [u8; 5] = [0xff, 0xff, 0xff, 0xff, 0x0f];
    const PAST: [u8; 5] = [0x80, 0x80, 0x80, 0x80, 0x10];
    let with = |head: &[u8], int: &[u8], tail: &[u8]| [head, int, tail].concat();

    assert!(SerializedValue::decode(&body(0, &[0])).is_ok());
    refuses(&[], Truncated);
    refuses(&body(0, &[0, 0]), TrailingBytes);
    for version in [0, 2, 0xff] {
        refuses(&[version, 0, 0, 0], DecodeError::UnknownVersion);
    }

    // The shortest entries that a count can stand for: two bytes for one of a Map, two for a
    // platform object's field.
    assert!(SerializedValue::decode(&node(&[12, 1, 0, 0])).is_ok());
    let fields = [1, 2, 1, 97, 0, 1, 98, 0, 1, 8, 0, 15, 0, 2, 0, 1, 1, 1];
    assert!(SerializedValue::decode(&fields).is_ok());

    // A count that the bytes left cannot hold, in each place.
    let huge = with(&[1], &MAX, &[0, 0, 0, 0]);
    assert_eq!(huge.len(), 10);
    refuses(&huge, Truncated);
    refuses(&with(&[1, 1], &MAX, &[0, 0, 0]), Truncated);
    refuses(&with(&[1, 0], &MAX, &[0, 0, 0]), Truncated);
    for head in [
        &[0][..],
        &[1, 0],
        &[1, 0, 0],
        &[1, 0, 0, 0],
        &[5],
        &[10],
        &[12],
        &[13],
        &[14, 0, 0],
        &[15, 0],
        &[15, 0, 1, 0, 9],
        &[15, 0, 1, 0, 10],
    ] {
        refuses(&node(&with(head, &MAX, &[0, 0, 0])), Truncated);
    }

    refuses(&body(0, &[9]), UnknownTag);
    refuses(&body(0, &[10]), UnknownTag);
    refuses(&body(0, &[0xff]), UnknownTag);
    refuses(&node(&[16]), UnknownTag);
    refuses(&node(&[11, 12, 0, 0, 0]), UnknownTag);
    refuses(&node(&[14, 7, 0, 0]), UnknownTag);
    refuses(&node(&[14, 0, 2, 0]), UnknownTag);
    refuses(&node(&[15, 0, 1, 0, 11]), UnknownTag);

    refuses(&[1, 0x80, 0, 0, 0], NotMinimal);
    refuses(&body(1, &[8, 0x80, 0, 13, 0]), NotMinimal);
    refuses(&node(&[13, 0x81, 0, 0]), NotMinimal);
    // Longer than any `u64`, and ending in a zero.
    refuses(&with(&[1], &[0x80; 12], &[0]), NotMinimal);

    // A string, a node id, an Array's length and an index of `rest`.
    refuses(&body(0, &with(&[7], &PAST, &[])), TooLarge);
    refuses(&body(0, &with(&[8], &PAST, &[])), TooLarge);
    refuses(&node(&with(&[1], &PAST, &[0, 0, 0])), TooLarge);
    refuses(&node(&with(&[1, 1, 0, 1], &PAST, &[0, 0])), TooLarge);
    // 2^64, in the ten bytes of a `u64` field and beyond.
    for length in [9, 10] {
        let mut past = vec![0x80; length];
        past.push(2);
        refuses(&node(&with(&[11, 0, 0], &past, &[0])), TooLarge);
    }

    let nan = |bits: u64| with(&[4], &bits.to_le_bytes(), &[]);
    assert!(SerializedValue::decode(&body(0, &nan(0x7ff8_0000_0000_0000))).is_ok());
    for bits in [
        0x7ff8_0000_0000_0001,
        0xfff8_0000_0000_0000,
        0x7ff0_0000_0000_0001,
    ] {
        refuses(&body(0, &nan(bits)), NotNormal);
        refuses(&node(&nan(bits)), NotNormal);
        refuses(&node(&with(&[8], &bits.to_le_bytes(), &[])), NotNormal);
    }
    // A zero byte at the most significant end, and a negative zero.
    for bigint in [&[5, 1, 0][..], &[5, 2, 1, 0], &[6, 2, 1, 0], &[6, 0]] {
        refuses(&body(0, bigint), NotNormal);
        refuses(&node(bigint), NotNormal);
    }
}
