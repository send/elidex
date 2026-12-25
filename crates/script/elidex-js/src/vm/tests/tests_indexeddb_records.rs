//! The values of a cursor iteration are made when the operation runs and reach
//! the cursor's attributes at delivery.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};
use super::tests_indexeddb_gc::{drain_with_gc, render};

#[test]
fn a_cursors_staged_values_are_kept_while_the_next_result_is_made() {
    for k in 1..=12 {
        with_vm(|vm| {
            // The requests run when the transaction starts, the cursor's first.
            // A stored value is parsed with collection off, so the key request
            // is where a collection lands after the cursor's values are staged.
            drain_with_gc(
                vm,
                k,
                "const s = db.transaction(['items']).objectStore('items');
                 globalThis.cur = s.openCursor();
                 globalThis.got = s.get([1, ['p']]);
                 globalThis.found = s.getKey([1, ['p']]);",
            );
            let out = render(
                vm,
                "[cur.result.key, cur.result.primaryKey, cur.result.value, got.result,
                  found.result]",
            );
            let value = r#"{"id":[1,["p"]],"k":[2,["q"]],"o":[{"b":{}}]}"#;
            assert_eq!(
                out,
                format!(r#"[[1,["p"]],[1,["p"]],{value},{value},[1,["p"]]]"#),
                "k = {k}"
            );
        });
    }
}

#[test]
fn a_cursors_attributes_are_the_old_ones_until_delivery() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.log = [];
             const open = indexedDB.open('records', 1);
             open.onupgradeneeded = (e) => {
                 const s = e.target.result.createObjectStore('items', { keyPath: 'id' });
                 s.add({ id: 1, n: 'a' });
                 s.add({ id: 2, n: 'b' });
             };
             open.onsuccess = (e) => {
                 const store = e.target.result.transaction(['items']).objectStore('items');
                 const req = store.openCursor();
                 let cursor;
                 const seen = () => log.push(
                     [cursor.key, cursor.primaryKey, cursor.value?.n].map(String).join('/'));
                 req.onsuccess = () => {
                     if (!req.result) { seen(); return; }
                     cursor = req.result;
                     seen();
                     cursor.continue();
                     seen();
                 };
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "log.join()"),
            "1/1/a,1/1/a,2/2/b,2/2/b,undefined/undefined/undefined"
        );
    });
}
