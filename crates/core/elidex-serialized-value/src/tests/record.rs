//! What a record holds, through both conversions.

use super::*;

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
        Value::BigInt(pool.enter_bigint(true, &[1, 0])),
        Value::BigInt(pool.enter_bigint(true, &[0])),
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
        Node::BigInt(pool.enter_bigint(true, &[7])),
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
    let table = pool.table(finish_set(builder, members)).unwrap();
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

#[test]
fn an_error_of_enter_leaves_into_handles() {
    let mut pool = Pool::new();
    let record = one(Node::String(pool.str("a")));
    let table = pool.table(record).unwrap();
    let result = table.into_handles::<TestHandle, _>(|_| Err("full"), |_| Err("no BigInt"));
    assert_eq!(result.err(), Some("full"));

    let record = one(Node::BigInt(pool.enter_bigint(false, &[1])));
    let table = pool.table(record).unwrap();
    let result = table.into_handles::<TestHandle, _>(|_| Err("no string"), |_| Err("full"));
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
    let table = pool.table(record).unwrap();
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

/// An Array and a Map whose run, `rest`, `named` values and keys each hold the
/// only way to a node and the only use of their strings.
#[test]
fn a_node_and_its_strings_are_reached_through_each_place() {
    let mut pool = Pool::new();
    let mut builder = TestBuilder::new();
    let [in_run, in_rest, in_named, in_key] = ["run", "rest", "named", "key"].map(|place| {
        let name = pool.str(&format!("name under {place}"));
        let value = Value::String(pool.str(&format!("value under {place}")));
        fill_object(&mut builder, vec![(name, value)])
    });
    let run = builder
        .open_elements([in_run, Value::String(pool.str("in run"))].into_iter())
        .unwrap()
        .close();
    let array = fill_node(
        &mut builder,
        Node::Array {
            length: 5,
            run,
            rest: vec![(3, in_rest), (4, Value::String(pool.str("in rest")))],
            named: vec![
                (pool.str("to node"), in_named),
                (pool.str("to string"), Value::String(pool.str("in named"))),
            ],
        },
    );
    let map = fill_node(
        &mut builder,
        Node::Map {
            entries: vec![
                (in_key, Value::Null),
                (Value::String(pool.str("in key")), Value::Null),
            ],
        },
    );
    let table = round_trip(finish_set(builder, vec![array, map]), &pool);
    // A name and a value in each of four objects, four values, two names.
    assert_eq!(table.strings.len(), 14);
}

#[test]
fn each_element_kind_has_its_size() {
    for (kind, size) in [
        (ElementKind::Int8, 1),
        (ElementKind::Uint8, 1),
        (ElementKind::Uint8Clamped, 1),
        (ElementKind::Int16, 2),
        (ElementKind::Uint16, 2),
        (ElementKind::Int32, 4),
        (ElementKind::Uint32, 4),
        (ElementKind::Float32, 4),
        (ElementKind::Float64, 8),
        (ElementKind::BigInt64, 8),
        (ElementKind::BigUint64, 8),
    ] {
        assert_eq!(kind.bytes_per_element(), size, "{kind:?}");
    }
}
