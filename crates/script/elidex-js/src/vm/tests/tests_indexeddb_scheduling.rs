//! Pin tests for how IndexedDB requests and transactions are scheduled today
//! (prereq C plan §6, C-1).  They record the BASE behaviour — the in-line
//! `BEGIN` at transaction creation, no transaction queue and no connection
//! queue, synchronous `DataError`s — so C-2 flips the entries the plan marks
//! "反転" (X0, X1, X7, X15 (v), X16) with the diff in view; X15 (i) and (ii)
//! stay.  Each test names the plan entry it pins and what the later slice
//! changes.  C1 (below) pins the one behaviour of this slice that is not a
//! plan entry: a store deleted while `add()` / `put()` clones its value.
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
/// `options_js` (a JS expression run as `db.createObjectStore('s', …)`'s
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
        // The write itself already happened: the record is readable from the
        // backend at the checkpoint (an implementation that delays the write
        // until the delivery fails here).
        let backend = vm
            .inner
            .ensure_idb_backend()
            .expect("the put created the backend");
        assert_eq!(
            elidex_indexeddb::ops::get(
                &backend,
                "x0",
                "s",
                &elidex_indexeddb::IdbKey::String("k".into())
            )
            .unwrap()
            .as_deref(),
            Some(r#""v""#),
            "base: the put's record is written before its delivery"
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
                 globalThis.__db.transaction('s', 'readwrite');
                 globalThis.__log.push('created');
             } catch (e) {
                 globalThis.__log.push('threw:' + e.name);
             }",
        )
        .unwrap();
        let log = eval_string(vm, "globalThis.__log.join(',')");
        // The backend's nested-`BEGIN` rejection is `BackendError::Internal`,
        // whose DOMException name is `UnknownError`.
        assert_eq!(
            log, "threw:UnknownError",
            "base: B's creation throws while A holds the connection"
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
             o2.onerror = () => { globalThis.__log.push('error:' + o2.error.name); };",
        )
        .unwrap();
        let log = eval_string(vm, "globalThis.__log.join(',')");
        // The upgrade's `BEGIN` failure is `BackendError::Internal` (`UnknownError`).
        assert_eq!(
            log, "error:UnknownError",
            "base: the second open fails without an upgrade"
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

/// X15 (i) (C-1 pin): §4.5 add or put step 11.4.1 — key path `id`, no
/// generator, a value without `id`: the call throws `DataError` synchronously
/// (no request).  C-2 keeps this.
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

/// Install the `toJSON` hook on `Object.prototype` around `body` (removed
/// even when `body` throws).  The hook records `globalThis.__ran`.  An own
/// accessor would prove nothing: this VM's clone skips own accessors, and the
/// script that the clone step can run is an inherited `toJSON`, called when
/// the clone is serialized.
fn with_to_json_hook(body: &str) -> String {
    format!(
        "Object.prototype.toJSON = function () {{ globalThis.__ran = true; return {{}}; }};
         try {{ {body} }} finally {{ delete Object.prototype.toJSON; }}"
    )
}

/// X15 (ii) (C-1 pin): §4.5 add or put step 6 runs before the clone — an
/// explicit key to an in-line-key store throws `DataError`, and the script
/// that the clone step can run (an inherited `toJSON`) never runs.  Step 7
/// (no key, no key path, no generator) likewise.  The value also carries a
/// function property, whose clone would fail with `DataCloneError`: an
/// implementation that cloned before the check would report that instead (or
/// run the hook).  C-2 keeps this and adds the waiting-transaction version.
#[test]
fn x15_ii_step_6_and_7_throw_before_the_clone_runs_script() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15ii_inline",
            "{ keyPath: 'id' }",
            &with_to_json_hook("attempt('step6', () => store.put({ f() {} }, 5));"),
        );
        assert_eq!(log, "step6:DataError");
        assert!(
            !eval_bool(vm, "globalThis.__ran"),
            "the hook must not run: step 6 precedes the clone"
        );

        let log = run_put_cases(
            vm,
            "x15ii_outofline",
            "{}",
            &with_to_json_hook("attempt('step7', () => store.put({ f() {} }));"),
        );
        assert_eq!(log, "step7:DataError");
        assert!(
            !eval_bool(vm, "globalThis.__ran"),
            "the hook must not run: step 7 precedes the clone"
        );
    });
}

/// Control for X15 (ii): the same hook DOES run for a `put()` that passes the
/// step 6 / 7 checks, so the `__ran == false` assertions above are meaningful.
#[test]
fn x15_ii_control_the_hook_runs_for_a_put_that_passes_the_checks() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15ii_control",
            "{}",
            &with_to_json_hook("attempt('control', () => store.put({ a: 1 }, 5));"),
        );
        assert_eq!(log, "control:ok");
        assert!(
            eval_bool(vm, "globalThis.__ran"),
            "the hook runs when the clone runs"
        );
    });
}

/// C1 (this slice, not a plan entry): the clone of `add()` / `put()` can run
/// script (an inherited `toJSON`) that deletes the database.  The store's
/// metadata is read again after the clone, so the call returns a request that
/// fails with `NotFoundError` (delivered as an `error` event, whose
/// uncancelled dispatch aborts the transaction and rolls the deletion back)
/// instead of deciding from metadata read before the clone.  Today
/// `deleteDatabase` deletes at once on the same backend (VM-defined; plan C-3
/// removes the route).  Wrong implementation: deciding the key check from
/// the metadata read before the clone (no throw, a wrong request, or a
/// `DataError` thrown from the stale decision).
fn delete_database_during_clone(vm: &mut super::super::Vm, name: &str, method: &str) {
    open_with_store(vm, name, "{ keyPath: 'id' }");
    vm.eval(
        "globalThis.__done = false;
         const first = globalThis.__db.transaction('s', 'readwrite');
         first.objectStore('s').put({ id: 1, v: 'old' });
         first.oncomplete = () => { globalThis.__done = true; };",
    )
    .unwrap();
    assert!(
        eval_bool(vm, "globalThis.__done"),
        "the first record committed"
    );

    vm.eval(
        &r"globalThis.__log = [];
         const tx = globalThis.__db.transaction('s', 'readwrite');
         tx.onabort = () => globalThis.__log.push('abort');
         const hooked = tx.objectStore('s');
         Object.prototype.toJSON = function () {
             delete Object.prototype.toJSON;
             indexedDB.deleteDatabase('NAME');
             return {};
         };
         try {
             const r = hooked.METHOD({});
             r.onsuccess = () => globalThis.__log.push('success');
             r.onerror = () => globalThis.__log.push('error:' + r.error.name);
             globalThis.__log.push('returned');
         } catch (e) {
             globalThis.__log.push('threw:' + e.name);
         } finally {
             delete Object.prototype.toJSON;
         }"
        .replace("NAME", name)
        .replace("METHOD", method),
    )
    .unwrap();
    assert_eq!(
        eval_string(vm, "globalThis.__log.join(',')"),
        "returned,error:NotFoundError,abort",
        "{method}: no throw; the request fails and the transaction aborts"
    );

    // The abort rolled the deletion back: version 1, no upgrade, old record.
    vm.eval(
        &r"globalThis.__log2 = [];
         const reopen = indexedDB.open('NAME');
         reopen.onupgradeneeded = () => globalThis.__log2.push('upgradeneeded');
         reopen.onsuccess = (e) => {
             const db = e.target.result;
             globalThis.__log2.push('version:' + db.version);
             const g = db.transaction('s').objectStore('s').get(1);
             g.onsuccess = () => globalThis.__log2.push('old:' + g.result.v);
         };"
        .replace("NAME", name),
    )
    .unwrap();
    assert_eq!(
        eval_string(vm, "globalThis.__log2.join(',')"),
        "version:1,old:old",
        "{method}: the database survived the aborted deletion"
    );
}

#[test]
fn c1_put_after_a_clone_that_deletes_the_database_fails_with_not_found() {
    with_vm(|vm| delete_database_during_clone(vm, "c1put", "put"));
}

#[test]
fn c1_add_after_a_clone_that_deletes_the_database_fails_with_not_found() {
    with_vm(|vm| delete_database_during_clone(vm, "c1add", "add"));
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
/// BEFORE the first open's success (after the first open's `upgradeneeded`,
/// whose task was queued first).  C-2 flips the order: the second open is
/// decided after the first upgrade finishes (error after the first success).
#[test]
fn x16_i_second_open_decides_before_the_first_upgrade_finishes() {
    with_vm(|vm| {
        let log = open_sequence(vm, "x16i", &[3, 2]);
        assert_eq!(
            log, "0:upgradeneeded,1:error:VersionError,0:success",
            "base: the second open's VersionError precedes the first success"
        );
    });
}

/// X16 (ii) (C-1 pin): the database exists at version 3 (created, then the
/// connection closed); `open('n', 4)` twice in one task.  Base: the second
/// open reads the version the first already wrote (autocommit, before its
/// `BEGIN`) and succeeds without an upgrade while the first upgrade is still
/// running — it does not wait (§5.1 step 3).  Records the event order; C-2
/// makes the second success follow the first.
#[test]
fn x16_ii_second_open_of_same_version_does_not_wait_for_the_first_upgrade() {
    with_vm(|vm| {
        vm.eval(
            "globalThis.__created = false;
             const create = indexedDB.open('x16ii', 3);
             create.onsuccess = (e) => {
                 e.target.result.close();
                 globalThis.__created = true;
             };",
        )
        .unwrap();
        assert!(eval_bool(vm, "globalThis.__created"), "version 3 created");
        let log = open_sequence(vm, "x16ii", &[4, 4]);
        assert_eq!(
            log, "0:upgradeneeded,1:success,0:success",
            "base: the second success is delivered during the first upgrade"
        );
    });
}

#[test]
fn sequence_binding_store_names_use_iterator_and_deduplicate() {
    with_vm(|vm| {
        open_with_store(vm, "sequence_scope", "{}");
        assert!(eval_bool(
            vm,
            "let reads=0;
             const names=['missing'];
             Object.defineProperty(names, Symbol.iterator, {get() {
                 reads++; return function(){return ['s','s'].values();};
             }});
             const tx=__db.transaction(names);
             reads===1 && tx.objectStoreNames.length===1 && tx.objectStoreNames[0]==='s';"
        ));
    });
}

#[test]
fn sequence_binding_transaction_rechecks_connection_after_conversion() {
    with_vm(|vm| {
        open_with_store(vm, "sequence_reentry", "{}");
        assert!(eval_bool(
            vm,
            "const names={[Symbol.iterator](){ __db.close(); return ['s'].values(); }};
             let err;
             try { __db.transaction(names); } catch(e) {err=e;}
             err.name==='InvalidStateError';"
        ));
    });
}

#[test]
fn sequence_binding_transaction_mode_error_order() {
    with_vm(|vm| {
        open_with_store(vm, "mode_order", "{}");
        let errors = eval_string(
            vm,
            "function error(names,mode){
                 try { __db.transaction(names,mode); } catch(e) { return e.name; }
             }
             const results = [error([], 'versionchange'),
                              error('missing', 'versionchange'),
                              error('s', 'versionchange')];
             __db.close();
             results.push(error('s','versionchange'), error('s','bogus'));
             results.join();",
        );
        assert_eq!(
            errors,
            "InvalidAccessError,NotFoundError,TypeError,InvalidStateError,TypeError"
        );
    });
}
