//! Pin tests for how IndexedDB requests and transactions are scheduled today
//! (prereq C plan §6, C-1).  They record the BASE behaviour — the in-line
//! `BEGIN` at transaction creation, no connection queue, synchronous
//! `DataError`s — so C-2 / C-3 flip the entries the plan marks "反転" with
//! the diff in view.  Each test names the plan entry (X0, X1, X7, X15, X16)
//! it pins and what the later slice changes.
//!
//! Tasks are not stepped one at a time here: X0 runs `Vm::call` + an explicit
//! `drain_microtasks` (the shell's animation checkpoint path), and the others
//! read `__log` after `Vm::eval`'s own task drain (plan §6, "task を 1 つずつ
//! 進める seam": not needed for the C-1 pins).

#![cfg(feature = "engine")]

use super::super::host::pending_tasks::PendingTask;
use super::super::value::JsValue;
use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm};

/// Open database `name` (version 1) with one store `s` created by
/// `create_store_js` (a JS expression run as `db.createObjectStore('s', …)`'s
/// options argument), and leave the connection in `globalThis.__db`.
fn open_with_store(vm: &mut super::super::Vm, name: &str, options_js: &str) {
    vm.eval(&format!(
        "globalThis.__db = null;
         const o = indexedDB.open('{name}', 1);
         o.onupgradeneeded = (e) => {{ e.target.result.createObjectStore('s', {options_js}); }};
         o.onsuccess = (e) => {{ globalThis.__db = e.target.result; }};"
    ))
    .unwrap();
    assert!(eval_bool(vm, "globalThis.__db !== null"), "open succeeded");
}

/// X0 (U9, C-1 pin): the animation checkpoint path — `Vm::call` then only
/// `drain_microtasks` — leaves the transaction's backend `BEGIN` open and its
/// request's `IdbDeliver` queued.  Recorded base: the backend transaction is
/// opened at creation and survives the checkpoint until the bracket closes
/// (`unbind` then rolls it back).  C-2 flips this: `BEGIN` moves into a start
/// task, so at the same point `backend_txn` is `None` and the queued task is
/// `IdbStartTransaction`.
#[test]
fn x0_checkpoint_only_path_keeps_backend_txn_open_with_deliver_queued() {
    with_vm(|vm| {
        open_with_store(vm, "x0", "{}");
        vm.eval(
            "globalThis.__f = function () {
                 const tx = globalThis.__db.transaction('s', 'readwrite');
                 tx.objectStore('s').put('v', 'k');
                 globalThis.__tx = tx;
             };",
        )
        .unwrap();
        let JsValue::Object(f) = vm.eval("globalThis.__f").unwrap() else {
            panic!("function expected");
        };
        vm.call(f, JsValue::Undefined, &[]).unwrap();
        // The checkpoint that runs after the animation callbacks: microtasks
        // only, no task drain.
        vm.inner.drain_microtasks();

        let open_backend_txns = vm
            .inner
            .idb_transaction_states
            .values()
            .filter(|t| t.backend_txn.is_some())
            .count();
        assert_eq!(
            open_backend_txns, 1,
            "base: the put's transaction still holds its backend BEGIN"
        );
        assert!(
            vm.inner
                .pending_tasks
                .iter()
                .any(|t| matches!(t, PendingTask::IdbDeliver { .. })),
            "base: the put's delivery is queued, not run"
        );
        assert!(
            !vm.inner
                .pending_tasks
                .iter()
                .any(|t| matches!(t, PendingTask::IdbCommitDone { .. })),
            "base: the transaction has not committed yet"
        );
    });
}

/// X1 (C-1 pin): with a readwrite transaction A holding the connection, a
/// second `db.transaction()` in the same task THROWS today (the in-line
/// `BEGIN` fails — `database.rs` creation path, U-C6).  C-2 flips this: B is
/// created, waits for A, and its get sees A's put.
#[test]
fn x1_second_overlapping_transaction_throws_at_creation() {
    with_vm(|vm| {
        open_with_store(vm, "x1", "{}");
        vm.eval(
            "globalThis.__log = [];
             const a = globalThis.__db.transaction('s', 'readwrite');
             a.objectStore('s').put('v', 1);
             try {
                 const b = globalThis.__db.transaction('s', 'readwrite');
                 b.objectStore('s').get(1);
                 globalThis.__log.push('created');
             } catch (e) {
                 globalThis.__log.push('threw:' + e.name);
             }",
        )
        .unwrap();
        let log = eval_string(vm, "globalThis.__log.join(',')");
        assert!(
            log.starts_with("threw:"),
            "base: B's creation throws while A holds the connection, got {log:?}"
        );
    });
}

/// X7 (C-1 pin): `indexedDB.open('db2', 1)` while db1's transaction A holds
/// the connection ends in an `error` event today (the upgrade's `BEGIN`
/// fails), not an `upgradeneeded` after A completes.  C-2 flips this.
#[test]
fn x7_open_of_another_db_during_a_held_transaction_errors() {
    with_vm(|vm| {
        open_with_store(vm, "x7_db1", "{}");
        vm.eval(
            "globalThis.__log = [];
             const a = globalThis.__db.transaction('s', 'readwrite');
             a.objectStore('s').put('v', 1);
             const o2 = indexedDB.open('x7_db2', 1);
             o2.onupgradeneeded = () => { globalThis.__log.push('upgradeneeded'); };
             o2.onsuccess = () => { globalThis.__log.push('success'); };
             o2.onerror = () => { globalThis.__log.push('error'); };",
        )
        .unwrap();
        let log = eval_string(vm, "globalThis.__log.join(',')");
        assert!(
            log.contains("error") && !log.contains("upgradeneeded"),
            "base: the second open fails without an upgrade, got {log:?}"
        );
    });
}

/// Run `body` (a JS block using `store`, an `IDBObjectStore` on a readwrite
/// transaction) and return what it logged.
fn run_put_cases(vm: &mut super::super::Vm, db: &str, options_js: &str, body: &str) -> String {
    open_with_store(vm, db, options_js);
    vm.eval(&format!(
        "globalThis.__log = [];
         globalThis.__ran = false;
         const store = globalThis.__db.transaction('s', 'readwrite').objectStore('s');
         const attempt = (label, fn) => {{
             try {{ fn(); globalThis.__log.push(label + ':ok'); }}
             catch (e) {{ globalThis.__log.push(label + ':' + e.name); }}
         }};
         {body}"
    ))
    .unwrap();
    eval_string(vm, "globalThis.__log.join(',')")
}

/// X15 (i) (C-1 pin): step 11.4.1 — key path `id`, no generator, a value
/// without `id`: the call throws `DataError` synchronously (no request).
#[test]
fn x15_i_missing_inline_key_is_a_synchronous_data_error() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15i",
            "{ keyPath: 'id' }",
            "attempt('put', () => store.put({}));
             attempt('add', () => store.add({ other: 1 }));",
        );
        assert_eq!(log, "put:DataError,add:DataError");
    });
}

/// X15 (ii) (C-1 pin): step 6 runs before the clone — an explicit key to an
/// in-line-key store throws `DataError` and the value's getter never runs.
/// Step 7 (no key, no key path, no generator) likewise.  C-2 keeps this and
/// adds the waiting-transaction version.
#[test]
fn x15_ii_step_6_and_7_throw_before_the_clone_runs_getters() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15ii_inline",
            "{ keyPath: 'id' }",
            "attempt('step6', () => store.put({ get x() { globalThis.__ran = true; throw 1; } }, 5));",
        );
        assert_eq!(log, "step6:DataError");
        assert!(
            !eval_bool(vm, "globalThis.__ran"),
            "the getter must not run: step 6 precedes the clone"
        );

        let log = run_put_cases(
            vm,
            "x15ii_outofline",
            "{}",
            "attempt('step7', () => store.put({ get x() { globalThis.__ran = true; throw 1; } }));",
        );
        assert_eq!(log, "step7:DataError");
        assert!(
            !eval_bool(vm, "globalThis.__ran"),
            "the getter must not run: step 7 precedes the clone"
        );
    });
}

/// X15 (v) (C-1 pin, base): the storage-format guard (DataCloneError) runs
/// BEFORE step 11, so these values are DataCloneError today.  C-2 moves the
/// guard after step 11: the first two become `DataError`; the generator cases
/// stay DataCloneError (spec expects success — existing defect, slots
/// `#11-idb-structured-clone-storage` and `#11-idb-binary-key`, not a core
/// expectation).
#[test]
fn x15_v_storage_guard_precedes_step_11_in_base() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15v_nogen",
            "{ keyPath: 'id' }",
            "attempt('undef', () => store.put({ id: undefined }));
             attempt('invalid_nan', () => store.put({ id: {}, x: NaN }));",
        );
        assert_eq!(log, "undef:DataCloneError,invalid_nan:DataCloneError");

        let log = run_put_cases(
            vm,
            "x15v_gen",
            "{ keyPath: 'id', autoIncrement: true }",
            "attempt('undef', () => store.put({ id: undefined }));
             attempt('date', () => store.put({ id: new Date(0) }));
             attempt('binary', () => store.put({ id: new Uint8Array([1]) }));",
        );
        assert_eq!(
            log,
            "undef:DataCloneError,date:DataCloneError,binary:DataCloneError"
        );
    });
}

/// Open `name` at each `(version)` in one task and log every event as
/// `<tag>:<event>` in delivery order.
fn open_sequence(vm: &mut super::super::Vm, name: &str, versions: &[u32]) -> String {
    let opens = versions
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{{ const o = indexedDB.open('{name}', {v});
                   o.onupgradeneeded = () => globalThis.__log.push('{i}:upgradeneeded');
                   o.onsuccess = () => globalThis.__log.push('{i}:success');
                   o.onerror = (e) => {{ globalThis.__log.push('{i}:error:' + o.error.name); e.preventDefault(); }}; }}"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    vm.eval(&format!("globalThis.__log = []; {opens}")).unwrap();
    eval_string(vm, "globalThis.__log.join(',')")
}

/// X16 (i) (C-1 pin): `open('n', 3)` then `open('n', 2)` in one task.  Base:
/// the first open writes version 3 before its `BEGIN`, so the second open
/// decides VersionError at its call site and its error event is delivered
/// BEFORE the first open's success.  C-2 flips the order: the second open is
/// decided after the first upgrade finishes (error after the first success).
#[test]
fn x16_i_second_open_decides_before_the_first_upgrade_finishes() {
    with_vm(|vm| {
        let log = open_sequence(vm, "x16i", &[3, 2]);
        let pos = |needle: &str| {
            log.find(needle)
                .unwrap_or_else(|| panic!("{needle} in {log:?}"))
        };
        assert!(log.contains("0:upgradeneeded"), "{log:?}");
        assert!(
            pos("1:error:VersionError") < pos("0:success"),
            "base: the second open's VersionError precedes the first success, got {log:?}"
        );
    });
}

/// X16 (ii) (C-1 pin): `open('n', 4)` twice in one task.  Base: the second
/// open reads the version the first already wrote (autocommit, before its
/// `BEGIN`) and succeeds without an upgrade while the first upgrade is still
/// running — it does not wait (§5.1 step 3).  Records the event order; C-2
/// makes the second success follow the first.
#[test]
fn x16_ii_second_open_of_same_version_does_not_wait_for_the_first_upgrade() {
    with_vm(|vm| {
        let log = open_sequence(vm, "x16ii", &[4, 4]);
        assert!(log.contains("0:upgradeneeded"), "{log:?}");
        assert!(
            !log.contains("1:upgradeneeded"),
            "the second open needs no upgrade, got {log:?}"
        );
        assert!(
            log.contains("1:success") && log.contains("0:success"),
            "{log:?}"
        );
        assert_eq!(
            log, "0:upgradeneeded,1:success,0:success",
            "base: the second success is delivered during the first upgrade"
        );
    });
}
