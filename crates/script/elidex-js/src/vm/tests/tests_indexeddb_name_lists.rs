//! `DOMStringList` (HTML §2.6.5) and "create a sorted name list" (IndexedDB §2).

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_bool, with_vm};

/// `lists`: the name lists in the upgrade that made the stores and the indexes
/// `names`, then those of a normal transaction.
const SETUP: &str = r"
    const names = ['c', '\uFF5E', 'a', '\u{10000}'];
    var sorted = ['a', 'c', '\u{10000}', '\uFF5E'];
    var db, tx, lists;
    const open = indexedDB.open('names', 1);
    open.onupgradeneeded = () => {
        db = open.result;
        for (const n of names) db.createObjectStore(n);
        const store = open.transaction.objectStore('a');
        for (const n of names) store.createIndex(n, 'k');
        lists = [db.objectStoreNames, store.indexNames, open.transaction.objectStoreNames];
    };
    open.onsuccess = () => {
        tx = db.transaction(names);
        lists.push(db.objectStoreNames, tx.objectStoreNames, tx.objectStore('a').indexNames);
    };";

fn check(expressions: &[&str]) {
    with_vm(|vm| {
        vm.eval(SETUP).unwrap();
        assert!(eval_bool(vm, "lists.length === 6"));
        for expr in expressions {
            let source = format!("lists.every((list) => {expr})");
            assert!(eval_bool(vm, &source), "{expr}");
        }
    });
}

#[test]
fn every_name_list_is_a_sorted_dom_string_list() {
    check(&[
        "list instanceof DOMStringList && !Array.isArray(list)",
        "Object.prototype.toString.call(list) === '[object DOMStringList]'",
        "list.length === 4 && sorted.every((name, i) => list[i] === name)",
        "[...list].join() === sorted.join()",
        "Object.keys(list).join() === '0,1,2,3'",
    ]);
}

#[test]
fn members_of_a_dom_string_list() {
    check(&[
        "sorted.every((name, i) => list.item(i) === name && list.contains(name))",
        "list.item(4) === null && list[4] === undefined && list.item(-1) === null",
        "list.item('1') === 'c' && list.item(NaN) === 'a' && list.item(2 ** 32) === 'a'",
        "!list.contains('') && !list.contains('A') && !list.contains(undefined)",
        "list.contains({ toString() { return 'c'; } })",
        "[() => list.item(), () => list.contains(), () => new DOMStringList(),
          () => DOMStringList.prototype.length, () => list.item.call([], 0),
          () => list.contains.call({}, 'a')]
             .every((f) => { try { f(); } catch (e) { return e instanceof TypeError; } })",
        "(() => { try { structuredClone(list); } catch (e) { return e.name === 'DataCloneError'; } })()",
    ]);
}

#[test]
fn a_dom_string_list_has_read_only_indexed_properties() {
    check(&[
        "[0, 9].every((i) => { try { list[i] = 'x'; } catch (e) { return e instanceof TypeError; } })
             && list[0] === 'a' && !(9 in list)",
        "(() => { try { delete list[0]; } catch (e) { return e instanceof TypeError; } })()",
        "list[Symbol.iterator] === Array.prototype.values",
    ]);
}

/// A list is what the names were when the getter ran; each read makes another.
#[test]
fn a_name_list_does_not_change() {
    with_vm(|vm| {
        vm.eval(
            "var before, after, again;
             const open = indexedDB.open('names', 1);
             open.onupgradeneeded = () => {
                 const db = open.result;
                 db.createObjectStore('a');
                 before = db.objectStoreNames;
                 db.createObjectStore('b');
                 after = db.objectStoreNames;
                 again = db.objectStoreNames;
             };",
        )
        .unwrap();
        vm.inner.collect_garbage();
        assert!(eval_bool(
            vm,
            "[...before].join() === 'a' && [...after].join() === 'a,b' && after !== again"
        ));
    });
}
