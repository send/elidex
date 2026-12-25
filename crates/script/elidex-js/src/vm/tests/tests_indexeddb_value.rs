//! What IndexedDB stores as a **value** (W3C IDB §5.11 clone) and takes as a
//! **key** (§7.3 "convert a key to a value", §7.4 "convert a value to a key").
//!
//! Split out of `tests_indexeddb.rs` at touch time (CLAUDE.md's 1000-line rule;
//! Codex R8), joining the existing `_common` / `_cursor` / `_events` scenario
//! split. A value that has a structured clone is stored and read back equal.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm, STORED};

/// Runs `body` in an upgrade with an out-of-line store `store`, [`STORED`] in
/// scope, and returns the log once everything has settled.
fn stored_log(body: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             {STORED}
             const open = indexedDB.open('stored', 1);
             open.onupgradeneeded = () => {{
                 const store = open.result.createObjectStore('s');
                 {body}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join(', ')")
    })
}

#[test]
fn a_cyclic_value_is_stored() {
    assert_eq!(
        stored_log("const cyclic = {}; cyclic.self = cyclic; stored(store, 'cyclic', cyclic, 1);"),
        "cyclic:same"
    );
}

#[test]
fn a_date_value_is_stored() {
    assert_eq!(
        stored_log("stored(store, 'date', { d: new Date(0) }, 1);"),
        "date:same"
    );
}

#[test]
fn add_with_explicit_key_on_inline_store_throws_sync_data_error() {
    with_vm(|vm| {
        // R9 #1 / §4.5 add or put step 6: providing an explicit key to an inline-key store is
        // a deterministic DataError thrown SYNCHRONOUSLY from add()/put(), not
        // delivered as an async request error (only ConstraintError is async).
        vm.eval(
            "globalThis.__err = 'none';
             const open = indexedDB.open('db_sync_de', 1);
             open.onupgradeneeded = (e) => {
                 e.target.result.createObjectStore('s', { keyPath: 'id' });
             };
             open.onsuccess = (e) => {
                 const tx = e.target.result.transaction(['s'], 'readwrite');
                 const store = tx.objectStore('s');
                 try { store.add({ id: 1 }, 1); } // explicit key on inline store
                 catch (err) { globalThis.__err = err.name; }
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.__err"), "DataError");
    });
}

#[test]
fn live_descriptor_array_keys_observe_own_values_in_order() {
    with_vm(|vm| {
        assert!(eval_bool(
            vm,
            r"
            var a=[1], calls=0, b=[1,2];
            Object.defineProperty(a,'0',{value:1,writable:true,configurable:true});
            a[0]=2;
            Object.defineProperty(b,'0',{get(){calls++;b[1]=3;return a}});
            indexedDB.cmp(a,[2])===0 && indexedDB.cmp(b,[[2],3])===0 && calls===1;
        "
        ));
    });
}

#[test]
fn live_descriptor_array_key_rejects_holes_and_propagates_throws() {
    with_vm(|vm| {
        assert!(eval_bool(
            vm,
            r"
            var a=[1,2], b=[1], invalid=false, thrown=false;
            Object.setPrototypeOf(a,{1:3});
            Object.defineProperty(a,'0',{get(){a.length=1;return 1}});
            Object.defineProperty(b,'0',{get(){throw 42}});
            try{indexedDB.cmp(a,[1,3])}catch(e){invalid=e.name==='DataError'}
            try{indexedDB.cmp(b,[1])}catch(e){thrown=e===42}
            invalid && thrown;
        "
        ));
    });
}

#[test]
fn live_descriptor_storage_validates_the_current_index() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.result = 'pending';
             const open = indexedDB.open('live_index', 1);
             open.onupgradeneeded = e => e.target.result.createObjectStore('s');
             open.onsuccess = e => {
                 const tx = e.target.result.transaction(['s'], 'readwrite');
                 const store = tx.objectStore('s');
                 const a = [NaN];
                 Object.defineProperty(a,'0',{value:NaN,writable:true,enumerable:true,configurable:true});
                 a[0]=2;
                 store.add(a,1);
                 a[0]=NaN;
                 store.add(a,2);
                 const both = store.getAll();
                 both.onsuccess = () => globalThis.result = both.result.map(String).join();
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.result"), "2,NaN");
    });
}

#[test]
fn live_descriptor_aborting_key_getter_prevents_backend_write() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.result = 'pending';
             const open = indexedDB.open('abort_key', 1);
             open.onupgradeneeded = e => e.target.result.createObjectStore('s');
             open.onsuccess = e => {
                 const tx = e.target.result.transaction(['s'], 'readwrite');
                 const store = tx.objectStore('s');
                 const key = [1];
                 Object.defineProperty(key,'0',{get(){tx.abort();return 1}});
                 try { store.delete(key); } catch (err) { globalThis.result=err.name; }
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.result"),
            "TransactionInactiveError"
        );
    });
}

#[test]
fn live_index_replacement_table() {
    // In the reviver, install the test array before visiting the second item.
    let revive = "JSON.parse('[0,0]',function(k,v){
        if(k==='0'&&this!==a)this[1]=a;
        if(this===a)globalThis.out=v;
        return v;
    })";
    let store = "var open=indexedDB.open('replacement',1);
        open.onupgradeneeded=e=>e.target.result.createObjectStore('s');
        open.onsuccess=e=>{
            var s=e.target.result.transaction(['s'],'readwrite').objectStore('s');
            try { s.add(a,1); s.get(1).onsuccess=e=>globalThis.out=JSON.stringify(e.target.result); }
            catch(e){globalThis.out=e.name}
        };";
    for (site, read, expected) in [
        ("sort", "globalThis.out=a.sort()[0]", "3"),
        ("iterator", "globalThis.out=a.values().next().value", "3"),
        (
            "apply",
            "globalThis.out=(function(x){return x}).apply(null,a)",
            "3",
        ),
        ("reviver", revive, "3"),
        ("stringify", "globalThis.out=JSON.stringify(a)", "[3]"),
        (
            "replacer",
            "globalThis.out=JSON.stringify({1:1,2:2,3:3},a)",
            r#"{"3":3}"#,
        ),
        ("key", "globalThis.out=indexedDB.cmp(a,[3])", "0"),
        ("storage", store, "[3]"),
        ("entries", "Object.fromEntries(a)", "TypeError"),
        ("in", "globalThis.out=0 in a", "true"),
        (
            "own",
            "globalThis.out='';for(var k in a)globalThis.out+=k",
            "0",
        ),
        (
            "inherited",
            "globalThis.out='';for(var k in Object.create(a))globalThis.out+=k",
            "0",
        ),
        (
            "enumerable",
            "globalThis.out=Object.prototype.propertyIsEnumerable.call(a,'0')",
            "true",
        ),
        ("clone", "globalThis.out=structuredClone(a)[0]", "3"),
    ] {
        with_vm(|vm| {
            let initial = if site == "clone" { "()=>0" } else { "1" };
            vm.eval(&format!(
                "var a=[{initial}];
                 globalThis.out='unset';
                 Object.defineProperty(a,'0',{{value:2,writable:true,enumerable:true,configurable:true}});
                 a[0]=3;
                 try{{{read}}}catch(e){{globalThis.out=e.name}}"
            ))
            .unwrap();
            let actual = eval_string(vm, "String(globalThis.out)");
            assert_eq!(actual, expected, "{site}");
        });
    }
}

// IndexedDB §§4.5, 4.9, 5.11. The clone may run JS even without a JSON hook.
#[test]
fn clone_reentry_transaction_state() {
    for operation in ["s.add(v,2)", "s.put(v,1)", "cursor.update(v)"] {
        for (effect, expected) in [
            ("return 3", "outer,active"),
            (
                "tx.abort();return 3",
                "TransactionInactiveError,TransactionInactiveError",
            ),
            ("throw 42", "sentinel,active"),
        ] {
            with_vm(|vm| {
                let script = "
                    globalThis.log = [];
                    const open = indexedDB.open('getter',1);
                    open.onupgradeneeded = e => { e.target.result.createObjectStore('s'); };
                    open.onsuccess = e => {
                        const tx = e.target.result.transaction(['s'],'readwrite');
                        const s = tx.objectStore('s');
                        s.put(1,1);
                        const r = s.openCursor();
                        r.onsuccess = () => {
                            const cursor = r.result;
                            const v = {get x(){
                                try {s.put(2,2);} catch(e){log.push(e.name);}
                                try {s.delete(1);} catch(e){log.push(e.name);}
                                EFFECT;
                            }};
                            try {OPERATION;log.push('outer');}
                            catch(e){log.push(e===42?'sentinel':e.name);}
                            try {s.get(1);log.push('active');} catch(e){log.push(e.name);}
                        };
                    };"
                .replace("EFFECT", effect)
                .replace("OPERATION", operation);
                vm.eval(&script).unwrap();
                assert_eq!(
                    eval_string(vm, "globalThis.log.join()"),
                    format!("TransactionInactiveError,TransactionInactiveError,{expected}"),
                    "{operation} with {effect}"
                );
            });
        }
    }
}

/// The record holds an Array's own enumerable string-keyed properties; the
/// others are not serialized (HTML §2.7.4 step 28).
#[test]
fn an_array_keeps_its_named_properties() {
    assert_eq!(
        stored_log(
            "stored(store, 'k', Object.assign([1], { k: 5 }), 1);
             stored(store, 'deep', { a: [{ b: Object.assign([], { deep: 1 }) }] }, 2);
             stored(store, 'match', 'abc'.match(/b/), 3);
             const hidden = [1, 2];
             Object.defineProperty(hidden, 'h', { value: 1, enumerable: false });
             hidden[Symbol('y')] = 1;
             stored(store, 'hidden', hidden, 4);
             const g = store.get(4);
             g.onsuccess = () => __log.push(String([g.result.h, Object.getOwnPropertySymbols(g.result).length]));",
        ),
        "k:same, deep:same, match:same, hidden:same, ,0"
    );
}

#[test]
fn structured_clone_keeps_an_arrays_named_property() {
    with_vm(|vm| {
        assert!(eval_bool(
            vm,
            "structuredClone(Object.assign([1], { k: 5 })).k === 5"
        ));
    });
}

/// T-IDB-FAKE: an object that only inherits from an error prototype has no
/// `[[ErrorData]]`, so its clone is a plain object.
#[test]
fn an_object_on_an_error_prototype_is_stored_as_a_plain_object() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__out = 'pending';
             const open = indexedDB.open('db_error_forged', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const store = e.target.result.transaction(['s'], 'readwrite').objectStore('s');
                 const forged = Object.create(Error.prototype);
                 forged.k = 1;
                 try { store.add({ wrapped: forged }, 1); }
                 catch (err) { globalThis.__out = err.name; return; }
                 const g = store.get(1);
                 g.onsuccess = () => {
                     const w = g.result.wrapped;
                     globalThis.__out = (Object.getPrototypeOf(w) === Object.prototype) + ' '
                         + JSON.stringify(w);
                 };
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.__out"), "true {\"k\":1}");
    });
}

/// T-IDB-SUB: every object with `[[ErrorData]]` is stored by `add`, `put` and
/// `IDBCursor.update` as an Error, its name one of HTML §2.7.4 step 18.2's.
#[test]
fn an_error_object_is_stored() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             const open = indexedDB.open('db_error_kinds', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 class E extends TypeError {}
                 let caught;
                 try { null.x; } catch (x) { caught = x; }
                 const cases = {
                     subclass: new E('m'),
                     reprototyped: Object.setPrototypeOf(new TypeError('m'), {}),
                     wasm: new WebAssembly.CompileError('m'),
                     aggregate: new AggregateError([], 'm'),
                     caught,
                 };
                 const store = e.target.result.transaction(['s'], 'readwrite').objectStore('s');
                 const read = (name, message) => {
                     const g = store.get(name);
                     g.onsuccess = () => {
                         const w = g.result.wrapped;
                         __log.push([name, w instanceof Error, w.name, w.message === message].join(' '));
                     };
                 };
                 for (const [name, v] of Object.entries(cases)) {
                     store.add({ wrapped: v }, name);
                     read(name, v.message);
                 }
                 store.put({ wrapped: new E('m') }, 'put');
                 read('put', 'm');
                 store.put(1, 'row');
                 const r = store.openCursor(IDBKeyRange.only('row'));
                 r.onsuccess = () => {
                     r.result.update({ wrapped: new E('m') });
                     read('row', 'm');
                 };
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(', ')"),
            "subclass true TypeError true, reprototyped true TypeError true, \
             wasm true Error true, aggregate true Error true, caught true TypeError true, \
             put true TypeError true, row true TypeError true"
        );
    });
}

/// A record whose key holds U+0000 is listed like any other, in key order, by
/// the object store and by an index.
#[test]
fn a_key_that_holds_u0000_is_listed() {
    with_vm(|vm| {
        vm.eval(
            r"globalThis.__log = [];
             const show = (k) => JSON.stringify(k).replaceAll('\uFFFF', '~');
             const open = indexedDB.open('db_nul', 1);
             open.onupgradeneeded = () => {
                 const store = open.result.createObjectStore('s');
                 const index = store.createIndex('i', 'k');
                 const keys = [['a\0'], 'a\u0001', 'a\0b', ['a', 1], 'a\0', '\0\uFFFF', 'a', 'a\uFFFF'];
                 for (const k of keys) store.put({ k }, k);
                 const log = (name, r) => {
                     r.onsuccess = () => __log.push(name + ' ' + show(r.result));
                     r.onerror = () => __log.push(name + ' ' + r.error.name);
                 };
                 for (const [name, source] of [['store', store], ['index', index]]) {
                     log(name + ' keys', source.getAllKeys());
                     log(name + ' range', source.getAllKeys(IDBKeyRange.bound('a', 'a\0b', true)));
                     log(name + ' getKey', source.getKey('a\0'));
                     log(name + ' first', source.getKey(IDBKeyRange.lowerBound('a', true)));
                     const walked = [];
                     const r = source.openKeyCursor();
                     r.onsuccess = () => {
                         const c = r.result;
                         if (!c) { __log.push(name + ' cursor ' + show(walked)); return; }
                         walked.push(c.key);
                         if (c.key === 'a') c.continue('a\0b'); else c.continue();
                     };
                 }
                 const sorted = keys.slice().sort((a, b) => indexedDB.cmp(a, b));
                 __log.push('cmp ' + show(sorted));
             };",
        )
        .unwrap();
        let all = r#"["\u0000~","a","a\u0000","a\u0000b","a\u0001","a~",["a",1],["a\u0000"]]"#;
        let walked = r#"["\u0000~","a","a\u0000b","a\u0001","a~",["a",1],["a\u0000"]]"#;
        let mut want = vec![format!("cmp {all}")];
        for name in ["store", "index"] {
            want.push(format!("{name} keys {all}"));
            want.push(format!(r#"{name} range ["a\u0000","a\u0000b"]"#));
            want.push(format!(r#"{name} getKey "a\u0000""#));
            want.push(format!(r#"{name} first "a\u0000""#));
            want.push(format!("{name} cursor {walked}"));
        }
        want.sort();
        let log = eval_string(vm, "globalThis.__log.sort().join('\\n')");
        assert_eq!(log.lines().collect::<Vec<_>>(), want);
    });
}

/// An object of every kind that has a clone, at the top and nested, is stored
/// and read back equal.
#[test]
fn an_object_of_every_kind_is_stored() {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             {STORED}
             const kinds = [
                 ['Map', new Map([[1, 2]])],
                 ['Set', new Set([1])],
                 ['Date', new Date(0)],
                 ['RegExp', /a/g],
                 ['Error', new Error('m')],
                 ['ArrayBuffer', new ArrayBuffer(1)],
                 ['typed array', new Uint8Array(1)],
                 ['DataView', new DataView(new ArrayBuffer(1))],
                 ['Blob', new Blob(['x'])],
                 ['BigInt object', Object(1n)],
                 ['NaN object', new Number(NaN)],
                 ['object', {{ x: 1 }}],
                 ['array', [1]],
                 ['holes', [1, , 3]],
                 ['Number', new Number(1)],
                 ['String', new String('s')],
                 ['Boolean', new Boolean(false)],
             ];
             const run = (key) => {{
                 kinds.push(['CryptoKey', key]);
                 const open = indexedDB.open('db_kinds', 1);
                 open.onupgradeneeded = () => {{
                     const store = open.result.createObjectStore('s');
                     let next = 0;
                     for (const [name, value] of kinds) {{
                         for (const v of [value, {{ a: value }}, [[value]]]) {{
                             stored(store, name, v, next++);
                         }}
                     }}
                 }};
             }};
             crypto.subtle.importKey('raw', new Uint8Array(16), 'AES-CTR', false, ['encrypt'])
                 .then(run).catch((e) => __log.push('setup ' + e.name + ' ' + e.message));"
        ))
        .unwrap();
        let log = eval_string(vm, "globalThis.__log.join('\\n')");
        assert_eq!(log.lines().count(), 18 * 3, "{log}");
        assert!(log.lines().all(|line| line.ends_with(":same")), "{log}");
    });
}

/// T-IDB-MSG: the clone step converts a `message` that is a function, and the
/// Error is stored with that String.
#[test]
fn a_function_message_is_stored_as_its_string() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__out = 'pending';
             const open = indexedDB.open('db_error_message', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const store = e.target.result.transaction(['s'], 'readwrite').objectStore('s');
                 const message = function () {};
                 const err = new Error();
                 Object.defineProperty(err, 'message', { value: message });
                 store.add(err, 1);
                 const g = store.get(1);
                 g.onsuccess = () => __out = String(g.result.message === String(message));
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.__out"), "true");
    });
}
