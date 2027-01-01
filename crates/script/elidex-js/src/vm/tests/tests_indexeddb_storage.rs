//! What a store holds of a value, read back through script: values and keys in a
//! store that has an index, and the record of an injected generated key.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, in_store, script_log, with_vm};

/// The values of Appendix A of
/// `docs/plans/2026-12-serialized-value-and-idb-storage.md`, the other
/// serializable interfaces and a CryptoKey,
/// each at the top, under a property and in an Array, in a store without an
/// index and in one with an index.
#[test]
fn each_value_is_read_back_with_and_without_an_index() {
    // The values of the script, the CryptoKey included; each has three records.
    let records = 46 * 3;
    for indexes in ["[]", "['i']"] {
        let got = script_log(&format!(
            r"const nan = new Float64Array(new Uint8Array([1, 0, 0, 0, 0, 0, 248, 127]).buffer)[0];
             const cycle = {{}}; cycle.self = cycle;
             const shared = {{ n: 1 }};
             const values = [
                 new Date(0), undefined, {{ a: undefined }}, NaN, Infinity, 1e400, 5n, Object(1n),
                 new ArrayBuffer(2), new Uint8Array([1, 2]), new DataView(new ArrayBuffer(2)),
                 new Blob(['abc'], {{ type: 'text/plain' }}), /a/gi, new RangeError('m'), cycle,
                 Object.assign([1], {{ k: 5 }}), new Map([[1, 2]]), new Set([1]),
                 {{ m: new Map([[1, 2]]) }}, -0, [-0], [1, , 3], [1, ,], {{ a: shared, b: shared }},
                 new String('s'), new Number(2), new Boolean(false),
                 '\ud800', {{ ['\udc00']: 1 }}, new ImageData(1, 1), nan, 0n, Object(0n),
                 new Number(NaN), new Number(-Infinity), -Infinity, [undefined], new Error('m'),
                 {{ x: 1 }}, [1], new Blob(['x']),
                 new File(['x'], 'f', {{ lastModified: 7 }}),
                 new DOMException('m', 'DataError'), new DOMRect(1, -2, NaN, -0),
                 new DOMRectReadOnly(1, 2, 3, 4),
             ];
             const run = (key) => {{
                 values.push(key);
                 const open = indexedDB.open('storage', 1);
                 open.onupgradeneeded = () => {{
                     const store = open.result.createObjectStore('s');
                     for (const i of {indexes}) store.createIndex(i, i);
                     values.forEach((v, n) => {{
                         stored(store, n + ' top', v, 3 * n);
                         stored(store, n + ' under', {{ i: n, v }}, 3 * n + 1);
                         stored(store, n + ' in', [[v]], 3 * n + 2);
                     }});
                     const r = store.get(3 * 23);
                     r.onsuccess = () => __log.push('shared ' + (r.result.a === r.result.b));
                     const all = store.count();
                     all.onsuccess = () =>
                         __log.push('records ' + (all.result === 3 * values.length));
                     for (const i of {indexes}) {{
                         const indexed = store.index(i).count();
                         indexed.onsuccess = () =>
                             __log.push('indexed ' + (indexed.result === values.length));
                     }}
                 }};
             }};
             crypto.subtle.importKey('raw', new Uint8Array(16), 'AES-CTR', false, ['encrypt'])
                 .then(run).catch((e) => __log.push('setup ' + e.name + ' ' + e.message));",
        ));
        let mut want = vec!["shared true", "records true"];
        if indexes != "[]" {
            want.push("indexed true");
        }
        let lines: Vec<_> = got.split("; ").collect();
        assert_eq!(lines.len(), records + want.len(), "{indexes}: {got}");
        let (rows, checks) = lines.split_at(records);
        assert!(
            rows.iter().all(|line| line.ends_with(":same")),
            "{indexes}: {got}"
        );
        assert_eq!(checks, want, "{indexes}");
    }
}

/// 200 and 2,000 levels: HTML §2.7 has no limit of depth.
#[test]
fn a_deeply_nested_value_is_put_and_read_back() {
    for (indexes, source) in [("[]", "store"), ("['i']", "store.index('i')")] {
        for levels in [200, 2000] {
            let got = in_store(
                "",
                indexes,
                &format!(
                    "let v = 7; for (let i = 0; i < {levels}; i++) v = [v];
                     store.put({{ i: 1, v }}, 1);
                     const r = {source}.get(1);
                     r.onsuccess = () => {{
                         let w = r.result.v, depth = 0;
                         for (; Array.isArray(w); w = w[0]) depth++;
                         __log.push(depth + ' ' + w);
                     }};"
                ),
            );
            assert_eq!(got, format!("{levels} 7"), "{indexes}");
        }
    }
}

#[test]
fn a_crypto_key_that_is_not_extractable_stays_so() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             crypto.subtle.importKey('raw', new Uint8Array(16), 'AES-CTR', false, ['encrypt'])
                 .then((key) => { globalThis.key = key; });",
        )
        .unwrap();
        vm.eval(
            "const open = indexedDB.open('crypto', 1);
             open.onupgradeneeded = () => {
                 const store = open.result.createObjectStore('s');
                 store.put(key, 1);
                 const r = store.get(1);
                 r.onsuccess = () => {
                     __log.push(r.result !== key, r.result.extractable);
                     crypto.subtle.exportKey('raw', r.result).then(
                         () => __log.push('exported'), (e) => __log.push(e.name));
                 };
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join()"),
            "true,false,InvalidAccessError"
        );
    });
}

/// §7.1 reads a Blob's `size` and `type` from the record.
#[test]
fn a_blob_is_indexed_by_its_size_and_type() {
    let got = in_store(
        "",
        "['size', 'type']",
        "store.put(new Blob(['abc'], { type: 'text/plain' }), 1);
         const a = store.index('size').getKey(3), b = store.index('type').getKey('text/plain');
         a.onsuccess = () => __log.push('size ' + a.result);
         b.onsuccess = () => __log.push('type ' + b.result);",
    );
    assert_eq!(got, "size 1; type 1");
}

/// A stored File comes back with its name and its modification time, and is
/// indexed by them (§7.1).
#[test]
fn a_file_is_stored_and_indexed() {
    let got = in_store(
        "",
        "['size', 'type', 'name', 'lastModified']",
        "store.put(new File(['abc'], 'f.txt', { type: 'text/plain', lastModified: 7 }), 1);
         for (const [name, key] of [['size', 3], ['type', 'text/plain'], ['name', 'f.txt'],
                 ['lastModified', 7]]) {
             const r = store.index(name).getKey(key);
             r.onsuccess = () => __log.push(name + ' ' + r.result);
         }
         const r = store.get(1);
         r.onsuccess = () => __log.push([r.result instanceof File, r.result.size, r.result.type,
             r.result.name, r.result.lastModified].join());",
    );
    assert_eq!(
        got,
        "size 1; type 1; name 1; lastModified 1; true,3,text/plain,f.txt,7"
    );
}

/// The attributes of these interfaces are accessors of a prototype, and a key path
/// reads own properties of the clone (§7.1).
#[test]
fn a_key_path_finds_no_attribute_of_a_platform_object() {
    let got = in_store(
        "{ keyPath: 'width' }",
        "[]",
        "attempt('image', () => store.put(new ImageData(2, 1)));
         attempt('rect', () => store.put(new DOMRect(1, 2, 3, 4)));
         attempt('fixed', () => store.put(new DOMRectReadOnly(1, 2, 3, 4)));
         attempt('control', () => store.put({ width: 5 }));",
    );
    assert_eq!(
        got,
        "image:DataError; rect:DataError; fixed:DataError; control=5"
    );
    let got = in_store(
        "",
        "['width', 'v.width', 'name', 'message']",
        "store.put(new ImageData(2, 1), 1);
         store.put({ v: new ImageData(2, 1) }, 2);
         store.put(new DOMRect(1, 2, 3, 4), 3);
         store.put(new DOMRectReadOnly(1, 2, 3, 4), 4);
         store.put(new DOMException('m', 'DataError'), 5);
         attempt('records', () => store.count());
         for (const i of store.indexNames) attempt(i, () => store.index(i).count());
         store.put({ width: 5 }, 6);
         attempt('control', () => store.index('width').count());",
    );
    assert_eq!(
        got,
        "records=5; message=0; name=0; v.width=0; width=0; control=1"
    );
}

/// §7.2 defines the generated key as a property of the clone, and the serialization
/// of a platform object has its state only.
#[test]
fn a_generated_key_is_not_in_a_platform_object_read_back() {
    for (path, value) in [
        ("id", "new ImageData(2, 3)"),
        ("width", "new ImageData(2, 3)"),
        ("id", "new DOMRect(5, 6, 7, 8)"),
        ("width", "new DOMRect(5, 6, 7, 8)"),
        ("id", "new DOMRectReadOnly(5, 6, 7, 8)"),
        ("id", "new DOMException('m', 'DataError')"),
        ("message", "new DOMException('m', 'DataError')"),
    ] {
        let got = in_store(
            &format!("{{ keyPath: '{path}', autoIncrement: true }}"),
            "[]",
            &format!(
                "const v = {value}, before = show(v);
                 const put = store.put(v), got = store.get(1);
                 put.onsuccess = () => __log.push('key ' + put.result);
                 got.onsuccess = () =>
                     __log.push(show(got.result) === before, 'id' in got.result, show(v) === before);"
            ),
        );
        assert_eq!(got, "key 1; true; false; true", "{path}: {value}");
    }
}

/// The keys that only a stored record can hold are keys of an index and of an
/// in-line key path; an invalid Date is no key of either.
#[test]
fn key_paths_yield_keys_from_the_record() {
    let got = in_store(
        "{ keyPath: 'id' }",
        "['x']",
        r"attempt('inline', () => store.put({ id: Infinity, x: -Infinity }));
         attempt('surrogate', () => store.put({ id: 1, x: '\ud800' }));
         attempt('bad index', () => store.put({ id: 2, x: new Date(NaN) }));
         attempt('bad id', () => store.put({ id: new Date(NaN) }));
         const a = store.index('x').getKey(-Infinity), b = store.index('x').getKey('\ud800');
         const n = store.index('x').count(), kept = store.get(2);
         a.onsuccess = () => __log.push('-inf ' + a.result);
         b.onsuccess = () => __log.push('surrogate at ' + b.result);
         n.onsuccess = () => __log.push('entries ' + n.result);
         kept.onsuccess = () => __log.push('kept ' + Number.isNaN(kept.result.x.getTime()));",
    );
    assert_eq!(
        got,
        "bad id:DataError; inline=null; surrogate=1; bad index=2; -inf Infinity; \
         surrogate at 1; entries 2; kept true"
    );
}

/// §7.4 multiEntry: a hole, an entry that is no key and a repeat make no entry
/// of their own, and the value keeps its hole.
#[test]
fn a_multi_entry_index_over_an_array_with_a_hole() {
    let got = script_log(
        "const open = indexedDB.open('multi', 1);
         open.onupgradeneeded = () => {
             const store = open.result.createObjectStore('s');
             const index = store.createIndex('x', 'x', { multiEntry: true });
             store.put({ x: [1, , {}, 1, 2] }, 'r');
             const n = index.count(), r = store.get('r');
             n.onsuccess = () => __log.push('entries ' + n.result);
             r.onsuccess = () => __log.push(r.result.x.length, 1 in r.result.x);
         };",
    );
    assert_eq!(got, "entries 2; 5; false");
}

/// §7.4 step 2: one Array found twice is no key.
#[test]
fn an_array_twice_in_a_value_makes_no_index_entry() {
    let got = in_store(
        "",
        "['x']",
        "const a = [1];
         store.put({ x: [a, a] }, 1);
         const n = store.index('x').count(), r = store.get(1);
         n.onsuccess = () => __log.push('entries ' + n.result);
         r.onsuccess = () => __log.push(r.result.x[0] === r.result.x[1]);",
    );
    assert_eq!(got, "entries 0; true");
}

/// The key path, the value put, what is read back (of `r`), each index with the
/// key it is asked for, and the log.
type Injection = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

/// §6.1 step 1.1.3, then steps 4 and 5.1: the generated key 1 in the value read
/// back and in the indexes.
#[test]
fn a_generated_key_is_in_the_value_and_in_the_indexes() {
    let rows: [Injection; 10] = [
        (
            "a.id",
            "{ z: 0 }",
            "show(r)",
            &[("a.id", "1")],
            "{z:0,a:{id:1}}; 1 of 1",
        ),
        (
            "a.b.id",
            "{}",
            "show(r)",
            &[("a.b.id", "1")],
            "{a:{b:{id:1}}}; 1 of 1",
        ),
        (
            "id",
            "{ id: undefined, z: 0 }",
            "show(r)",
            &[("id", "1")],
            "{id:1,z:0}; 1 of 1",
        ),
        (
            "message",
            "new TypeError()",
            "[r.name, typeof r.message, r.message].join()",
            &[("message", "1")],
            "TypeError,string,1; 1 of 1",
        ),
        (
            "name",
            "new TypeError('m')",
            "[r.name, Object.prototype.hasOwnProperty.call(r, 'name'), r.message].join()",
            &[("name", "1")],
            "Error,false,m; 1 of 1",
        ),
        (
            "cause.x",
            "new Error('m')",
            "(({ writable: w, enumerable: e, configurable: c }) => [r.cause.x, w, e, c])(
                 Object.getOwnPropertyDescriptor(r, 'cause')).join()",
            &[("cause.x", "1")],
            "1,true,true,true; 1 of 1",
        ),
        (
            "message.x",
            "new Error()",
            "r.message",
            &[("message", "'[object Object]'"), ("message.x", "1")],
            "[object Object]; undefined of 0; 1 of 1",
        ),
        (
            "d.x.y",
            "{ d: new Date(0) }",
            "[r.d instanceof Date, r.d.getTime(), Object.keys(r.d).length, r.d.x].join()",
            &[("d.x.y", "1"), ("d.x", "1")],
            "true,0,0,; 1 of 1; undefined of 0",
        ),
        (
            "w.id",
            "{ w: new Map() }",
            "show(r)",
            &[("w.id", "1")],
            "{w:Map [0;]}; 1 of 1",
        ),
        (
            "a.id",
            "(w => ({ a: w, b: w }))(new String('ab'))",
            "[r.a === r.b, r.a instanceof String, r.b.id].join()",
            &[("b.id", "1"), ("b.length", "2")],
            "true,true,; 1 of 1; 1 of 1",
        ),
    ];
    for (path, value, read, probes, expected) in rows {
        let names: Vec<_> = probes.iter().map(|(name, _)| format!("'{name}'")).collect();
        let asked: Vec<_> = probes
            .iter()
            .map(|(name, key)| format!("probe('{name}', {key});"))
            .collect();
        let got = in_store(
            &format!("{{ keyPath: '{path}', autoIncrement: true }}"),
            &format!("[{}]", names.join(",")),
            &format!(
                "const probe = (name, key) => {{
                     const g = store.index(name).getKey(key), n = store.index(name).count();
                     n.onsuccess = () => __log.push(g.result + ' of ' + n.result);
                 }};
                 store.put({value});
                 const got = store.get(1);
                 got.onsuccess = () => {{ const r = got.result; __log.push({read}); }};
                 {}",
                asked.join(" ")
            ),
        );
        assert_eq!(got, expected, "{path}: {value}");
    }
}

/// A put that a unique index refuses stores nothing, and the next put takes the
/// key that it would have taken.
#[test]
fn a_violated_unique_index_keeps_the_generated_key() {
    let got = script_log(
        "const open = indexedDB.open('unique', 1);
         open.onupgradeneeded = () => {
             const store = open.result.createObjectStore('s',
                 { keyPath: 'd.id', autoIncrement: true });
             store.createIndex('u', 'u', { unique: true });
             const put = (u) => attempt(u, () => store.put({ d: new Date(0), u }));
             put('x');
             put('x');
             attempt('count', () => store.count());
             put('y');
         };",
    );
    assert_eq!(got, "x=1; x:request ConstraintError; count=1; y=2");
}

/// §7.2 "check that a key could be injected into a value": the `DataError` of
/// add or put step 11, which takes no key from the generator.
#[test]
fn a_value_that_cannot_take_the_key_is_a_data_error() {
    let got = in_store(
        "{ keyPath: 'a.b', autoIncrement: true }",
        "[]",
        "attempt('number', () => store.put(5));
         attempt('hop', () => store.put({ a: 1 }));
         attempt('count', () => store.count());
         attempt('next', () => store.put({}));",
    );
    assert_eq!(got, "number:DataError; hop:DataError; count=0; next=1");
}
