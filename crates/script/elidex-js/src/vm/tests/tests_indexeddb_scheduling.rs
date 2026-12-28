//! How IndexedDB transactions wait for each other (IndexedDB §2.7.1, §2.7.2) and
//! for the open requests that write (§5.1, §5.3).  One backend connection takes
//! one writer at a time, in creation order.

#![cfg(feature = "engine")]

use std::rc::Rc;

use super::super::host::indexeddb::{IdbReadyState, IdbTransactionState, IdbTxnState};
use super::super::host::pending_tasks::PendingTask;
use super::super::value::ObjectId;
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::tests_indexeddb_common::{
    backend, call_logged, call_only, create_version, eval_bool, eval_string, finish, hold_backend,
    logged, open_stores, run_logged, start_queued, sweep_allocations, txn_on, with_vm,
};
use elidex_indexeddb::scheduling::StartStage;
use elidex_indexeddb::{IdbBackend, IdbKey};

/// X0: §2.7.1 step 2 "queue a database task to start the transaction".  A
/// checkpoint without tasks therefore leaves nothing open in the backend, and
/// the request placed on the transaction has not run.
#[test]
fn x0_a_checkpoint_alone_starts_no_transaction() {
    with_vm(|vm| {
        open_stores(vm, "x0", "'s'");
        call_only(
            vm,
            "x0.transaction('s', 'readwrite').objectStore('s').put('v', 'k');",
        );
        vm.inner.drain_microtasks();

        assert!(vm
            .inner
            .idb_transaction_states
            .values()
            .all(|t| t.backend_txn.is_none()));
        let queued: Vec<_> = vm.inner.pending_tasks.iter().collect();
        assert!(
            matches!(queued[..], [PendingTask::IdbStartTransaction { .. }]),
            "{queued:?}"
        );
        let backend = backend(vm);
        let key = IdbKey::string("k");
        assert!(elidex_indexeddb::ops::get(&backend, "x0", "s", &key)
            .unwrap()
            .is_none());
    });
}

/// X1: a transaction whose scope overlaps that of an earlier read/write one
/// waits for it to finish (§2.7.2) and then sees its writes.
#[test]
fn x1_an_overlapping_transaction_waits_and_sees_the_writes() {
    with_vm(|vm| {
        open_stores(vm, "x1", "'s'");
        let log = run_logged(
            vm,
            "const a = watch('a', x1.transaction('s', 'readwrite'));
             watch('put', a.objectStore('s').put('v', 1));
             const b = watch('b', x1.transaction('s', 'readwrite'));
             const get = watch('get', b.objectStore('s').get(1));
             get.addEventListener('success', () => log(get.result));",
        );
        assert_eq!(log, "put:success,a:complete,get:success,v,b:complete");
    });
}

/// X7: the upgrade transaction of another database waits too, and its version
/// change is part of it (§5.7 steps 6 and 8), not of the transaction before.
#[test]
fn x7_an_upgrade_of_another_database_waits() {
    for (end, ended) in [("", "a:complete"), ("a.abort();", "a:abort")] {
        with_vm(|vm| {
            open_stores(vm, "x7", "'s'");
            let log = run_logged(
                vm,
                &format!(
                    "const a = watch('a', x7.transaction('s', 'readwrite'));
                     watch('put', a.objectStore('s').put('v', 1))
                         .addEventListener('success', () => {{ {end} }});
                     watch('open', indexedDB.open('other', 1));"
                ),
            );
            assert_eq!(
                log,
                format!("put:success,{ended},open:upgradeneeded 0,open:success")
            );
            let backend = backend(vm);
            assert_eq!(backend.get_version("other").unwrap(), Some(1), "{end}");
        });
    }
}

/// X13: a first upgrade that aborts leaves the database at version 0: §5.1 step
/// 6 creates it outside the upgrade transaction, whose abort reverts only the
/// version (§5.7 step 8, §5.8 step 3).  Without a version it opens as it is
/// (§5.1 step 5), and `databases()` skips it (step 4.3.1).
#[test]
fn x13_an_aborted_first_upgrade_leaves_the_database_at_version_0() {
    with_vm(|vm| {
        open_stores(vm, "x13", "'s'");
        let log = run_logged(
            vm,
            "const o = watch('open', indexedDB.open('n', 2));
             o.addEventListener('upgradeneeded', () => o.transaction.abort());",
        );
        assert_eq!(log, "open:upgradeneeded 0,open:error AbortError");
        let log = run_logged(
            vm,
            "const again = watch('again', indexedDB.open('n'));
             again.addEventListener('success', () => log(again.result.version));
             indexedDB.databases().then((all) => log(all.map((d) => d.name).join('+')));",
        );
        assert_eq!(log, "x13,again:success,0");
    });
}

/// Run `body` (a JS block using `store`, an `IDBObjectStore` on a readwrite
/// transaction) and return what it logged.
fn run_put_cases(vm: &mut super::super::Vm, db: &str, options_js: &str, body: &str) -> String {
    open_stores(vm, db, &format!("['s', {options_js}]"));
    vm.eval(&format!(
        "globalThis.__log = [];
         globalThis.__ran = false;
         {{
         const store = {db}.transaction('s', 'readwrite').objectStore('s');
         const attempt = (label, fn) => {{
             try {{ fn(); globalThis.__log.push(label + ':ok'); }}
             catch (e) {{ globalThis.__log.push(label + ':' + e.name); }}
         }};
         {body}
         }}"
    ))
    .unwrap();
    eval_string(vm, "globalThis.__log.join(',')")
}

/// X15 (i) (C-1 pin): §4.5 add or put step 11.4.1 — key path `id`, no
/// generator, a value without `id`: the call throws `DataError` synchronously
/// (no request).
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

/// X15 (ii): §4.5 add or put step 6 runs before the clone — an
/// explicit key to an in-line-key store throws `DataError`, and the script
/// that the clone step can run (an own getter) never runs.  Step 7
/// (no key, no key path, no generator) likewise.  The value also carries a
/// function property, whose clone would fail with `DataCloneError`: an
/// implementation that cloned before the check would report that instead (or
/// run the getter).  X15 (iii) is the waiting-transaction version.
#[test]
fn x15_ii_step_6_and_7_throw_before_the_clone_runs_script() {
    with_vm(|vm| {
        for (db, options, body) in [
            (
                "x15ii_inline",
                "{ keyPath: 'id' }",
                "attempt('put', () => store.put({ get x() { globalThis.__ran = true; }, f() {} }, 5));",
            ),
            (
                "x15ii_outofline",
                "{}",
                "attempt('put', () => store.put({ get x() { globalThis.__ran = true; }, f() {} }));",
            ),
        ] {
            assert_eq!(run_put_cases(vm, db, options, body), "put:DataError", "{db}");
            assert!(
                !eval_bool(vm, "globalThis.__ran"),
                "{db}: the getter must not run before steps 6 and 7"
            );
        }
    });
}

/// Control for X15 (ii): the same getter DOES run for a `put()` that passes
/// the step 6 / 7 checks, so the `__ran == false` assertions above are
/// meaningful.
#[test]
fn x15_ii_control_the_getter_runs_for_a_put_that_passes_the_checks() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15ii_control",
            "{}",
            "attempt('control', () => store.put({ get x() { globalThis.__ran = true; return 1; } }, 5));",
        );
        assert_eq!(log, "control:ok");
        assert!(eval_bool(vm, "globalThis.__ran"));
    });
}

/// X15 (v): §4.5 add or put step 11 decides on the clone.  Without a generator,
/// `undefined` is a failure (§7.1) → step 11.4.1, and `{}` is an invalid key →
/// step 11.2.  With one, `{ id: undefined }` takes a generated key, and a Date or
/// a binary value is a key.
#[test]
fn x15_v_step_11_decides_on_the_clone() {
    with_vm(|vm| {
        let log = run_put_cases(
            vm,
            "x15v_nogen",
            "{ keyPath: 'id' }",
            "attempt('undef', () => store.put({ id: undefined }));
             attempt('invalid_nan', () => store.put({ id: {}, x: NaN }));",
        );
        assert_eq!(log, "undef:DataError,invalid_nan:DataError");

        let log = run_put_cases(
            vm,
            "x15v_gen",
            "{ keyPath: 'id', autoIncrement: true }",
            "attempt('undef', () => store.put({ id: undefined }));
             attempt('date', () => store.put({ id: new Date(0) }));
             attempt('binary', () => store.put({ id: new Uint8Array([1]) }));",
        );
        assert_eq!(log, "undef:ok,date:ok,binary:ok");
    });
}

#[test]
fn sequence_binding_store_names_use_iterator_and_deduplicate() {
    with_vm(|vm| {
        open_stores(vm, "sequence_scope", "['s', {}]");
        assert!(eval_bool(
            vm,
            "let reads=0;
             const names=['missing'];
             Object.defineProperty(names, Symbol.iterator, {get() {
                 reads++; return function(){return ['s','s'].values();};
             }});
             const tx=sequence_scope.transaction(names);
             reads===1 && tx.objectStoreNames.length===1 && tx.objectStoreNames[0]==='s';"
        ));
    });
}

#[test]
fn sequence_binding_transaction_rechecks_connection_after_conversion() {
    with_vm(|vm| {
        open_stores(vm, "sequence_reentry", "['s', {}]");
        assert!(eval_bool(
            vm,
            "const names={[Symbol.iterator](){ sequence_reentry.close(); return ['s'].values(); }};
             let err;
             try { sequence_reentry.transaction(names); } catch(e) {err=e;}
             err.name==='InvalidStateError';"
        ));
    });
}

#[test]
fn sequence_binding_transaction_mode_error_order() {
    with_vm(|vm| {
        open_stores(vm, "mode_order", "['s', {}]");
        let errors = eval_string(
            vm,
            "function error(names,mode){
                 try { mode_order.transaction(names,mode); } catch(e) { return e.name; }
             }
             const results = [error([], 'versionchange'),
                              error('missing', 'versionchange'),
                              error('s', 'versionchange')];
             mode_order.close();
             results.push(error('s','versionchange'), error('s','bogus'));
             results.join();",
        );
        assert_eq!(
            errors,
            "InvalidAccessError,NotFoundError,TypeError,InvalidStateError,TypeError"
        );
    });
}

/// X16: open requests for one name are decided one at a time (§5.1 step 3), so
/// each reads the version (steps 4 and 7) that the one before it left.
#[test]
fn x16_an_open_is_decided_after_the_upgrade_before_it() {
    with_vm(|vm| {
        open_stores(vm, "x16", "'s'");
        let open_twice = |versions: [u32; 2]| {
            format!(
                "{versions:?}.forEach((version, i) => {{
                     const o = watch(i, indexedDB.open('n', version));
                     o.addEventListener('success', () => o.result.close());
                 }});"
            )
        };
        assert_eq!(
            run_logged(vm, &open_twice([3, 2])),
            "0:upgradeneeded 0,0:success,1:error VersionError"
        );
        let backend = backend(vm);
        assert_eq!(backend.get_version("n").unwrap(), Some(3));
        assert_eq!(
            run_logged(vm, &open_twice([4, 4])),
            "0:upgradeneeded 3,0:success,1:success"
        );
    });
}

/// Runs tasks one by one and checks, as long as the transaction on `first` has
/// not finished, that the one on `second` has not been started.
fn assert_waits(vm: &mut Vm, first: &str, second: &str) {
    let mut checked = 0;
    while vm.inner.run_next_task() {
        if txn_on(vm, first).state != IdbTxnState::Finished {
            assert_eq!(txn_on(vm, second).start, StartStage::Waiting);
            checked += 1;
        }
    }
    assert!(checked > 1, "control: the first one took some tasks");
}

/// X2, X3: two transactions that could overlap in time by the constraints of
/// §2.7.2 (disjoint scopes; two readers) still run one after the other, which
/// it allows ("Implementations may impose additional constraints"): the backend
/// is one connection, with one transaction at a time.
#[test]
fn x2_x3_transactions_without_a_conflict_are_serial_too() {
    for (mode, first, second, op) in [
        ("readwrite", "['s1']", "['s2']", "put('v', 1)"),
        ("readonly", "['s1', 's2']", "['s2']", "count()"),
    ] {
        with_vm(|vm| {
            open_stores(vm, "x2", "'s1', 's2'");
            call_only(
                vm,
                &format!(
                    "const a = watch('a', x2.transaction({first}, '{mode}'));
                     watch('a-op', a.objectStore('s1').{op});
                     const b = watch('b', x2.transaction({second}, '{mode}'));
                     watch('b-op', b.objectStore('s2').{op});"
                ),
            );
            assert_waits(vm, "s1", "s2");
            assert_eq!(
                logged(vm),
                "a-op:success,a:complete,b-op:success,b:complete",
                "{mode}"
            );
        });
    }
}

/// X5: a transaction can be aborted before it has started (§2.7.1 step 4); its
/// requests get their `AbortError` (§5.5 step 6), and the others go on.
#[test]
fn x5_a_waiting_transaction_can_be_aborted() {
    with_vm(|vm| {
        open_stores(vm, "x5", "'s'");
        let log = call_logged(
            vm,
            "const a = watch('a', x5.transaction('s', 'readwrite'));
             watch('a-put', a.objectStore('s').put('a', 1));
             const b = watch('b', x5.transaction('s', 'readwrite'));
             watch('b-put', b.objectStore('s').put('b', 2));
             b.abort();
             const c = watch('c', x5.transaction('s', 'readwrite'));
             const keys = watch('c-keys', c.objectStore('s').getAllKeys());
             keys.addEventListener('success', () => log(keys.result.join('+')));",
        );
        assert_eq!(
            log,
            "b-put:error AbortError,b:abort,a-put:success,a:complete,c-keys:success,1,c:complete"
        );
    });
}

/// X6: a transaction without requests commits without having started: there is
/// nothing to wait for (§5.4 step 2.1) and nothing to write.
#[test]
fn x6_an_empty_transaction_completes_without_a_start() {
    for (commit, expected) in [
        ("", "a-put:success,b:complete,a:complete"),
        ("b.commit();", "b:complete,a-put:success,a:complete"),
    ] {
        with_vm(|vm| {
            open_stores(vm, "x6", "'s1', 's2'");
            call_only(
                vm,
                &format!(
                    "const a = watch('a', x6.transaction('s1', 'readwrite'));
                     watch('a-put', a.objectStore('s1').put('v', 1));
                     const b = watch('b', x6.transaction('s2', 'readwrite')); {commit}"
                ),
            );
            assert!(vm.inner.run_next_task());
            assert!(!txn_on(vm, "s2").start.has_begun());
            let done = vm
                .inner
                .pending_tasks
                .iter()
                .filter(|t| matches!(t, PendingTask::IdbCommitDone { .. }))
                .count();
            assert_eq!(done, 1, "one `complete` is queued for b");
            assert_eq!(finish(vm), expected);
        });
    }
}

/// X6, with nothing holding the backend: the start of an empty transaction is
/// queued before the checkpoint commits it (§2.7.1 steps 2 and 5), and then
/// does nothing.
#[test]
fn x6_a_queued_start_of_a_committed_transaction_does_nothing() {
    with_vm(|vm| {
        open_stores(vm, "x6n", "'s1', 's2'");
        call_only(
            vm,
            "watch('a', x6n.transaction('s1', 'readwrite'));
             const b = watch('b', x6n.transaction('s2', 'readwrite'));
             watch('b-put', b.objectStore('s2').put('v', 1));",
        );
        assert!(start_queued(vm));
        assert_eq!(txn_on(vm, "s1").start, StartStage::StartQueued);
        vm.inner.drain_microtasks();
        assert_eq!(txn_on(vm, "s1").state, IdbTxnState::Committing);
        assert!(vm.inner.run_next_task());
        let a = txn_on(vm, "s1");
        assert!(a.backend_txn.is_none() && !a.start.has_begun());
        assert_eq!(finish(vm), "a:complete,b-put:success,b:complete");
    });
}

/// The empty transactions of one task complete in the order they were made
/// (VM-defined: §2.7.1 states no order for the cleanup).  Enough of them that
/// hash order does not pass for it.
#[test]
fn empty_transactions_of_one_task_complete_in_creation_order() {
    with_vm(|vm| {
        open_stores(vm, "order", "'s'");
        let log = run_logged(
            vm,
            "for (const tag of ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'])
                 watch(tag, order.transaction('s', 'readwrite'));",
        );
        assert_eq!(
            log,
            "a:complete,b:complete,c:complete,d:complete,e:complete,f:complete,g:complete,h:complete"
        );
    });
}

/// X8: a waiting transaction that nothing else refers to is kept, with its
/// requests, until it has run (§2.7.1: it is live from its creation).
#[test]
fn x8_a_waiting_transaction_survives_a_collection() {
    with_vm(|vm| {
        open_stores(vm, "x8", "'s'");
        call_only(
            vm,
            "x8.transaction('s', 'readwrite').objectStore('s').put('a', 1);
             x8.transaction('s', 'readwrite').objectStore('s').put('b', 2);",
        );
        vm.inner.collect_garbage();
        finish(vm);
        let log = run_logged(
            vm,
            "const all = x8.transaction('s').objectStore('s').getAll();
             all.onsuccess = () => log(all.result.join('+'));",
        );
        assert_eq!(log, "a+b");
    });
}

/// X9: the next start is queued by the checkpoint after the task in which the
/// transaction finishes, not after the one that commits it: until `complete` it
/// is committing (§5.4 step 2.5).  No transaction is new in that checkpoint.
#[test]
fn x9_the_next_start_is_queued_by_a_checkpoint() {
    for listener in ["", "a.oncomplete = () => log('complete');"] {
        with_vm(|vm| {
            open_stores(vm, "x9", "'s1', 's2'");
            call_only(
                vm,
                &format!(
                    "const a = x9.transaction('s1', 'readwrite'); {listener}
                     a.objectStore('s1').put('v', 1);
                     x9.transaction('s2', 'readwrite').objectStore('s2').put('v', 1);"
                ),
            );
            for (task, state) in [
                ("start", IdbTxnState::Inactive),
                ("delivery", IdbTxnState::Committing),
            ] {
                assert!(vm.inner.run_next_task());
                assert_eq!(txn_on(vm, "s1").state, state, "after the {task}");
                assert!(!start_queued(vm), "after the {task}");
            }
            assert!(vm
                .inner
                .idb_transaction_states
                .values()
                .all(|t| !t.cleanup_pending));
            assert!(vm.inner.run_next_task());
            assert_eq!(txn_on(vm, "s1").state, IdbTxnState::Finished);
            assert!(start_queued(vm), "after `complete`");
            let b = txn_on(vm, "s2");
            assert!(b.start == StartStage::StartQueued && b.backend_txn.is_none());
            finish(vm);
            assert_eq!(txn_on(vm, "s2").state, IdbTxnState::Finished);
        });
    }
}

/// X11: `commit()` before the start: the requests placed so far still run.
#[test]
fn x11_a_waiting_transaction_can_be_committed() {
    with_vm(|vm| {
        open_stores(vm, "x11", "'s'");
        let log = call_logged(
            vm,
            "const a = watch('a', x11.transaction('s', 'readwrite'));
             watch('a-put', a.objectStore('s').put('v', 1));
             const b = watch('b', x11.transaction('s', 'readwrite'));
             watch('b-put', b.objectStore('s').put('w', 2));
             b.commit();",
        );
        assert_eq!(log, "a-put:success,a:complete,b-put:success,b:complete");
        let keys = run_logged(
            vm,
            "const keys = x11.transaction('s').objectStore('s').getAllKeys();
             keys.onsuccess = () => log(keys.result.join('+'));",
        );
        assert_eq!(keys, "1+2");
    });
}

/// X12: a transaction left without a request is committed in the checkpoint
/// after its creation (§2.7.1 step 5), so before any later task sees it.
#[test]
fn x12_an_empty_sibling_is_committed_before_a_later_task() {
    with_vm(|vm| {
        open_stores(vm, "x12", "'s1', 's2'");
        let log = call_logged(
            vm,
            "const a = watch('a', x12.transaction('s1', 'readwrite'));
             const b = watch('b', x12.transaction('s2', 'readwrite'));
             watch('b-put', b.objectStore('s2').put('v', 1)).addEventListener('success', () => {
                 try { a.objectStore('s1'); log('usable'); } catch (e) { log(e.name); }
             });",
        );
        assert_eq!(log, "a:complete,b-put:success,InvalidStateError,b:complete");
    });
}

/// X14: a cursor opened on a waiting transaction reads at the start, so it
/// finds what the transaction before it wrote (§2.7.1: "Until the transaction is
/// started the implementation must not execute these requests").
#[test]
fn x14_a_waiting_cursor_reads_after_the_start() {
    with_vm(|vm| {
        open_stores(vm, "x14", "'s'");
        call_only(
            vm,
            "x14.transaction('s', 'readwrite').objectStore('s').put(1, 'k');
             const open = x14.transaction('s').objectStore('s').openCursor();
             open.onsuccess = () => log(open.result && open.result.key + '=' + open.result.value);",
        );
        let positions: Vec<_> = vm
            .inner
            .idb_cursor_states
            .values()
            .map(|c| c.backend.current().is_some())
            .collect();
        assert_eq!(positions, [false]);
        assert_eq!(finish(vm), "k=1");
    });
}

/// X15 (iii): the checks of add or put that throw (§4.5 steps 6 and 11.4.1) do
/// so at the call when the transaction waits too, and place no request.
#[test]
fn x15_iii_a_data_error_is_synchronous_while_waiting() {
    with_vm(|vm| {
        open_stores(vm, "x15", "['s', { keyPath: 'id' }]");
        call_only(
            vm,
            "globalThis.ran = 'getter not run';
             const attempt = (f) => { try { f(); log('no throw'); } catch (e) { log(e.name); } };
             x15.transaction('s', 'readwrite').objectStore('s').put({ id: 1 });
             const s = x15.transaction('s', 'readwrite').objectStore('s');
             attempt(() => s.put({}));
             attempt(() => s.put({ get x() { ran = 'ran'; throw 1; } }, 5));
             log(ran);",
        );
        assert_eq!(logged(vm), "DataError,DataError,getter not run");
        let placed: usize = vm
            .inner
            .idb_transaction_states
            .values()
            .filter(|t| t.state != IdbTxnState::Finished)
            .map(|t| t.request_list.len())
            .sum();
        assert_eq!(placed, 1, "the request of the first transaction only");
    });
}

fn waiting_requests(vm: &Vm) -> Vec<ObjectId> {
    vm.inner
        .idb_request_states
        .iter()
        .filter_map(|(id, r)| (r.pending_op.is_some() || r.conn_queue.is_some()).then_some(*id))
        .collect()
}

/// X10 and Y13: what a replacement of the backend leaves of `waiting` requests,
/// and of the one task queued for them: nothing that touches the new `backend`.
fn assert_replaced(vm: &mut Vm, backend: &IdbBackend, waiting: &[ObjectId]) {
    assert!(vm.inner.idb_transaction_states.is_empty());
    for id in waiting {
        let request = &vm.inner.idb_request_states[id];
        assert_eq!(request.ready_state, IdbReadyState::Done);
        assert!(request.error.is_some());
        assert!(request.pending_op.is_none() && request.conn_queue.is_none());
    }
    assert_eq!(vm.inner.pending_tasks.len(), 1, "control: a task is left");
    assert!(vm.inner.run_next_task());
    assert!(vm.inner.pending_tasks.is_empty());
    assert!(backend.conn().is_autocommit());
    assert_eq!(logged(vm), "", "no event");

    vm.inner.collect_garbage();
    for id in waiting {
        assert!(
            !vm.inner.idb_request_states.contains_key(id),
            "kept: {id:?}"
        );
    }

    open_stores(vm, "c", "'s'");
    let log = run_logged(
        vm,
        "const t = watch('t', c.transaction('s', 'readwrite'));
         watch('put', t.objectStore('s').put('v', 1));",
    );
    assert_eq!(log, "put:success,t:complete");
}

/// X10 and Y13: gives `vm` a new backend while `count` requests wait, and checks
/// what that leaves.  `deleted` is the database that a waiting deletion names:
/// it is gone from the old backend at once, and one of that name in the new
/// backend stays.
pub(super) fn replace_backend(vm: &mut Vm, count: usize, deleted: Option<&str>) {
    let waiting = waiting_requests(vm);
    assert_eq!(waiting.len(), count, "control");
    let old = backend(vm);
    let new = Rc::new(IdbBackend::open_in_memory().unwrap());
    if let Some(name) = deleted {
        create_version(&new, name, 1);
    }
    vm.install_idb_backend(new.clone());
    if let Some(name) = deleted {
        assert_eq!(old.get_version(name).unwrap(), None);
    }
    assert_replaced(vm, &new, &waiting);
    if let Some(name) = deleted {
        assert_eq!(new.get_version(name).unwrap(), Some(1));
    }
}

/// X10 (a): a start that was queued for the old backend.
#[test]
fn x10_a_a_queued_start_does_not_reach_a_new_backend() {
    with_vm(|vm| {
        open_stores(vm, "x10", "'s'");
        call_only(
            vm,
            "for (const tag of ['t', 'b']) {
                 watch(tag, x10.transaction('s', 'readwrite').objectStore('s').put('v', tag));
             }",
        );
        assert!(start_queued(vm));
        let mut starts: Vec<_> = vm
            .inner
            .idb_transaction_states
            .values()
            .filter(|t| t.state != IdbTxnState::Finished)
            .map(|t| (t.seq, t.start))
            .collect();
        starts.sort_by_key(|(seq, _)| *seq);
        let starts: Vec<_> = starts.into_iter().map(|(_, start)| start).collect();
        assert_eq!(starts, [StartStage::StartQueued, StartStage::Waiting]);
        replace_backend(vm, 2, None);
    });
}

/// X10 (b): a deletion queued for the old backend happens there, at the
/// replacement (VM-defined), and not in the new one.  An open behind it is
/// never decided.
#[test]
fn x10_b_a_queued_deletion_does_not_reach_a_new_backend() {
    with_vm(|vm| {
        open_stores(vm, "x10", "'s'");
        create_version(&backend(vm), "m", 1);
        call_only(
            vm,
            "watch('delete', indexedDB.deleteDatabase('m')); watch('open', indexedDB.open('m', 1));",
        );
        assert!(matches!(
            vm.inner.pending_tasks.front(),
            Some(PendingTask::IdbDeleteStep { .. })
        ));
        replace_backend(vm, 2, Some("m"));
    });
}

/// X10 (d): a deletion that waits for a started transaction happens after its
/// rollback, which would otherwise undo it.
#[test]
fn x10_d_a_waiting_deletion_happens_in_the_old_backend() {
    with_vm(|vm| {
        open_stores(vm, "x10", "'s'");
        let old = backend(vm);
        create_version(&old, "m", 1);
        call_only(
            vm,
            "x10.transaction('s', 'readwrite').objectStore('s').put('v', 1);
             watch('delete', indexedDB.deleteDatabase('m'));",
        );
        assert!(vm.inner.run_next_task());
        let one = IdbKey::Number(1.0);
        let stored = || elidex_indexeddb::ops::get(&old, "x10", "s", &one).unwrap();
        assert!(stored().is_some() && !old.conn().is_autocommit(), "control");
        replace_backend(vm, 1, Some("m"));
        assert!(stored().is_none());
    });
}

/// X17: open requests that wait are kept though script holds none of them and
/// no task or transaction refers to them.
#[test]
fn x17_waiting_open_requests_survive_a_collection() {
    with_vm(|vm| {
        open_stores(vm, "x17", "'s'");
        create_version(&backend(vm), "n", 1);
        call_only(
            vm,
            "watch('put', x17.transaction('s', 'readwrite').objectStore('s').put('v', 1));
             watch('delete', indexedDB.deleteDatabase('n'));
             watch('open', indexedDB.open('n', 1));",
        );
        vm.inner.collect_garbage();
        assert_eq!(
            finish(vm),
            "put:success,delete:success,open:upgradeneeded 0,open:success"
        );
    });
}

/// X18 (i), (ii): the backend goes on to the next one after a deletion, whether
/// it succeeds or fails.
#[test]
fn x18_a_deletion_gives_the_backend_back() {
    for fails in [false, true] {
        with_vm(|vm| {
            open_stores(vm, "x18", "'s'");
            let backend = backend(vm);
            create_version(&backend, "n", 1);
            call_only(
                vm,
                "watch('delete', indexedDB.deleteDatabase('n'));
                 const t = watch('t', x18.transaction('s', 'readwrite'));
                 watch('put', t.objectStore('s').put('v', 1));",
            );
            if fails {
                // Now: earlier, the deletion would fail before it waits.
                let sql = "DROP TABLE _idb_meta";
                backend.conn().execute_batch(sql).unwrap();
            }
            assert_eq!(txn_on(vm, "s").start, StartStage::Waiting);
            assert!(vm.inner.run_next_task());
            assert!(waiting_requests(vm).len() == 1, "the put only");
            assert_eq!(txn_on(vm, "s").start, StartStage::StartQueued);
            let log = finish(vm);
            if fails {
                assert!(log.starts_with("delete:error UnknownError,"), "{log}");
                assert_eq!(txn_on(vm, "s").state, IdbTxnState::Finished);
            } else {
                assert_eq!(log, "delete:success,put:success,t:complete");
            }
        });
    }
}

/// X18 (iii): an upgrade that cannot begin fails the open, and does not keep the
/// name or the backend.  §5.1 step 10.8 gives `AbortError` for an aborted
/// upgrade; VM-defined: for one that could not begin, the VM reports the
/// backend's error.
#[test]
fn x18_an_upgrade_that_cannot_begin_gives_the_backend_back() {
    with_vm(|vm| {
        open_stores(vm, "x18", "'s'");
        let backend = backend(vm);
        call_only(vm, "watch('open', indexedDB.open('n', 1));");
        let mut held = hold_backend(&backend);
        let log = finish(vm);
        assert_eq!(log, "open:error UnknownError");
        assert!(vm
            .inner
            .idb_transaction_states
            .values()
            .all(|t| t.state == IdbTxnState::Finished));
        held.abort(backend.conn()).unwrap();
        let log = run_logged(vm, "watch('open', indexedDB.open('n', 1));");
        assert_eq!(log, "open:upgradeneeded 0,open:success");
    });
}

/// X27: requests recorded on a waiting transaction, held by nothing else, and
/// the cursor of one, survive a collection at any allocation of the start.
#[test]
fn x27_recorded_requests_survive_a_collection_during_the_start() {
    let waits = |t: &IdbTransactionState| t.start == StartStage::Waiting;
    let k = sweep_allocations(|vm, k| {
        open_stores(vm, "x27", "'s1', 's2'");
        call_only(
            vm,
            "x27.transaction('s1', 'readwrite').objectStore('s1').put('v', 1);
                 const s = x27.transaction('s2', 'readwrite').objectStore('s2');
                 watch('put', s.put({ a: [1] }, [1, ['k']]));
                 const cursor = watch('cursor', s.openCursor());
                 cursor.addEventListener('success', (e) => log(JSON.stringify(
                     [e.target.result.key, e.target.result.value])));
                 const all = watch('all', s.getAll());
                 all.addEventListener('success', (e) => log(JSON.stringify(e.target.result)));",
        );
        while waits(txn_on(vm, "s2")) {
            assert!(vm.inner.run_next_task());
        }
        arm_gc_at_alloc(vm, k);
        assert!(vm.inner.run_next_task());
        assert!(txn_on(vm, "s2").start.has_begun(), "control");
        let fired = armed_gc_fired(vm, k);
        assert_eq!(
            finish(vm),
            r#"put:success,cursor:success,[[1,["k"]],{"a":[1]}],all:success,[{"a":[1]}]"#,
            "k = {k}"
        );
        fired
    });
    assert!(k > 3, "control: the start allocates");
}

/// X28 (i): a deletion comes after the transactions made before it, which also
/// keep the closed connection open (§5.2 step 3, §5.3 step 9).
#[test]
fn x28_a_deletion_waits_for_an_earlier_transaction() {
    with_vm(|vm| {
        open_stores(vm, "x28", "'s'");
        let log = call_logged(
            vm,
            "const t = watch('t', x28.transaction('s', 'readwrite'));
             watch('put', t.objectStore('s').put('v', 1));
             x28.close();
             watch('delete', indexedDB.deleteDatabase('x28'));",
        );
        assert_eq!(log, "put:success,t:complete,delete:success");
        let log = run_logged(vm, "watch('open', indexedDB.open('x28', 1));");
        assert_eq!(log, "open:upgradeneeded 0,open:success");
    });
}

/// X28 (ii): also a deletion asked for by script that the clone of the value
/// runs (§4.5 add or put step 10): the request being made is on a transaction
/// that exists already.  The put runs in a transaction that a task starts
/// (§2.7.1 step 2), and the deletion is asked for with an open request
/// (§2.8.1).
#[test]
fn x28_a_deletion_during_the_clone_waits_for_the_transaction() {
    for method in ["put", "add"] {
        with_vm(|vm| {
            open_stores(vm, "x28", "['s', { keyPath: 'id' }]");
            let log = call_logged(
                vm,
                &format!(
                    "const t = watch('t', x28.transaction('s', 'readwrite'));
                     const value = {{ id: 1, get x() {{
                         watch('delete', indexedDB.deleteDatabase('x28')); return 1; }} }};
                     watch('{method}', t.objectStore('s').{method}(value));
                     x28.close();"
                ),
            );
            assert_eq!(log, format!("{method}:success,t:complete,delete:success"));
            let backend = backend(vm);
            assert_eq!(backend.get_version("x28").unwrap(), None);
        });
    }
}

/// A checkpoint looks only at the requests that wait in a connection queue:
/// otherwise each of n deliveries would look at n requests.
#[test]
fn requests_are_not_searched_when_no_open_request_waits() {
    with_vm(|vm| {
        open_stores(vm, "many", "'s'");
        call_only(
            vm,
            "watch('put', many.transaction('s', 'readwrite').objectStore('s').put('v', 1));
             watch('b', many.transaction('s', 'readwrite').objectStore('s').put('v', 2));
             indexedDB.deleteDatabase('absent');",
        );
        assert_eq!(vm.inner.idb_unfinished.open_requests.len(), 1, "control");
        vm.inner.drain_microtasks();
        assert!(vm.inner.idb_unfinished.open_requests.is_empty());
        assert_eq!(finish(vm), "put:success,b:success");
    });
}

/// Likewise during an upgrade, however many requests it makes.
#[test]
fn requests_are_not_searched_during_an_upgrade() {
    with_vm(|vm| {
        open_stores(vm, "many", "'s'");
        call_only(
            vm,
            "watch('0', indexedDB.open('n', 1)).addEventListener('upgradeneeded', (e) => {
                 const store = e.target.result.createObjectStore('s');
                 for (let i = 0; i < 9; i++) store.put('v', i);
             });
             watch('1', indexedDB.open('n', 1));",
        );
        while logged(vm).is_empty() {
            assert!(vm.inner.run_next_task());
        }
        assert!(vm.inner.idb_request_states.len() >= 11, "control");
        assert_eq!(vm.inner.conn_queue_requests().len(), 2);
        // Without its entry in the list, a request that waits is not found.
        let next = vm.inner.idb_unfinished.open_requests.pop().unwrap();
        assert!(vm.inner.idb_request_states[&next].conn_queue.is_some());
        assert_eq!(vm.inner.conn_queue_requests().len(), 1);
        vm.inner.idb_unfinished.open_requests.push(next);
        assert_eq!(finish(vm), "0:upgradeneeded 0,0:success,1:success");
        assert!(vm.inner.idb_unfinished.open_requests.is_empty());
    });
}
