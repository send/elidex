//! The host tables of a document's objects: how the work of IndexedDB goes on from
//! one bind bracket to the next, which entries the engine still looks at, and what a
//! table entry keeps alive.

#![cfg(feature = "engine")]

use elidex_indexeddb::scheduling::ConnQueueStage;
use elidex_indexeddb::{IdbKey, IdbTransactionMode};

use super::super::host::indexeddb::database::create_database_wrapper;
use super::super::host::indexeddb::IdbTxnState;
use super::super::host::pending_tasks::PendingTask;
use super::super::value::{JsValue, ObjectId};
use super::super::Vm;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{
    announced, call_only, create_version, eval_bool, eval_number, finish, hold_backend,
    install_backend, logged, open_stores, run_logged, txn_on, with_vm, Page,
};
use super::tests_indexeddb_open_step::stages;

/// The lengths of two lists of `IdbUnfinished`: transactions, open requests.
fn unfinished(vm: &Vm) -> (usize, usize) {
    let lists = &vm.inner.idb_unfinished;
    (lists.transactions.len(), lists.open_requests.len())
}

/// Calls `f` as a bracket that has a microtask checkpoint and runs no task.
fn microtasks_only(vm: &mut Vm, f: ObjectId) {
    vm.inner
        .invoke_callback(f, JsValue::Undefined, &[], |_, v| Ok(v))
        .unwrap();
    vm.inner.drain_microtasks();
}

/// T1: a transaction that has started outlives the bracket, and the end of the
/// document rolls it back.
#[test]
fn t1_only_the_end_of_the_document_rolls_a_transaction_back() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let backend = page.with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "d", "'s'");
        call_only(
            vm,
            "d.transaction('s', 'readwrite').objectStore('s').put('v', 1);",
        );
        assert!(vm.inner.run_next_task());
        backend
    });
    assert!(txn_on(&vm, "s").backend_txn.is_some());
    assert!(!backend.conn().is_autocommit());

    page.with_bound(&mut vm, Vm::release_document_state);
    assert!(backend.conn().is_autocommit());
    let _next = hold_backend(&backend);
    let put = elidex_indexeddb::ops::get(&backend, "d", "s", &IdbKey::Number(1.0));
    assert!(put.unwrap().is_none());
}

/// Control of T1: the end of the document does not undo what the backend has
/// committed, although `complete` has not fired (IndexedDB §5.4).
#[test]
fn t1_a_committed_transaction_keeps_its_writes_before_complete() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let backend = page.with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "d", "'s'");
        call_only(
            vm,
            "const t = watch('t', d.transaction('s', 'readwrite'));
             t.objectStore('s').put('v', 1);
             t.commit();",
        );
        let committed = |t: &PendingTask| matches!(t, PendingTask::IdbCommitDone { .. });
        while !vm.inner.pending_tasks.iter().any(committed) {
            assert!(vm.inner.run_next_task());
        }
        backend
    });
    let transaction = txn_on(&vm, "s");
    assert_eq!(transaction.state, IdbTxnState::Committing);
    assert!(transaction.backend_txn.is_none());
    assert_eq!(logged(&vm), "");

    page.with_bound(&mut vm, Vm::release_document_state);
    let put = elidex_indexeddb::ops::get(&backend, "d", "s", &IdbKey::Number(1.0));
    assert!(put.unwrap().is_some());
}

/// Two transactions on one store that brackets without a task have made, the
/// second of them in a later bracket.
const PUT_AND_GET: &str = "globalThis.put = () => {
         watch('t1', d.transaction('s', 'readwrite')).objectStore('s').put('v', 1);
     };
     globalThis.get = () => {
         const t = watch('t2', d.transaction('s', 'readwrite'));
         t.objectStore('s').get(1).onsuccess = (e) => log('got ' + e.target.result);
     };";

/// T2: a transaction made in a bracket that runs no task commits in a later one.
#[test]
fn t2_a_transaction_commits_in_a_later_bracket() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let put = page.with_bound(&mut vm, |vm| {
        open_stores(vm, "d", "'s'");
        vm.eval(PUT_AND_GET).unwrap();
        signal_id(vm, "put")
    });
    page.with_bound(&mut vm, |vm| microtasks_only(vm, put));
    assert_eq!((logged(&vm).as_str(), unfinished(&vm)), ("", (1, 0)));

    assert_eq!(page.with_bound(&mut vm, finish), "t1:complete");
    let got = page.with_bound(&mut vm, |vm| run_logged(vm, "get();"));
    assert_eq!(got, "got v,t2:complete");
}

/// T3: a transaction made while one of an earlier bracket is unfinished waits for
/// it and sees what it wrote (IndexedDB §2.7.2).
#[test]
fn t3_a_transaction_waits_for_one_of_an_earlier_bracket() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let (put, get) = page.with_bound(&mut vm, |vm| {
        open_stores(vm, "d", "'s'");
        vm.eval(PUT_AND_GET).unwrap();
        (signal_id(vm, "put"), signal_id(vm, "get"))
    });
    page.with_bound(&mut vm, |vm| microtasks_only(vm, put));
    page.with_bound(&mut vm, |vm| microtasks_only(vm, get));
    assert_eq!((logged(&vm).as_str(), unfinished(&vm)), ("", (2, 0)));

    assert_eq!(
        page.with_bound(&mut vm, finish),
        "t1:complete,got v,t2:complete"
    );
}

/// Opens `d` at version 2 and logs `blocked` too.
const OPEN_2: &str =
    "watch('2', indexedDB.open('d', 2)).addEventListener('blocked', () => log('blocked'));";

/// Logs each `versionchange` of the connection `d`.
const HEAR: &str = "d.addEventListener('versionchange', (e) => {
         log('versionchange ' + e.oldVersion + ' ' + e.newVersion);
     });";

/// T4: an open that an earlier bracket left `blocked` goes on when a later one
/// closes the connection.
#[test]
fn t4_a_blocked_open_goes_on_in_a_later_bracket() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        open_stores(vm, "d", "'s'");
        assert_eq!(run_logged(vm, OPEN_2), "blocked");
    });
    assert_eq!(
        page.with_bound(&mut vm, |vm| run_logged(vm, "d.close();")),
        "2:upgradeneeded 1,2:success"
    );
}

/// T5 (a): the connection of an earlier bracket is told of the new version, and an
/// open that finds it closed after that is not `blocked` (IndexedDB §5.1 step 10.4).
#[test]
fn t5_a_connection_of_an_earlier_bracket_closes_on_versionchange() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        open_stores(vm, "d", "'s'");
        vm.eval(&format!(
            "{HEAR} d.addEventListener('versionchange', (e) => e.target.close());"
        ))
        .unwrap();
    });
    assert_eq!(
        page.with_bound(&mut vm, |vm| run_logged(vm, OPEN_2)),
        "versionchange 1 2,2:upgradeneeded 1,2:success"
    );
}

/// T5 (b): it blocks the open if it stays open, until a later bracket closes it.
#[test]
fn t5_a_connection_of_an_earlier_bracket_blocks_an_open() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        open_stores(vm, "d", "'s'");
        vm.eval(HEAR).unwrap();
    });
    assert_eq!(
        page.with_bound(&mut vm, |vm| run_logged(vm, OPEN_2)),
        "versionchange 1 2,blocked"
    );
    assert_eq!(
        page.with_bound(&mut vm, |vm| run_logged(vm, "d.close();")),
        "2:upgradeneeded 1,2:success"
    );
}

/// T6: a deletion that waits is not done at the end of a bracket, but in the later
/// one where the connection closes.
#[test]
fn t6_a_waiting_deletion_ends_in_a_later_bracket() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let backend = page.with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "d", "'s'");
        assert_eq!(
            run_logged(vm, "watch('delete', indexedDB.deleteDatabase('d'));"),
            ""
        );
        backend
    });
    assert_eq!(backend.get_version("d").unwrap(), Some(1));
    assert_eq!(
        page.with_bound(&mut vm, |vm| run_logged(vm, "d.close();")),
        "delete:success"
    );
    assert_eq!(backend.get_version("d").unwrap(), None);
}

/// T6: the end of the document does a deletion that still waits, and then tells the
/// other contexts of it if that has not happened yet: here the request is behind
/// another one.
#[test]
fn t6_the_end_of_the_document_announces_and_does_a_waiting_deletion() {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    let backend = page.with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        open_stores(vm, "d", "'s'");
        announced(vm);
        run_logged(vm, "indexedDB.open('d', 2); indexedDB.deleteDatabase('d');");
        assert_eq!(announced(vm), [("d".to_owned(), 1, Some(2))]);
        backend
    });
    page.with_bound(&mut vm, |vm| {
        assert_eq!(announced(vm), []);
        assert_eq!(backend.get_version("d").unwrap(), Some(1), "control");
        vm.release_document_state();
        assert_eq!(announced(vm), [("d".to_owned(), 1, None)]);
    });
    assert_eq!(backend.get_version("d").unwrap(), None);
}

/// A page with the connection `d` at version 1, which only that global holds, after
/// `script`.  The next end of a bracket collects.
fn collected_connection(script: &str) -> (Page, Vm) {
    let (mut page, mut vm) = (Page::new(), Vm::new());
    page.with_bound(&mut vm, |vm| {
        let backend = install_backend(vm);
        create_version(&backend, "d", 1);
        open_stores(vm, "other", "'s'");
        vm.eval("indexedDB.open('d', 1).onsuccess = (e) => { globalThis.d = e.target.result; };")
            .unwrap();
        run_logged(vm, script);
        vm.inner.gc_bytes_since_last = vm.inner.gc_threshold;
    });
    assert!(vm.inner.gc_bytes_since_last < vm.inner.gc_threshold);
    assert!(vm.inner.pending_tasks.is_empty(), "d is held");
    page.with_bound(&mut vm, |vm| {
        vm.eval("d.version; d = undefined;").unwrap();
        vm.inner.gc_bytes_since_last = vm.inner.gc_threshold;
    });
    (page, vm)
}

/// T7: a connection that the collector closes (IndexedDB §4.4) lets the open go on
/// that it blocked, without input or a timer.
#[test]
fn t7_a_collected_connection_unblocks_an_open() {
    let (mut page, mut vm) = collected_connection(OPEN_2);
    assert_eq!(logged(&vm), "blocked", "control: not while it was held");
    assert!(matches!(
        vm.inner.pending_tasks.iter().collect::<Vec<_>>()[..],
        [PendingTask::IdbRecheckQueues]
    ));
    assert_eq!(
        page.with_bound(&mut vm, finish),
        "blocked,2:upgradeneeded 1,2:success"
    );
}

/// Control of T7: no task without a request that waits.
#[test]
fn t7_a_collected_connection_queues_nothing_if_nothing_waits() {
    let (_page, vm) = collected_connection("");
    assert_eq!(vm.inner.idb_database_states.len(), 1, "control: `other`");
    assert!(vm.inner.pending_tasks.is_empty());
}

/// T4b: an upgrade is finished before its open request has its outcome
/// (IndexedDB §5.1 step 10.6, then step 11).  Each listener of `complete` ends in
/// a checkpoint in between, and none of them lets the next request of the
/// connection queue go on.
#[test]
fn t4b_the_next_open_waits_for_the_outcome_of_a_committed_upgrade() {
    with_vm(|vm| {
        open_stores(vm, "other", "'s'");
        call_only(
            vm,
            "watch('0', indexedDB.open('n', 1)).addEventListener('upgradeneeded', (e) => {
                 const t = watch('t', e.target.transaction);
                 for (let i = 0; i < 3; i++)
                     t.addEventListener('complete', () => {
                         Promise.resolve().then(() => log('checkpoint'));
                     });
             });
             watch('1', indexedDB.open('n', 1));",
        );
        assert_eq!(
            finish(vm),
            "0:upgradeneeded 0,t:complete,checkpoint,checkpoint,checkpoint,0:success,1:success"
        );
        assert_eq!(unfinished(vm), (0, 0));
    });
}

/// T4b for an upgrade that is aborted, which is finished tasks before its
/// `abort` event.
#[test]
fn t4b_the_next_open_waits_for_the_outcome_of_an_aborted_upgrade() {
    with_vm(|vm| {
        open_stores(vm, "other", "'s'");
        call_only(
            vm,
            "watch('0', indexedDB.open('n', 1)).addEventListener('upgradeneeded', (e) => {
                 watch('t', e.target.transaction).abort();
             });
             watch('1', indexedDB.open('n', 1));",
        );
        while logged(vm).is_empty() {
            assert!(vm.inner.run_next_task());
        }
        for _ in 0..2 {
            vm.inner.drain_microtasks();
            assert_eq!(
                stages(vm),
                [ConnQueueStage::Upgrading, ConnQueueStage::Queued]
            );
        }
        assert_eq!(
            finish(vm),
            "0:upgradeneeded 0,t:abort,0:error AbortError,1:upgradeneeded 0,1:success"
        );
        assert_eq!(unfinished(vm), (0, 0));
    });
}

/// T8: what script holds of finished work is not looked at again.
#[test]
fn t8_finished_transactions_and_requests_leave_the_lists() {
    with_vm(|vm| {
        open_stores(vm, "many", "'s'");
        call_only(
            vm,
            "globalThis.keep = [];
             for (let i = 0; i < 9; i++) {
                 const t = many.transaction('s', 'readwrite');
                 keep.push(t, t.objectStore('s').put('v', i));
             }
             keep.push(many.transaction('s'));
             const aborted = many.transaction('s');
             aborted.abort();
             keep.push(aborted, indexedDB.open('many'), indexedDB.open('n', 1),
                       indexedDB.deleteDatabase('absent'));",
        );
        let (transactions, open_requests) = unfinished(vm);
        assert!(transactions >= 10 && open_requests >= 2, "control");
        finish(vm);
        vm.inner.collect_garbage();

        assert_eq!(unfinished(vm), (0, 0));
        let states = &vm.inner.idb_transaction_states;
        assert!(states.len() >= 11, "control: held");
        assert!(states.values().all(|t| t.state == IdbTxnState::Finished));
        assert!(vm.inner.idb_request_states.len() >= 12, "control: held");
    });
}

/// T8: the id of a collected transaction leaves the list before a new
/// transaction is given it.
#[test]
fn t8_a_reused_id_is_listed_once() {
    with_vm(|vm| {
        open_stores(vm, "d", "'s'");
        let make = signal_id(vm, "globalThis.make = () => { d.transaction('s'); }; make");
        call_only(vm, "d.transaction('s').abort();");
        let listed = |vm: &Vm, id: ObjectId| {
            let ids = vm.inner.idb_unfinished.transactions.iter();
            ids.filter(|listed| **listed == id).count()
        };
        let mut states = vm.inner.idb_transaction_states.iter();
        let (&old, _) = states
            .find(|(_, t)| {
                t.state == IdbTxnState::Finished && t.mode == IdbTransactionMode::ReadOnly
            })
            .expect("the aborted transaction");
        assert_eq!(listed(vm, old), 1, "control: no checkpoint since");
        // Its `abort` task keeps it.
        vm.inner.discard_tasks();
        vm.inner.collect_garbage();
        assert!(!vm.inner.idb_transaction_states.contains_key(&old));
        assert_eq!(listed(vm, old), 0);

        // The next allocation takes the last free slot.
        let free = &mut vm.inner.free_objects;
        let at = free.iter().position(|slot| *slot == old.0).expect("freed");
        let last = free.len() - 1;
        free.swap(at, last);
        vm.call(make, JsValue::Undefined, &[]).unwrap();
        assert!(
            vm.inner.idb_transaction_states.contains_key(&old),
            "control: the id is reused"
        );
        assert_eq!(listed(vm, old), 1);
    });
}

/// T8: an open that waits looks only at the connections that are not closed,
/// however many script has opened and closed.
#[test]
fn t8_closed_connections_leave_the_list() {
    with_vm(|vm| {
        open_stores(vm, "many", "'s'");
        call_only(
            vm,
            "globalThis.keep = [];
             for (let i = 0; i < 9; i++) {
                 indexedDB.open('many').onsuccess = (e) => {
                     keep.push(e.target.result);
                     e.target.result.close();
                 };
             }",
        );
        finish(vm);
        assert_eq!(eval_number(vm, "keep.length"), 9.0, "control");
        call_only(vm, "watch('2', indexedDB.open('many', 2));");
        assert_eq!(finish(vm), "");
        assert_eq!(unfinished(vm).1, 1, "control: the open waits");

        assert!(vm.inner.idb_database_states.len() >= 10, "control: held");
        let many = signal_id(vm, "many");
        assert_eq!(vm.inner.idb_unfinished.connections, [many]);
        // Without its entry in the list, a connection is not found.
        vm.inner.idb_unfinished.connections.clear();
        assert!(vm.inner.connections_to("many").0.is_empty());
        vm.inner.idb_unfinished.connections.push(many);

        assert_eq!(
            run_logged(vm, "many.close();"),
            "2:upgradeneeded 1,2:success"
        );
        assert!(eval_bool(vm, "keep.every((db) => db.name === 'many')"));
    });
}

/// T8: the list of connections keeps none alive, and the id of a collected one
/// leaves it before a new connection is given it.
#[test]
fn t8_a_listed_connection_is_collected_and_its_id_listed_once() {
    with_vm(|vm| {
        // The listener does not refer to the request, which would keep both.
        vm.eval("indexedDB.open('d', 1).onsuccess = (e) => { globalThis.d = e.target.result; };")
            .unwrap();
        let old = signal_id(vm, "d");
        assert_eq!(vm.inner.idb_unfinished.connections, [old], "control");
        vm.eval("d = undefined;").unwrap();
        vm.inner.collect_garbage();
        assert!(!vm.inner.idb_database_states.contains_key(&old));
        assert!(vm.inner.idb_unfinished.connections.is_empty());

        // The next allocation takes the last free slot.
        let free = &mut vm.inner.free_objects;
        let at = free.iter().position(|slot| *slot == old.0).expect("freed");
        let last = free.len() - 1;
        free.swap(at, last);
        let new = create_database_wrapper(&mut vm.inner, "d", 1);
        assert_eq!(new, old, "control: the id is reused");
        assert_eq!(vm.inner.idb_unfinished.connections, [old]);

        // The events go by id, whatever the order in which the ids were listed.
        let other = create_database_wrapper(&mut vm.inner, "d", 1);
        let mut by_id = [old, other];
        by_id.sort_unstable_by_key(|id| id.0);
        vm.inner.idb_unfinished.connections = vec![by_id[1], by_id[0]];
        assert_eq!(vm.inner.connections_to("d").0, by_id);
    });
}

/// The lists are emptied with the tables when the backend is replaced.
#[test]
fn a_backend_swap_empties_the_lists() {
    with_vm(|vm| {
        open_stores(vm, "d", "'s'");
        call_only(
            vm,
            "d.transaction('s').objectStore('s').get(1); indexedDB.open('d', 2);",
        );
        assert_eq!(unfinished(vm), (1, 1), "control");
        assert_eq!(vm.inner.idb_unfinished.connections.len(), 1, "control");
        install_backend(vm);
        assert_eq!(unfinished(vm), (0, 0));
        assert!(vm.inner.idb_unfinished.connections.is_empty());
    });
}

/// `(module (func (export "f") (result i32) i32.const 42)
///    (table (export "t") 1 funcref) (elem (i32.const 0) func 0)
///    (global (export "g") funcref (ref.func 0)))`
pub(super) const FUNCREF_MODULE: &str = "new Uint8Array([
    0,0x61,0x73,0x6d,1,0,0,0,
    1,5,1,0x60,0,1,0x7f,
    3,2,1,0,
    4,4,1,0x70,0,1,
    6,6,1,0x70,0,0xd2,0,0x0b,
    7,13,3,1,0x66,0,0,1,0x74,1,0,1,0x67,3,0,
    9,7,1,0,0x41,0,0x0b,1,0,
    10,6,1,4,0,0x41,0x2a,0x0b])";

/// L3: a function read from an exported table or global is the wrapper it has
/// already (WASM JS API §4.2, the Exported Function cache), also after a
/// collection when script holds only the table or the global.
#[test]
fn l3_an_exported_table_or_global_keeps_its_functions() {
    for (export, read) in [("t", "kept.get(0)"), ("g", "kept.value")] {
        with_vm(|vm| {
            vm.eval(&format!(
                "{{ const m = new WebAssembly.Module({FUNCREF_MODULE});
                    const i = new WebAssembly.Instance(m);
                    i.exports.f.mark = 'f';
                    globalThis.kept = i.exports.{export}; }}"
            ))
            .unwrap();
            let before = signal_id(vm, read);
            vm.inner.collect_garbage();

            assert!(eval_bool(vm, &format!("{read} !== null")), "{export}");
            assert_eq!(signal_id(vm, read), before, "{export}");
            assert!(eval_bool(vm, &format!("{read}.mark === 'f'")), "{export}");
            assert_eq!(eval_number(vm, &format!("{read}()")), 42.0, "{export}");

            vm.eval("kept = undefined;").unwrap();
            vm.inner.collect_garbage();
            assert!(vm.inner.wasm_instance_storage.is_empty(), "{export}");
            assert!(vm.inner.wasm_exported_func_storage.is_empty(), "{export}");
        });
    }
}
