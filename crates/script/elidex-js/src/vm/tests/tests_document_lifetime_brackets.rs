//! Objects whose state is in a table of the VM stay usable in the bind brackets
//! after the one that made them.

#![cfg(feature = "engine")]

use std::time::Instant;

use super::super::Vm;
use super::tests_document_lifetime_stores::FUNCREF_MODULE;
use super::tests_indexeddb_common::{eval_string, Page};
use super::tests_wasm::{ANSWER_MODULE_BYTES_JS, MEM_WRITE_MODULE_BYTES};

/// Runs `first` in one bracket and then each expression of `later` in a bracket of
/// its own, with what it must be as a string.
fn across(first: &str, later: &[(&str, &str)]) {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| vm.eval(first).unwrap());
    for (expression, want) in later {
        let got = page.with_bound(&mut vm, |vm| {
            eval_string(vm, &format!("String({expression})"))
        });
        assert_eq!(got, *want, "{expression}");
    }
}

/// Makes an HMAC key and keeps it as `k`.
const KEY: &str = "crypto.subtle
    .generateKey({ name: 'HMAC', hash: 'SHA-256' }, true, ['sign', 'verify'])
    .then((key) => { globalThis.k = key; globalThis.a = key.algorithm; });";

#[test]
fn k1_a_key() {
    across(
        KEY,
        &[
            ("k.type", "secret"),
            ("k.extractable", "true"),
            ("k.algorithm.name", "HMAC"),
            ("k.usages.length", "2"),
            ("k.algorithm === a", "true"),
            ("structuredClone(k).type", "secret"),
            (
                "void crypto.subtle.sign('HMAC', k, new Uint8Array(1))
                     .then((mac) => { globalThis.mac = mac; })",
                "undefined",
            ),
            ("mac.byteLength", "32"),
        ],
    );
}

#[test]
fn k2_a_key_in_a_timer() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        vm.eval(KEY).unwrap();
        vm.eval("setTimeout(() => { globalThis.seen = k.type; }, 0);")
            .unwrap();
    });
    let fired = page.with_bound(&mut vm, |vm| vm.inner.drain_timers(Instant::now()));
    assert_eq!(fired, [Ok(())]);
    let seen = page.with_bound(&mut vm, |vm| eval_string(vm, "seen"));
    assert_eq!(seen, "secret");
}

#[test]
fn k3_an_instance_and_its_exports() {
    across(
        &format!(
            "globalThis.i = new WebAssembly.Instance(
                 new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}));
             globalThis.i2 = new WebAssembly.Instance(
                 new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}));
             globalThis.e = i2.exports;
             globalThis.f = e.main;"
        ),
        &[
            ("i.exports.main()", "42"),
            ("f()", "42"),
            ("i2.exports === e", "true"),
        ],
    );
}

#[test]
fn k4_a_memory_and_its_buffer() {
    across(
        "globalThis.m = new WebAssembly.Memory({ initial: 1 });
         globalThis.b = m.buffer;
         new Uint8Array(b)[3] = 9;",
        &[
            ("m.buffer.byteLength", "65536"),
            ("b.byteLength", "65536"),
            ("new Uint8Array(b)[3]", "9"),
            ("m.buffer === b", "true"),
        ],
    );
}

/// `(module (func (export "r") (param funcref)))`
pub(super) const FUNCREF_PARAMETER_MODULE: &str = "new Uint8Array([
    0,0x61,0x73,0x6d,1,0,0,0,
    1,5,1,0x60,1,0x70,0,
    3,2,1,0,
    7,5,1,1,0x72,0,0,
    10,4,1,2,0,0x0b])";

#[test]
fn k5_a_table_a_global_and_a_module() {
    across(
        &format!(
            "globalThis.t = new WebAssembly.Table({{ element: 'anyfunc', initial: 2 }});
             globalThis.g = new WebAssembly.Global({{ value: 'i32', mutable: true }}, 7);
             globalThis.fg = new WebAssembly.Global({{ value: 'anyfunc', mutable: true }}, null);
             globalThis.mod = new WebAssembly.Module({FUNCREF_MODULE});
             globalThis.r = new WebAssembly.Instance(
                 new WebAssembly.Module({FUNCREF_PARAMETER_MODULE})).exports.r;
             globalThis.nameOf = (f) => {{ try {{ f(); return 'none'; }} catch (e) {{ return e.name; }} }};"
        ),
        &[
            ("t.length", "2"),
            ("g.value", "7"),
            ("(g.value = 8, g.value)", "8"),
            ("WebAssembly.Module.exports(mod).length", "3"),
            // Each object that a constructor makes has a store of its own, so a function
            // goes only into the table of its instance.
            (
                "(globalThis.x = new WebAssembly.Instance(mod).exports).f()",
                "42",
            ),
            ("(x.t.set(0, null), x.t.get(0))", "null"),
            ("(x.t.set(0, x.f), x.t.get(0)())", "42"),
            ("nameOf(() => t.set(0, {}))", "TypeError"),
            ("nameOf(() => { fg.value = {}; })", "TypeError"),
            ("nameOf(() => r({}))", "TypeError"),
        ],
    );
}

#[test]
fn k6_an_export_writes_to_the_memory_of_its_instance() {
    across(
        &format!(
            "globalThis.i = new WebAssembly.Instance(
                 new WebAssembly.Module({MEM_WRITE_MODULE_BYTES}));
             globalThis.v = new Uint8Array(i.exports.mem.buffer);"
        ),
        &[("i.exports.write(9)", "undefined"), ("v[0]", "9")],
    );
}

#[test]
fn k7_indexeddb_objects() {
    across(
        "globalThis.req = indexedDB.open('d', 1);
         req.onupgradeneeded = () => {
             const s = req.result.createObjectStore('s');
             s.createIndex('i', 'p');
             s.put({ p: 1 }, 'one');
         };
         req.onsuccess = () => {
             globalThis.db = req.result;
             globalThis.tx = db.transaction('s');
             globalThis.store = tx.objectStore('s');
             globalThis.index = store.index('i');
             store.openCursor().onsuccess = (e) => { globalThis.cursor = e.target.result; };
         };",
        &[
            ("db.name + db.version", "d1"),
            ("req.result === db", "true"),
            ("req.readyState", "done"),
            ("tx.mode", "readonly"),
            ("tx.db === db", "true"),
            ("store.name", "s"),
            ("index.name + index.keyPath", "ip"),
            ("cursor.key", "one"),
            (
                "void db.transaction('s', 'readwrite').objectStore('s').put('two', 2)",
                "undefined",
            ),
            (
                "void (db.transaction('s').objectStore('s').get(2).onsuccess =
                     (e) => { globalThis.got = e.target.result; })",
                "undefined",
            ),
            ("got", "two"),
        ],
    );
}

#[test]
fn k8_a_cache() {
    across(
        "caches.open('v1').then((cache) => { globalThis.c = cache; });",
        &[
            (
                "void c.keys().then((keys) => { globalThis.count = keys.length; })",
                "undefined",
            ),
            ("count", "0"),
        ],
    );
}
