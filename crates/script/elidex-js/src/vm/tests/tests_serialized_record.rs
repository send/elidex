//! The serializer and the deserializer of `vm/host/serialized_value`, less what the
//! tables of `tests_serialize_*` run: the transfer mode, a collection at each
//! allocation, the refusals of the deserializer, and the forms of an Array.

#![cfg(feature = "engine")]

use std::sync::Arc;

use elidex_api_crypto::{
    CryptoKeyData, HashAlgorithm, KeyAlgorithm, KeyMaterial, KeyType, KeyUsage,
};
use elidex_serialized_value::{Field, Node, Num, Value};

use super::super::array_store::with_byte_limit;
use super::super::error::VmErrorKind;
use super::super::host::array_buffer::array_buffer_detach;
use super::super::host::file::file_name_and_time;
use super::super::host::serialized_value::structured_clone;
use super::super::host::serialized_value::test_seam::{
    clone_with, deserialize_nodes, deserialize_platform,
};
use super::super::value::{JsValue, ObjectId, VmError};
use super::super::{Vm, VmInner};
use super::helpers::{arm_gc_at_alloc_in, armed_gc_fired};
use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm};
use super::tests_serialize_results::{clone_script, row, run_rows, Path};
use super::tests_stack_guard::on_thread;

/// What script sees of an exception of the clone.
pub(super) fn assert_data_clone_error(vm: &VmInner, result: Result<JsValue, VmError>, what: &str) {
    match result {
        Err(VmError {
            kind: VmErrorKind::DomException { name },
            ..
        }) => assert_eq!(vm.strings.get_utf8(name), "DataCloneError", "{what}"),
        other => panic!("{what}: {other:?}"),
    }
}

/// A getter of an Error's `name` runs before anything else of the Error is read,
/// and before what comes after the Error.
#[test]
fn a_name_getter_that_writes_a_later_property() {
    run_rows(
        &[
            row(
                "of the object that holds the error",
                "var v = {e: new Error('m'), later: 'old'};
                 Object.defineProperty(v.e, 'name', {configurable: true,
                     get() { v.later = 'new'; return 'Error'; }});",
                "c.later",
                "new",
            ),
            row(
                "of the error",
                "var v = new Error('old');
                 v.cause = 'old'; v.later = 'old';
                 Object.defineProperty(v, 'name', {configurable: true,
                     get() { v.message = v.cause = v.later = 'new'; return 'Error'; }});",
                "[c.message, c.cause, c.later].join()",
                "new,new,new",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

fn objects(args: &[JsValue]) -> Vec<ObjectId> {
    args.iter()
        .map(|arg| match arg {
            JsValue::Object(id) => *id,
            other => panic!("not an object: {other:?}"),
        })
        .collect()
}

/// What `transfer(message, ...list)` throws, as `name: message`.
fn transfer_error(source: &str) -> String {
    let mut vm = Vm::new();
    vm.eval("function transfer(m, ...list) { structuredClone(m, {transfer: list}); }")
        .unwrap();
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        for id in objects(args) {
            array_buffer_detach(ctx.vm, id);
        }
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    eval_string(
        &mut vm,
        &format!(
            "var a = new ArrayBuffer(1), b = new ArrayBuffer(8), out = 'no error';
             function throwing(more) {{
                 return {{...more, get z() {{ throw new RangeError('of the getter'); }}}};
             }}
             try {{ {source} }} catch (e) {{ out = e.name + ': ' + e.message; }}
             out"
        ),
    )
}

/// One case per position in the order of the checks: the first two that apply, and
/// the one that wins.
#[test]
fn the_order_of_the_transfer_checks() {
    const INVALID: &str = "DataCloneError: invalid or duplicate Transferable could not be cloned.";
    const GETTER: &str = "RangeError: of the getter";
    const DETACHED: &str = "DataCloneError: detached ArrayBuffer could not be cloned.";
    const FUNCTION: &str = "DataCloneError: Function could not be cloned.";
    const REFUSED: &str =
        "DataCloneError: Transferable objects are not yet supported could not be cloned.";
    for (source, want) in [
        ("transfer(throwing(), {})", INVALID),
        ("transfer(throwing(), b, {})", INVALID),
        // Found through the field of node 0.
        ("transfer(throwing(), b, b)", INVALID),
        // Found in the memo.
        ("transfer(throwing(), a, b, b)", INVALID),
        ("transfer(throwing(), a, b, a)", INVALID),
        ("detach(b); transfer(throwing(), b)", GETTER),
        ("detach(b); transfer(function () {}, b)", FUNCTION),
        // The view's buffer is in the memo, with nothing copied of it.
        ("transfer(throwing({v: new Uint8Array(b, 4)}), b)", GETTER),
        ("transfer(throwing({v: new DataView(b)}), a, b)", GETTER),
        // So is the buffer under the `data` of an ImageData.
        (
            "transfer(throwing({v: new ImageData(new Uint8ClampedArray(b), 1)}), a, b)",
            GETTER,
        ),
        // The view is refused in its turn, before the getter after it.
        (
            "var v = new Uint8Array(b); detach(b); transfer(throwing({v}), b)",
            DETACHED,
        ),
        // The buffer itself is not: step 5 refuses it after the getter.
        ("detach(b); transfer(throwing({b}), b)", GETTER),
        ("detach(b); transfer({b}, a, b)", DETACHED),
        (
            "transfer({b, get x() { detach(b); return 1; }}, b)",
            DETACHED,
        ),
        ("transfer({b, v: new Uint8Array(b)}, a, b)", REFUSED),
    ] {
        assert_eq!(transfer_error(source), want, "{source}");
    }
}

const EVERY_KIND: &str = r"
var shared = {s: 1};
var v = {
    array: [1, 'a', , shared], named: Object.assign([1], {k: shared}),
    far: (() => { var x = [1]; x[1000] = shared; return x; })(),
    boolean: Object(true), number: Object(1.5), bigint: Object(-300n), string: Object('t'),
    date: new Date(86400000), regexp: /a(b)/gi,
    bytes: new Uint8Array([1, 2, 3, 4]), key,
    map: new Map([[shared, [2]]]), set: new Set([shared, 3n]),
    error: Object.assign(new RangeError('m'), {cause: shared, more: [4]}),
    blob: new Blob(['hi'], {type: 'a/b'}),
    file: new File(['hey'], 'f.txt', {type: 'c/d', lastModified: 7}),
    image: new ImageData(new Uint8ClampedArray([5, 6, 7, 8]), 1), rect: new DOMRect(1, 2, 3, 4),
    fixed: new DOMRectReadOnly(5, 6, 7, 8), exception: new DOMException('m', 'AbortError'),
};
v.pixels = v.image.data;
v.view = new DataView(v.bytes.buffer, 1, 2);
v.self = v;
function check(c) {
    var s = c.array[3];
    var parts = {
        array: c.array.length === 4 && c.array[0] === 1 && c.array[1] === 'a' && !(2 in c.array),
        identity: c !== v && c.self === c && s !== shared && s.s === 1 && c.named.k === s
            && c.far[1000] === s && c.map.has(s) && c.set.has(s) && c.error.cause === s,
        named: c.named.length === 1 && c.named[0] === 1,
        far: c.far.length === 1001 && Object.keys(c.far).join() === '0,1000',
        wrappers: c.boolean.valueOf() === true && c.number.valueOf() === 1.5
            && c.bigint.valueOf() === -300n && c.string.valueOf() === 't',
        date: c.date.getTime() === 86400000,
        regexp: c.regexp.exec('xAB')[1] === 'B' && c.regexp.flags === 'gi',
        bytes: c.bytes.join() === '1,2,3,4' && c.bytes.buffer !== v.bytes.buffer,
        view: c.view.buffer === c.bytes.buffer && c.view.getUint8(0) === 2 && c.view.byteLength === 2,
        map: c.map.get(s)[0] === 2, set: c.set.has(3n) && c.set.size === 2,
        error: c.error instanceof RangeError && c.error.name === 'RangeError'
            && c.error.message === 'm' && c.error.more[0] === 4,
        blob: c.blob instanceof Blob && c.blob.size === 2 && c.blob.type === 'a/b',
        file: c.file instanceof File && c.file.size === 3 && c.file.type === 'c/d'
            && c.file.name === 'f.txt' && c.file.lastModified === 7,
        image: c.image instanceof ImageData && c.image.data === c.pixels
            && c.pixels !== v.pixels && c.pixels.join() === '5,6,7,8',
        rect: c.rect instanceof DOMRect && c.rect.width === 3 && !(c.fixed instanceof DOMRect)
            && c.fixed.width === 7,
        exception: c.exception instanceof DOMException && c.exception.name === 'AbortError',
        key: c.key instanceof CryptoKey && c.key !== v.key && c.key.type === 'secret'
            && c.key.algorithm.name === 'HMAC' && c.key.usages.join() === 'sign,verify',
    };
    return Object.keys(parts).filter((k) => !parts[k]).join() || 'equal';
}
";

fn hmac_key() -> CryptoKeyData {
    CryptoKeyData {
        key_type: KeyType::Secret,
        extractable: false,
        algorithm: KeyAlgorithm::Hmac {
            hash: HashAlgorithm::Sha256,
            length: 16,
        },
        usages: vec![KeyUsage::Sign, KeyUsage::Verify],
        material: KeyMaterial::Raw(vec![7, 8]),
    }
}

/// A VM with [`EVERY_KIND`], and the value `v`.
fn every_kind() -> (Vm, JsValue) {
    let mut vm = Vm::new();
    let key = vm.inner.alloc_crypto_key(hmac_key());
    vm.set_global("key", JsValue::Object(key));
    vm.eval(EVERY_KIND).unwrap();
    let v = vm.get_global("v").unwrap();
    (vm, v)
}

fn check_every_kind(vm: &mut Vm, clone: JsValue) -> String {
    vm.set_global("c", clone);
    // The slot of an object that a collection took by mistake is used again.
    eval_string(vm, "for (var i = 0; i < 100; i++) ({x: [i]}); check(c)")
}

/// The deserializer runs with collection on when a task calls it. A collection at
/// its k-th allocation, for every k, leaves the clone whole.
#[test]
fn a_collection_at_each_allocation_of_the_deserializer() {
    let (mut vm, v) = every_kind();
    let mut nodes = 0;
    let clone = clone_with(&mut vm.inner, v, |_, count| nodes = count).unwrap();
    assert_eq!(check_every_kind(&mut vm, clone), "equal");
    assert!(nodes > 20, "{nodes} nodes");
    let run = |k: usize| {
        let (mut vm, v) = every_kind();
        let clone = clone_with(&mut vm.inner, v, |inner, _| {
            inner.gc_enabled = true;
            arm_gc_at_alloc_in(inner, k);
        })
        .unwrap();
        let fired = armed_gc_fired(&vm, k);
        (fired, check_every_kind(&mut vm, clone))
    };
    for k in 1..=nodes {
        assert_eq!(
            run(k),
            (true, "equal".into()),
            "a collection at {k} of {nodes}"
        );
    }
    // One object for each node and no more.
    assert!(!run(nodes + 1).0);
}

#[test]
fn a_cloned_key_holds_the_same_data() {
    let mut vm = Vm::new();
    let key = vm.inner.alloc_crypto_key(hmac_key());
    let clone = structured_clone(&mut vm.inner, JsValue::Object(key)).unwrap();
    let JsValue::Object(clone) = clone else {
        panic!("{clone:?}")
    };
    assert_ne!(clone, key);
    assert_eq!(vm.inner.crypto_key_states.get(&clone), Some(&hmac_key()));
}

#[test]
fn a_platform_object_whose_fields_are_not_its_interfaces_is_refused() {
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    let bytes = || Field::Bytes(Arc::from([1_u8, 2]));
    let text = vm.strings.intern("a/b");
    let word = || Field::Value(Value::String(text));
    let blob = deserialize_platform(vm, "Blob", vec![("bytes", bytes()), ("type", word())]);
    assert!(blob.is_ok(), "the control: {blob:?}");
    let time = |n| Field::Value(Value::Number(Num::new(n)));
    let file = |last_modified| {
        vec![
            ("bytes", bytes()),
            ("type", word()),
            ("name", word()),
            ("lastModified", last_modified),
        ]
    };
    let limit = 2.0_f64.powi(63);
    for last_modified in [0.0, -7.0, 1e15, -limit, limit.next_down()] {
        let made = deserialize_platform(vm, "File", file(time(last_modified)));
        let Ok(JsValue::Object(made)) = made else {
            panic!("{last_modified}: {made:?}")
        };
        let (_, got) = file_name_and_time(vm, made);
        assert_eq!(got.to_bits(), last_modified.to_bits());
    }
    // Stored code units are kept, also those that no script can give to a File.
    let mut lone = file(time(1.0));
    let surrogate = vm.strings.intern_utf16(&[0xD800]);
    lone[2].1 = Field::Value(Value::String(surrogate));
    let Ok(JsValue::Object(made)) = deserialize_platform(vm, "File", lone) else {
        panic!("a lone surrogate")
    };
    assert_eq!(file_name_and_time(vm, made).0, surrogate);
    let mut reordered = file(time(1.0));
    reordered.swap(2, 3);
    let mut renamed = file(time(1.0));
    renamed.swap(1, 2);
    let mut longer = file(time(1.0));
    longer.push(("more", word()));
    let mut without_time = file(time(1.0));
    without_time.pop();
    for (interface, fields) in [
        ("File", vec![("bytes", bytes()), ("type", word())]),
        ("File", without_time),
        ("File", reordered),
        ("File", renamed),
        ("File", longer),
        ("File", file(word())),
        ("File", file(time(0.5))),
        ("File", file(time(f64::NAN))),
        ("File", file(time(f64::INFINITY))),
        ("File", file(time(-0.0))),
        ("File", file(time(limit))),
        ("File", file(time((-limit).next_down()))),
        ("Blob", file(time(1.0))),
        ("Blob", vec![("bytes", bytes())]),
        ("Blob", vec![("type", word())]),
        ("Blob", vec![("bytes", word()), ("type", word())]),
        ("Blob", vec![("bytes", bytes()), ("type", bytes())]),
        ("Blob", vec![("data", bytes()), ("type", word())]),
        ("CryptoKey", vec![]),
        ("CryptoKey", vec![("type", word())]),
        ("blob", vec![("bytes", bytes()), ("type", word())]),
        ("DOMMatrix", vec![]),
    ] {
        let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
        let what = format!("{interface} {names:?}");
        let result = deserialize_platform(vm, interface, fields);
        assert_data_clone_error(vm, result, &what);
    }
}

/// The record has no matcher, so the source is compiled again, which takes native
/// stack: on a small thread the same record ends in the resource limit.
#[test]
fn a_regexp_that_does_not_compile_again() {
    const GROUPS: usize = 1000;
    fn result() -> Result<bool, bool> {
        let mut vm = Vm::new();
        let source = format!("{}a{}", "(".repeat(GROUPS), ")".repeat(GROUPS));
        let node = Node::RegExp {
            source: vm.inner.strings.intern(&source),
            flags: vm.inner.strings.intern("g"),
        };
        match deserialize_nodes(&mut vm.inner, 0, |_, [_]| [node]) {
            Ok(regexp) => {
                vm.set_global("r", regexp);
                Ok(eval_bool(
                    &mut vm,
                    "r.source.length === 2001 && r.flags === 'g'",
                ))
            }
            Err(error) => Err(error.is_resource_limit()),
        }
    }
    assert_eq!(on_thread(64 * 1024 * 1024, result), Ok(true));
    assert_eq!(on_thread(1536 * 1024, result), Err(true));
}

/// The deserializer builds the element vector past a hole while half of it is
/// filled, and gives the rest to the store's table. Script sees one Array.
#[test]
fn arrays_with_holes_and_far_elements() {
    const SHAPE: &str = "c.length + ' ' + Object.entries(c).join(';')";
    run_rows(
        &[
            row(
                "a hole, then full",
                "var v = [0, , 2, 3];",
                SHAPE,
                "4 0,0;2,2;3,3",
            ),
            row("a hole at 0", "var v = [, 1, 2];", SHAPE, "3 1,1;2,2"),
            row(
                "holes that leave less than half",
                "var v = [0]; v[4] = 4; v[5] = 5; v[6] = 6;",
                SHAPE,
                "7 0,0;4,4;5,5;6,6",
            ),
            row(
                "the largest index",
                "var v = [0]; v[4294967294] = 'last';",
                SHAPE,
                "4294967295 0,0;4294967294,last",
            ),
            row(
                "no element, a length",
                "var v = []; v.length = 4294967295;",
                SHAPE,
                "4294967295 ",
            ),
            row("an empty Array", "var v = [];", SHAPE, "0 "),
            row(
                "far elements and a name",
                "var v = []; v[70000] = 'a'; v[70001] = 'b'; v.k = 'n';",
                SHAPE,
                "70002 70000,a;70001,b;k,n",
            ),
            row(
                "a clone that is written to",
                "var v = [0, , 2]; v[9] = 9;",
                "(c[1] = 1, c.push(10), c.length + ' ' + Object.entries(c).join(';'))",
                "11 0,0;1,1;2,2;9,9;10,10",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

/// The store limits its vector and its table together. Where the vector that goes
/// past the holes leaves no room for the far element, the clone is built as script
/// built the source, and is equal.
#[test]
fn an_array_near_the_limit_of_its_store() {
    const LIMIT: usize = 4096;
    let (mut by_vector, mut one_by_one) = (0, 0);
    with_vm(|vm| {
        with_byte_limit(LIMIT, || {
            for end in 200..=LIMIT / size_of::<JsValue>() {
                vm.eval(&format!(
                    "var v = []; for (var i = 0; i < {end} / 2; i++) {{ v.push(i); }}
                     v[{end} - 1] = 'end'; v[1000000] = 'far';"
                ))
                .unwrap();
                let source = vm.get_global("v").unwrap();
                let clone = structured_clone(&mut vm.inner, source)
                    .unwrap_or_else(|error| panic!("{end}: {error:?}"));
                vm.set_global("c", clone);
                assert!(
                    eval_bool(
                        vm,
                        "c.length === 1000001 && c[1000000] === 'far'
                         && Object.entries(c).join() === Object.entries(v).join()",
                    ),
                    "{end}"
                );
                let JsValue::Object(id) = clone else {
                    panic!("{end}: {clone:?}")
                };
                let (_, vector, _) = vm.inner.array_parts(id).unwrap();
                if vector.len() == end {
                    by_vector += 1;
                } else {
                    one_by_one += 1;
                }
            }
        });
    });
    assert!(by_vector > 0 && one_by_one > 0, "{by_vector} {one_by_one}");
}

/// The memo: the root through the field of node 0, the others through the map, and
/// a buffer reached first through a view.
#[test]
fn identity_of_the_root_and_of_buffers() {
    run_rows(
        &[
            row(
                "the root again, deep inside",
                "var v = [new Map([[1, {}]])]; v[0].get(1).up = v; v[0].set(v, 2);",
                "c[0].get(1).up === c && c[0].get(c)",
                "2",
            ),
            row(
                "a view as the root",
                "var v = new Uint8Array([1, 2]); ",
                "c.join()",
                "1,2",
            ),
            row(
                "a buffer after two views on it",
                "var b = new ArrayBuffer(8); var v = [new Uint8Array(b), new Float64Array(b), b, b];",
                "c[0].buffer === c[1].buffer && c[1].buffer === c[2] && c[2] === c[3]",
                "true",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}

/// A Date is a node of its own, and a NaN in it stays one.
#[test]
fn an_invalid_date() {
    let ok = with_vm(|vm| {
        let date = Node::Date(Num::new(f64::NAN));
        let date = deserialize_nodes(&mut vm.inner, 0, |_, [_]| [date]).unwrap();
        vm.set_global("d", date);
        eval_bool(vm, "d instanceof Date && Number.isNaN(d.getTime())")
    });
    assert!(ok);
}

/// The entries before the first object are read from the store, the others from a
/// copy of the list, which a getter that empties the collection does not change.
#[test]
fn collections_of_primitives_and_objects() {
    run_rows(
        &[
            row(
                "a Map",
                "var v = new Map([[1, 'a'], [2n, undefined], [NaN, null]]);
                 v.set('o', {get x() { v.clear(); return 'x'; }}).set('p', true).set({}, 5);",
                "[...c].map(([k, w]) => typeof k + String(w && w.x || w)).join()",
                "numbera,bigintundefined,numbernull,stringx,stringtrue,object5",
            ),
            row(
                "a Set",
                "var v = new Set([1, 'a', -2n]);
                 v.add({get x() { v.clear(); return 'x'; }}).add(false);",
                "[...c].map((e) => String(e.x || e)).join()",
                "1,a,-2,x,false",
            ),
            row(
                "empty ones",
                "var v = [new Map(), new Set()];",
                "c[0].size + c[1].size",
                "0",
            ),
        ],
        clone_script,
        Path::ALL,
    );
}
