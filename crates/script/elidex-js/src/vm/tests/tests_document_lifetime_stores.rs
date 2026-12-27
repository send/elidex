//! The host tables of a document's objects: which entries the engine still looks
//! at, and what a table entry keeps alive.

#![cfg(feature = "engine")]

use elidex_indexeddb::scheduling::ConnQueueStage;
use elidex_indexeddb::IdbTransactionMode;

use super::super::host::indexeddb::IdbTxnState;
use super::super::value::{JsValue, ObjectId};
use super::super::Vm;
use super::helpers::signal_id;
use super::tests_indexeddb_common::{
    call_only, eval_bool, eval_number, finish, install_backend, logged, open_stores, with_vm,
};
use super::tests_indexeddb_open_step::stages;

/// The lengths of the two lists of `IdbUnfinished`: transactions, open requests.
fn unfinished(vm: &Vm) -> (usize, usize) {
    let lists = &vm.inner.idb_unfinished;
    (lists.transactions.len(), lists.open_requests.len())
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
        install_backend(vm);
        assert_eq!(unfinished(vm), (0, 0));
    });
}

/// `(module (func (export "f") (result i32) i32.const 42)
///    (table (export "t") 1 funcref) (elem (i32.const 0) func 0)
///    (global (export "g") funcref (ref.func 0)))`
const FUNCREF_MODULE: &str = "new Uint8Array([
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
