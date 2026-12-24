//! Open requests: opens and deletes (IndexedDB §2.8.1).  They are taken one at a
//! time per database name (§2.8.2); those that write also take their turn among
//! the transactions.

#![cfg(feature = "engine")]

use std::rc::Rc;

use super::super::host::indexeddb::conn_queue::{IdbConnQueueEntry, OpenRequestKind};
use super::super::host::indexeddb::IdbTxnState;
use super::super::host::pending_tasks::PendingTask;
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::tests_indexeddb_common::{
    backend, call_logged, call_only, create_version, finish, hold_backend, install_backend,
    open_stores, run_logged, sweep_allocations, with_bound, with_vm,
};
use elidex_indexeddb::scheduling::ConnQueueStage;
use elidex_indexeddb::{IdbBackend, IdbKey};

/// Keeps the transaction `tx` going, one `get` on `store` after another, until
/// `until` (a function) is true.  Gives up after 50, so that an order that never
/// comes fails the test instead of hanging it.
const KEEP: &str = "const keep = (tx, store, until) => {
    let n = 0;
    const next = () => {
        if (until()) return;
        if (++n > 50) { log('gave up'); return; }
        tx.objectStore(store).get(1).onsuccess = next;
    };
    next();
};";

/// Has a transaction on `holder` kept going until the open request `request`
/// has an event, and returns the log.
fn log_while_held(vm: &mut Vm, holder: &str, request: &str) -> String {
    call_logged(
        vm,
        &format!(
            "{KEEP}
             let done = false;
             keep(watch('t', {holder}.transaction('s', 'readwrite')), 's', () => done);
             const request = watch('request', {request});
             for (const type of ['success', 'error'])
                 request.addEventListener(type, () => {{ done = true; }});"
        ),
    )
}

/// X31 (i) to (iii): an open that needs no upgrade does not wait for the
/// transactions: §5.1 waits only for the requests before it in the queue of its
/// name (step 3).
#[test]
fn x31_an_open_without_an_upgrade_does_not_wait_for_a_transaction() {
    for (request, outcome) in [
        ("indexedDB.open('other', 2)", "success"),
        ("indexedDB.open('other', 1)", "error VersionError"),
        ("indexedDB.open('x31', 1)", "success"),
    ] {
        with_vm(|vm| {
            open_stores(vm, "x31", "'s'");
            create_version(&backend(vm), "other", 2);
            assert_eq!(
                log_while_held(vm, "x31", request),
                format!("request:{outcome},t:complete"),
                "{request}"
            );
        });
    }
}

/// X31 (iv): what a transaction of the same database has written and later
/// takes back makes no difference to the open.
#[test]
fn x31_an_open_during_a_transaction_that_aborts() {
    with_vm(|vm| {
        open_stores(vm, "x31", "'s'");
        let log = call_logged(
            vm,
            &format!(
                "{KEEP}
                 let open;
                 const t = watch('t', x31.transaction('s', 'readwrite'));
                 watch('put', t.objectStore('s').put('v', 1)).addEventListener('success', () => {{
                     open = watch('open', indexedDB.open('x31', 1));
                     open.addEventListener('success', () => {{
                         log(open.result.version);
                         t.abort();
                     }});
                     keep(t, 's', () => open.readyState === 'done');
                 }});"
            ),
        );
        assert_eq!(log, "put:success,open:success,1,t:abort");
    });
}

/// X31 (v): one that needs an upgrade waits like a transaction (VM-defined for
/// another database: the backend takes one writer at a time).
#[test]
fn x31_an_open_with_an_upgrade_waits() {
    with_vm(|vm| {
        open_stores(vm, "x31", "'s'");
        create_version(&backend(vm), "other", 1);
        let log = call_logged(
            vm,
            "const t = watch('t', x31.transaction('s', 'readwrite'));
             watch('put', t.objectStore('s').put('v', 1));
             watch('open', indexedDB.open('other', 2));",
        );
        assert_eq!(
            log,
            "put:success,t:complete,open:upgradeneeded 1,open:success"
        );
    });
}

/// X32 (i), (ii): an open after a deletion of the same name is decided after it
/// (§5.1 step 3), whether or not the deletion itself has to wait.
#[test]
fn x32_an_open_after_a_deletion_creates_the_database_again() {
    for (before, expected) in [
        ("", ""),
        (
            "const a = watch('a', x32.transaction('s', 'readwrite'));
             watch('put', a.objectStore('s').put('v', 1));",
            "put:success,a:complete,",
        ),
    ] {
        with_vm(|vm| {
            open_stores(vm, "x32", "'s'");
            create_version(&backend(vm), "n", 1);
            let log = call_logged(
                vm,
                &format!(
                    "{before}
                     watch('delete', indexedDB.deleteDatabase('n'));
                     watch('open', indexedDB.open('n', 1));"
                ),
            );
            assert_eq!(
                log,
                format!("{expected}delete:success,open:upgradeneeded 0,open:success")
            );
        });
    }
}

/// The stages of the requests in the connection queues, in request order.
pub(super) fn stages(vm: &Vm) -> Vec<ConnQueueStage> {
    let requests = vm.inner.idb_request_states.values();
    let mut entries: Vec<&IdbConnQueueEntry> =
        requests.filter_map(|r| r.conn_queue.as_ref()).collect();
    entries.sort_unstable_by_key(|e| e.queue_seq);
    entries.iter().map(|e| e.stage).collect()
}

/// X32 (iii): while the upgrade of the first open waits for the backend, a
/// second one for the name is not decided.
#[test]
fn x32_an_open_is_not_decided_while_an_upgrade_of_its_name_waits() {
    with_vm(|vm| {
        open_stores(vm, "x32", "'s'");
        call_only(
            vm,
            "const a = watch('a', x32.transaction('s', 'readwrite'));
             watch('put', a.objectStore('s').put('v', 1));
             watch('0', indexedDB.open('n', 2));
             watch('1', indexedDB.open('n', 2));",
        );
        let upgrading = |vm: &Vm| {
            let mut all = vm.inner.idb_transaction_states.values();
            all.any(|t| t.db_name == "n" && t.state != IdbTxnState::Finished)
        };
        let mut checked = 0;
        while upgrading(vm) {
            assert_eq!(
                stages(vm),
                [ConnQueueStage::Upgrading, ConnQueueStage::Queued]
            );
            assert!(vm.inner.run_next_task());
            checked += 1;
        }
        assert!(checked > 3, "control: the upgrade waited");
        assert_eq!(
            finish(vm),
            "put:success,a:complete,0:upgradeneeded 0,0:success,1:success"
        );
    });
}

/// X32 (iv): an open made during the upgrade of its name waits for the end of
/// the upgrade, and reads the version it leaves: none after an abort (§5.7 step
/// 8, §5.8 step 3).
#[test]
fn x32_an_open_made_in_upgradeneeded_waits_for_the_upgrade() {
    for (act, expected) in [
        ("", "0:upgradeneeded 0,0:success,1:success,3"),
        (
            "first.transaction.abort();",
            "0:upgradeneeded 0,0:error AbortError,1:success,0",
        ),
    ] {
        with_vm(|vm| {
            open_stores(vm, "x32", "'s'");
            let log = call_logged(
                vm,
                &format!(
                    "const first = watch('0', indexedDB.open('n', 3));
                     first.addEventListener('upgradeneeded', () => {{
                         const second = watch('1', indexedDB.open('n'));
                         second.addEventListener('success', () => log(second.result.version));
                         {act}
                     }});"
                ),
            );
            assert_eq!(log, expected);
        });
    }
}

/// X32 (vi): an open with nothing before it is decided in the call; its result
/// still comes in a task (§4.3 `open()` step 5.3), after the listeners are set.
#[test]
fn x32_a_first_open_is_decided_in_the_call() {
    with_vm(|vm| {
        open_stores(vm, "x32", "'s'");
        create_version(&backend(vm), "n", 1);
        call_only(vm, "watch('open', indexedDB.open('n', 1));");
        assert_eq!(stages(vm), []);
        let queued: Vec<_> = vm.inner.pending_tasks.iter().collect();
        assert!(
            matches!(queued[..], [PendingTask::IdbDeliver { .. }]),
            "{queued:?}"
        );
        assert_eq!(finish(vm), "open:success");
    });
}

/// X32 (vii): the deletion of a database that does not exist is over at §5.3
/// step 4: it waits for no transaction and announces nothing.
#[test]
fn x32_the_deletion_of_an_absent_database_does_not_wait() {
    with_vm(|vm| {
        open_stores(vm, "x32", "'s'");
        vm.host_data()
            .unwrap()
            .take_pending_idb_versionchange_requests();
        call_only(
            vm,
            &format!(
                "{KEEP}
                 let done = false;
                 keep(watch('t', x32.transaction('s', 'readwrite')), 's', () => done);
                 watch('delete', indexedDB.deleteDatabase('absent'))
                     .addEventListener('success', () => {{ done = true; }});
                 watch('open', indexedDB.open('absent', 1));"
            ),
        );
        loop {
            assert!(!vm
                .inner
                .pending_tasks
                .iter()
                .any(|t| matches!(t, PendingTask::IdbDeleteStep { .. })));
            if !vm.inner.run_next_task() {
                break;
            }
        }
        assert_eq!(
            finish(vm),
            "delete:success,t:complete,open:upgradeneeded 0,open:success"
        );
        let announced = vm
            .host_data()
            .unwrap()
            .take_pending_idb_versionchange_requests();
        assert!(announced.iter().all(|r| r.new_version.is_some()));
    });
}

/// X33: an unbind drops the open requests that wait, but a deletion that was
/// asked for still happens (§5.3 step 11; at that moment: VM-defined).
/// `script` runs in a microtask after which no task runs, and `started` says
/// whether to run the start of the transaction on `a` that precedes it.
fn unbind_with_waiting(started: bool, script: &str) -> (Vm, Rc<IdbBackend>) {
    let mut vm = Vm::new();
    let backend = with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "a", "'s'");
        create_version(&backend, "b", 1);
        vm.host_data()
            .unwrap()
            .take_pending_idb_versionchange_requests();
        // Defined first: an `eval` would run the tasks.
        let go = super::helpers::signal_id(
            vm,
            &format!(
                "globalThis.go = () => {{
                     Promise.resolve().then(() => {{ {script} }});
                 }};
                 go"
            ),
        );
        if started {
            call_only(
                vm,
                "watch('put', a.transaction('s', 'readwrite').objectStore('s').put('v', 1));",
            );
            assert!(vm.inner.run_next_task());
            assert!(
                stored(&backend) && !backend.conn().is_autocommit(),
                "control"
            );
        }
        vm.inner
            .invoke_callback(go, super::super::value::JsValue::Undefined, &[])
            .unwrap();
        vm.inner.drain_microtasks();
        assert!(
            !stages(vm).is_empty() || !script.contains("delete"),
            "control"
        );
        backend
    });
    assert!(backend.conn().is_autocommit(), "rolled back");
    (vm, backend)
}

/// Whether the record that [`unbind_with_waiting`] puts is there.
fn stored(backend: &IdbBackend) -> bool {
    let one = IdbKey::Number(1.0);
    elidex_indexeddb::ops::get(backend, "a", "s", &one)
        .unwrap()
        .is_some()
}

const DELETE_B: &str = "watch('delete', indexedDB.deleteDatabase('b'));";

/// X33 (i), (v), (vi).
#[test]
fn x33_a_waiting_deletion_happens_at_unbind() {
    let (mut vm, backend) = unbind_with_waiting(false, DELETE_B);
    assert_eq!(backend.get_version("b").unwrap(), None);
    assert_eq!(backend.get_version("a").unwrap(), Some(1));
    let announced = vm
        .host_data()
        .unwrap()
        .take_pending_idb_versionchange_requests();
    let announced: Vec<_> = announced
        .iter()
        .map(|r| (r.db_name.as_str(), r.old_version, r.new_version))
        .collect();
    assert_eq!(announced, [("b", 1, None)]);
    with_bound(&mut vm, |vm| assert_eq!(finish(vm), "", "no event"));
}

/// X33 (ii): the open transaction is rolled back first, which would take the
/// deletion with it; and the deletion comes before the requests are dropped.
#[test]
fn x33_a_waiting_deletion_happens_after_the_rollback() {
    let (_vm, backend) = unbind_with_waiting(true, DELETE_B);
    assert_eq!(backend.get_version("b").unwrap(), None);
    assert!(!stored(&backend));
}

/// X33 (iii): the same, of the database that the transaction is on.
#[test]
fn x33_a_waiting_deletion_of_the_transactions_own_database() {
    let (mut vm, backend) = unbind_with_waiting(true, "indexedDB.deleteDatabase('a');");
    assert_eq!(backend.get_version("a").unwrap(), None);
    with_bound(&mut vm, |vm| {
        vm.install_idb_backend(backend);
        let log = run_logged(vm, "watch('open', indexedDB.open('a', 1));");
        assert_eq!(log, "open:upgradeneeded 0,open:success");
    });
}

/// X33 (iv): a waiting open has written nothing, and writes nothing: neither one
/// that is not decided yet nor one whose upgrade has not started.
#[test]
fn x33_a_waiting_open_is_dropped_at_unbind() {
    let (mut vm, backend) = unbind_with_waiting(
        true,
        "watch('delete', indexedDB.deleteDatabase('c'));
         watch('0', indexedDB.deleteDatabase('b'));
         watch('1', indexedDB.open('b', 1));
         watch('2', indexedDB.open('d', 1));",
    );
    for name in ["b", "c", "d"] {
        assert_eq!(backend.get_version(name).unwrap(), None, "{name}");
    }
    with_bound(&mut vm, |vm| assert_eq!(finish(vm), "", "no event"));
}

/// X33 (vii): the `versionchange` goes to the origin of the call, also for a
/// deletion that is first in its queue only at the unbind: the open before it
/// has not finished.
#[test]
fn x33_a_deletion_is_announced_to_the_origin_of_the_call() {
    let origin = |url: &str| {
        elidex_plugin::SecurityOrigin::from_url(&url::Url::parse(url).expect("a valid URL"))
    };
    let mut vm = Vm::new();
    let (before, after) = (
        origin("https://one.example/"),
        origin("https://two.example/"),
    );
    with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "a", "'s'");
        create_version(&backend, "b", 1);
        let host = vm.host_data().unwrap();
        host.take_pending_idb_versionchange_requests();
        host.set_origin(before.clone());
        call_only(vm, &format!("indexedDB.open('b', 2); {DELETE_B}"));
        vm.host_data().unwrap().set_origin(after);
    });
    let announced = vm
        .host_data()
        .unwrap()
        .take_pending_idb_versionchange_requests();
    let announced: Vec<_> = announced
        .into_iter()
        .map(|r| (r.origin, r.old_version, r.new_version))
        .collect();
    let one = before.serialize();
    assert_eq!(announced, [(one.clone(), 1, Some(2)), (one, 1, None)]);
}

/// Runs what `prepare` leaves queued with a collection at each allocation in
/// turn; the log is `expected` every time.
fn sweep(expected: &str, prepare: impl Fn(&mut Vm)) {
    let k = sweep_allocations(|vm, k| {
        open_stores(vm, "x34", "'s'");
        prepare(vm);
        arm_gc_at_alloc(vm, k);
        assert_eq!(finish(vm), expected, "k = {k}");
        armed_gc_fired(vm, k)
    });
    assert!(k > 5, "control: the tasks allocate");
}

/// X34 (i): the request and the connection of an open that a checkpoint decides
/// are kept while it is decided, though script holds neither.
#[test]
fn x34_an_open_survives_a_collection_while_it_is_decided() {
    sweep(
        "delete:success,0:upgradeneeded 0,same db,0:success,1:success,2,2:error VersionError",
        |vm| {
            create_version(&backend(vm), "n", 1);
            call_only(
                vm,
                "watch('delete', indexedDB.deleteDatabase('n'));
                 const first = watch('0', indexedDB.open('n', 2));
                 first.addEventListener('upgradeneeded', ({ target }) => {
                     if (target.transaction.db === target.result) log('same db');
                     target.result.createObjectStore('t');
                 });
                 const second = watch('1', indexedDB.open('n'));
                 second.addEventListener('success', ({ target }) => {
                     target.result.transaction('t').abort();
                     log(target.result.version);
                 });
                 watch('2', indexedDB.open('n', 1));",
            );
        },
    );
}

/// X34 (i): likewise when the backend fails: in the deletion itself, and in
/// what decides the open and the deletion after it.
#[test]
fn x34_a_failed_open_request_survives_a_collection() {
    sweep(
        "0:error UnknownError,1:error UnknownError,2:error UnknownError",
        |vm| {
            let backend = backend(vm);
            create_version(&backend, "n", 1);
            call_only(
                vm,
                "watch('0', indexedDB.deleteDatabase('n'));
                 watch('1', indexedDB.open('n', 1));
                 watch('2', indexedDB.deleteDatabase('n'));",
            );
            assert!(
                vm.inner.idb_request_states.values().any(|r| {
                    r.conn_queue.as_ref().is_some_and(|e| {
                        matches!(e.stage, ConnQueueStage::StepQueued { .. })
                            && matches!(e.kind, OpenRequestKind::Delete { .. })
                    })
                }),
                "control: the first deletion is past its decision"
            );
            let sql = "DROP TABLE _idb_meta";
            backend.conn().execute_batch(sql).unwrap();
        },
    );
}

/// X34 (ii): requests recorded on a transaction that then cannot begin have no
/// task yet; its abort (§5.5 step 6) keeps them until each has one.
#[test]
fn x34_a_failed_start_survives_a_collection() {
    sweep("1:error AbortError,2:error AbortError,t:abort", |vm| {
        call_only(
            vm,
            "const t = watch('t', x34.transaction('s', 'readwrite'));
                 watch('1', t.objectStore('s').put('v', 1));
                 watch('2', t.objectStore('s').put('v', 2));",
        );
        // Left open: the backend is dropped with the VM.
        hold_backend(&backend(vm));
    });
}

/// X35: a transaction made after `deleteDatabase()` on an open connection comes
/// before the deletion, which waits until the connection is closed (§5.3 step
/// 9): that is, until `close()` and the end of the transaction (§5.2 step 3).
#[test]
fn x35_a_deletion_waits_for_a_transaction_made_after_it() {
    with_vm(|vm| {
        open_stores(vm, "x35", "'s'");
        let log = run_logged(
            vm,
            "watch('delete', indexedDB.deleteDatabase('x35'));
             const t = watch('t', x35.transaction('s', 'readwrite'));
             watch('put', t.objectStore('s').put('v', 1));",
        );
        assert_eq!(log, "put:success,t:complete");
        assert_eq!(run_logged(vm, "x35.close();"), "delete:success");
    });
}
