//! The steps of `DOMException`, `DOMRect`, `DOMRectReadOnly` and `ImageData` (HTML
//! §2.7.1): what a clone has, and which fields the deserialization steps refuse.

#![cfg(feature = "engine")]

use std::sync::Arc;

use elidex_serialized_value::{ElementKind, Field, Node, NodeId, Num, Value, ViewKind};

use super::super::host::array_buffer::array_buffer_detach;
use super::super::host::serialized_value::structured_clone;
use super::super::host::serialized_value::test_seam::{
    clone_with, deserialize_nodes, deserialize_platform, platform_node,
};
use super::super::value::{JsValue, StringId, VmError};
use super::super::{Vm, VmInner};
use super::helpers::{arm_gc_at_alloc_in, armed_gc_fired};
use super::tests_indexeddb_common::{eval_bool, eval_string};
use super::tests_serialize_results::{clone_script, row, run_rows, Path};
use super::tests_serialized_record::assert_data_clone_error;

type Fields = Vec<(&'static str, Field<StringId>)>;
/// The fields of an `ImageData` for its `data`.
type WithData = fn(Field<StringId>) -> Fields;

fn number(n: f64) -> Field<StringId> {
    Field::Value(Value::Number(Num::new(n)))
}

fn node(id: NodeId) -> Field<StringId> {
    Field::Value(Value::Node(id))
}

fn bytes() -> Field<StringId> {
    Field::Bytes(Arc::from([1_u8, 2, 3, 4]))
}

#[test]
fn a_dom_exception_has_its_name_and_message() {
    run_rows(
        &[
            row(
                "a name of no table",
                "var v = new DOMException('', 'any name');",
                "[c.name, c.message, c.code, Object.getOwnPropertyNames(c).length].join()",
                "any name,,0,0",
            ),
            row(
                "unpaired surrogates",
                r"var v = new DOMException('a\uD800', '\uDC00');",
                r"eq(c.message === 'a\uD800' && c.name === '\uDC00')",
                "equal",
            ),
            row(
                "one that the engine threw",
                "var v; try { structuredClone(function () {}); } catch (e) { v = e; }",
                "eq(c instanceof DOMException && c.name === 'DataCloneError' && c.code === 25 \
                    && c.message === v.message)",
                "equal",
            ),
            row(
                "a subclass, and a property",
                "class E extends DOMException {} var v = new E('m', 'n'); v.extra = 1;",
                "eq(Object.getPrototypeOf(c) === DOMException.prototype && c.name === 'n' \
                    && !('extra' in c))",
                "equal",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

#[test]
fn a_rect_has_its_coordinates() {
    run_rows(
        &[
            row(
                "any number",
                "var v = new DOMRect(NaN, -0, -Infinity, 0.1);",
                "eq(Number.isNaN(c.x) && Object.is(c.y, -0) && c.width === -Infinity \
                    && c.height === 0.1)",
                "equal",
            ),
            row(
                "a DOMRect that is written to",
                "var v = new DOMRect(1, 2, 3, 4); v.x = 7;",
                "(c.width = 9, [v.x, v.width, c.x, c.width, c.right].join())",
                "7,3,7,9,16",
            ),
            row(
                "a DOMRectReadOnly has no setter",
                "var v = new DOMRectReadOnly(1, 2, 3, 4);",
                "(() => { try { c.x = 9; } catch (e) { return e.name + ' ' + c.x; } })()",
                "TypeError 1",
            ),
            row(
                "accessors of the page are not called",
                "var calls = 0;
                 for (const k of ['x', 'y', 'width', 'height'])
                     Object.defineProperty(DOMRect.prototype, k, {get() { calls++; return 0; }});
                 var v = new DOMRect(1, 2, 3, 4);",
                "calls + ' ' + c.toJSON().width",
                "0 3",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

#[test]
fn an_image_data_has_its_array_once() {
    run_rows(
        &[
            row(
                "the array before the ImageData",
                "var i = new ImageData(1, 1); var v = {a: i.data, i, b: i.data.buffer};",
                "eq(c.a === c.i.data && c.b === c.a.buffer && c.a !== v.a)",
                "equal",
            ),
            row(
                "the array after the ImageData",
                "var i = new ImageData(1, 1); var v = [i, i.data, i];",
                "eq(c[0].data === c[1] && c[2] === c[0])",
                "equal",
            ),
            row(
                "two of one array",
                "var a = new Uint8ClampedArray([1, 2, 3, 4]);
                 var v = new Map([[new ImageData(a, 1), new ImageData(a, 1)]]);",
                "(([[k, w]]) => eq(k !== w && k.data === w.data && k.data.join() === '1,2,3,4'))([...c])",
                "equal",
            ),
            row(
                "an array in the middle of its buffer",
                "var b = new Uint8ClampedArray([9, 9, 9, 9, 1, 2, 3, 4, 9, 9, 9, 9]).buffer;
                 var v = new ImageData(new Uint8ClampedArray(b, 4, 4), 1);",
                "[c.data.join('.'), c.data.byteOffset, c.data.buffer.byteLength].join()",
                "1.2.3.4,4,12",
            ),
            row(
                "a canvas takes the clone",
                "var v = new ImageData(3, 2); v.extra = 1;",
                "((i) => [i.width, i.height, 'extra' in c].join())( \
                    document.createElement('canvas').getContext('2d').createImageData(c))",
                "3,2,false",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

/// The sub-serialization of the array refuses it (HTML §2.7.4 step 15.1).
#[test]
fn an_image_data_of_a_detached_buffer_is_refused() {
    let mut vm = Vm::new();
    vm.eval("var v = new ImageData(1, 1);").unwrap();
    let JsValue::Object(buffer) = vm.eval("v.data.buffer").unwrap() else {
        panic!("not an object")
    };
    array_buffer_detach(&mut vm.inner, buffer);
    let v = vm.get_global("v").unwrap();
    let result = structured_clone(&mut vm.inner, v);
    assert_data_clone_error(&vm.inner, result, "detached");
}

/// An `ImageData` whose `data` is a view of the kind `kind` on all of a buffer of
/// `length` bytes.
fn image(
    vm: &mut VmInner,
    kind: ViewKind,
    length: usize,
    fields: impl FnOnce(Field<StringId>) -> Fields,
) -> Result<JsValue, VmError> {
    deserialize_nodes(vm, 2, |vm, [buffer, data, _]| {
        [
            Node::ArrayBuffer {
                bytes: vec![7; length],
            },
            Node::View {
                kind,
                buffer,
                byte_offset: 0,
                byte_length: length as u64,
            },
            platform_node(vm, "ImageData", fields(node(data))),
        ]
    })
}

const CLAMPED: ViewKind = ViewKind::TypedArray(ElementKind::Uint8Clamped);

fn of_size(
    vm: &mut VmInner,
    kind: ViewKind,
    length: usize,
    width: f64,
    height: f64,
) -> Result<JsValue, VmError> {
    image(vm, kind, length, |data| {
        vec![
            ("data", data),
            ("width", number(width)),
            ("height", number(height)),
        ]
    })
}

#[test]
fn an_image_data_whose_array_does_not_fit_is_refused() {
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    let control = of_size(vm, CLAMPED, 8, 2.0, 1.0);
    assert!(control.is_ok(), "the control: {control:?}");
    let two_31 = 2_147_483_648.0;
    for (kind, length, width, height) in [
        (ViewKind::DataView, 8, 2.0, 1.0),
        (ViewKind::TypedArray(ElementKind::Uint8), 8, 2.0, 1.0),
        (ViewKind::TypedArray(ElementKind::Int8), 8, 2.0, 1.0),
        (CLAMPED, 4, 2.0, 1.0),
        (CLAMPED, 12, 2.0, 1.0),
        (CLAMPED, 0, 2.0, 1.0),
        (CLAMPED, 0, 0.0, 0.0),
        (CLAMPED, 0, 0.0, 1.0),
        (CLAMPED, 0, 1.0, 0.0),
        // The product is 2^64 and 2^32.
        (CLAMPED, 0, two_31, two_31),
        (CLAMPED, 0, 65536.0, 16384.0),
        (CLAMPED, 8, 1.5, 2.0),
        (CLAMPED, 12, 1.5, 2.0),
        (CLAMPED, 8, 2.0, 1.5),
        (CLAMPED, 4, -1.0, -1.0),
        (CLAMPED, 4, f64::NAN, 1.0),
        (CLAMPED, 4, 1.0, f64::INFINITY),
        (CLAMPED, 0, 4_294_967_296.0, 1.0),
    ] {
        let result = of_size(vm, kind, length, width, height);
        let what = format!("{kind:?} of {length} bytes, {width} x {height}");
        assert_data_clone_error(vm, result, &what);
    }
}

/// The `data` of a stored record can name any node. One that is not made yet has no
/// object, though the record is valid.
#[test]
fn an_image_data_accepts_an_earlier_node_only() {
    let result = |own: usize, data: usize| {
        let mut vm = Vm::new();
        let result = deserialize_nodes(&mut vm.inner, own, |vm, ids: [NodeId; 3]| {
            let mut nodes = [0, 1, 2].map(|_| Node::Boolean(true));
            nodes[0] = Node::ArrayBuffer { bytes: vec![7; 4] };
            nodes[3 - own] = Node::View {
                kind: CLAMPED,
                buffer: ids[0],
                byte_offset: 0,
                byte_length: 4,
            };
            let fields = vec![
                ("data", node(ids[data])),
                ("width", number(1.0)),
                ("height", number(1.0)),
            ];
            nodes[own] = platform_node(vm, "ImageData", fields);
            nodes
        });
        (vm, result)
    };
    let (_, control) = result(2, 1);
    assert!(control.is_ok(), "the control: {control:?}");
    let (vm, later) = result(1, 2);
    assert_data_clone_error(&vm.inner, later, "a later node");

    let mut vm = Vm::new();
    let own = deserialize_nodes(&mut vm.inner, 0, |vm, [id]| {
        let fields = vec![
            ("data", node(id)),
            ("width", number(1.0)),
            ("height", number(1.0)),
        ];
        [platform_node(vm, "ImageData", fields)]
    });
    assert_data_clone_error(&vm.inner, own, "its own node");

    let buffer = deserialize_nodes(&mut vm.inner, 1, |vm, [buffer, _]| {
        let fields = vec![
            ("data", node(buffer)),
            ("width", number(1.0)),
            ("height", number(1.0)),
        ];
        [
            Node::ArrayBuffer { bytes: vec![7; 4] },
            platform_node(vm, "ImageData", fields),
        ]
    });
    assert_data_clone_error(&vm.inner, buffer, "an ArrayBuffer");
}

#[test]
fn an_image_data_with_other_fields_is_refused() {
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    let one = || number(1.0);
    let control = of_size(vm, CLAMPED, 4, 1.0, 1.0);
    assert!(control.is_ok(), "the control: {control:?}");
    let rows: [(&str, WithData); 8] = [
        ("no height", |data| {
            vec![("data", data), ("width", number(1.0))]
        }),
        ("no width", |data| {
            vec![("data", data), ("height", number(1.0))]
        }),
        ("only data", |data| vec![("data", data)]),
        ("one more", |data| {
            vec![
                ("data", data),
                ("width", number(1.0)),
                ("height", number(1.0)),
                ("more", number(1.0)),
            ]
        }),
        ("data last", |data| {
            vec![
                ("width", number(1.0)),
                ("height", number(1.0)),
                ("data", data),
            ]
        }),
        ("height before width", |data| {
            vec![
                ("data", data),
                ("height", number(1.0)),
                ("width", number(1.0)),
            ]
        }),
        ("a width of another type", |data| {
            vec![
                ("data", data),
                ("width", Field::Value(Value::Boolean(true))),
                ("height", number(1.0)),
            ]
        }),
        ("another name", |data| {
            vec![
                ("pixels", data),
                ("width", number(1.0)),
                ("height", number(1.0)),
            ]
        }),
    ];
    for (what, fields) in rows {
        let result = image(vm, CLAMPED, 4, fields);
        assert_data_clone_error(vm, result, what);
    }
    for (what, fields) in [
        ("no field", vec![]),
        ("no data", vec![("width", one()), ("height", one())]),
        (
            "data of bytes",
            vec![("data", bytes()), ("width", one()), ("height", one())],
        ),
        (
            "data of a number",
            vec![("data", one()), ("width", one()), ("height", one())],
        ),
    ] {
        let result = deserialize_platform(vm, "ImageData", fields);
        assert_data_clone_error(vm, result, what);
    }
}

#[test]
fn a_rect_with_other_fields_is_refused() {
    const NAMES: [&str; 4] = ["x", "y", "width", "height"];
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    for interface in ["DOMRect", "DOMRectReadOnly"] {
        let fields = |names: &[&'static str]| -> Fields {
            names.iter().map(|name| (*name, number(1.0))).collect()
        };
        let control = deserialize_platform(vm, interface, fields(&NAMES));
        assert!(control.is_ok(), "the control: {control:?}");
        let mut refused = vec![
            fields(&[]),
            fields(&["x", "y", "width", "height", "top"]),
            fields(&["y", "x", "width", "height"]),
            fields(&["x", "y", "height", "width"]),
            fields(&["x", "y", "w", "h"]),
        ];
        for at in 0..NAMES.len() {
            let mut missing = fields(&NAMES);
            missing.remove(at);
            refused.push(missing);
            for other in [bytes(), Field::Value(Value::Undefined)] {
                let mut typed = fields(&NAMES);
                typed[at].1 = other;
                refused.push(typed);
            }
        }
        for fields in refused {
            let what = format!("{interface} {fields:?}");
            let result = deserialize_platform(vm, interface, fields);
            assert_data_clone_error(vm, result, &what);
        }
    }
}

#[test]
fn a_dom_exception_with_other_fields_is_refused() {
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    let text = vm.strings.intern("AbortError");
    let word = || Field::Value(Value::String(text));
    let control = deserialize_platform(
        vm,
        "DOMException",
        vec![("name", word()), ("message", word())],
    );
    assert!(control.is_ok(), "the control: {control:?}");
    for fields in [
        vec![],
        vec![("name", word())],
        vec![("message", word())],
        vec![("message", word()), ("name", word())],
        vec![("name", word()), ("message", word()), ("stack", word())],
        vec![("name", word()), ("message", number(1.0))],
        vec![("name", number(1.0)), ("message", word())],
        vec![("name", bytes()), ("message", word())],
        vec![("name", word()), ("text", word())],
    ] {
        let what = format!("{fields:?}");
        let result = deserialize_platform(vm, "DOMException", fields);
        assert_data_clone_error(vm, result, &what);
    }
}

/// The steps allocate the `ImageData` when its array is made, and that allocation
/// can collect.
#[test]
fn a_collection_while_an_image_data_is_made() {
    for k in 1..=3 {
        let mut vm = Vm::new();
        vm.eval("var v = new ImageData(new Uint8ClampedArray([1, 2, 3, 4]), 1);")
            .unwrap();
        let v = vm.get_global("v").unwrap();
        let clone = clone_with(&mut vm.inner, v, |inner, nodes| {
            assert_eq!(nodes, 3);
            inner.gc_enabled = true;
            arm_gc_at_alloc_in(inner, k);
        })
        .unwrap();
        assert!(armed_gc_fired(&vm, k), "{k}");
        vm.set_global("c", clone);
        // An object that the collection took by mistake has its slot used again.
        assert!(
            eval_bool(
                &mut vm,
                "for (var i = 0; i < 100; i++) ({x: [i]});
                 c.data instanceof Uint8ClampedArray && c.data.join() === '1,2,3,4'
                     && c.width === 1 && c.data.buffer.byteLength === 4"
            ),
            "a collection at {k}"
        );
        assert_eq!(eval_string(&mut vm, "v.data.join()"), "1,2,3,4");
    }
}
