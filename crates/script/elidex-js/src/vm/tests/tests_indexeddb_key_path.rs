//! IndexedDB key paths: what a path reads from a value (§7.1), the step 11
//! `DataError`s of add()/put(), and which paths are valid (§2.5).

#![cfg(feature = "engine")]

use elidex_indexeddb::key_path::{could_inject, extract_key, KeyPath, KeyPathEval};
use elidex_indexeddb::IdbKey;

use super::super::host::indexeddb::value::{clone_for_storage, JsCloneValue};
use super::super::value::JsValue;
use super::super::Vm;
use super::tests_indexeddb_common::{eval_string, with_vm, ATTEMPT};

/// §2.6 / §6.1 store a record step 5.1: an index key is the §7.1 extraction on
/// the stored value, for records put after and before `createIndex`.
#[test]
fn x20_index_keys_follow_the_key_path_algorithm() {
    for index_first in [true, false] {
        with_vm(|vm| {
            vm.eval(&format!(
                "globalThis.__log = [];
                 const o = indexedDB.open('x20', 1);
                 o.onupgradeneeded = (e) => {{
                     const s = e.target.result.createObjectStore('s');
                     const index = () => {{
                         s.createIndex('len', 's.length');
                         s.createIndex('whole', '');
                         s.createIndex('tags', 'tags', {{ multiEntry: true }});
                         s.createIndex('n', 'n');
                         s.createIndex('t', 't');
                     }};
                     if ({index_first}) index();
                     s.put({{ s: 'abc' }}, 1);
                     s.put('v', 2);
                     s.put({{ tags: [1, 1, {{}}, 2] }}, 3);
                     s.put({{ n: null }}, 4);
                     // Storage-form difference: the clone's String wrapper is an
                     // invalid key, the stored JSON holds 'ab'
                     // (#11-idb-structured-clone-storage).
                     s.put({{ t: new String('ab') }}, 5);
                     if (!{index_first}) index();
                 }};
                 o.onsuccess = (e) => {{
                     const s = e.target.result.transaction('s').objectStore('s');
                     const read = (name, req) => {{
                         req.onsuccess = () => __log.push(name + '=' + req.result);
                     }};
                     read('len', s.index('len').getKey(3));
                     read('whole', s.index('whole').getKey('v'));
                     read('wholeCount', s.index('whole').count());
                     read('tag1', s.index('tags').getKey(1));
                     read('tag2', s.index('tags').getKey(2));
                     read('tagCount', s.index('tags').count());
                     read('nCount', s.index('n').count());
                     read('t', s.index('t').getKey('ab'));
                 }};"
            ))
            .unwrap();
            assert_eq!(
                eval_string(vm, "globalThis.__log.join(',')"),
                "len=1,whole=2,wholeCount=1,tag1=3,tag2=3,tagCount=2,nCount=0,t=5",
                "index_first: {index_first}"
            );
        });
    }
}

/// §4.5 add or put steps 11.1, 11.2 and 11.4.2.
#[test]
fn x15_put_step_11_throws_data_error_at_the_call() {
    with_vm(|vm| {
        vm.eval(ATTEMPT).unwrap();
        vm.eval(
            "globalThis.__log = [];
             const o = indexedDB.open('x15', 1);
             o.onupgradeneeded = (e) => {
                 const db = e.target.result;
                 db.createObjectStore('gen', { keyPath: 'id', autoIncrement: true });
                 db.createObjectStore('deep', { keyPath: 'a.b', autoIncrement: true });
                 db.createObjectStore('len', { keyPath: 's.length' });
             };
             o.onsuccess = (e) => {
                 const tx = e.target.result.transaction(['gen', 'deep', 'len'], 'readwrite');
                 const put = (name, value) =>
                     attempt(name, () => tx.objectStore(name).put(value));
                 put('gen', { id: {} });     // 11.2: invalid key
                 put('deep', { a: 1 });      // 11.4.2: cannot inject
                 put('len', { s: 'abc' });   // 11.1: String length
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "gen:DataError,deep:DataError,len=3"
        );
    });
}

/// §4.5 createIndex step 7: a valid key path (§2.5) is built of ECMAScript
/// `IdentifierName`s (ECMA-262 §12.7.1), not only ASCII ones.
#[test]
fn x21_create_index_accepts_unicode_identifier_names() {
    with_vm(|vm| {
        vm.eval(
            r"globalThis.__log = [];
             const o = indexedDB.open('x21', 1);
             o.onupgradeneeded = (e) => {
                 const s = e.target.result.createObjectStore('s');
                 for (const path of ['café', '名前', 'a.$b', 'a\u200Cb', 'a.0']) {
                     try { s.createIndex(path, path); __log.push('ok'); }
                     catch (err) { __log.push(err.name); }
                 }
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "ok,ok,ok,ok,SyntaxError"
        );
    });
}

/// §4.4 createObjectStore steps 5, 6 and 8, in this order: the key path is not
/// valid, the name exists, a key generator with an empty path.
#[test]
fn x21_create_object_store_checks_in_step_order() {
    with_vm(|vm| {
        vm.eval(
            r"globalThis.__log = [];
             const o = indexedDB.open('x21-store', 1);
             o.onupgradeneeded = (e) => {
                 const db = e.target.result;
                 const make = (name, options) => {
                     let outcome = 'ok';
                     try { db.createObjectStore(name, options); }
                     catch (err) { outcome = err.name; }
                     const there = db.objectStoreNames.includes(name) ? 'there' : 'absent';
                     __log.push(outcome + ' ' + there);
                 };
                 make('bad', { keyPath: 'a.0' });
                 for (const path of ['café', '名前', 'a.$b', 'a\u200Cb']) make(path, { keyPath: path });
                 make('existing');
                 make('existing', { keyPath: 'a.0', autoIncrement: true });
                 make('existing', { keyPath: '', autoIncrement: true });
                 make('fresh', { keyPath: '', autoIncrement: true });
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(', ')"),
            "SyntaxError absent, ok there, ok there, ok there, ok there, ok there, \
             SyntaxError there, ConstraintError there, InvalidAccessError absent"
        );
    });
}

/// Open a database whose store `s` is created with `options` (plus `upgrade`,
/// with `s` in scope), run `body` in a `readwrite` transaction `tx` on it, and
/// return the log once everything has settled.
fn in_transaction(options: &str, upgrade: &str, body: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             const o = indexedDB.open('in-tx', 1);
             o.onupgradeneeded = (e) => {{
                 const s = e.target.result.createObjectStore('s', {options});
                 {upgrade}
             }};
             o.onsuccess = (e) => {{
                 const tx = e.target.result.transaction('s', 'readwrite');
                 const s = tx.objectStore('s');
                 tx.oncomplete = () => __log.push('complete');
                 {body}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('; ')")
    })
}

/// A generated key that the JSON storage form cannot take at the key path (into
/// an Array, or into or beneath a primitive wrapper) is refused at the call,
/// although §7.2 could inject it (`#11-idb-structured-clone-storage`).  Nothing
/// is stored, the generator does not advance and the transaction stays usable.
#[test]
fn a_generated_key_the_storage_form_cannot_take_is_a_data_clone_error() {
    for (path, value) in [
        ("id", "[1, 2]"),
        ("a.b", "{ a: [] }"),
        ("a.b", "{ a: new Number(1) }"),
        ("id", "new String('x')"),
    ] {
        let log = in_transaction(
            &format!("{{ keyPath: '{path}', autoIncrement: true }}"),
            "",
            &format!(
                "try {{ s.put({value}); __log.push('stored'); }}
                 catch (err) {{ __log.push(err.name); }}
                 s.put({{}}).onsuccess = (e) => __log.push('key ' + e.target.result);
                 s.count().onsuccess = (e) => __log.push('count ' + e.target.result);"
            ),
        );
        assert_eq!(
            log, "DataCloneError; key 1; count 1; complete",
            "{path} / {value}"
        );
    }
}

/// Key injection reads the stored JSON with the reader the indexes use: a value
/// it refuses fails the operation (`#11-idb-structured-clone-storage`).
#[test]
fn key_injection_into_an_unreadable_value_is_an_unknown_error() {
    let log = in_transaction(
        "{ keyPath: 'id', autoIncrement: true }",
        "",
        r"const r = s.put({ s: '\ud800' });
         r.onerror = (e) => {
             e.preventDefault();
             const read = r.error.message.includes('cannot be read for key injection');
             __log.push(r.error.name + ' ' + read);
         };",
    );
    assert_eq!(log, "UnknownError true; complete");
}

/// A number read back from the stored JSON is the number that was stored: the
/// index key of a record equals its store key.
#[test]
fn an_index_key_is_the_exact_number_of_the_value() {
    let log = in_transaction(
        "{ keyPath: 'n' }",
        "s.createIndex('n', 'n');",
        "const x = 0.9452706955539223;
         s.put({ n: x });
         const index = s.index('n');
         index.get(x).onsuccess = (e) => __log.push('get ' + (e.target.result?.n === x));
         index.openKeyCursor().onsuccess = (e) => {
             const c = e.target.result;
             if (!c) return;
             __log.push('keys ' + (c.key === x) + ' ' + (c.primaryKey === x));
             c.continue();
         };",
    );
    assert_eq!(log, "get true; keys true true; complete");
}

/// A value rewritten to hold its generated key keeps the script's property
/// order.
#[test]
fn key_injection_keeps_the_property_order() {
    let log = in_transaction(
        "{ keyPath: 'id', autoIncrement: true }",
        "",
        "s.put({ z: 1, a: 2 });
         s.get(1).onsuccess = (e) => __log.push(Object.keys(e.target.result).join());",
    );
    assert_eq!(log, "z,a,id; complete");
}

/// Run `body` against store `s` (created with `options`, holding `seed`), with
/// `store`, [`ATTEMPT`]'s `attempt` and `cursor` (on the first record) in scope,
/// then log the stored records.
fn run(options: &str, seed: &str, body: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             {ATTEMPT}
             const o = indexedDB.open('run', 1);
             o.onupgradeneeded = (e) => {{
                 const s = e.target.result.createObjectStore('s', {options});
                 {seed}
             }};
             o.onsuccess = (e) => {{
                 const store = e.target.result.transaction('s', 'readwrite').objectStore('s');
                 let done = false;
                 store.openCursor().onsuccess = (ev) => {{
                     if (done) return;
                     done = true;
                     const cursor = ev.target.result;
                     {body}
                     attempt('all', () => store.getAll());
                 }};
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('; ')")
    })
}

/// X15 (iv): §4.5 add or put step 6 precedes step 8, the key conversion, which
/// can run a getter.
#[test]
fn x15_iv_step_6_precedes_the_key_conversion() {
    assert_eq!(
        run(
            "{ keyPath: 'id' }",
            "",
            "const key = Object.defineProperty([], '0', { get() { throw 1; }, enumerable: true });
             attempt('put', () => store.put({}, key));",
        ),
        "put:DataError; all=[]"
    );
}

/// X15 (vi): step 11.1 reads the clone, where a primitive wrapper is an Object:
/// not a key (§7.4), but with the own `length` of a String exotic object
/// (ECMA-262 §10.4.3.4).
#[test]
fn x15_vi_step_11_reads_the_clone() {
    assert_eq!(
        run(
            "{ keyPath: 'id', autoIncrement: true }",
            "",
            "attempt('number', () => store.put({ id: new Number(5) }));
             attempt('string', () => store.put({ id: new String('a') }));
             attempt('boolean', () => store.put({ id: new Boolean(true) }));",
        ),
        "number:DataError; string:DataError; boolean:DataError; all=[]"
    );
    assert_eq!(
        run(
            "{ keyPath: 't.length' }",
            "",
            "attempt('put', () => store.put({ t: new String('ab') }));",
        ),
        r#"put=2; all=[{"t":"ab"}]"#
    );
}

/// A key found on an Array's own named property passes step 11, and the value
/// is then refused: the storage form holds an Array's elements only
/// (`#11-idb-structured-clone-storage`; the spec stores it).
#[test]
fn a_key_on_an_array_property() {
    assert_eq!(
        run(
            "{ keyPath: 'a.k' }",
            "",
            "const value = (k) => ({ a: Object.assign([1], { k }) });
             attempt('number', () => store.put(value(5)));
             attempt('date', () => store.put(value(new Date(0))));
             attempt('nested', () => store.put(value([[new Date(0)]])));
             attempt('binary', () => store.put(value(new Uint8Array(1))));",
        ),
        "number:DataCloneError; date:DataCloneError; nested:DataCloneError; \
         binary:DataCloneError; all=[]"
    );
}

/// X15 (viii): the clone is stored without running script (HTML §2.7.4
/// `StructuredSerializeInternal` has no `toJSON` or `valueOf` step).  The spec
/// keeps the wrappers; the storage form opens them
/// (`#11-idb-structured-clone-storage`).
#[test]
fn x15_viii_storing_the_clone_runs_no_script() {
    assert_eq!(
        run(
            "{}",
            "",
            "const hook = (name) => function () { __log.push('ran ' + name); return 'hooked'; };
             Object.prototype.toJSON = hook('toJSON');
             Number.prototype.valueOf = hook('valueOf');
             String.prototype.toString = hook('toString');
             Object.defineProperty(Array.prototype, '1', { get: hook('hole'), configurable: true });
             try {
                 attempt('put', () => store.put(
                     { a: 1, n: new Number(5), s: new String('x'), b: new Boolean(false),
                       h: [1, , { c: 3 }] }, 5));
             } finally {
                 delete Object.prototype.toJSON;
                 delete Array.prototype[1];
             }",
        ),
        r#"put=5; all=[{"a":1,"n":5,"s":"x","b":false,"h":[1,null,{"c":3}]}]"#
    );
}

/// X19: §4.9 `IDBCursor` update step 9.2 throws for a failure, an invalid key and
/// any key but the cursor's, read from the clone and before the storage guard.
#[test]
fn x19_cursor_update_checks_the_key_of_the_clone() {
    assert_eq!(
        run(
            "{ keyPath: 'id' }",
            "s.put({ id: 1 });",
            "attempt('failure', () => cursor.update({}));
             attempt('invalid', () => cursor.update({ id: {} }));
             attempt('other', () => cursor.update({ id: 2 }));
             attempt('wrapper', () => cursor.update({ id: new Number(1) }));
             attempt('guard', () => cursor.update({ id: 1, x: NaN }));
             attempt('other first', () => cursor.update({ id: 9, x: NaN }));
             attempt('binary', () => cursor.update({ id: new Uint8Array([1]) }));
             attempt('date', () => cursor.update({ id: new Date(1) }));",
        ),
        r#"failure:DataError; invalid:DataError; other:DataError; wrapper:DataError; guard:DataCloneError; other first:DataError; binary:DataError; date:DataError; all=[{"id":1}]"#
    );
    assert_eq!(
        run(
            "{ keyPath: 's.length' }",
            "s.put({ s: 'ab' });",
            "attempt('same', () => cursor.update({ s: 'cd' }));",
        ),
        r#"same=2; all=[{"s":"cd"}]"#
    );
    assert_eq!(
        run(
            "{}",
            "s.put('v', 1);",
            "attempt('out-of-line', () => cursor.update({}));",
        ),
        "out-of-line=1; all=[{}]"
    );
}

/// The structured clone of the value of `source`.
fn cloned(vm: &mut Vm, source: &str) -> JsValue {
    let value = vm.eval(source).unwrap();
    let gc = std::mem::replace(&mut vm.inner.gc_enabled, false);
    let clone = clone_for_storage(&mut vm.inner, value).unwrap();
    vm.inner.gc_enabled = gc;
    clone
}

/// The crate's `extract_key_table` (`key_path.rs`), read from clones, with the
/// values JSON cannot hold.
#[test]
fn js_clone_value_extract_key_table() {
    use KeyPathEval::{Failure, Invalid, Key};
    let n = |n: f64| Key(IdbKey::Number(n));
    let s = |s: &str| Key(IdbKey::string(s));
    let units = |units: &[u16]| Key(IdbKey::String(units.to_vec()));
    let bytes = |bytes: &[u8]| Key(IdbKey::Binary(bytes.to_vec()));
    let array = |keys: &[f64]| {
        Key(IdbKey::Array(
            keys.iter().map(|k| IdbKey::Number(*k)).collect(),
        ))
    };
    let nested = |depth: usize| format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let (deepest, too_deep) = (nested(64), nested(65));
    let cases = [
        ("({ a: { b: { c: 7 } } })", "a.b.c", n(7.0)),
        ("({ name: 'bob' })", "id", Failure),
        ("({})", "toString", Failure), // inherited only
        ("({ a: 1 })", "a.b", Failure),
        ("({ a: undefined })", "a", Failure),
        ("({ a: null })", "a", Invalid),
        ("'v'", "", s("v")),
        ("({})", "", Invalid),
        ("true", "", Invalid),
        ("10n", "", Invalid),
        ("/x/", "", Invalid),
        ("new Map()", "", Invalid),
        // `length`
        ("'abc'", "length", n(3.0)),
        ("'😀'", "length", n(2.0)),
        ("[]", "length", n(0.0)),
        ("[1, , 3]", "length", n(3.0)),
        ("({ s: 'abc' })", "s.length.x", Failure),
        ("({ t: new String('ab') })", "t.length", n(2.0)),
        ("({ length: 9 })", "length", n(9.0)),
        // Numbers and Dates
        ("NaN", "", Invalid),
        ("-Infinity", "", n(f64::NEG_INFINITY)),
        ("new Date(5)", "", Key(IdbKey::Date(5.0))),
        ("new Date(NaN)", "", Invalid),
        (
            "({ d: [new Date(5)] })",
            "d",
            Key(IdbKey::Array(vec![IdbKey::Date(5.0)])),
        ),
        // Strings
        ("'😀'", "", s("😀")),
        ("'\\uD800'", "", units(&[0xD800])),
        ("'\\uDC00a'", "", units(&[0xDC00, 0x61])),
        // Binary
        ("new ArrayBuffer(1)", "", bytes(&[0])),
        ("new Uint8Array([7, 8, 9]).subarray(1)", "", bytes(&[8, 9])),
        ("new DataView(new ArrayBuffer(4), 1, 2)", "", bytes(&[0, 0])),
        (
            "[1, new Uint8Array(1)]",
            "",
            Key(IdbKey::Array(vec![
                IdbKey::Number(1.0),
                IdbKey::Binary(vec![0]),
            ])),
        ),
        ("[new Uint8Array(1), {}]", "", Invalid),
        ("[{}, new Uint8Array(1)]", "", Invalid),
        // Wrappers
        ("new Number(1)", "", Invalid),
        ("new String('a')", "", Invalid),
        ("new Boolean(true)", "", Invalid),
        ("[new Number(1)]", "", Invalid),
        // Arrays
        ("[1, 2]", "", array(&[1.0, 2.0])),
        ("[1, , 3]", "", Invalid),
        ("[1, undefined]", "", Invalid),
        ("const cycle = [1]; cycle.push(cycle); cycle", "", Invalid),
        ("const twice = [1]; [twice, twice]", "", Invalid),
        ("Object.assign([1], { k: 5 })", "k", n(5.0)),
        ("Object.assign([1], { k: 5 })", "", array(&[1.0])),
        ("Object.assign([1], { k: undefined })", "k", Failure),
        (&too_deep, "", Invalid),
        // Blob
        ("new Blob(['abc'], { type: 'text/plain' })", "size", n(3.0)),
        (
            "new Blob(['abc'], { type: 'text/plain' })",
            "type",
            s("text/plain"),
        ),
        (
            "new Blob(['abc'], { type: 'text/plain' })",
            "type.length",
            n(10.0),
        ),
        ("new Blob(['abc'])", "name", Failure),
        ("new Blob(['abc'])", "", Invalid),
    ];
    with_vm(|vm| {
        for (source, path, expected) in &cases {
            let clone = cloned(vm, source);
            let path_value = KeyPath::String((*path).to_owned());
            let got = extract_key(&mut JsCloneValue(&mut vm.inner), clone, &path_value, false);
            assert_eq!(got, *expected, "{source} / {path}");
        }
        let clone = cloned(vm, &deepest);
        let whole = KeyPath::String(String::new());
        let got = extract_key(&mut JsCloneValue(&mut vm.inner), clone, &whole, false);
        assert!(matches!(got, Key(_)), "depth 64");
    });
}

/// §7.1 step 4 for a File.  Read without a clone: the VM's structured clone
/// refuses a File (`#11-file-filelist-serializable`).
#[test]
fn js_clone_value_reads_a_file() {
    use KeyPathEval::{Invalid, Key};
    with_vm(|vm| {
        let file = vm
            .eval("new File(['ab'], 'f.txt', { type: 'text/x', lastModified: 12 })")
            .unwrap();
        for (path, expected) in [
            ("size", Key(IdbKey::Number(2.0))),
            ("type", Key(IdbKey::string("text/x"))),
            ("name", Key(IdbKey::string("f.txt"))),
            ("lastModified", Key(IdbKey::Number(12.0))),
            ("", Invalid),
        ] {
            let key_path = KeyPath::String(path.to_owned());
            let got = extract_key(&mut JsCloneValue(&mut vm.inner), file, &key_path, false);
            assert_eq!(got, expected, "{path}");
        }
    });
}

#[test]
fn js_clone_value_list_multi_entry_and_injection_tables() {
    use KeyPathEval::{Failure, Invalid, Key};
    let array = |keys: &[f64]| {
        Key(IdbKey::Array(
            keys.iter().map(|k| IdbKey::Number(*k)).collect(),
        ))
    };
    with_vm(|vm| {
        let list = KeyPath::List(vec!["a".into(), "b".into()]);
        for (source, expected) in [
            ("({ a: 1, b: 2 })", array(&[1.0, 2.0])),
            ("({ a: 1, b: undefined })", Failure),
            ("({ a: 1, b: {} })", Invalid),
            ("(() => { const a = [1]; return { a, b: a }; })()", Invalid),
        ] {
            let clone = cloned(vm, source);
            let got = extract_key(&mut JsCloneValue(&mut vm.inner), clone, &list, false);
            assert_eq!(got, expected, "{source}");
        }
        let whole = KeyPath::String(String::new());
        for (source, expected) in [
            (
                "[2, 1, , 1, {}, NaN, new Uint8Array(1), new Number(3), 2, new Uint8Array(1)]",
                Key(IdbKey::Array(vec![
                    IdbKey::Number(1.0),
                    IdbKey::Number(2.0),
                    IdbKey::Binary(vec![0]),
                ])),
            ),
            // A sparse Array costs its entries and not its length.
            (
                "(() => { const a = [1]; a[4294967294] = 2; return a; })()",
                array(&[1.0, 2.0]),
            ),
            ("({})", Invalid),
        ] {
            let clone = cloned(vm, source);
            let got = extract_key(&mut JsCloneValue(&mut vm.inner), clone, &whole, true);
            assert_eq!(got, expected, "{source}");
        }
        for (source, path, expected) in [
            ("({ a: 1 })", "a.b", false),
            ("({ a: undefined })", "a.b", false),
            ("({})", "a.b", true),
            ("({ a: {} })", "a.b", true),
            ("({ a: [] })", "a.b", true),
            ("({ a: new Number(1) })", "a.b", true),
            ("({ a: new String('x') })", "a.length.b", false),
            ("'v'", "id", false),
        ] {
            let clone = cloned(vm, source);
            let got = could_inject(&mut JsCloneValue(&mut vm.inner), clone, path);
            assert_eq!(got, expected, "{source} / {path}");
        }
    });
}
