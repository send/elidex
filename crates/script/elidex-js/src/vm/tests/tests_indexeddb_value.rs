//! IndexedDB **value / key marshalling** constraints — the `host/indexeddb/value.rs`
//! surface (W3C IDB §5.11 clone, §7.3 "convert a key to a value", §7.4 "convert a
//! value to a key").
//!
//! Split out of `tests_indexeddb.rs` at touch time (CLAUDE.md's 1000-line rule;
//! Codex R8), joining the existing `_common` / `_cursor` / `_events` scenario
//! split. Every case here pins the same thing: which JS values may cross into the
//! backend — as a **value** (structured-cloneable *and* faithfully JSON-storable)
//! or as a **key** (§7.4) — and which are **rejected** rather than silently
//! corrupted by the interim JSON storage.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm};

#[test]
fn add_cyclic_value_throws_data_clone_error() {
    with_vm(|vm| {
        // R8 / §5.11: a value that cannot be serialized for storage (a cyclic
        // object — the JSON copy rejects it with TypeError) surfaces as
        // DataCloneError, not that TypeError.
        vm.eval(
            "globalThis.__err = 'none';
             const open = indexedDB.open('db_clone', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const tx = e.target.result.transaction(['s'], 'readwrite');
                 const cyclic = {}; cyclic.self = cyclic;
                 try { tx.objectStore('s').add(cyclic, 1); }
                 catch (err) { globalThis.__err = err.name; }
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.__err"), "DataCloneError");
    });
}

#[test]
fn date_is_not_a_valid_key() {
    with_vm(|vm| {
        // §7.4 admits Date keys, but index keys are read from the stored JSON
        // and a result key has no Date form (see `host/indexeddb/value.rs`) —
        // deferred to `#11-idb-binary-key`.  Until the backend lands, the VM now has a
        // `Date` builtin, so a Date key is reachable and must be a DataError
        // rather than an explicit-key-only half-support.  Exercised
        // synchronously via `indexedDB.cmp` → `js_to_idb_key`.
        assert!(eval_bool(
            vm,
            "(() => { try { indexedDB.cmp(new Date(1000), new Date(2000)); return false; } \
             catch (e) { return e.name === 'DataError'; } })()"
        ));
    });
}

#[test]
fn add_date_value_throws_data_clone_error() {
    with_vm(|vm| {
        // A Date is structured-cloneable but not JSON-representable: the
        // JSON copy would silently persist `{}`.
        // Reject with DataCloneError — same stance as Error / RegExp / Blob
        // values — until `#11-idb-structured-clone-storage` lands.
        vm.eval(
            "globalThis.__err = 'none';
             const open = indexedDB.open('db_date_clone', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const tx = e.target.result.transaction(['s'], 'readwrite');
                 try { tx.objectStore('s').add({ d: new Date(0) }, 1); }
                 catch (err) { globalThis.__err = err.name; }
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.__err"), "DataCloneError");
    });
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
fn lone_surrogate_string_key_is_rejected() {
    with_vm(|vm| {
        // R9 #4: an unpaired-surrogate string key has no UTF-8 representation
        // and would alias under the backend's UTF-8 key storage — reject with
        // DataError rather than lossy-convert.
        assert!(eval_bool(
            vm,
            "(() => { try { indexedDB.cmp('\\uD800', 'a'); return false; } \
             catch (e) { return e.name === 'DataError'; } })()"
        ));
        // A well-formed surrogate pair (😀) is a valid key — no false reject.
        assert!(eval_bool(
            vm,
            "(() => { try { indexedDB.cmp('\\uD83D\\uDE00', 'a'); return true; } \
             catch (e) { return false; } })()"
        ));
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
                 try { store.add(a,2); } catch (err) { globalThis.result=err.name; }
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "globalThis.result"), "DataCloneError");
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

/// `#11-idb-structured-clone-storage`: the storage form holds an Array's
/// elements only, so an Array with another own enumerable string-keyed property
/// is refused (the specification stores and keeps it).  Non-enumerable and
/// symbol-keyed ones are not part of what is refused.
#[test]
fn an_array_with_a_named_property_is_not_storable() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             const open = indexedDB.open('db_array_props', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const s = e.target.result.transaction('s', 'readwrite').objectStore('s');
                 const attempt = (value) => {
                     try { s.put(value, 1); __log.push('stored'); }
                     catch (err) {
                         const named = /property named '(\\w+)'/.exec(err.message);
                         __log.push(err.name + ' ' + (named && named[1]));
                     }
                 };
                 attempt(Object.assign([1], { k: 5 }));
                 attempt({ a: [{ b: Object.assign([], { deep: 1 }) }] });
                 attempt('abc'.match(/b/));
                 const hidden = [1, 2];
                 Object.defineProperty(hidden, 'h', { value: 1, enumerable: false });
                 hidden[Symbol('y')] = 1;
                 attempt(hidden);
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(', ')"),
            "DataCloneError k, DataCloneError deep, DataCloneError index, stored"
        );
    });
}

/// The refusal above is IndexedDB storage's alone.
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
/// `[[ErrorData]]`, so its clone is a plain object, which JSON storage holds.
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

/// T-IDB-SUB: every object with `[[ErrorData]]` is refused, whatever its
/// prototype, by `add`, `put` and `IDBCursor.update` (VM-defined, until
/// `#11-idb-structured-clone-storage`).
#[test]
fn no_error_object_is_stored() {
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
                 for (const [name, v] of Object.entries(cases)) {
                     try {
                         store.add({ wrapped: v }, name);
                         globalThis.__log.push(name + ':STORED');
                     } catch (err) {
                         globalThis.__log.push(name + ':' + err.name);
                     }
                 }
                 const refused = (name, write) => {
                     try { write(); globalThis.__log.push(name + ':STORED'); }
                     catch (err) { globalThis.__log.push(name + ':' + err.name); }
                 };
                 refused('put', () => store.put({ wrapped: new E('m') }, 'put'));
                 store.put(1, 'row');
                 const r = store.openCursor();
                 r.onsuccess = () => {
                     refused('update', () => r.result.update({ wrapped: new E('m') }));
                 };
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "subclass:DataCloneError,reprototyped:DataCloneError,wasm:DataCloneError,\
             aggregate:DataCloneError,caught:DataCloneError,put:DataCloneError,\
             update:DataCloneError"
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

/// Every kind of object the clone step passes on: the JSON storage form holds
/// the kinds below the line, and an object of any other kind is refused by name,
/// not stored as something else (VM-defined; `#11-idb-structured-clone-storage`).
#[test]
fn an_object_the_storage_form_cannot_hold_is_refused() {
    with_vm(|vm| {
        vm.eval(
            r"globalThis.__log = [];
             const refused = [
                 ['a Map', new Map([[1, 2]])],
                 ['a Set', new Set([1])],
                 ['a Date', new Date(0)],
                 ['a RegExp', /a/g],
                 ['an Error', new Error('m')],
                 ['an ArrayBuffer', new ArrayBuffer(1)],
                 ['a typed array', new Uint8Array(1)],
                 ['a DataView', new DataView(new ArrayBuffer(1))],
                 ['a Blob', new Blob(['x'])],
                 ['a BigInt object', Object(1n)],
             ];
             const held = [{ x: 1 }, [1], [1, , 3], new Number(1), new String('s'), new Boolean(false)];
             const attempt = (store, value) => {
                 try {
                     const r = store.get((store.put(value, 1), 1));
                     return new Promise((resolve) => {
                         r.onsuccess = () => resolve('stored ' + JSON.stringify(r.result));
                     });
                 } catch (e) { return e.name + ': ' + e.message.split(' is not yet')[0]; }
             };
             const run = async (key) => {
                 refused.push(['a CryptoKey', key]);
                 const open = indexedDB.open('db_kinds', 1);
                 open.onupgradeneeded = () => {
                     const store = open.result.createObjectStore('s');
                     for (const [name, value] of refused) {
                         for (const v of [value, { a: value }, [[value]]]) {
                             const got = attempt(store, v);
                             if (got !== 'DataCloneError: ' + name) {
                                 Promise.resolve(got).then((g) => __log.push(name + ' -> ' + g));
                             }
                         }
                     }
                     for (const v of held) {
                         Promise.resolve(attempt(store, v)).then((g) => __log.push(g));
                     }
                 };
             };
             crypto.subtle.importKey('raw', new Uint8Array(16), 'AES-CTR', false, ['encrypt'])
                 .then(run).catch((e) => __log.push('setup ' + e.name + ' ' + e.message));",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join('\\n')"),
            "stored {\"x\":1}\nstored [1]\nstored [1,null,3]\nstored 1\nstored \"s\"\nstored false"
        );
    });
}

/// T-IDB-MSG: the clone step converts a `message` that is a function, so the
/// refusal is that of the storable check.
#[test]
fn a_function_message_reaches_the_storable_check() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__out = 'pending';
             const open = indexedDB.open('db_error_message', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const store = e.target.result.transaction(['s'], 'readwrite').objectStore('s');
                 const err = new Error();
                 Object.defineProperty(err, 'message', { value: function () {} });
                 try { store.add(err, 1); globalThis.__out = 'STORED'; }
                 catch (x) { globalThis.__out = x.name + ': ' + x.message; }
             };",
        )
        .unwrap();
        let out = eval_string(vm, "globalThis.__out");
        assert!(
            out.starts_with("DataCloneError: ") && out.contains("an Error is not yet storable"),
            "{out}"
        );
    });
}
