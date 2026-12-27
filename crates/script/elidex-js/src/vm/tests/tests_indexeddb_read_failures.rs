//! A stored value that cannot be read, and a record that cannot be made
//! (VM-defined `NotReadableError` and `UnknownError`; IndexedDB §6.2 step 3).

#![cfg(feature = "engine")]

use elidex_indexeddb::IdbKey;
use elidex_serialized_value::SerializedValue;

use super::super::host::serialized_value::{break_next_record, report_pool_full_next};
use super::super::Vm;
use super::tests_indexeddb_common::{eval_string, with_vm, STORED};

/// Why the value of record 2 cannot be read.
#[derive(Clone, Copy, Debug)]
enum Broken {
    /// Bytes that are no record.
    Bytes,
    /// A record that decodes and names an interface the VM does not know.
    Interface,
    /// The string pool is full when its string is entered.
    Pool,
}

const BROKEN: [Broken; 3] = [Broken::Bytes, Broken::Interface, Broken::Pool];

/// Database `db` with the store `s` holding 1, 'b' and [3] under the keys 1, 2
/// and 3, and the index `i` on the values, which are in key order there too.
/// Only record 2 holds a string.
const SETUP: &str = "globalThis.__log = [];
    globalThis.thrown = (f) => {
        try { f(); } catch (e) { return e.name; }
        return 'no throw';
    };
    const open = indexedDB.open('db', 1);
    open.onupgradeneeded = () => {
        const s = open.result.createObjectStore('s');
        s.createIndex('i', '');
        s.put(1, 1);
        s.put('b', 2);
        s.put([3], 3);
    };
    open.onsuccess = () => { globalThis.db = open.result; };";

/// Makes the value of record 2 of `db` unreadable.
fn break_record(vm: &mut Vm, broken: Broken) {
    if matches!(broken, Broken::Pool) {
        report_pool_full_next();
        return;
    }
    if matches!(broken, Broken::Interface) {
        vm.eval("db.transaction('s', 'readwrite').objectStore('s').put(new Blob([]), 9);")
            .unwrap();
    }
    let backend = vm.inner.ensure_idb_backend().unwrap();
    let table = backend.data_table("db", "s");
    let conn = backend.conn();
    let key = |n: f64| IdbKey::Number(n).serialize();
    let bytes = if matches!(broken, Broken::Interface) {
        let select = format!("SELECT value FROM [{table}] WHERE key_data = ?1");
        let mut blob: Vec<u8> = conn
            .query_row(&select, [key(9.0)], |row| row.get(0))
            .unwrap();
        let name: Vec<u8> = "Blob".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let at = blob.windows(name.len()).position(|w| w == name).unwrap();
        blob[at + name.len() - 2] = b'x';
        assert!(
            SerializedValue::decode(&blob).is_ok(),
            "control: it decodes"
        );
        let delete = format!("DELETE FROM [{table}] WHERE key_data = ?1");
        assert_eq!(conn.execute(&delete, [key(9.0)]).unwrap(), 1);
        blob
    } else {
        vec![0]
    };
    let update = format!("UPDATE [{table}] SET value = ?1 WHERE key_data = ?2");
    assert_eq!(conn.execute(&update, [bytes, key(2.0)]).unwrap(), 1);
}

/// Runs `script` over the database of [`SETUP`] with record 2 `broken`, and
/// returns `__log`.
fn run_broken(broken: Broken, script: &str) -> String {
    with_vm(|vm| {
        vm.eval(SETUP).unwrap();
        break_record(vm, broken);
        vm.eval(&format!("{{ {STORED} {script} }}")).unwrap();
        eval_string(vm, "__log.join('; ')")
    })
}

/// A read whose value is record 2: the request, and for a cursor that first
/// stops at record 1, the method that moves it on.
const READS: [(&str, &str); 12] = [
    ("s.get(2)", ""),
    ("i.get('b')", ""),
    ("s.getAll()", ""),
    ("i.getAll()", ""),
    ("s.getAllRecords()", ""),
    ("i.getAllRecords()", ""),
    ("s.openCursor(2)", ""),
    ("i.openCursor('b')", ""),
    ("s.openCursor()", "c.continue()"),
    ("i.openCursor()", "c.continue()"),
    ("s.openCursor()", "c.advance(1)"),
    ("i.openCursor()", "c.continuePrimaryKey('b', 2)"),
];

/// The table of the plan's §4.3 (`docs/plans/2026-12-serialized-value-and-idb-storage.md`):
/// the request of the read fails and gives no row.  A cursor keeps the attributes
/// of its last stop and cannot go on.  A canceled error leaves
/// the transaction and the store working; another aborts the transaction.
#[test]
fn a_value_that_cannot_be_read_fails_the_request() {
    for broken in BROKEN {
        for (read, step) in READS {
            for cancel in [true, false] {
                let prevent = if cancel { "e.preventDefault();" } else { "" };
                let on_success = if step.is_empty() {
                    "__log.push('success');".to_string()
                } else {
                    format!("if (c) {{ __log.push('success'); return; }} c = r.result; {step};")
                };
                let got = run_broken(
                    broken,
                    &format!(
                        "const tx = db.transaction('s', 'readwrite');
                         const s = tx.objectStore('s'), i = s.index('i');
                         const r = {read};
                         let c;
                         r.onsuccess = () => {{ {on_success} }};
                         r.onerror = (e) => {{
                             {prevent}
                             __log.push(r.error.name, String(r.result));
                             if (c) __log.push([c.key, c.primaryKey, c.value].join('/'),
                                               thrown(() => c.continue()));
                             const n = s.count();
                             n.onsuccess = () => __log.push('count ' + n.result);
                         }};
                         tx.oncomplete = () => __log.push('complete');
                         tx.onabort = () => __log.push('abort, same error: ' + (tx.error === r.error));"
                    ),
                );
                let cursor = if step.is_empty() {
                    ""
                } else {
                    "1/1/1; InvalidStateError; "
                };
                // An aborted transaction delivers no success to the count.
                let end = if cancel {
                    "count 3; complete"
                } else {
                    "abort, same error: true"
                };
                assert_eq!(
                    got,
                    format!("NotReadableError; undefined; {cursor}{end}"),
                    "{broken:?}: {read} {step}, canceled: {cancel}"
                );
            }
        }
    }
}

/// The table of the plan's §4.3 (`docs/plans/2026-12-serialized-value-and-idb-storage.md`):
/// these read no value of record 2.
#[test]
fn keys_and_passed_over_records_are_read_without_their_values() {
    let walk = "const keys = [];
         r.onsuccess = () => {
             const c = r.result;
             if (!c) { __log.push(keys.join()); return; }
             keys.push(c.primaryKey);
             c.continue();
         };";
    let result = "r.onsuccess = () => __log.push(String(r.result));";
    let past = |step: &str| {
        format!(
            "let c;
             r.onsuccess = () => {{
                 if (c) {{ __log.push(c.primaryKey + ' ' + show(c.value)); return; }}
                 c = r.result;
                 {step};
             }};"
        )
    };
    // Pool: a value that is not read enters no string.
    for broken in [Broken::Bytes, Broken::Interface] {
        for (read, then, expected) in [
            ("s.getKey(2)", result.to_string(), "2"),
            ("i.getKey('b')", result.to_string(), "2"),
            ("s.getAllKeys()", result.to_string(), "1,2,3"),
            ("i.getAllKeys()", result.to_string(), "1,2,3"),
            ("s.count()", result.to_string(), "3"),
            ("i.count()", result.to_string(), "3"),
            ("s.openKeyCursor()", walk.to_string(), "1,2,3"),
            ("i.openKeyCursor()", walk.to_string(), "1,2,3"),
            ("s.openCursor()", past("c.advance(2)"), "3 [1;0:3]"),
            ("i.openCursor()", past("c.advance(2)"), "3 [1;0:3]"),
            (
                "i.openCursor()",
                past("c.continuePrimaryKey([3], 3)"),
                "3 [1;0:3]",
            ),
        ] {
            let got = run_broken(
                broken,
                &format!(
                    "const tx = db.transaction('s');
                     const s = tx.objectStore('s'), i = s.index('i');
                     const r = {read};
                     {then}
                     tx.oncomplete = () => __log.push('complete');
                     tx.onabort = () => __log.push('abort ' + tx.error.name);"
                ),
            );
            assert_eq!(
                got,
                format!("{expected}; complete"),
                "{broken:?}: {read} {then}"
            );
        }
    }
}

/// §5.6 step 5.3: the failure of a cursor in a committing transaction aborts it.
#[test]
fn a_cursor_that_cannot_read_while_committing_aborts() {
    for broken in BROKEN {
        let got = run_broken(
            broken,
            "const tx = db.transaction('s', 'readwrite');
             const r = tx.objectStore('s').openCursor();
             r.onsuccess = () => { r.result.continue(); tx.commit(); };
             r.onerror = (e) => { e.preventDefault(); __log.push(r.error.name); };
             tx.oncomplete = () => __log.push('complete');
             tx.onabort = () => __log.push('abort ' + tx.error.name);",
        );
        assert_eq!(got, "AbortError; abort NotReadableError", "{broken:?}");
    }
}

/// The table of the plan's §4.3 (`docs/plans/2026-12-serialized-value-and-idb-storage.md`):
/// `createIndex` decodes each record and deserializes none.
#[test]
fn create_index_over_a_record_that_does_not_decode_aborts_the_upgrade() {
    for (broken, expected) in [
        (Broken::Bytes, "abort NotReadableError"),
        (Broken::Interface, "complete"),
    ] {
        let got = run_broken(
            broken,
            "db.close();
             const open = indexedDB.open('db', 2);
             open.onupgradeneeded = () => {
                 const tx = open.transaction, s = tx.objectStore('s');
                 tx.oncomplete = () => __log.push('complete');
                 tx.onabort = () => __log.push('abort ' + tx.error.name);
                 s.createIndex('j', '');
             };",
        );
        assert_eq!(got, expected, "{broken:?}");
    }
}

/// A serializer defect is an `UnknownError` of the call: nothing is stored, no
/// key is taken and the transaction stays usable.
#[test]
fn a_record_that_cannot_be_made_is_an_unknown_error_of_the_call() {
    for call in [
        "s.put({ a: 1, b: 2 })",
        "s.add({ a: 1, b: 2 })",
        "cursor.update({ id: 1, b: 2 })",
    ] {
        with_vm(|vm| {
            vm.eval(
                "globalThis.__log = [];
                 const open = indexedDB.open('broken', 1);
                 open.onupgradeneeded = () => {
                     open.result.createObjectStore('s', { keyPath: 'id', autoIncrement: true })
                         .put({ a: 0 });
                 };
                 open.onsuccess = () => { globalThis.db = open.result; };",
            )
            .unwrap();
            break_next_record();
            vm.eval(&format!(
                "const s = db.transaction('s', 'readwrite').objectStore('s');
                 const r = s.openCursor();
                 r.onsuccess = () => {{
                     r.onsuccess = null;
                     const cursor = r.result;
                     try {{ {call}; __log.push('stored'); }}
                     catch (e) {{ __log.push((e instanceof DOMException) + ' ' + e.name); }}
                     const all = s.getAll(), n = s.count();
                     n.onsuccess = () => __log.push(JSON.stringify(all.result), n.result);
                     const next = s.put({{ a: 3, b: 4 }});
                     next.onsuccess = () => __log.push('next ' + next.result);
                 }};"
            ))
            .unwrap();
            assert_eq!(
                eval_string(vm, "__log.join('; ')"),
                r#"true UnknownError; [{"a":0,"id":1}]; 1; next 2"#,
                "{call}"
            );
        });
    }
}
