//! Microtasks of an IndexedDB event's listeners. IndexedDB §5.9 "fire a success event" sets the transaction active before
//! the dispatch (step 6) and inactive after it (step 8.1). Each listener's microtask checkpoint (HTML §8.1.4.4 clean up
//! after running script, step 3) lies inside the dispatch, so it finds the transaction active.

#![cfg(feature = "engine")]

use super::super::error::report_count::count as count_reports;
use super::super::value::{JsValue, VmError, VmErrorKind};
use super::super::Vm;
use super::helpers::{arm_gc_at_alloc, armed_gc_fired, signal_id};
use super::tests_indexeddb_common::{eval_bool, eval_string, with_vm};

/// Opens a database with a store `s` that holds `1 -> 10`, as `globalThis.db`, and an empty `globalThis.log`.
fn open_seeded(vm: &mut Vm) {
    vm.eval(
        "globalThis.db = null;
         globalThis.log = [];
         const o = indexedDB.open('micro', 1);
         o.onupgradeneeded = (e) => { e.target.result.createObjectStore('s').put(10, 1); };
         o.onsuccess = (e) => { globalThis.db = e.target.result; };",
    )
    .unwrap();
    assert!(eval_bool(vm, "db !== null"), "control: the database opened");
}

/// Reads key 1 in a new transaction, as a string.
fn stored(vm: &mut Vm) -> String {
    vm.eval(
        "globalThis.got = 'none';
         db.transaction('s').objectStore('s').get(1).onsuccess = (e) => { got = String(e.target.result); };",
    )
    .unwrap();
    eval_string(vm, "got")
}

#[test]
fn the_code_after_await_on_a_request_can_use_the_transaction() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const wrap = (r) => new Promise((ok, no) => {
                 r.onsuccess = () => ok(r.result);
                 r.onerror = () => no(r.error);
             });
             (async () => {
                 const tx = db.transaction('s', 'readwrite');
                 tx.oncomplete = () => log.push('complete');
                 const store = tx.objectStore('s');
                 const v = await wrap(store.get(1));
                 log.push('got' + v);
                 try { store.put(v + 1, 1); log.push('put'); } catch (e) { log.push(e.name); }
             })();",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "got10,put,complete");
        assert_eq!(stored(vm), "11");
    });
}

#[test]
fn a_promise_reaction_queued_by_a_success_handler_can_use_the_transaction() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             const store = tx.objectStore('s');
             store.get(1).onsuccess = () => {
                 Promise.resolve().then(() => {
                     try { store.put(11, 1); log.push('put'); } catch (e) { log.push(e.name); }
                 });
             };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "put,complete");
        assert_eq!(stored(vm), "11");
    });
}

/// Control: the same `put` made directly in the handler, without a microtask.
#[test]
fn a_success_handler_itself_can_use_the_transaction() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             const store = tx.objectStore('s');
             store.get(1).onsuccess = () => { store.put(11, 1); log.push('put'); };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "put,complete");
        assert_eq!(stored(vm), "11");
    });
}

/// The checkpoint after the first listener does not commit or deactivate the transaction (IndexedDB §2.7.1 cleanup
/// applies only to a transaction whose cleanup event loop is set).
#[test]
fn a_microtask_of_one_success_listener_leaves_the_transaction_to_the_next_listener() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             const store = tx.objectStore('s');
             const r = store.get(1);
             r.addEventListener('success', () => { Promise.resolve().then(() => {}); });
             r.addEventListener('success', () => {
                 try { store.put(11, 1); log.push('put'); } catch (e) { log.push(e.name); }
             });",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "put,complete");
    });
}

/// Web IDL "invoke a callback function" cleans up after running script whether or not the callback throws, and DOM §2.9
/// inner invoke step 2.13.1 reports what it threw.
#[test]
fn a_listener_that_throws_is_reported_and_its_microtasks_still_run_before_the_next_listener() {
    for (body, reports) in [("", 0), ("throw new Error('x');", 1)] {
        with_vm(|vm| {
            open_seeded(vm);
            let ((), count) = count_reports(|| {
                vm.eval(&format!(
                    "const r = db.transaction('s').objectStore('s').get(1);
                     r.addEventListener('success', () => {{
                         Promise.resolve().then(() => log.push('microtask'));
                         log.push('first');
                         {body}
                     }});
                     r.addEventListener('success', () => log.push('second'));"
                ))
                .unwrap();
            });
            assert_eq!(
                eval_string(vm, "log.join(',')"),
                "first,microtask,second",
                "{body}"
            );
            assert_eq!(count, reports, "{body}");
        });
    }
}

/// Control: a transaction created in a handler is cleaned up at that handler's checkpoint, so a later task finds it
/// inactive, and an empty one commits.
#[test]
fn a_transaction_created_in_a_handler_commits_when_it_stays_empty() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s');
             tx.oncomplete = () => {
                 const inner = db.transaction('s');
                 inner.oncomplete = () => log.push('inner complete');
                 setTimeout(() => {
                     try { inner.objectStore('s').get(1); log.push('late get'); } catch (e) { log.push(e.name); }
                 }, 0);
             };
             tx.objectStore('s').get(1);",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log[0]"), "inner complete");
    });
}

#[test]
fn an_error_event_cancelled_in_a_microtask_of_its_listener_does_not_abort() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             tx.onabort = () => log.push('abort');
             tx.objectStore('s').add('again', 1).onerror = (e) => {
                 log.push(e.target.error.name);
                 Promise.resolve().then(() => { e.preventDefault(); log.push('micro'); });
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "log.join(',')"),
            "ConstraintError,micro,complete"
        );
    });
}

/// Control: the in passive listener flag is still set while the listener's microtasks run (DOM §2.9 inner invoke: step 14 unsets
/// it after step 13's callback has returned).
#[test]
fn a_passive_listener_cannot_cancel_the_event_in_a_microtask() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             tx.onabort = () => log.push('abort');
             tx.objectStore('s').add('again', 1).addEventListener('error', (e) => {
                 Promise.resolve().then(() => { e.preventDefault(); log.push('micro'); });
             }, { passive: true });",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "micro,abort");
    });
}

/// A listener's microtask commits the transaction, and so writes it: its request list is empty. An exception of the next
/// listener changes nothing (IndexedDB §5.9 step 8 applies to an active transaction only).
#[test]
fn a_transaction_committed_in_a_microtask_is_not_aborted_by_the_next_listener() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             tx.onabort = () => log.push('abort');
             const r = tx.objectStore('s').put(11, 1);
             r.addEventListener('success', () => { Promise.resolve().then(() => { tx.commit(); log.push('commit'); }); });
             r.addEventListener('success', () => { log.push('throw'); throw new Error('x'); });",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "commit,throw,complete");
        assert_eq!(stored(vm), "11");
    });
}

/// The same for an error event that nobody cancels (§5.10 step 8), here without a microtask. The other side, `commit()` before the
/// event, is `a_failure_while_committing_aborts_though_the_event_is_cancelled`.
#[test]
fn a_transaction_committed_by_an_error_listener_is_not_aborted_by_the_error() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             tx.onabort = () => log.push('abort');
             const store = tx.objectStore('s');
             store.put(11, 1);
             store.add('again', 1).onerror = () => { tx.commit(); log.push('commit'); };",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "commit,complete");
        assert_eq!(stored(vm), "11");
    });
}

/// Control: `commit()` in the creating task waits for the request; the checkpoint in between leaves the transaction alone.
#[test]
fn commit_with_an_outstanding_request_in_the_creating_task_completes() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             tx.objectStore('s').put(11, 1).onsuccess = () => log.push('success');
             tx.commit();",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "success,complete");
        assert_eq!(stored(vm), "11");
    });
}

/// The last microtask of a chain can still add a request, and the transaction waits for it. Likewise in an upgrade.
#[test]
fn a_request_added_by_the_last_microtask_belongs_to_the_transaction() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "const tx = db.transaction('s', 'readwrite');
             tx.oncomplete = () => log.push('complete');
             const store = tx.objectStore('s');
             store.openCursor().onsuccess = (e) => {
                 const c = e.target.result;
                 if (!c) { log.push('end'); return; }
                 log.push('key' + c.key);
                 Promise.resolve().then(() => {}).then(() => c.continue());
             };
             store.put(20, 2);",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "key1,key2,end,complete");
        vm.eval(
            "globalThis.log = [];
             const up = indexedDB.open('micro-up', 1);
             up.onupgradeneeded = (e) => {
                 const store = e.target.result.createObjectStore('s');
                 Promise.resolve().then(() => {
                     store.put('v', 1).onsuccess = () => log.push('put');
                 });
             };
             up.onsuccess = () => log.push('open');",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "log.join(',')"), "put,open");
    });
}

/// An `unhandledrejection` listener, and a microtask it leaves, try a `put` in the transaction `t`.
const WRITE_FROM_A_REJECTION: &str = "
    const t = db.transaction('s', 'readwrite');
    const s = t.objectStore('s');
    const write = (who) => {
        try { s.put(99, 1); log.push(who + ':put'); } catch (err) { log.push(who + ':' + err.name); }
    };
    window.addEventListener('unhandledrejection', (e) => {
        e.preventDefault();
        write('listener');
        Promise.resolve().then(() => write('micro'));
    }, { once: true });
";

/// `unhandledrejection` is an event of its own task (HTML "notify about rejected promises" step 4). Neither its listener nor a
/// microtask the listener leaves runs while the transaction is active for another event, wherever the rejection was made.
#[test]
fn an_unhandled_rejection_and_its_microtasks_stay_outside_a_request_event() {
    let refused = "listener:TransactionInactiveError,micro:TransactionInactiveError";
    for (script, expected) in [
        // Between two listeners of one event.
        (
            "const r = s.get(1);
             r.addEventListener('success', () => { log.push('a'); Promise.reject(1); });
             r.addEventListener('success', () => { log.push('b'); });",
            format!("a,b,{refused}"),
        ),
        // In the script that made the request, which runs in a later task: the
        // transaction starts in one of its own first (IndexedDB §2.7.1 step 2).
        (
            "s.get(1).onsuccess = () => log.push('a');
             Promise.reject(1);",
            format!("{refused},a"),
        ),
        // Between two requests of one transaction, so that it has not ended.
        (
            "s.get(1).onsuccess = () => {
                 log.push('a');
                 Promise.reject(1);
                 s.get(1).onsuccess = () => {
                     log.push('b');
                     s.get(1).onsuccess = () => log.push('c');
                 };
             };",
            format!("a,b,{refused},c"),
        ),
    ] {
        with_vm(|vm| {
            open_seeded(vm);
            vm.eval(&format!("{WRITE_FROM_A_REJECTION}{script}"))
                .unwrap();
            assert_eq!(eval_string(vm, "log.join(',')"), expected, "{script}");
            assert_eq!(stored(vm), "10", "{script}");
        });
    }
}

/// `commit()` was called before the failed request's event, so the failure aborts the transaction (IndexedDB §5.6 step 5.3). A
/// listener cannot keep it, not at once and not in a microtask. The transaction's error is the failure's; the request's is a new
/// `AbortError` (§5.5 step 6.3).
#[test]
fn a_failure_while_committing_aborts_though_the_event_is_cancelled() {
    for cancel in [
        "e.preventDefault(); log.push('cancel');",
        "Promise.resolve().then(() => { e.preventDefault(); log.push('cancel'); });",
    ] {
        with_vm(|vm| {
            open_seeded(vm);
            vm.eval(&format!(
                "const t = db.transaction('s', 'readwrite'), s = t.objectStore('s');
                 t.onabort = () => log.push('abort ' + t.error.name);
                 t.oncomplete = () => log.push('complete');
                 s.put(11, 1);
                 s.add(22, 1).onerror = (e) => {{ log.push(e.target.error.name); {cancel} }};
                 t.commit();"
            ))
            .unwrap();
            assert_eq!(
                eval_string(vm, "log.join(',')"),
                "AbortError,cancel,abort ConstraintError",
                "{cancel}"
            );
            assert_eq!(stored(vm), "10", "{cancel}");
        });
    }
}

/// Three connections; the first to hear `versionchange` closes the other two and drops them, and a collection follows. They get no
/// event (IndexedDB §5.1 step 10.2 NOTE), and their ids are not used after they are gone.
fn versionchange_closes_the_others(close: &str) {
    with_vm(|vm| {
        vm.eval(&format!(
            "globalThis.log = [];
             globalThis.conns = [];
             const closeOthers = (me) => {{
                 for (const c of conns) if (c !== me) c.close();
                 conns = [];
                 for (let i = 0; i < 2000; i++) ({{ i }});
             }};
             const add = () => {{
                 indexedDB.open('vc', 1).onsuccess = (e) => {{
                     const c = e.target.result;
                     // Names only the event: a handler that names `c` would keep `c` alive.
                     c.onversionchange = (e) => {{ const me = e.target; log.push('vc'); {close} }};
                     conns.push(c);
                     if (conns.length < 3) add();
                 }};
             }};
             add();"
        ))
        .unwrap();
        assert!(eval_bool(vm, "conns.length === 3"), "control");
        assert_eq!(vm.inner.idb_database_states.len(), 3, "control");
        arm_gc_at_alloc(vm, 50);
        assert!(!armed_gc_fired(vm, 50), "control: no collection yet");
        vm.inner.deliver_idb_versionchange("vc", 1, Some(2));
        assert!(armed_gc_fired(vm, 50), "control: a collection ran");
        assert_eq!(eval_string(vm, "log.join(',')"), "vc");
        vm.inner.collect_garbage();
        assert!(
            vm.inner.idb_database_states.len() <= 1,
            "control: nothing but the delivery kept the closed connections"
        );
    });
}

#[test]
fn a_connection_closed_by_an_earlier_versionchange_listener_gets_no_event() {
    versionchange_closes_the_others("closeOthers(me);");
}

#[test]
fn a_connection_closed_in_a_microtask_of_an_earlier_versionchange_listener_gets_no_event() {
    versionchange_closes_the_others("Promise.resolve().then(() => closeOthers(me));");
}

/// What a callback returns or throws is kept while its microtasks run, though nothing else refers to it.
#[test]
fn the_result_of_a_callback_survives_a_collection_in_its_microtasks() {
    with_vm(|vm| {
        for (body, throws) in [("return { tag: 7 };", false), ("throw { tag: 7 };", true)] {
            let f = signal_id(
                vm,
                &format!(
                    "(() => {{
                         Promise.resolve().then(() => {{
                             try {{ throw 0; }} catch (e) {{}} // the register of the exception
                             for (let i = 0; i < 2000; i++) ({{ i }});
                         }});
                         {body}
                     }})"
                ),
            );
            arm_gc_at_alloc(vm, 50);
            assert!(!armed_gc_fired(vm, 50), "control: no collection yet");
            let value = match vm
                .inner
                .invoke_callback(f, JsValue::Undefined, &[], |_, v| Ok(v))
            {
                Ok(v) if !throws => v,
                Err(VmError {
                    kind: VmErrorKind::ThrowValue(v),
                    ..
                }) if throws => v,
                other => panic!("unexpected {other:?}"),
            };
            assert!(armed_gc_fired(vm, 50), "control: a collection ran");
            vm.set_global("result", value);
            assert!(eval_bool(vm, "result.tag === 7"));
        }
    });
}

#[test]
fn deferred_post_does_not_split_request_and_complete() {
    with_vm(|vm| {
        open_seeded(vm);
        vm.eval(
            "globalThis.phase=0;
            onmessage=()=>{ phase=3; };
            const tx=db.transaction('s');
            tx.objectStore('s').get(1).onsuccess=()=>{
                phase=1;
                postMessage(0,'*');
            };
            tx.oncomplete=()=>{ if (phase===1) phase=2; };",
        )
        .unwrap();
        assert_eq!(vm.get_global("phase"), Some(JsValue::Number(2.0)));
        vm.inner.settle_tasks_and_reactions();
        assert_eq!(vm.get_global("phase"), Some(JsValue::Number(3.0)));
    });
}

#[test]
fn commit_on_inactive_transaction_throws_invalid_state() {
    with_vm(|vm| {
        // §4.10 commit() step 1: the transaction must be active.  The second
        // open's `success` task is queued before `tx` exists, so it runs while
        // the put is outstanding and after the checkpoint that set `tx`
        // inactive.  `complete` is logged to tell inactive from finished,
        // which throws the same exception.
        vm.eval(
            "globalThis.__log = [];
             const open = indexedDB.open('db_commit_inactive', 1);
             open.onupgradeneeded = (e) => { e.target.result.createObjectStore('s'); };
             open.onsuccess = (e) => {
                 const db = e.target.result;
                 let tx;
                 indexedDB.open('db_commit_inactive', 1).onsuccess = () => {
                     try { tx.commit(); __log.push('no throw'); }
                     catch (err) { __log.push(err.name); }
                 };
                 tx = db.transaction(['s'], 'readwrite');
                 tx.oncomplete = () => { __log.push('complete'); };
                 tx.objectStore('s').put('a', 1);
             };",
        )
        .unwrap();
        assert_eq!(
            eval_string(vm, "__log.join(',')"),
            "InvalidStateError,complete"
        );
    });
}

#[test]
fn object_listener_getter_errors_run_the_callback_checkpoint() {
    for (body, reports) in [
        ("throw new Error('x');", 1),
        ("return 1;", 1),
        (
            "return function() { if (this === obj) log.push('call'); };",
            0,
        ),
    ] {
        with_vm(|vm| {
            open_seeded(vm);
            let ((), count) = count_reports(|| {
                vm.eval(&format!(
                    "const r = db.transaction('s').objectStore('s').get(1);
                     const obj = {{get handleEvent() {{
                         log.push('get');
                         Promise.resolve().then(() => log.push('microtask'));
                         {body}
                     }}}};
                     r.addEventListener('success', obj);
                     r.addEventListener('success', () => log.push('second'));"
                ))
                .unwrap();
            });
            let expected = if reports == 0 {
                "get,call,microtask,second"
            } else {
                "get,microtask,second"
            };
            assert_eq!(eval_string(vm, "log.join(',')"), expected, "{body}");
            assert_eq!(count, reports, "{body}");
        });
    }
}
