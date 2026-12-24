//! There is one `IDBObjectStore` per object store and transaction (W3C
//! `IndexedDB` 3.0 §2.2.1 object store handle, §4.10 `objectStore()`).

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{eval_string, with_vm};

#[test]
fn a_transaction_has_one_handle_for_each_store() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             const same = (name, a, b) => __log.push(name + ' ' + (a === b));
             const o = indexedDB.open('store_handle', 1);
             o.onupgradeneeded = () => {
                 const db = o.result, tx = o.transaction;
                 const a = db.createObjectStore('s');
                 same('created', tx.objectStore('s'), a);
                 same('index', tx.objectStore('s').createIndex('x', 't'), a.index('x'));
                 db.deleteObjectStore('s');
                 const b = db.createObjectStore('s');
                 same('replaced', b, a);
                 same('current', tx.objectStore('s'), b);
             };
             o.onsuccess = () => {
                 const db = o.result;
                 const tx = db.transaction('s'), other = db.transaction('s');
                 same('again', tx.objectStore('s'), tx.objectStore('s'));
                 same('other transaction', other.objectStore('s'), tx.objectStore('s'));
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join('\\n')"),
            "created true\nindex true\nreplaced false\ncurrent true\nagain true\n\
             other transaction false"
        );
    });
}

/// The transaction keeps the handle, and what script put on it.
#[test]
fn a_handle_that_script_dropped_survives_a_collection() {
    with_vm(|vm| {
        vm.eval(
            "const o = indexedDB.open('store_handle', 1);
             o.onupgradeneeded = () => o.result.createObjectStore('s');
             globalThis.mark = () => {
                 globalThis.tx = o.result.transaction('s');
                 tx.objectStore('s').mark = 'kept';
             };
             globalThis.read = () => { globalThis.found = String(tx.objectStore('s').mark); };",
        )
        .unwrap();
        // Taken first: an evaluation between the calls would end the transaction.
        let [mark, read] = ["mark", "read"].map(|name| signal_id(vm, name));
        vm.call(mark, JsValue::Undefined, &[]).unwrap();
        vm.inner.collect_garbage();
        vm.call(read, JsValue::Undefined, &[]).unwrap();
        assert_eq!(eval_string(vm, "found"), "kept");
    });
}
