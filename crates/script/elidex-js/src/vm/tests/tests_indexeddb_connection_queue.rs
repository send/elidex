//! The connection queues (IndexedDB §2.8.2): an upgrade or a deletion tells the
//! other connections of the VM to the database (`versionchange`), then waits
//! until they have closed (§5.1 step 10, §5.3 steps 5 to 9).  What the open
//! requests wait for among each other is also in `tests_indexeddb_open_step`.

#![cfg(feature = "engine")]

use elidex_indexeddb::scheduling::ConnQueueStage;

use super::super::host::indexeddb::IdbTxnState;
use super::super::host::pending_tasks::PendingTask;
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::tests_indexeddb_common::{
    backend, call_logged, call_only, create_version, eval_number, finish, install_backend, logged,
    open_stores, run_logged, sweep_allocations, txn_on, with_bound, with_vm,
};
use super::tests_indexeddb_open_step::stages;
use super::tests_indexeddb_scheduling::{assert_replaced, waiting_requests};

/// Defines `follow(tag, request)`, which is `watch` with `blocked` and the
/// versions that a `success` has, and `hear(tag, db, act)`, which logs the
/// `versionchange` events of a connection and then calls `act`, if given, with
/// them.  Versions are logged as `old>new`.
const HELPERS: &str = "globalThis.versions = (e) => e.oldVersion + '>' + e.newVersion;
globalThis.follow = (tag, request) => {
    watch(tag, request);
    request.addEventListener('blocked', (e) => { log(tag + ':blocked ' + versions(e)); });
    request.addEventListener('success', (e) => {
        if (e instanceof IDBVersionChangeEvent) log(versions(e));
    });
    return request;
};
globalThis.hear = (tag, db, act) => {
    db.addEventListener('versionchange', (e) => {
        log(tag + ':versionchange ' + versions(e));
        if (act) act(e);
    });
    return db;
};";

/// Leaves a connection to database `n`, at version 1, in the global `n`.
fn open_n(vm: &mut Vm) {
    open_stores(vm, "n", "'s'");
    vm.eval(HELPERS).unwrap();
}

/// Runs `script` with the connection [`open_n`] makes; returns the log.
fn log_with_n(script: &str) -> String {
    with_vm(|vm| {
        open_n(vm);
        run_logged(vm, script)
    })
}

/// The database name, old version and new version of what other contexts have
/// been told since the last call.
fn announced(vm: &mut Vm) -> Vec<(String, u64, Option<u64>)> {
    vm.host_data()
        .unwrap()
        .take_pending_idb_versionchange_requests()
        .into_iter()
        .map(|r| (r.db_name, r.old_version, r.new_version))
        .collect()
}

/// Y1.
#[test]
fn y1_a_connection_that_closes_on_versionchange_does_not_block() {
    assert_eq!(
        log_with_n(
            "hear('n', n, (e) => { e.target.close(); });
             follow('open', indexedDB.open('n', 2));"
        ),
        "n:versionchange 1>2,open:upgradeneeded 1,open:success"
    );
}

/// Y2: other contexts are told when this VM's connections are (§5.1 step 10.2),
/// before the wait.
#[test]
fn y2_an_upgrade_waits_for_a_connection_that_stays_open() {
    with_vm(|vm| {
        open_n(vm);
        announced(vm);
        let log = run_logged(vm, "hear('n', n); follow('open', indexedDB.open('n', 2));");
        assert_eq!(log, "n:versionchange 1>2,open:blocked 1>2");
        assert_eq!(announced(vm), [("n".to_owned(), 1, Some(2))]);
        assert_eq!(
            run_logged(vm, "n.close();"),
            "open:upgradeneeded 1,open:success"
        );
        assert!(announced(vm).is_empty(), "once");
    });
}

/// Y3: a connection whose `close()` waits for a transaction (§5.2 step 3) gets
/// no `versionchange` (§5.1 step 10.2) but is not closed (steps 10.4, 10.5).
#[test]
fn y3_a_closing_connection_blocks_until_its_transaction_ends() {
    with_vm(|vm| {
        open_n(vm);
        let log = call_logged(
            vm,
            "hear('n', n);
             const a = watch('a', n.transaction('s', 'readwrite'));
             watch('put', a.objectStore('s').put('v', 1));
             n.close();
             follow('open', indexedDB.open('n', 2));",
        );
        assert_eq!(
            log,
            "open:blocked 1>2,put:success,a:complete,open:upgradeneeded 1,open:success"
        );
    });
}

/// Y4: §5.3 steps 6, 8 and 9.
#[test]
fn y4_a_deletion_waits_for_a_connection_that_stays_open() {
    with_vm(|vm| {
        open_n(vm);
        announced(vm);
        let log = run_logged(
            vm,
            "hear('n', n); follow('delete', indexedDB.deleteDatabase('n'));",
        );
        assert_eq!(log, "n:versionchange 1>null,delete:blocked 1>null");
        assert_eq!(backend(vm).get_version("n").unwrap(), Some(1));
        assert_eq!(run_logged(vm, "n.close();"), "delete:success,1>null");
        assert_eq!(backend(vm).get_version("n").unwrap(), None);
        assert_eq!(announced(vm), [("n".to_owned(), 1, None)], "once");
    });
}

/// Y5: a deletion does not run inside the transaction of another database,
/// whose abort would undo it.
#[test]
fn y5_a_deletion_stays_out_of_the_transaction_of_another_database() {
    for (act, end) in [("", "complete"), ("t.abort();", "abort")] {
        with_vm(|vm| {
            open_n(vm);
            create_version(&backend(vm), "b", 1);
            call_only(
                vm,
                &format!(
                    "const t = watch('t', n.transaction('s', 'readwrite'));
                     watch('put', t.objectStore('s').put('v', 1))
                         .addEventListener('success', () => {{ {act} }});
                     follow('delete', indexedDB.deleteDatabase('b'));"
                ),
            );
            let mut steps = 0;
            while vm.inner.run_next_task() {
                let tasks = &vm.inner.pending_tasks;
                if tasks
                    .iter()
                    .any(|t| matches!(t, PendingTask::IdbDeleteStep { .. }))
                {
                    assert_eq!(txn_on(vm, "s").state, IdbTxnState::Finished);
                    steps += 1;
                }
            }
            assert!(steps > 0, "control: the deletion was a task");
            assert_eq!(
                logged(vm),
                format!("put:success,t:{end},delete:success,1>null")
            );
            assert_eq!(backend(vm).get_version("b").unwrap(), None);
        });
    }
}

/// Y6: §5.1 step 3, §5.3 step 3.
#[test]
fn y6_the_requests_of_one_name_are_processed_in_order() {
    assert_eq!(
        log_with_n(
            "follow('0', indexedDB.open('m', 2))
                 .addEventListener('success', (e) => { e.target.result.close(); });
             follow('1', indexedDB.deleteDatabase('m'));
             follow('2', indexedDB.open('m', 3));"
        ),
        "0:upgradeneeded 0,0:success,1:success,2>null,2:upgradeneeded 0,2:success"
    );
}

/// Y7.
#[test]
fn y7_a_blocked_open_does_not_hold_up_another_name() {
    assert_eq!(
        log_with_n("follow('n2', indexedDB.open('n', 2)); follow('b', indexedDB.open('b', 1));"),
        "n2:blocked 1>2,b:upgradeneeded 0,b:success"
    );
}

/// Y8: script holds neither the request nor a listener of it.
#[test]
fn y8_a_blocked_deletion_survives_a_collection() {
    with_vm(|vm| {
        open_n(vm);
        run_logged(vm, "indexedDB.deleteDatabase('n');");
        assert_eq!(stages(vm), [ConnQueueStage::AwaitingClose], "control");
        vm.inner.collect_garbage();
        assert_eq!(backend(vm).get_version("n").unwrap(), Some(1));
        run_logged(vm, "n.close();");
        assert_eq!(backend(vm).get_version("n").unwrap(), None);
    });
}

/// Y9: the current version is read when the open is first in its queue (§5.1
/// steps 4 and 5), so after the upgrade before it.
#[test]
fn y9_an_open_made_during_an_upgrade_gets_the_new_version() {
    assert_eq!(
        log_with_n(
            "follow('0', indexedDB.open('m', 2)).addEventListener('upgradeneeded', () => {
                 follow('1', indexedDB.open('m'))
                     .addEventListener('success', (e) => { log(e.target.result.version); });
             });"
        ),
        "0:upgradeneeded 0,0:success,1:success,2"
    );
}

/// Y10: a database that an aborted first upgrade left at version 0 exists, so
/// its deletion does not end at §5.3 step 4.
#[test]
fn y10_a_deletion_of_a_database_at_version_0_waits_too() {
    with_vm(|vm| {
        open_n(vm);
        vm.eval(
            "{ const r = indexedDB.open('m', 1);
               r.onupgradeneeded = () => { r.transaction.abort(); };
               r.onerror = (e) => { e.preventDefault(); }; }",
        )
        .unwrap();
        vm.eval("indexedDB.open('m').onsuccess = (e) => { globalThis.m0 = e.target.result; };")
            .unwrap();
        assert_eq!(eval_number(vm, "m0.version"), 0.0, "control");
        announced(vm);
        let log = run_logged(
            vm,
            "hear('m0', m0); follow('delete', indexedDB.deleteDatabase('m'));",
        );
        assert_eq!(log, "m0:versionchange 0>null,delete:blocked 0>null");
        assert_eq!(announced(vm), [("m".to_owned(), 0, None)]);
        assert_eq!(run_logged(vm, "m0.close();"), "delete:success,0>null");
        assert_eq!(backend(vm).get_version("m").unwrap(), None);
    });
}

/// Y11: an event has been fired only when its last listener has returned (§5.1
/// step 10.3).  A request made in a listener, and the checkpoint after each
/// listener, look at the queue before that.
#[test]
fn y11_a_connection_may_close_at_the_end_of_its_event() {
    assert_eq!(
        log_with_n(
            "hear('n', n, (e) => {
                 follow('other', indexedDB.open('other', 1));
                 e.target.close();
             });
             follow('open', indexedDB.open('n', 2));"
        ),
        "n:versionchange 1>2,other:upgradeneeded 0,other:success,\
         open:upgradeneeded 1,open:success"
    );
    assert_eq!(
        log_with_n(
            "hear('n', n);
             hear('last', n, (e) => { e.target.close(); });
             follow('open', indexedDB.open('n', 2));"
        ),
        "n:versionchange 1>2,last:versionchange 1>2,open:upgradeneeded 1,open:success"
    );
}

/// Y12: the NOTE of §5.1 step 10.2.  Each closes the other, because the order of
/// the two is VM-defined.
#[test]
fn y12_a_connection_that_another_listener_closed_gets_no_event() {
    with_vm(|vm| {
        open_n(vm);
        vm.eval("indexedDB.open('n', 1).onsuccess = (e) => { globalThis.m = e.target.result; };")
            .unwrap();
        let log = run_logged(
            vm,
            "hear('c', n, () => { m.close(); });
             hear('c', m, () => { n.close(); });
             follow('open', indexedDB.open('n', 2));",
        );
        assert_eq!(log, "c:versionchange 1>2,open:blocked 1>2");
    });
}

/// §5.1 step 10.4 queues a task: what happens before that runs does not take the
/// event back.
#[test]
fn a_queued_blocked_is_fired_though_the_connection_has_closed() {
    with_vm(|vm| {
        open_n(vm);
        call_only(vm, "follow('open', indexedDB.open('n', 2));");
        run_until_blocked_is_queued(vm);
        for connection in vm.inner.idb_database_states.values_mut() {
            connection.closed = true;
        }
        vm.inner.drain_microtasks();
        assert_eq!(stages(vm), [ConnQueueStage::Upgrading], "control");
        assert_eq!(
            finish(vm),
            "open:blocked 1>2,open:upgradeneeded 1,open:success"
        );
    });
}

/// Runs the one queued task, a `versionchange` that no listener hears.
fn run_until_blocked_is_queued(vm: &mut Vm) {
    assert!(vm.inner.run_next_task());
    let tasks = &vm.inner.pending_tasks;
    assert_eq!(tasks.len(), 1, "control");
    assert!(
        matches!(tasks.front(), Some(PendingTask::IdbBlocked { .. })),
        "control"
    );
}

/// Y13 (a).
#[test]
fn y13_a_queued_versionchange_does_nothing_after_a_new_backend() {
    with_vm(|vm| {
        open_n(vm);
        call_only(vm, "hear('n', n); follow('open', indexedDB.open('n', 2));");
        assert!(
            matches!(
                vm.inner.pending_tasks.front(),
                Some(PendingTask::IdbVersionChange { .. })
            ),
            "control"
        );
        let waiting = waiting_requests(vm);
        assert_eq!(waiting.len(), 1, "control");
        let new = install_backend(vm);
        assert_replaced(vm, &new, &waiting);
    });
}

/// Y13 (b).
#[test]
fn y13_a_queued_blocked_does_nothing_after_a_new_backend() {
    with_vm(|vm| {
        open_n(vm);
        call_only(vm, "follow('open', indexedDB.open('n', 2));");
        run_until_blocked_is_queued(vm);
        let waiting = waiting_requests(vm);
        assert_eq!(waiting.len(), 1, "control");
        let new = install_backend(vm);
        assert_replaced(vm, &new, &waiting);
    });
}

/// Y13 (c).
#[test]
fn y13_a_queued_deletion_does_nothing_after_a_new_backend() {
    with_vm(|vm| {
        open_n(vm);
        call_only(
            vm,
            "n.close(); follow('delete', indexedDB.deleteDatabase('n'));",
        );
        assert!(
            matches!(
                vm.inner.pending_tasks.front(),
                Some(PendingTask::IdbDeleteStep { .. })
            ),
            "control"
        );
        let waiting = waiting_requests(vm);
        assert_eq!(waiting.len(), 1, "control");
        let new = install_backend(vm);
        create_version(&new, "n", 1);
        assert_replaced(vm, &new, &waiting);
        assert_eq!(new.get_version("n").unwrap(), Some(1));
    });
}

fn has_connection_to_y(vm: &Vm) -> bool {
    let mut connections = vm.inner.idb_database_states.values();
    connections.any(|c| c.db_name == "y")
}

/// Opens database `y` at version 1, runs `listen` with its connection `db`,
/// which script then no longer refers to, and collects garbage.  Returns whether
/// the connection is still there.
fn kept_by(vm: &mut Vm, listen: &str) -> bool {
    open_n(vm);
    vm.eval(&format!(
        "indexedDB.open('y', 1).onsuccess = (e) => {{
             const db = e.target.result;
             {listen}
         }};"
    ))
    .unwrap();
    assert!(has_connection_to_y(vm), "control: {listen}");
    vm.inner.collect_garbage();
    has_connection_to_y(vm)
}

/// Y14: §4.4, "must not be garbage collected".
#[test]
fn y14_a_connection_with_a_listener_is_kept_while_it_is_open() {
    for (listen, expected) in [
        ("db.onversionchange = () => {};", true),
        ("db.addEventListener('versionchange', () => {});", true),
        ("db.onabort = () => {};", true),
        ("db.onerror = () => {};", true),
        ("", false),
        ("db.onclose = () => {};", false),
        ("db.onversionchange = () => {}; db.close();", false),
    ] {
        with_vm(|vm| assert_eq!(kept_by(vm, listen), expected, "{listen}"));
    }
}

/// Y14: one that is kept gets its event; one that was collected is closed (§4.4)
/// and does not block.
#[test]
fn y14_a_connection_kept_by_its_listener_gets_versionchange() {
    for (listen, expected) in [
        (
            "hear('y', db, (e) => { e.target.close(); });",
            "y:versionchange 1>2,",
        ),
        ("", ""),
    ] {
        with_vm(|vm| {
            kept_by(vm, listen);
            assert_eq!(
                run_logged(vm, "follow('open', indexedDB.open('y', 2));"),
                format!("{expected}open:upgradeneeded 1,open:success")
            );
        });
    }
}

/// Y15: as X33 for a deletion that waits for the backend.
#[test]
fn y15_a_blocked_deletion_happens_at_unbind() {
    let mut vm = Vm::new();
    let backend = with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_n(vm);
        announced(vm);
        let log = run_logged(vm, "follow('delete', indexedDB.deleteDatabase('n'));");
        assert_eq!(log, "delete:blocked 1>null", "control");
        assert_eq!(backend.get_version("n").unwrap(), Some(1), "control");
        backend
    });
    assert_eq!(backend.get_version("n").unwrap(), None);
    assert_eq!(announced(&mut vm), [("n".to_owned(), 1, None)], "once");
}

/// What the tasks and the decisions between them use is kept, though script
/// holds neither request.
#[test]
fn a_collection_at_any_allocation_changes_nothing() {
    let k = sweep_allocations(|vm, k| {
        open_n(vm);
        call_only(
            vm,
            "hear('n', n, (e) => { e.target.close(); });
             follow('open', indexedDB.open('n', 2))
                 .addEventListener('success', (e) => { e.target.result.close(); });
             follow('delete', indexedDB.deleteDatabase('n'));",
        );
        arm_gc_at_alloc(vm, k);
        assert_eq!(
            finish(vm),
            "n:versionchange 1>2,open:upgradeneeded 1,open:success,delete:success,2>null",
            "k = {k}"
        );
        armed_gc_fired(vm, k)
    });
    assert!(k > 5, "control: the tasks allocate");
}
