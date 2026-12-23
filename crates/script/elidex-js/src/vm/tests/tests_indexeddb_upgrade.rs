//! When script can first see an upgrade transaction (IndexedDB §5.7): the
//! open request carries it, with its `result` and done flag, from the queued
//! task that fires `upgradeneeded`, not from the `open()` call.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{
    call_only, create_version, eval_string, finish, logged, open_stores, with_vm,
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
            let other = std::rc::Rc::new(elidex_indexeddb::IdbBackend::open_in_memory().unwrap());
            vm.install_idb_backend(other);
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
            let backend = vm.inner.ensure_idb_backend().unwrap();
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
