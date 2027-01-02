//! What follows a dispatch, by its outcome (DOM §2.9 step 13): the report of an
//! unhandled rejection (HTML §8.1.4.7) and the transaction of a failed request
//! (IndexedDB §5.10). The other readers of the outcome have their cells in
//! `tests_dispatch_event`, `tests_form_submit` and `tests_html_form_proto`.

#![cfg(feature = "engine")]

use super::tests_indexeddb_common::{eval_string, with_vm};
use super::Vm;

/// `reason(name)` writes `name` into `reported` when it is formatted for the report.
const REASON: &str = "globalThis.reported = [];
    globalThis.reason = name => ({ name, toString() { reported.push(name); return name; } });";

#[test]
fn a_rejection_is_reported_unless_its_event_is_canceled() {
    with_vm(|vm| {
        vm.eval(REASON).unwrap();
        vm.eval(
            "globalThis.seen = [];
             window.addEventListener('unhandledrejection', e => {
                 seen.push(e.reason.name);
                 if (e.reason.name === 'canceled') e.preventDefault();
             });
             Promise.reject(reason('canceled'));
             Promise.reject(reason('let through'));",
        )
        .unwrap();
        assert_eq!(eval_string(vm, "seen.join()"), "canceled,let through");
        assert_eq!(eval_string(vm, "reported.join()"), "let through");
    });
}

#[test]
fn a_rejection_without_an_event_target_is_reported() {
    let mut vm = Vm::new();
    assert!(vm.host_data().is_none(), "nothing can be dispatched");
    vm.eval(REASON).unwrap();
    vm.eval("Promise.reject(reason('no target'));").unwrap();
    assert_eq!(eval_string(&mut vm, "reported.join()"), "no target");
}

#[test]
fn a_failed_request_aborts_its_transaction_by_the_outcome_and_the_exception() {
    for (listener, end) in [
        ("", "abort"),
        ("failed.onerror = () => {};", "abort"),
        ("failed.onerror = e => e.preventDefault();", "complete"),
        ("failed.onerror = () => { throw 1; };", "abort"),
        (
            "failed.onerror = e => { e.preventDefault(); throw 1; };",
            "abort",
        ),
    ] {
        with_vm(|vm| {
            vm.eval(&format!(
                "globalThis.ends = [];
                 const open = indexedDB.open('outcome', 1);
                 open.onupgradeneeded = () => open.result.createObjectStore('s');
                 open.onsuccess = () => {{
                     const tx = open.result.transaction(['s'], 'readwrite');
                     tx.oncomplete = tx.onabort = e => ends.push(e.type);
                     const store = tx.objectStore('s');
                     store.add('first', 1);
                     const failed = store.add('same key', 1);
                     {listener}
                 }};"
            ))
            .unwrap();
            assert_eq!(eval_string(vm, "ends.join()"), end, "{listener}");
        });
    }
}
