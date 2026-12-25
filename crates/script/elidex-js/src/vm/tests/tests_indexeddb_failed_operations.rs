//! IndexedDB: what an operation leaves behind (W3C Indexed Database API 3.0):
//! a write through a cursor whose record is gone (§4.9), and a failed operation
//! whose `error` event is canceled (§5.6 step 5.4 "revert all changes made by
//! operation", §2.11).  And how a failure reaches script: the checks of the
//! iteration methods throw in step order (§4.9), a failure of the operation
//! arrives at the request (§5.6 steps 5.3 and 5.6.3, §5.5).

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired, signal_id};
use super::tests_indexeddb_common::{eval_string, with_vm, ATTEMPT};

/// Opens a new database made by `upgrade` (`db` in scope there) as
/// `globalThis.db`, with an empty `__log`, [`ATTEMPT`] and these helpers.
/// `dump(tx, ...reads)` logs how
/// `tx` ends and then the results of the `reads` in a new transaction.
/// `thrown(f)` is the name of the exception `f` throws, or `'no throw'`.
fn open_db(vm: &mut Vm, upgrade: &str) {
    vm.eval(&format!(
        "globalThis.__log = [];
         {ATTEMPT}
         globalThis.thrown = (f) => {{
             try {{ f(); }} catch (e) {{ return e.name; }}
             return 'no throw';
         }};
         globalThis.dump = (tx, ...reads) => {{
             const read = (end) => () => {{
                 __log.push(end);
                 const s = db.transaction('s').objectStore('s');
                 for (const [name, f] of reads) attempt(name, () => f(s));
             }};
             tx.oncomplete = read('complete');
             tx.onabort = read('abort');
         }};
         const o = indexedDB.open('ops', 1);
         o.onupgradeneeded = (e) => {{ const db = e.target.result; {upgrade} }};
         o.onsuccess = (e) => {{ globalThis.db = e.target.result; }};"
    ))
    .unwrap();
}

/// Calls a function with the body `script`, leaving its tasks queued.
fn call(vm: &mut Vm, script: &str) {
    vm.eval(&format!("globalThis.go = () => {{ {script} }};"))
        .unwrap();
    let go = signal_id(vm, "go");
    vm.inner
        .invoke_callback(go, JsValue::Undefined, &[])
        .unwrap();
    assert!(!vm.inner.pending_tasks.is_empty(), "control: task queued");
}

/// Runs `script` on the database of [`open_db`], does `before_tasks` while its
/// tasks are queued, runs them and returns `__log`.
fn run_with(upgrade: &str, script: &str, before_tasks: impl FnOnce(&mut Vm)) -> String {
    with_vm(|vm| {
        open_db(vm, upgrade);
        call(vm, script);
        before_tasks(vm);
        vm.inner.settle_tasks_and_reactions();
        eval_string(vm, "__log.join('; ')")
    })
}

fn run(upgrade: &str, script: &str) -> String {
    run_with(upgrade, script, |_| {})
}

/// Starts the transaction, which opens its cursor, and then makes every later
/// read of the store `s` fail in the backend.
fn drop_records(vm: &mut Vm) {
    assert!(vm.inner.run_next_task());
    assert!(
        vm.inner
            .idb_cursor_states
            .values()
            .all(|c| c.backend.current().is_some()),
        "control: the cursor is at a record"
    );
    let backend = vm.inner.ensure_idb_backend().unwrap();
    let table = backend.data_table("ops", "s");
    backend
        .conn()
        .execute_batch(&format!("DROP TABLE [{table}]"))
        .unwrap();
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
        "at 1; other key:DataError; delete=undefined; update=1; at 2; complete; \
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
        r#"update:request ConstraintError; complete; get={"id":1,"u":1,"n":"old"}; u1=1; u2=2; a=1; z=1"#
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
    let expected = "first=1; second:request ConstraintError; third=2; complete; keys=[1,2]";
    assert_eq!(got, cases.map(|(name, _)| (name, expected.to_owned())));
}

/// Three records, `{ v: 1 }` to `{ v: 3 }` at the keys 1 to 3, indexed by `v`.
const THREE: &str = "const s = db.createObjectStore('s');
     s.createIndex('v', 'v');
     for (const v of [1, 2, 3]) s.put({ v }, v);";

/// X24 (R-3): §4.9 continue steps 6-11, §5.6 step 5.6.3.  An iteration that the
/// backend fails is not thrown: it arrives as an `error` event at the cursor's
/// request, and aborts the transaction unless canceled (§5.10 steps 8.3, 8.4).
/// The got value flag is false by then, and the cursor's attributes are the old
/// ones: the failure is not the end of the records, §6.7 step 9.2 ("If found
/// record is not defined").
#[test]
fn x24_a_failed_iteration_arrives_at_the_cursors_request() {
    let calls = ["c.continue()", "c.advance(2)", "c.continuePrimaryKey(2, 2)"];
    let cases = calls.map(|call| [(call, false), (call, true)]).concat();
    let got: Vec<_> = cases
        .iter()
        .map(|&(call, cancel)| {
            let cancel = if cancel { "e.preventDefault();" } else { "" };
            let script = format!(
                "const tx = db.transaction('s', 'readwrite');
                 const r = tx.objectStore('s').index('v').openCursor();
                 let c;
                 r.onsuccess = () => {{ c = r.result; __log.push(thrown(() => {call})); }};
                 r.onerror = (e) => {{
                     {cancel}
                     __log.push(r.error.name, r.result, c.key, thrown(() => c.continue()));
                 }};
                 tx.oncomplete = () => __log.push('complete');
                 tx.onabort = () => __log.push('abort, same error: ' + (tx.error === r.error));"
            );
            run_with(THREE, &script, drop_records)
        })
        .collect();
    let expected: Vec<_> = cases
        .iter()
        .map(|&(_, cancel)| {
            let end = if cancel {
                "complete"
            } else {
                "abort, same error: true"
            };
            format!("no throw; UnknownError; ; 1; InvalidStateError; {end}")
        })
        .collect();
    assert_eq!(got, expected);
}

/// Control for X24: the checks of the methods throw, before the operation (so
/// also with the records gone), and leave the cursor where it is.
#[test]
fn x24_the_checks_of_an_iteration_method_throw() {
    let script = "const tx = db.transaction('s');
         tx.objectStore('s').index('v').openCursor(2).onsuccess = (e) => {
             const c = e.target.result;
             __log.push(thrown(() => c.advance(0)), thrown(() => c.continue(2)),
                        thrown(() => c.continue(null)), thrown(() => c.continuePrimaryKey(1, 9)),
                        thrown(() => c.continuePrimaryKey(2, 2)), c.key);
         };
         tx.oncomplete = () => __log.push('complete');";
    assert_eq!(
        run_with(THREE, script, drop_records),
        "TypeError; DataError; DataError; DataError; DataError; 2; complete"
    );
}

/// X25 (i) (R-3): §5.6 step 5.3.  A failure in a transaction that is committing
/// aborts it with that error, canceled or not; the request, still in the list,
/// gets an `AbortError` of its own (§5.5 step 6.3).
///
/// VM-defined: whether the transaction is committing is seen when the outcome is
/// delivered.  The specification runs the operation in parallel, so one that
/// fails before `commit()` may also have its own error delivered, and complete
/// when that is canceled.  With an abort, both errors are those here.
#[test]
fn x25_a_failure_while_committing_aborts_with_its_error() {
    let script = "const tx = db.transaction('s', 'readwrite');
         const r = tx.objectStore('s').openCursor();
         r.onsuccess = () => { r.result.continue(); tx.commit(); };
         r.onerror = (e) => { e.preventDefault(); __log.push(r.error.name); };
         tx.oncomplete = () => __log.push('complete');
         tx.onabort = () => __log.push('abort ' + tx.error.name);";
    assert_eq!(
        run_with(THREE, script, drop_records),
        "AbortError; abort UnknownError"
    );
}

/// X25 (ii): §5.5 step 6 for each request of the list.  That the first `put`
/// succeeds is VM-defined too: its delivery comes before the one that aborts.
/// (iii): the same when the transaction still waits for an earlier one at the
/// `commit()`, so that the operations run and fail while it is committing.
#[test]
fn x25_the_requests_after_the_failed_one_are_aborted() {
    for earlier in [
        "",
        "db.transaction('s', 'readwrite').objectStore('s').get(1);",
    ] {
        let script = format!(
            "{earlier}
             const tx = db.transaction('s', 'readwrite'), s = tx.objectStore('s');
             attempt('put', () => s.put(2, 2));
             const add = s.add(1, 1), last = s.put(3, 3);
             attempt('add', () => add);
             attempt('last', () => last);
             tx.commit();
             dump(tx, ['keys', (s) => s.getAllKeys()]);
             tx.addEventListener('abort', () => __log.push(tx.error.name,
                 'same error: ' + (add.error === last.error || add.error === tx.error)));"
        );
        assert_eq!(
            run("db.createObjectStore('s').put(0, 1);", &script),
            "put=2; add:request AbortError; last:request AbortError; abort; ConstraintError; \
             same error: false; keys=[1]",
            "after: {earlier}"
        );
    }
}

/// X29: §4.9 `continuePrimaryKey()` step 3 (the source is deleted) comes before
/// step 4 (it is not an index), and steps 4 and 5 before step 6 (got value flag).
#[test]
fn x29_continue_primary_key_checks_in_step_order() {
    let deleted = "const s = db.createObjectStore('s');
         s.put(1, 1);
         s.openCursor().onsuccess = (e) => {
             const c = e.target.result;
             db.deleteObjectStore('s');
             __log.push(thrown(() => c.continuePrimaryKey(1, 1)));
         };";
    let iterating = "const s = db.transaction('s').objectStore('s');
         [s.openCursor(), s.index('v').openCursor(undefined, 'nextunique'),
          s.index('v').openCursor()].forEach((r) => {
             r.onsuccess = () => {
                 const c = r.result;
                 r.onsuccess = null;
                 c.continue();
                 __log.push(thrown(() => c.continuePrimaryKey(1, 1)));
             };
         });";
    let deleted = with_vm(|vm| {
        open_db(vm, deleted);
        eval_string(vm, "__log.join('; ')")
    });
    assert_eq!(
        (deleted.as_str(), run(THREE, iterating).as_str()),
        (
            "InvalidStateError",
            "InvalidAccessError; InvalidAccessError; InvalidStateError"
        )
    );
}

/// Web IDL's overload resolution comes before the method's steps: a missing
/// argument is a `TypeError` whatever the cursor's state is.
#[test]
fn x29_a_missing_argument_comes_before_the_steps() {
    let script = "const tx = db.transaction('s');
         let c;
         tx.objectStore('s').openCursor().onsuccess = (e) => {
             c = e.target.result;
             __log.push(thrown(() => c.continuePrimaryKey(1)));
         };
         tx.oncomplete = () => __log.push(thrown(() => c.continuePrimaryKey()));";
    assert_eq!(run(THREE, script), "TypeError; TypeError");
}

/// X30: §5.5 steps 5-7 with a collection at each allocation of the deliveries
/// in turn, while script holds none of the objects.
#[test]
fn x30_the_abort_of_a_failed_request_survives_a_collection() {
    const LATER: &str = "s.put(2, 2).onerror = (e) => __log.push('later ' + e.target.error.name);";
    // The last column: an allocation for each event, and one for each `AbortError`.
    let cases = [
        ("", "t.commit();", "AbortError; abort ConstraintError", 3),
        (
            LATER,
            "t.commit();",
            "AbortError; later AbortError; abort ConstraintError",
            5,
        ),
        ("", "", "ConstraintError; abort ConstraintError", 2),
        (
            LATER,
            "",
            "ConstraintError; later AbortError; abort ConstraintError",
            4,
        ),
    ];
    for (later, commit, expected, allocations) in cases {
        let script = format!(
            "const t = db.transaction('s', 'readwrite'), s = t.objectStore('s');
             t.onabort = (e) => __log.push('abort ' + e.target.error.name);
             s.add(1, 1).onerror = (e) => __log.push(e.target.error.name);
             {later} {commit}"
        );
        let mut collected = 0;
        for k in 1..=100 {
            let (log, fired) = with_vm(|vm| {
                open_db(vm, "db.createObjectStore('s').put(0, 1);");
                call(vm, &script);
                arm_gc_at_alloc(vm, k);
                assert!(!armed_gc_fired(vm, k), "control: no collection yet");
                vm.inner.settle_tasks_and_reactions();
                let fired = armed_gc_fired(vm, k);
                (eval_string(vm, "__log.join('; ')"), fired)
            });
            assert_eq!(log, expected, "k = {k}, {later} {commit}");
            if !fired {
                break;
            }
            collected = k;
        }
        assert!(
            (allocations..100).contains(&collected),
            "control: a collection at each of {collected} allocations, {later} {commit}"
        );
    }
}

/// X36: a key's getter that moves the cursor or aborts the transaction.  The
/// checks of the cursor's state run again after the conversion and before those
/// of the key, or the cursor would move twice.  VM-defined: the steps of §4.9 do
/// not repeat the check.
#[test]
fn x36_the_cursor_is_checked_again_after_the_key_is_converted() {
    let cases = [
        // (direction, getter, outer call)
        ("next", "c.continue();", "c.continue(arr)"),
        ("next", "tx.abort();", "c.continue(arr)"),
        ("next", "c.continue();", "c.continuePrimaryKey(arr, 1)"),
        // An array is greater than any number: the wrong way for `prev`.
        ("prev", "c.continue();", "c.continue(arr)"),
    ];
    let got = cases.map(|(direction, getter, outer)| {
        let script = format!(
            "const tx = db.transaction('s');
             let first = true;
             tx.objectStore('s').index('v').openCursor(undefined, '{direction}').onsuccess = (e) => {{
                 const c = e.target.result;
                 if (!c) return;
                 __log.push(c.key);
                 if (!first) {{ c.continue(); return; }}
                 first = false;
                 const arr = [];
                 Object.defineProperty(arr, 0, {{ get() {{ {getter} return 1; }} }});
                 __log.push(thrown(() => {outer}));
             }};
             tx.oncomplete = () => __log.push('complete');
             tx.onabort = () => __log.push('abort');"
        );
        run(THREE, &script)
    });
    assert_eq!(
        got,
        [
            "1; InvalidStateError; 2; 3; complete",
            "1; TransactionInactiveError; abort",
            "1; InvalidStateError; 2; 3; complete",
            "3; InvalidStateError; 2; 1; complete",
        ]
    );
}

/// Values the stored JSON can hold but the crate's JSON reader cannot: a string
/// with an unpaired surrogate, and nesting of 128 levels or more
/// (`#11-idb-structured-clone-storage`).
const UNREADABLE: [(&str, &str); 2] = [
    ("surrogate", "'\\ud800'"),
    (
        "200 levels",
        "(() => { let v = 0; for (let i = 0; i < 200; i++) v = [v]; return v; })()",
    ),
];

/// A store with an index cannot take such a value: the request fails with
/// `UnknownError` (VM-defined), never a record that is in no index.
#[test]
fn an_unreadable_value_fails_the_put_to_an_indexed_store() {
    const STORE: &str =
        "db.createObjectStore('s', { keyPath: 'id' }).createIndex('u', 'u', { unique: true });";
    for (name, value) in UNREADABLE {
        let canceled = format!(
            "const tx = db.transaction('s', 'readwrite'), s = tx.objectStore('s');
             attempt('bad', () => s.put({{ id: 1, u: 1, s: {value} }}));
             attempt('good', () => s.put({{ id: 2, u: 2 }}));
             dump(tx, ['keys', (s) => s.getAllKeys()], ['u', (s) => s.index('u').count()]);"
        );
        assert_eq!(
            run(STORE, &canceled),
            "bad:request UnknownError; good=2; complete; keys=[2]; u=1",
            "{name}"
        );
        let uncanceled = format!(
            "const tx = db.transaction('s', 'readwrite');
             const r = tx.objectStore('s').put({{ id: 1, u: 1, s: {value} }});
             r.onerror = () => __log.push(r.error.name);
             tx.oncomplete = () => __log.push('complete');
             tx.onabort = () => __log.push('abort ' + tx.error.name);"
        );
        assert_eq!(
            run(STORE, &uncanceled),
            "UnknownError; abort UnknownError",
            "{name}"
        );
    }
}

/// Without an index nothing reads the value, which is stored and read back.
#[test]
fn an_unreadable_value_is_stored_without_an_index() {
    for (name, value) in UNREADABLE {
        let script = format!(
            "const tx = db.transaction('s', 'readwrite'), s = tx.objectStore('s');
             const value = {value};
             s.put({{ s: value }}, 1);
             const r = s.get(1);
             r.onsuccess = () => __log.push('equal ' + (JSON.stringify(r.result.s) === JSON.stringify(value)));
             tx.oncomplete = () => __log.push('complete');"
        );
        assert_eq!(
            run("db.createObjectStore('s');", &script),
            "equal true; complete",
            "{name}"
        );
    }
}

/// `createIndex` over such a record aborts the upgrade with that error.
#[test]
fn create_index_over_an_unreadable_record_aborts_the_upgrade() {
    for (name, value) in UNREADABLE {
        let script = format!(
            "const o = indexedDB.open('unreadable', 1);
             o.onupgradeneeded = (e) => {{
                 const s = e.target.result.createObjectStore('s');
                 s.put({{ u: 1, s: {value} }}, 1);
                 const tx = e.target.transaction;
                 tx.oncomplete = () => __log.push('complete');
                 tx.onabort = () => __log.push('abort ' + tx.error.name);
                 s.createIndex('u', 'u');
             }};
             o.onsuccess = () => __log.push('success');"
        );
        assert_eq!(
            run("db.createObjectStore('s');", &script),
            "abort UnknownError",
            "{name}"
        );
    }
}
