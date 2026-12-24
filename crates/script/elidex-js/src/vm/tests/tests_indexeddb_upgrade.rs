//! When script can first see an upgrade transaction (IndexedDB §5.7): the
//! open request carries it, with its `result` and done flag, from the queued
//! task that fires `upgradeneeded`, not from the `open()` call.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{
    backend, call_only, create_version, eval_string, finish, install_backend, logged, open_stores,
    with_vm,
};

#[test]
fn open_request_exposes_nothing_right_after_open() {
    with_vm(|vm| {
        // §5.7 step 10 queues a task for steps 10.1 to 10.4; until it runs the
        // request is pending, so `result` throws (§4.1).
        vm.eval(
            "const req = indexedDB.open('upgrade_hidden', 1);
             let result;
             try { req.result; result = 'readable'; }
             catch (e) { result = e.name; }
             globalThis.__seen = [String(req.transaction), req.readyState, result].join(',');",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__seen"),
            "null,pending,InvalidStateError"
        );
    });
}

#[test]
fn every_upgradeneeded_listener_sees_an_active_upgrade_transaction() {
    with_vm(|vm| {
        // §5.7 steps 10.2 to 10.5: the transaction is set and active for the
        // whole dispatch, including after the microtask checkpoint that runs
        // between two listeners.
        vm.eval(
            "globalThis.__log = [];
             const req = indexedDB.open('upgrade_listeners', 1);
             const create = (name) => (e) => {
                 const tx = req.transaction;
                 e.target.result.createObjectStore(name);
                 globalThis.__log.push(name + ':' + tx.mode + ':' + req.readyState);
             };
             req.addEventListener('upgradeneeded', create('a'));
             req.addEventListener('upgradeneeded', () => { Promise.resolve().then(() => {}); });
             req.addEventListener('upgradeneeded', create('b'));
             req.onsuccess = () => { globalThis.__log.push('success'); };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "globalThis.__log.join(',')"),
            "a:versionchange:done,b:versionchange:done,success"
        );
    });
}

/// Call `open()` without draining tasks, leaving the upgrade task queued.
fn open_leaving_upgrade_queued(vm: &mut Vm) {
    vm.eval(
        "globalThis.__log = [];
         globalThis.__open = function () {
             globalThis.__req = indexedDB.open('upgrade_dropped', 1);
             globalThis.__req.onupgradeneeded = () => { globalThis.__log.push('upgradeneeded'); };
         };",
    )
    .unwrap();
    let JsValue::Object(open) = vm.eval("globalThis.__open").unwrap() else {
        panic!("function expected");
    };
    vm.call(open, JsValue::Undefined, &[]).unwrap();
}

/// The start of the upgrade, a task of its own, makes no difference.
fn maybe_start(vm: &mut Vm, started: bool) {
    if started {
        assert!(vm.inner.run_next_task());
        assert!(
            vm.inner
                .idb_transaction_states
                .values()
                .all(|t| t.backend_txn.is_some()),
            "control: the upgrade has begun"
        );
    }
}

#[test]
fn backend_swap_before_the_upgrade_task_fires_no_upgradeneeded() {
    for started in [false, true] {
        with_vm(|vm| {
            open_leaving_upgrade_queued(vm);
            maybe_start(vm, started);
            install_backend(vm);
            // `eval` drains the queued tasks only after its script has run.
            vm.eval("").unwrap();
            assert_eq!(
                eval_string(
                    vm,
                    "[globalThis.__log.join('|'), __req.readyState, __req.error.name].join(',')"
                ),
                ",done,AbortError",
                "started: {started}"
            );
        });
    }
}

#[test]
fn unbind_before_the_upgrade_task_fires_no_upgradeneeded() {
    for started in [false, true] {
        with_vm(|vm| {
            open_leaving_upgrade_queued(vm);
            maybe_start(vm, started);
            vm.unbind();
            vm.eval("").unwrap();
            assert_eq!(
                eval_string(vm, "globalThis.__log.join('|')"),
                "",
                "started: {started}"
            );
        });
    }
}

/// X26: the start of the upgrade transaction (§5.7 step 6) does not show it
/// either, nor does it matter that the open was decided in a checkpoint, behind
/// a deletion of the same name.
#[test]
fn x26_a_started_upgrade_is_hidden_until_upgradeneeded() {
    // The tasks up to the start: the deletion and its `success` come before.
    for (before, tasks) in [("", 1), ("indexedDB.deleteDatabase('n');", 3)] {
        with_vm(|vm| {
            open_stores(vm, "x26", "'s'");
            let backend = backend(vm);
            if !before.is_empty() {
                create_version(&backend, "n", 1);
            }
            let look = signal_id(
                vm,
                "globalThis.look = () => {
                     let result = 'readable';
                     try { req.result; } catch (e) { result = e.name; }
                     log([req.transaction, req.readyState, result].join('/'));
                 };
                 look",
            );
            call_only(
                vm,
                &format!(
                    "{before} globalThis.req = watch('open', indexedDB.open('n', 1));
                     req.addEventListener('upgradeneeded', () => {{
                         log(req.transaction.mode + '/' + req.readyState);
                         req.result.createObjectStore('t');
                     }});"
                ),
            );
            for _ in 0..tasks {
                assert!(vm.inner.run_next_task());
            }
            assert!(!backend.conn().is_autocommit(), "control: started");
            vm.call(look, JsValue::Undefined, &[]).unwrap();
            assert_eq!(logged(vm), "/pending/InvalidStateError", "{before}");
            assert_eq!(
                finish(vm),
                "/pending/InvalidStateError,open:upgradeneeded 0,versionchange/done,open:success"
            );
        });
    }
}

/// §5.8 abort an upgrade transaction, steps 3 and 4: the connection gets back
/// the version and the object stores from before the upgrade, 0 and none for a
/// newly created database.
#[test]
fn an_aborted_upgrade_reverts_the_connection() {
    let got = [false, true].map(|existing| {
        with_vm(|vm| {
            if existing {
                open_stores(vm, "revert", "'s'");
                // The upgrade waits for it (§5.1 step 10.5).
                vm.eval("revert.close();").unwrap();
            }
            let version = if existing { 2 } else { 1 };
            vm.eval(&format!(
                "const o = indexedDB.open('revert', {version});
                 o.onupgradeneeded = () => {{
                     globalThis.db = o.result;
                     o.result.createObjectStore('t');
                     o.transaction.abort();
                 }};"
            ))
            .unwrap();
            eval_string(
                vm,
                "db.version + ':' + Array.prototype.join.call(db.objectStoreNames)",
            )
        })
    });
    assert_eq!(got, ["0:", "1:s"]);
}

/// `#11-idb-store-handles-by-name`
/// A record of a VM defect: the key conversion of §4.5 add or put step 8 runs a
/// getter, which here replaces the store with one of the same name and another
/// `autoIncrement`.  The request fails and nothing is written to the new store;
/// by the specification the record goes to the deleted store.
#[test]
fn a_store_replaced_during_the_key_conversion_fails_the_request() {
    for method in ["put", "add"] {
        with_vm(|vm| {
            vm.eval(&format!(
                "globalThis.seen = [];
                 const o = indexedDB.open('replaced', 1);
                 o.onupgradeneeded = () => {{
                     const db = o.result;
                     const store = db.createObjectStore('s');
                     const key = Object.defineProperty([], '0', {{ enumerable: true, get() {{
                         db.deleteObjectStore('s');
                         db.createObjectStore('s', {{ autoIncrement: true }});
                         return 1;
                     }} }});
                     const req = store.{method}('v', key);
                     req.onsuccess = () => seen.push('success');
                     req.onerror = (e) => {{
                         e.preventDefault();
                         seen.push(req.error.name);
                         const count = o.transaction.objectStore('s').count();
                         count.onsuccess = () => seen.push(count.result);
                     }};
                 }};
                 o.onsuccess = () => seen.push('open');"
            ))
            .unwrap();
            assert_eq!(
                eval_string(vm, "seen.join()"),
                "UnknownError,0,open",
                "{method}"
            );
        });
    }
}
