//! Storing records: the generated key, the index keys read from a record, and
//! the values that cannot be read.

use elidex_serialized_value::{
    ElementKind, ErrorName, Node, Num, SerializedValue, Value, ViewKind,
};

use crate::cursor::{self, CursorDirection, IdbCursorState};
use crate::index::{self, index_count, index_get, index_get_key};
use crate::key_path::{could_inject, extract_key, KeyPath, KeyPathEval};
use crate::ops::{self, test_support};
use crate::test_record::{bytes, canonical, node_id, number, record, Pool, Text};
use crate::{
    BackendError, IdbBackend, IdbKey, RecordSource, RequestOperation, RequestResult, RetrievalKind,
};

fn k(n: i32) -> IdbKey {
    IdbKey::Number(f64::from(n))
}

/// A store `s` with a key generator and the in-line key path `path`, and an
/// index on each of `indexes`, named by its path.
fn generator(path: &str, indexes: &[&str]) -> IdbBackend {
    let b = IdbBackend::open_in_memory().unwrap();
    b.set_version("db", 1).unwrap();
    b.create_object_store("db", "s", Some(path), true).unwrap();
    for index in indexes {
        index::create_index(&b, "db", "s", index, index, false, false).unwrap();
    }
    b
}

/// The primary key that the index `index` has for `key`.
fn entry(b: &IdbBackend, index: &str, key: &IdbKey) -> Option<IdbKey> {
    index_get_key(b, "db", "s", index, key).unwrap()
}

fn entries(b: &IdbBackend, index: &str) -> u64 {
    index_count(b, "db", "s", index, None).unwrap()
}

/// Put the value that `make` builds with a generated key, and give what was
/// stored beside what `expected` builds.
fn put_generated(
    b: &IdbBackend,
    make: impl Fn(&mut Pool) -> Value<Text>,
    expected: impl Fn(&mut Pool) -> Value<Text>,
) {
    let key = test_support::put_value(b, "db", "s", None, built(make)).unwrap();
    assert_eq!(key, k(1));
    assert_eq!(
        test_support::stored(b, "db", "s", &key),
        Some(canonical(&built(expected)))
    );
}

fn built(make: impl Fn(&mut Pool) -> Value<Text>) -> SerializedValue {
    let mut pool = Pool::new();
    let root = make(&mut pool);
    pool.finish(root)
}

#[test]
fn a_generated_key_goes_through_missing_hops() {
    for (path, value, expected) in [
        ("id", r#"{"a":1}"#, r#"{"a":1,"id":1}"#),
        ("b.c", r#"{"a":1}"#, r#"{"a":1,"b":{"c":1}}"#),
        ("b.c.d", r#"{"a":1}"#, r#"{"a":1,"b":{"c":{"d":1}}}"#),
        ("x.id", r#"{"x":{},"z":"q"}"#, r#"{"x":{"id":1},"z":"q"}"#),
    ] {
        let b = generator(path, &[path]);
        put_generated(&b, |p| p.literal(value), |p| p.literal(expected));
        assert_eq!(entry(&b, path, &k(1)), Some(k(1)), "{path}");
    }
}

#[test]
fn an_undefined_property_takes_the_key_in_its_place() {
    let b = generator("id", &[]);
    put_generated(
        &b,
        |p| {
            let z = p.string("q");
            p.object(vec![("id", Value::Undefined), ("z", z)])
        },
        |p| {
            let z = p.string("q");
            p.object(vec![("id", number(1.0)), ("z", z)])
        },
    );
}

#[test]
fn an_array_takes_the_key_as_a_named_property() {
    let b = generator("id", &["id"]);
    put_generated(
        &b,
        |p| p.array(1, vec![number(7.0)], vec![], vec![]),
        |p| p.array(1, vec![number(7.0)], vec![], vec![("id", number(1.0))]),
    );
    assert_eq!(entry(&b, "id", &k(1)), Some(k(1)));
}

fn error(
    pool: &mut Pool,
    name: ErrorName,
    message: Option<&str>,
    extra: Vec<(&str, u8, Value<Text>)>,
) -> Value<Text> {
    let message = message.map(|m| pool.text(m));
    let extra = extra
        .into_iter()
        .map(|(name, bits, value)| (pool.text(name), bits, value))
        .collect();
    pool.node(Node::Error {
        name,
        message,
        extra,
    })
}

#[test]
fn an_errors_message_takes_the_key_as_a_string_and_the_index_the_number() {
    let b = generator("message", &["message"]);
    put_generated(
        &b,
        |p| error(p, ErrorName::TypeError, None, vec![]),
        |p| error(p, ErrorName::TypeError, Some("1"), vec![]),
    );
    assert_eq!(entry(&b, "message", &k(1)), Some(k(1)));
    assert_eq!(entry(&b, "message", &IdbKey::string("1")), None);
}

#[test]
fn an_errors_name_is_not_kept_and_the_index_takes_the_number() {
    let b = generator("name", &["name"]);
    put_generated(
        &b,
        |p| error(p, ErrorName::TypeError, Some("m"), vec![]),
        |p| error(p, ErrorName::Error, Some("m"), vec![]),
    );
    assert_eq!(entry(&b, "name", &k(1)), Some(k(1)));
}

#[test]
fn an_errors_cause_takes_its_place_with_the_data_attributes() {
    let b = generator("cause.x", &["cause.x"]);
    put_generated(
        &b,
        |p| error(p, ErrorName::Error, None, vec![("z", 1, number(5.0))]),
        // The Error is numbered before its cause, as the serializer numbers them.
        |p| {
            p.parent(|p| {
                let cause = p.object(vec![("x", number(1.0))]);
                let extra = vec![
                    (p.text("cause"), 0b111, cause),
                    (p.text("z"), 1, number(5.0)),
                ];
                Node::Error {
                    name: ErrorName::Error,
                    message: None,
                    extra,
                }
            })
        },
    );
    assert_eq!(entry(&b, "cause.x", &k(1)), Some(k(1)));
}

#[test]
fn a_hop_under_an_errors_message_has_no_entry_at_the_message() {
    let b = generator("message.x", &["message", "message.x"]);
    put_generated(
        &b,
        |p| error(p, ErrorName::Error, None, vec![]),
        |p| error(p, ErrorName::Error, Some("[object Object]"), vec![]),
    );
    assert_eq!(entries(&b, "message"), 0);
    assert_eq!(entry(&b, "message.x", &k(1)), Some(k(1)));
}

fn date_holder(p: &mut Pool) -> Value<Text> {
    let d = p.node(Node::Date(Num::new(0.0)));
    p.object(vec![("d", d)])
}

#[test]
fn a_date_drops_the_key_and_the_index_has_it() {
    let b = generator("d.x.y", &["d.x.y", "d.x"]);
    put_generated(&b, date_holder, date_holder);
    assert_eq!(entry(&b, "d.x.y", &k(1)), Some(k(1)));
    assert_eq!(entries(&b, "d.x"), 0);
}

#[test]
fn a_wrapper_a_map_and_a_buffer_drop_the_key() {
    let holders: [fn(&mut Pool) -> Node<Text>; 3] = [
        |_| Node::Boolean(true),
        |_| Node::Map {
            entries: Vec::new(),
        },
        |_| Node::ArrayBuffer { bytes: vec![1] },
    ];
    for holder in holders {
        let b = generator("w.id", &["w.id"]);
        let make = |p: &mut Pool| {
            let node = holder(p);
            let w = p.node(node);
            p.object(vec![("w", w)])
        };
        put_generated(&b, make, make);
        assert_eq!(entry(&b, "w.id", &k(1)), Some(k(1)));
    }
}

#[test]
fn one_string_wrapper_under_two_paths_holds_the_key_for_both() {
    let b = generator("a.id", &["b.id", "b.length"]);
    let make = |p: &mut Pool| {
        let text = p.text("ab");
        let w = p.node(Node::String(text));
        let id = node_id(&w);
        p.object(vec![("a", w), ("b", Value::Node(id))])
    };
    put_generated(&b, make, make);
    assert_eq!(entry(&b, "b.id", &k(1)), Some(k(1)));
    assert_eq!(entry(&b, "b.length", &k(2)), Some(k(1)));
}

#[test]
fn a_violated_unique_index_stores_nothing_and_keeps_the_generator() {
    for path in ["id", "d.id"] {
        let b = generator(path, &[]);
        index::create_index(&b, "db", "s", "u", "u", true, false).unwrap();
        let value = |u: &str| {
            let mut p = Pool::new();
            let d = p.node(Node::Date(Num::new(0.0)));
            let u = p.string(u);
            let root = p.object(vec![("d", d), ("u", u)]);
            p.finish(root)
        };
        let put = |u| test_support::put_value(&b, "db", "s", None, value(u));
        assert_eq!(put("x").unwrap(), k(1));
        assert!(matches!(put("x"), Err(BackendError::ConstraintError(_))));
        assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 1);
        assert_eq!(put("y").unwrap(), k(2));
    }
}

fn path(p: &str) -> KeyPath {
    KeyPath::String(p.to_owned())
}

/// A record with one node of each kind that a key path reads.
fn kinds() -> SerializedValue {
    let mut p = Pool::new();
    let date = p.node(Node::Date(Num::new(5.0)));
    let invalid = p.node(Node::Date(Num::new(f64::NAN)));
    let buffer = p.node(Node::ArrayBuffer {
        bytes: vec![1, 2, 3, 4],
    });
    let view = p.node(Node::View {
        kind: ViewKind::TypedArray(ElementKind::Uint8),
        buffer: node_id(&buffer),
        byte_offset: 1,
        byte_length: 2,
    });
    let text = p.text("ab");
    let wrapper = p.node(Node::String(text));
    let source = p.text("a");
    let flags = p.text("");
    let regexp = p.node(Node::RegExp { source, flags });
    let cause = number(9.0);
    let error = error(
        &mut p,
        ErrorName::Error,
        Some("m"),
        vec![("cause", 7, cause)],
    );
    let blob = p.blob(&[1, 2, 3], "text/plain");
    let named_blob = p.blob_with_a_name_and_a_time();
    let file = p.file(&[1, 2], "a/b", "f.txt", 7.0);
    let sparse = p.array(
        5,
        vec![number(1.0)],
        vec![
            (2, Value::Boolean(true)),
            (3, number(1.0)),
            (4, number(2.0)),
        ],
        vec![("n", number(3.0))],
    );
    let root = p.object(vec![
        ("date", date),
        ("invalid", invalid),
        ("buffer", buffer),
        ("view", view),
        ("infinity", number(f64::INFINITY)),
        ("wrapper", wrapper),
        ("regexp", regexp),
        ("error", error),
        ("blob", blob),
        ("named_blob", named_blob),
        ("file", file),
        ("sparse", sparse),
    ]);
    p.finish(root)
}

#[test]
fn a_key_path_reads_each_kind_of_node() {
    use KeyPathEval::{Failure, Invalid, Key};
    let record = kinds();
    for (p, expected) in [
        ("date", Key(IdbKey::Date(5.0))),
        ("invalid", Invalid),
        ("buffer", Key(IdbKey::Binary(vec![1, 2, 3, 4]))),
        ("view", Key(IdbKey::Binary(vec![2, 3]))),
        ("infinity", Key(IdbKey::Number(f64::INFINITY))),
        ("wrapper", Invalid),
        ("wrapper.length", Key(k(2))),
        ("regexp.lastIndex", Key(k(0))),
        ("regexp.source", Failure),
        ("error.message", Key(IdbKey::string("m"))),
        ("error.message.length", Key(k(1))),
        ("error.cause", Key(k(9))),
        ("error.name", Failure),
        ("blob.size", Key(k(3))),
        ("blob.type", Key(IdbKey::string("text/plain"))),
        ("blob.type.length", Key(k(10))),
        ("blob.size.x", Failure),
        ("blob.bytes", Failure),
        ("blob.name", Failure),
        ("blob.lastModified", Failure),
        ("named_blob.type", Key(IdbKey::string("a/b"))),
        ("named_blob.name", Failure),
        ("named_blob.lastModified", Failure),
        ("file", Invalid),
        ("file.size", Key(k(2))),
        ("file.type", Key(IdbKey::string("a/b"))),
        ("file.name", Key(IdbKey::string("f.txt"))),
        ("file.name.length", Key(k(5))),
        ("file.lastModified", Key(k(7))),
        ("file.lastModified.x", Failure),
        ("file.bytes", Failure),
        ("sparse", Invalid),
        ("sparse.length", Key(k(5))),
        ("sparse.n", Key(k(3))),
    ] {
        let got = extract_key(&record, &path(p), false);
        assert_eq!(got, expected, "{p}");
    }
    // multiEntry: the hole, the entry that is no key and the repeat are left out.
    let got = extract_key(&record, &path("sparse"), true);
    assert_eq!(got, Key(IdbKey::Array(vec![k(1), k(2)])));
}

#[test]
fn a_multi_entry_array_costs_its_entries_and_not_its_length() {
    let mut p = Pool::new();
    let root = p.array(
        u32::MAX,
        vec![number(1.0)],
        vec![(u32::MAX - 1, number(2.0))],
        vec![],
    );
    let record = p.finish(root);
    let got = extract_key(&record, &path(""), true);
    assert_eq!(got, KeyPathEval::Key(IdbKey::Array(vec![k(1), k(2)])));
}

#[test]
fn a_key_path_reads_own_properties_only() {
    for (value, p, expected) in [
        (r#"{"length":9}"#, "length", KeyPathEval::Key(k(9))),
        (r"{}", "toString", KeyPathEval::Failure),
    ] {
        let record = record(value);
        let got = extract_key(&record, &path(p), false);
        assert_eq!(got, expected, "{value} / {p}");
    }
}

#[test]
fn no_key_is_injected_under_undefined_or_under_a_derived_property() {
    let under_undefined = built(|p| p.object(vec![("a", Value::Undefined)]));
    let under_length = built(|p| {
        let text = p.text("x");
        let wrapper = p.node(Node::String(text));
        p.object(vec![("a", wrapper)])
    });
    for (record, p) in [(under_undefined, "a.b"), (under_length, "a.length.b")] {
        assert!(!could_inject(&record, p), "{p}");
    }
}

#[test]
fn an_array_found_twice_in_a_record_makes_no_index_key() {
    let b = generator("id", &["x"]);
    let mut p = Pool::new();
    let a = p.array(1, vec![number(1.0)], vec![], vec![]);
    let again = Value::Node(node_id(&a));
    let x = p.array(2, vec![a, again], vec![], vec![]);
    let root = p.object(vec![("x", x)]);
    test_support::put_value(&b, "db", "s", None, p.finish(root)).unwrap();
    assert_eq!(entries(&b, "x"), 0);
}

#[test]
fn a_blob_has_no_entry_past_its_size() {
    let b = generator("size.x", &["size", "type", "size.x"]);
    let make = |p: &mut Pool| p.blob(&[1, 2, 3], "text/plain");
    put_generated(&b, make, make);
    assert_eq!(entry(&b, "size", &k(3)), Some(k(1)));
    assert_eq!(entry(&b, "type", &IdbKey::string("text/plain")), Some(k(1)));
    assert_eq!(entries(&b, "size.x"), 0);
}

#[test]
fn the_cursors_entry_gives_its_value_up_once() {
    let b = generator("id", &[]);
    test_support::put(&b, "db", "s", None, "{}").unwrap();
    let mut cur = IdbCursorState::new(store(), None, CursorDirection::Next, false);
    cur.position_first(&b).unwrap();
    let value = cur.take_value().unwrap();
    assert_eq!(canonical(&value), bytes(r#"{"id":1}"#));
    assert!(cur.take_value().is_none());
    assert!(cur.current().is_some());
}

fn store() -> RecordSource {
    RecordSource::ObjectStore {
        db_name: "db".into(),
        store_name: "s".into(),
    }
}

fn by_t() -> RecordSource {
    RecordSource::Index {
        db_name: "db".into(),
        store_name: "s".into(),
        index_name: "t".into(),
    }
}

/// Records 1 and 2 with the index `t`; the value of record 2 is `column`.
fn unreadable(column: &str) -> IdbBackend {
    let b = generator("id", &["t"]);
    for _ in 0..2 {
        test_support::put(&b, "db", "s", None, r#"{"t":1}"#).unwrap();
    }
    let table = b.data_table("db", "s");
    let sql = format!("UPDATE [{table}] SET value = {column} WHERE key_data = ?1");
    assert_eq!(b.conn().execute(&sql, [k(2).serialize()]).unwrap(), 1);
    b
}

fn is_not_readable<T>(result: Result<T, BackendError>) -> bool {
    matches!(result, Err(e @ BackendError::NotReadable(_)) if e.dom_exception_name() == "NotReadableError")
}

/// Bytes that are no record, and a column that is no BLOB.
const UNREADABLE: [&str; 2] = ["X'00'", "'{}'"];

#[test]
fn a_value_that_cannot_be_read_is_not_readable() {
    for column in UNREADABLE {
        let b = unreadable(column);
        assert!(is_not_readable(ops::get(&b, "db", "s", &k(2))), "{column}");

        // `get` on the index, whose first record for the key is record 2.
        ops::delete(&b, "db", "s", &crate::KeyQuery::Key(k(1))).unwrap();
        assert!(is_not_readable(index_get(&b, "db", "s", "t", &k(1))));

        for source in [store(), by_t()] {
            let b = unreadable(column);
            for kind in [RetrievalKind::Value, RetrievalKind::Record] {
                let all = RequestOperation::GetAll {
                    source: source.clone(),
                    kind,
                    range: None,
                    direction: CursorDirection::Next,
                    count: None,
                };
                assert!(is_not_readable(all.execute(&b, None)), "{column}");
            }
            let mut cur = IdbCursorState::new(source.clone(), None, CursorDirection::Next, false);
            cur.position_first(&b).unwrap();
            assert!(is_not_readable(cursor::continue_cursor(&b, &mut cur, None)));
        }

        let b = unreadable(column);
        let made = index::create_index(&b, "db", "s", "u", "t", false, false);
        assert!(is_not_readable(made), "{column}");
        assert_eq!(b.list_index_names("db", "s").unwrap(), ["t"]);
    }
}

#[test]
fn reads_of_keys_do_not_read_the_value() {
    for column in UNREADABLE {
        let b = unreadable(column);
        assert_eq!(ops::get_key(&b, "db", "s", &k(2)).unwrap(), Some(k(2)));
        assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 2);
        assert_eq!(entries(&b, "t"), 2);
        assert!(entry(&b, "t", &k(1)).is_some());
        for source in [store(), by_t()] {
            let all = RequestOperation::GetAll {
                source: source.clone(),
                kind: RetrievalKind::Key,
                range: None,
                direction: CursorDirection::Next,
                count: None,
            };
            let Ok(RequestResult::Keys(keys)) = all.execute(&b, None) else {
                panic!("{column}");
            };
            assert_eq!(keys, [k(1), k(2)]);
            let mut cur = IdbCursorState::new(source, None, CursorDirection::Next, true);
            cur.position_first(&b).unwrap();
            cursor::continue_cursor(&b, &mut cur, None).unwrap();
            assert_eq!(cur.current().unwrap().primary_key, k(2));
        }
    }
}

/// An index entry whose record is gone, which only a damaged file has: no read
/// of a value skips it or gives the value of the next entry.
#[test]
fn an_entry_without_a_record_is_not_readable() {
    let b = generator("id", &["t"]);
    for _ in 0..2 {
        test_support::put(&b, "db", "s", None, r#"{"t":1}"#).unwrap();
    }
    let table = b.data_table("db", "s");
    let sql = format!("DELETE FROM [{table}] WHERE key_data = ?1");
    assert_eq!(b.conn().execute(&sql, [k(1).serialize()]).unwrap(), 1);

    assert!(is_not_readable(index_get(&b, "db", "s", "t", &k(1))));
    for direction in [CursorDirection::Next, CursorDirection::NextUnique] {
        for kind in [RetrievalKind::Value, RetrievalKind::Record] {
            let all = RequestOperation::GetAll {
                source: by_t(),
                kind,
                range: None,
                direction,
                count: None,
            };
            assert!(is_not_readable(all.execute(&b, None)), "{direction:?}");
        }
        let mut cur = IdbCursorState::new(by_t(), None, direction, false);
        assert!(is_not_readable(cur.position_first(&b)), "{direction:?}");
    }
    let mut cur = IdbCursorState::new(by_t(), None, CursorDirection::Next, false);
    let got = cursor::continue_primary_key(&b, &mut cur, &k(1), &k(1));
    assert!(is_not_readable(got));
}

/// A step that reads no value, and a statement that is not prepared.
#[test]
fn another_failure_of_a_statement_is_an_unknown_error() {
    fn is_unknown<T>(result: Result<T, BackendError>) -> bool {
        matches!(result, Err(e) if e.dom_exception_name() == "UnknownError")
    }
    let b = generator("id", &["t"]);
    let table = b.data_table("db", "s");
    test_support::put(&b, "db", "s", None, r#"{"t":1}"#).unwrap();
    b.conn()
        .execute_batch(&format!(
            "ALTER TABLE [{table}] RENAME TO moved; \
             CREATE VIEW [{table}] AS \
             SELECT abs(-9223372036854775808) AS key_data, value FROM moved"
        ))
        .unwrap();
    assert!(is_unknown(ops::get_key(&b, "db", "s", &k(1))));
    let mut cur = IdbCursorState::new(store(), None, CursorDirection::Next, true);
    assert!(is_unknown(cur.position_first(&b)));

    b.conn()
        .execute_batch(&format!("DROP VIEW [{table}]"))
        .unwrap();
    assert!(is_unknown(ops::get(&b, "db", "s", &k(1))));
    assert!(is_unknown(index_get(&b, "db", "s", "t", &k(1))));
}

/// Records 1 and 2 with the index `t`, whose data table is a view: a step that
/// reads a value fails.
fn failing_step() -> IdbBackend {
    let b = generator("id", &["t"]);
    for _ in 0..2 {
        test_support::put(&b, "db", "s", None, r#"{"t":1}"#).unwrap();
    }
    let table = b.data_table("db", "s");
    b.conn()
        .execute_batch(&format!(
            "ALTER TABLE [{table}] RENAME TO moved; \
             CREATE VIEW [{table}] AS \
             SELECT key_data, abs(-9223372036854775808) AS value FROM moved"
        ))
        .unwrap();
    b
}

#[test]
fn a_step_that_fails_to_read_a_value_is_not_readable() {
    let b = failing_step();
    let mut wrong = Vec::new();
    let mut check = |row: &str, held: bool| {
        if !held {
            wrong.push(row.to_owned());
        }
    };
    check("get", is_not_readable(ops::get(&b, "db", "s", &k(2))));
    check(
        "index get",
        is_not_readable(index_get(&b, "db", "s", "t", &k(1))),
    );
    for source in [store(), by_t()] {
        for kind in [RetrievalKind::Value, RetrievalKind::Record] {
            let all = RequestOperation::GetAll {
                source: source.clone(),
                kind,
                range: None,
                direction: CursorDirection::Next,
                count: None,
            };
            check(
                &format!("{kind:?} of {source:?}"),
                is_not_readable(all.execute(&b, None)),
            );
        }
        let mut cur = IdbCursorState::new(source.clone(), None, CursorDirection::Next, false);
        check(
            &format!("cursor of {source:?}"),
            is_not_readable(cur.position_first(&b)),
        );
    }
    let made = index::create_index(&b, "db", "s", "u", "t", false, false);
    check("createIndex", is_not_readable(made));
    assert!(wrong.is_empty(), "{wrong:#?}");

    // Reads of keys do not read the value.
    assert_eq!(ops::get_key(&b, "db", "s", &k(2)).unwrap(), Some(k(2)));
    assert_eq!(ops::count(&b, "db", "s", None).unwrap(), 2);
    for source in [store(), by_t()] {
        let all = RequestOperation::GetAll {
            source: source.clone(),
            kind: RetrievalKind::Key,
            range: None,
            direction: CursorDirection::Next,
            count: None,
        };
        let Ok(RequestResult::Keys(keys)) = all.execute(&b, None) else {
            panic!("{source:?}");
        };
        assert_eq!(keys, [k(1), k(2)]);
        let mut cur = IdbCursorState::new(source, None, CursorDirection::Next, true);
        cur.position_first(&b).unwrap();
        cursor::continue_cursor(&b, &mut cur, None).unwrap();
        assert_eq!(cur.current().unwrap().primary_key, k(2));
    }
}

#[test]
fn a_record_is_stored_as_its_bytes() {
    let b = generator("id", &[]);
    test_support::put(&b, "db", "s", None, r#"{"a":"x"}"#).unwrap();
    let table = b.data_table("db", "s");
    let stored: Vec<u8> = b
        .conn()
        .query_row(&format!("SELECT value FROM [{table}]"), [], |row| {
            row.get(0)
        })
        .unwrap();
    let decoded = SerializedValue::decode(&stored).unwrap();
    assert_eq!(
        canonical(&decoded),
        canonical(&record(r#"{"a":"x","id":1}"#))
    );
}
