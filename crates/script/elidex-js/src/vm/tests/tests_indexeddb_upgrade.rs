//! When script can first see an upgrade transaction (IndexedDB §5.7): the
//! open request carries it, with its `result` and done flag, from the queued
//! task that fires `upgradeneeded`, not from the `open()` call.  And what the
//! open request comes to when the upgrade ends (§5.1 steps 10.7 to 11).

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{
    backend, call_logged, call_only, create_version, eval_string, finish, install_backend, logged,
    open_stores, run_logged, with_vm,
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

/// Starts an upgrade of `n` whose `upgradeneeded` listener runs `script`, with
/// `db`, `tx` and the new store `s`, and runs its tasks up to the one that fires
/// `end` at the transaction.  Then calls `look('between')`, before any other
/// task.  `look` logs whether the open request still has its transaction, its
/// `readyState`, and the type of its `result` or the name of what that throws.
fn upgrade_up_to(vm: &mut Vm, end: &str, script: &str) {
    open_stores(vm, "other", "'s'");
    let look = signal_id(
        vm,
        "globalThis.look = (when) => {
             let result;
             try { result = typeof r.result; } catch (e) { result = e.name; }
             log([when, r.transaction === tx, r.readyState, result].join(' '));
         };
         () => look('between')",
    );
    call_only(
        vm,
        &format!(
            "globalThis.r = watch('open', indexedDB.open('n', 1));
             r.addEventListener('upgradeneeded', () => {{
                 const db = r.result;
                 globalThis.tx = watch('tx', r.transaction);
                 const s = db.createObjectStore('s');
                 {script}
             }});"
        ),
    );
    while !logged(vm).contains(&format!("tx:{end}")) {
        assert!(vm.inner.run_next_task(), "no {end}: {}", logged(vm));
    }
    vm.call(look, JsValue::Undefined, &[]).unwrap();
}

/// §4.3 `open()` step 5.3: `success` has a task of its own, after the one that
/// fires `complete`.  Until then the request keeps the result and the done flag
/// it has since `upgradeneeded`; it loses its transaction once `complete` has
/// been fired (§5.4 step 2.5.4).
#[test]
fn a_committed_upgrade_delivers_success_in_a_later_task() {
    with_vm(|vm| {
        upgrade_up_to(
            vm,
            "complete",
            "tx.addEventListener('complete', () => {
                 look('listener');
                 Promise.resolve().then(() => look('microtask'));
             });",
        );
        assert_eq!(
            finish(vm),
            "open:upgradeneeded 0,tx:complete,listener true done object,\
             microtask true done object,between false done object,open:success"
        );
    });
}

/// §5.1 step 10.8: whatever aborted the upgrade, the open request gets an
/// `AbortError` of its own.  §5.5 step 7.3: it is as before `upgradeneeded`
/// again once `abort` has been fired.
#[test]
fn the_open_request_of_an_aborted_upgrade_gets_an_abort_error_of_its_own() {
    for (script, cause) in [
        ("s.add(1, 1); s.add(2, 1);", "ConstraintError"),
        ("tx.abort();", "null"),
        ("throw new Error('boom');", "AbortError"),
    ] {
        with_vm(|vm| {
            upgrade_up_to(
                vm,
                "abort",
                &format!(
                    "tx.addEventListener('abort', () => look('listener'));
                     r.addEventListener('error', () => {{
                         look('error');
                         log((tx.error && tx.error.name) + ' ' + (r.error === tx.error));
                     }});
                     {script}"
                ),
            );
            assert_eq!(
                finish(vm),
                format!(
                    "open:upgradeneeded 0,tx:abort,listener true done object,\
                     between false pending InvalidStateError,open:error AbortError,\
                     error false done undefined,{cause} false"
                ),
                "{script}"
            );
        });
    }
}

/// §5.1 step 10.7: the upgrade itself is kept, but the open fails if script has
/// closed the connection.  VM-defined: a listener of `complete` is still in time.
#[test]
fn a_connection_closed_during_the_upgrade_fails_the_open() {
    for script in [
        "db.close();",
        "s.add(1, 1).onsuccess = () => db.close();",
        "tx.addEventListener('complete', () => db.close());",
    ] {
        with_vm(|vm| {
            upgrade_up_to(vm, "complete", script);
            assert_eq!(
                finish(vm),
                "open:upgradeneeded 0,tx:complete,between false done object,\
                 open:error AbortError",
                "{script}"
            );
            assert_eq!(
                run_logged(vm, "watch('again', indexedDB.open('n', 1));"),
                "again:success",
                "{script}"
            );
        });
    }
}

/// §5.1 step 3: an open is processed only when the upgrade before it has given
/// its request an outcome.  So a new connection hears of the next upgrade after
/// its `success` (§4.3 `open()` step 5.3, note).
#[test]
fn the_next_open_waits_for_the_outcome_of_an_upgrade() {
    for (script, expected) in [
        (
            "",
            "a:upgradeneeded 0,a:success,versionchange,b:upgradeneeded 1,b:success",
        ),
        (
            "a.transaction.abort();",
            "a:upgradeneeded 0,a:error AbortError,b:upgradeneeded 0,b:success",
        ),
    ] {
        with_vm(|vm| {
            open_stores(vm, "other", "'s'");
            // The listeners of the transaction make a checkpoint before the
            // outcome is decided.
            let script = format!(
                "const a = watch('a', indexedDB.open('n', 1));
                 watch('b', indexedDB.open('n', 2));
                 a.addEventListener('upgradeneeded', () => {{
                     const db = a.result;
                     db.onversionchange = () => {{ log('versionchange'); db.close(); }};
                     for (const type of ['complete', 'abort'])
                         a.transaction.addEventListener(type, () => {{}});
                     {script}
                 }});"
            );
            assert_eq!(call_logged(vm, &script), expected);
        });
    }
}

/// VM-defined: a new backend before the outcome is delivered fails the open, as
/// it does every request that waits.
#[test]
fn a_new_backend_before_the_success_of_an_upgrade_fails_the_open() {
    with_vm(|vm| {
        upgrade_up_to(vm, "complete", "");
        install_backend(vm);
        assert_eq!(
            finish(vm),
            "open:upgradeneeded 0,tx:complete,between false done object"
        );
        assert_eq!(eval_string(vm, "r.error.name"), "AbortError");
    });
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
