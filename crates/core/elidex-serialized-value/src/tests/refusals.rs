//! The rules of the validation.

use super::*;

/// Asserts that both `check` and `into_table` refuse the record.
fn refused(make: impl Fn(&mut Pool) -> Record, rule: Invalid) {
    let mut pool = Pool::new();
    let record = make(&mut pool);
    assert_eq!(record.check(|h| pool.text(h)), Err(rule));
    let mut pool = Pool::new();
    let record = make(&mut pool);
    assert_eq!(pool.table(record).err(), Some(rule));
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
    let mut table = crate::value::Strings::default();
    for string in strings {
        table.push(string.encode_utf16());
    }
    SerializedValue {
        root,
        strings: table,
        nodes: Vec::new(),
        props: Vec::new(),
        values: Vec::new(),
    }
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

/// Up to 64 marks and above are kept by different means.
#[test]
fn each_name_and_node_is_marked_in_short_and_long_tables() {
    for count in [64_u32, 65, 66] {
        // An Array of `named` strings of a table of `count`.
        let of_strings = |named: std::ops::Range<u32>| {
            let texts: Vec<_> = (0..count).map(|i| format!("s{i}")).collect();
            let texts: Vec<_> = texts.iter().map(String::as_str).collect();
            let mut record = table_record(Value::Node(NodeId(0)), &texts);
            record.values = named.map(|i| Value::String(StrId(i))).collect();
            record.nodes.push(whole_array(record.values.len()));
            validate_table(&record)
        };
        assert_eq!(of_strings(0..count), Ok(()));
        assert_eq!(of_strings(0..count - 1), Err(Invalid::UnusedString));
        assert_eq!(of_strings(0..count + 1), Err(Invalid::StringRange));

        // An Array of `named` nodes of `count`, itself the first.
        let of_nodes = |named: std::ops::Range<u32>| {
            let mut record = table_record(Value::Node(NodeId(0)), &[]);
            record.values = named.map(|i| Value::Node(NodeId(i))).collect();
            record.nodes.push(whole_array(record.values.len()));
            record.nodes.extend((1..count).map(|_| Node::Boolean(true)));
            validate_table(&record)
        };
        assert_eq!(of_nodes(0..count), Ok(()));
        assert_eq!(of_nodes(0..count - 1), Err(Invalid::Unreachable));
        assert_eq!(of_nodes(0..count + 1), Err(Invalid::NodeRange));
    }
}

/// An Array whose run is the first `len` of the record's `values`.
fn whole_array(len: usize) -> Node<StrId> {
    let len = u32::try_from(len).unwrap();
    Node::Array {
        length: len,
        run: crate::value::Run {
            start: 0,
            len,
            of: std::marker::PhantomData,
        },
        rest: Vec::new(),
        named: Vec::new(),
    }
}

#[test]
fn node_range_is_refused_in_each_place() {
    let past = || Value::Node(NodeId(1));
    let array = |run: Vec<V>, rest: Vec<(u32, V)>, named: Option<V>, pool: &mut Pool| {
        let mut builder = TestBuilder::new();
        let run = builder.open_elements(run.into_iter()).unwrap().close();
        let named = named.map(|value| (pool.str("a"), value));
        let root = fill_node(
            &mut builder,
            Node::Array {
                length: 2,
                run,
                rest,
                named: named.into_iter().collect(),
            },
        );
        builder.finish(root).unwrap()
    };
    refused(
        |p| array(vec![past()], Vec::new(), None, p),
        Invalid::NodeRange,
    );
    refused(
        |p| array(Vec::new(), vec![(1, past())], None, p),
        Invalid::NodeRange,
    );
    refused(
        |p| array(Vec::new(), Vec::new(), Some(past()), p),
        Invalid::NodeRange,
    );
    refused(
        |_| {
            one(Node::Map {
                entries: vec![(past(), Value::Null)],
            })
        },
        Invalid::NodeRange,
    );
}

/// Up to 8 names and above are compared by different means.
#[test]
fn repeated_name_is_refused_in_short_and_long_lists() {
    for count in [8, 9] {
        let object = move |repeat: bool, pool: &mut Pool| {
            let mut names: Vec<_> = (0..count).map(|i| pool.str(&format!("n{i}"))).collect();
            if repeat {
                names[count - 1] = names[0];
            }
            let mut builder = TestBuilder::new();
            let props = names.into_iter().map(|name| (name, Value::Null)).collect();
            let root = fill_object(&mut builder, props);
            builder.finish(root).unwrap()
        };
        refused(|p| object(true, p), Invalid::RepeatedName);
        accepted(|p| object(false, p));
    }
}
