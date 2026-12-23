//! IndexedDB: what an operation leaves behind (W3C Indexed Database API 3.0):
//! a write through a cursor whose record is gone (§4.9), and a failed operation
//! whose `error` event is canceled (§5.6 step 5.4 "revert all changes made by
//! operation", §2.11).

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};

/// Runs `script` in the `success` handler of a new database made by `upgrade`
/// (`db` in scope), then returns `__log`.  `attempt(name, f)` logs the exception
/// `f` throws, or the outcome of the request it returns; a failed request's
/// `error` event is canceled.  `dump(tx, ...reads)` logs how `tx` ends and then
/// the results of the `reads` in a new transaction.
fn run(upgrade: &str, script: &str) -> String {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.__log = [];
             const attempt = (name, f) => {{
                 let r;
                 try {{ r = f(); }} catch (e) {{ __log.push(name + ' threw ' + e.name); return; }}
                 r.onsuccess = () => __log.push(name + '=' + JSON.stringify(r.result));
                 r.onerror = (e) => {{
                     e.preventDefault();
                     __log.push(name + ' failed ' + r.error.name);
                 }};
             }};
             const o = indexedDB.open('ops', 1);
             o.onupgradeneeded = (e) => {{ const db = e.target.result; {upgrade} }};
             o.onsuccess = (e) => {{
                 const db = e.target.result;
                 const dump = (tx, ...reads) => {{
                     const read = (end) => () => {{
                         __log.push(end);
                         const s = db.transaction('s').objectStore('s');
                         for (const [name, f] of reads) attempt(name, () => f(s));
                     }};
                     tx.oncomplete = read('complete');
                     tx.onabort = read('abort');
                 }};
                 {script}
             }};"
        ))
        .unwrap();
        eval_string(vm, "globalThis.__log.join('; ')")
    })
}

/// X22 (R-1): §4.9 update steps 1-11 and delete steps 1-8 do not look for the
/// record.  "If the record has been deleted since the cursor moved to it, a new
/// record will be created" (update's NOTE); §6.4 deletes the records there are.
#[test]
fn x22_a_cursor_writes_at_its_key_when_the_record_is_gone() {
    let cases = [
        (
            "update after cursor.delete()",
            "attempt('delete', () => c.delete());
             attempt('update', () => c.update({ v: 2 }));",
            r#"delete=undefined; update=1; complete; all=[{"v":2}]; keys=[1]; byV=[1]"#,
        ),
        (
            "a second cursor.delete()",
            "attempt('delete', () => c.delete());
             attempt('again', () => c.delete());",
            "delete=undefined; again=undefined; complete; all=[]; keys=[]; byV=[]",
        ),
        (
            "update after store.delete()",
            "attempt('delete', () => s.delete(1));
             attempt('update', () => c.update({ v: 2 }));",
            r#"delete=undefined; update=1; complete; all=[{"v":2}]; keys=[1]; byV=[1]"#,
        ),
    ];
    // All of them at once, so that one failure does not hide another.
    let got = cases.map(|(name, body, _)| {
        let script = format!(
            "const tx = db.transaction('s', 'readwrite');
             const s = tx.objectStore('s');
             s.openCursor().onsuccess = (e) => {{ const c = e.target.result; {body} }};
             dump(tx, ['all', (s) => s.getAll()], ['keys', (s) => s.getAllKeys()],
                      ['byV', (s) => s.index('v').getAllKeys()]);"
        );
        let log = run(
            "const s = db.createObjectStore('s');
             s.createIndex('v', 'v');
             s.put({ v: 1 }, 1);",
            &script,
        );
        (name, log)
    });
    let expected = cases.map(|(name, _, expected)| (name, expected.to_owned()));
    assert_eq!(got, expected);
}

/// The effective key outlives the record: update step 9 still compares the
/// in-line key with it, and the iteration goes on from it.
#[test]
fn x22_the_cursor_keeps_its_key_when_the_record_is_gone() {
    assert_eq!(
        run(
            "const s = db.createObjectStore('s', { keyPath: 'id' });
             for (const id of [1, 2]) s.put({ id });",
            "const tx = db.transaction('s', 'readwrite');
             tx.objectStore('s').openCursor().onsuccess = (e) => {
                 const c = e.target.result;
                 if (!c) return;
                 __log.push('at ' + c.key);
                 if (c.key === 1) {
                     attempt('delete', () => c.delete());
                     attempt('other key', () => c.update({ id: 9 }));
                     attempt('update', () => c.update({ id: 1, n: 1 }));
                 }
                 c.continue();
             };
             dump(tx, ['all', (s) => s.getAll()]);",
        ),
        "at 1; other key threw DataError; delete=undefined; update=1; at 2; complete; \
         all=[{\"id\":1,\"n\":1},{\"id\":2}]"
    );
}

/// X23 (i) (R-2): §5.6 step 5.4.  The refused `update()` changes neither the
/// record nor an index, whichever index the store updates first.
#[test]
fn x23_a_failed_cursor_update_changes_nothing() {
    assert_eq!(
        run(
            "const s = db.createObjectStore('s', { keyPath: 'id' });
             s.createIndex('a', 'n');
             s.createIndex('u', 'u', { unique: true });
             s.createIndex('z', 'n');
             s.put({ id: 1, u: 1, n: 'old' });
             s.put({ id: 2, u: 2, n: 'two' });",
            "const tx = db.transaction('s', 'readwrite');
             tx.objectStore('s').openCursor().onsuccess = (e) => {
                 attempt('update', () => e.target.result.update({ id: 1, u: 2, n: 'new' }));
             };
             dump(tx, ['get', (s) => s.get(1)],
                      ['u1', (s) => s.index('u').getKey(1)], ['u2', (s) => s.index('u').getKey(2)],
                      ['a', (s) => s.index('a').getKey('old')],
                      ['z', (s) => s.index('z').getKey('old')]);",
        ),
        r#"update failed ConstraintError; complete; get={"id":1,"u":1,"n":"old"}; u1=1; u2=2; a=1; z=1"#
    );
}

/// X23 (ii): §2.11 "if the operation fails and the operation is reverted, the
/// current number is reverted", for a generated and for an explicit key.
#[test]
fn x23_a_failed_operation_restores_the_key_generator() {
    let cases = [
        ("generated, add", "s.add({ u: 1 })"),
        ("generated, put", "s.put({ u: 1 })"),
        ("explicit, add", "s.add({ u: 1 }, 50)"),
        ("explicit, put", "s.put({ u: 1 }, 50)"),
    ];
    let got = cases.map(|(name, failing)| {
        let script = format!(
            "const tx = db.transaction('s', 'readwrite');
             const s = tx.objectStore('s');
             attempt('first', () => s.add({{ u: 1 }}));
             attempt('second', () => {failing});
             attempt('third', () => s.add({{ u: 2 }}));
             dump(tx, ['keys', (s) => s.getAllKeys()]);"
        );
        let log = run(
            "db.createObjectStore('s', { autoIncrement: true })
                 .createIndex('u', 'u', { unique: true });",
            &script,
        );
        (name, log)
    });
    let expected = "first=1; second failed ConstraintError; third=2; complete; keys=[1,2]";
    assert_eq!(got, cases.map(|(name, _)| (name, expected.to_owned())));
}
