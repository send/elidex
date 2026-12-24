//! Handles of an object store or index that was deleted, when another one of
//! the same name exists (W3C `IndexedDB` 3.0: "If store has been deleted, throw
//! an `InvalidStateError`").

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};

/// Run `script` in the `upgradeneeded` handler of a new database `db`, with its
/// transaction `tx`, and return the logged lines.  `thrown` logs the name of
/// what a call throws, `logged` a request's result or error.
fn upgrade(script: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             const thrown = (name, f) => {{
                 try {{ f(); __log.push(name + ' no throw'); }}
                 catch (e) {{ __log.push(name + ' ' + e.name); }}
             }};
             const logged = (name, r) => {{
                 r.onsuccess = () => __log.push(name + ' ' + JSON.stringify(r.result));
                 r.onerror = (e) => {{ e.preventDefault(); __log.push(name + ' error'); }};
             }};
             const o = indexedDB.open('deleted_source', 1);
             o.onupgradeneeded = (e) => {{
                 const db = o.result, tx = o.transaction;
                 {script}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('\\n')")
    })
}

#[test]
fn a_deleted_store_does_not_become_the_new_store_of_its_name() {
    let got = upgrade(
        "const a = db.createObjectStore('s');
         a.put('old', 1);
         db.deleteObjectStore('s');
         const b = db.createObjectStore('s');
         b.put('new', 2);
         thrown('put', () => a.put('x', 3));
         thrown('add', () => a.add('x', 4));
         thrown('get', () => a.get(2));
         thrown('getKey', () => a.getKey(2));
         thrown('getAll', () => a.getAll());
         thrown('count', () => a.count());
         thrown('delete', () => a.delete(2));
         thrown('clear', () => a.clear());
         thrown('openCursor', () => a.openCursor());
         thrown('index', () => a.index('t'));
         thrown('createIndex', () => a.createIndex('t', 't'));
         thrown('deleteIndex', () => a.deleteIndex('t'));
         logged('new keys', b.getAllKeys());",
    );
    let names = [
        "put",
        "add",
        "get",
        "getKey",
        "getAll",
        "count",
        "delete",
        "clear",
        "openCursor",
        "index",
        "createIndex",
        "deleteIndex",
    ];
    let mut want: Vec<String> = names
        .iter()
        .map(|name| format!("{name} InvalidStateError"))
        .collect();
    want.push("new keys [2]".to_owned());
    assert_eq!(got, want.join("\n"));
}

#[test]
fn a_deleted_index_does_not_become_the_new_index_of_its_name() {
    let got = upgrade(
        "const s = db.createObjectStore('s');
         s.put({ t: 'old', u: 'new' }, 1);
         const i = s.createIndex('x', 't');
         const other = tx.objectStore('s');
         const cached = other.index('x');
         s.deleteIndex('x');
         s.createIndex('x', 'u');
         thrown('get', () => i.get('new'));
         thrown('getKey', () => i.getKey('new'));
         thrown('getAllKeys', () => i.getAllKeys());
         thrown('count', () => i.count());
         thrown('openCursor', () => i.openCursor());
         thrown('other handle', () => cached.count());
         __log.push('same ' + (other.index('x') === cached));
         logged('new index', other.index('x').getKey('new'));",
    );
    assert_eq!(
        got,
        "get InvalidStateError\ngetKey InvalidStateError\ngetAllKeys InvalidStateError\n\
         count InvalidStateError\nopenCursor InvalidStateError\nother handle InvalidStateError\n\
         same false\nnew index 1"
    );
}

/// A deletion does not fail the requests made before it.
#[test]
fn a_request_made_before_the_deletion_succeeds() {
    let got = upgrade(
        "const a = db.createObjectStore('s');
         const i = a.createIndex('x', 't');
         logged('put', a.put({ t: 'old' }, 1));
         logged('get', a.get(1));
         logged('index', i.getKey('old'));
         a.deleteIndex('x');
         logged('count', a.count());
         db.deleteObjectStore('s');
         logged('new', db.createObjectStore('s').count());",
    );
    assert_eq!(got, "put 1\nget {\"t\":\"old\"}\nindex 1\ncount 1\nnew 0");
}

/// The key conversion runs script after the check of the method's step 3.
#[test]
fn an_operation_does_not_reach_a_store_created_while_its_key_was_converted() {
    let got = upgrade(
        "const replace = () => {
             db.deleteObjectStore('s');
             db.createObjectStore('s').put('new', 1);
             return 1;
         };
         const key = () => Object.defineProperty([0], 0, { get: replace });
         const next = () => tx.objectStore('s');
         db.createObjectStore('s');
         logged('put', next().put('x', key()));
         logged('get', next().get(key()));
         logged('delete', next().delete(key()));
         logged('records', next().getAll());",
    );
    assert_eq!(got, "put error\nget error\ndelete error\nrecords [\"new\"]");
}

#[test]
fn a_cursor_of_a_deleted_store_does_not_continue_in_the_new_one() {
    let got = upgrade(
        "const a = db.createObjectStore('s');
         a.put('old', 1); a.put('old', 2);
         a.openCursor().onsuccess = (e) => {
             const c = e.target.result;
             db.deleteObjectStore('s');
             db.createObjectStore('s').put('new', 2);
             thrown('continue', () => c.continue());
             thrown('update', () => c.update('x'));
             thrown('delete', () => c.delete());
             logged('records', tx.objectStore('s').getAll());
         };",
    );
    assert_eq!(
        got,
        "continue InvalidStateError\nupdate InvalidStateError\ndelete InvalidStateError\n\
         records [\"new\"]"
    );
}

/// An aborted upgrade brings the deleted store back, and with it the handle:
/// what stops it then is only its finished transaction.
#[test]
fn an_aborted_deletion_leaves_the_store_and_its_handle() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__log = [];
             const first = indexedDB.open('aborted', 1);
             first.onupgradeneeded = () => first.result.createObjectStore('s').put('old', 1);
             first.onsuccess = () => {
                 first.result.close();
                 const second = indexedDB.open('aborted', 2);
                 let handle;
                 const why = () => {
                     try { handle.get(1); return 'no throw'; } catch (e) { return e.name; }
                 };
                 second.onupgradeneeded = () => {
                     const db = second.result;
                     handle = second.transaction.objectStore('s');
                     db.deleteObjectStore('s');
                     db.createObjectStore('s').put('new', 1);
                     __log.push('replaced ' + why());
                     second.transaction.abort();
                 };
                 second.onerror = () => {
                     __log.push('aborted ' + why());
                     const third = indexedDB.open('aborted');
                     third.onsuccess = () => {
                         const r = third.result.transaction('s').objectStore('s').getAll();
                         r.onsuccess = () => __log.push('records ' + JSON.stringify(r.result));
                     };
                 };
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join('\\n')"),
            "replaced InvalidStateError\naborted TransactionInactiveError\nrecords [\"old\"]"
        );
    });
}
