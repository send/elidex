//! An event that the VM sends outside a native has no reference but the dispatch: it
//! lives until the last listener has run (DOM §2.9). And what an ExtendableEvent takes
//! during its dispatch and after it (Service Workers §4.4.1 and §4.6.7).
//!
//! The entries of the shell and of `dispatchEvent` have their cells in
//! `host/event_target_dispatch/tests/scope.rs`.

#![cfg(feature = "engine")]

use std::time::Duration;

use super::super::host::service_worker::event::{
    create_extendable_event, create_fetch_event, dispatch_event_at_sw_scope,
};
use super::super::value::{JsValue, ObjectId};
use super::super::Vm;
use super::helpers::collect_before_every_allocation;
use super::tests_indexeddb_common::{eval_string, with_vm};
use super::tests_worker::{with_service_worker_vm, with_worker_vm, WORKER_URL};
use super::tests_worker_parent::{pump_until, with_main_vm};

/// Evaluates `before`, gives `target` a listener for `ty` that allocates and one that
/// reads the event, and evaluates `after`, with a collection before every allocation.
fn listen(vm: &mut Vm, before: &str, target: &str, ty: &str, after: &str) {
    collect_before_every_allocation(vm);
    vm.eval(&format!(
        "globalThis.log = [];
         {before}
         {target}.addEventListener('{ty}', () => {{ globalThis.made = {{}}; }});
         {target}.addEventListener('{ty}', e => {{ log.push(e.type); }});
         {after}"
    ))
    .unwrap();
}

#[test]
fn an_event_from_a_task_of_the_page_lives_until_the_last_listener() {
    for (before, target, ty, after) in [
        ("", "window", "unhandledrejection", "Promise.reject(1);"),
        ("", "window", "message", "window.postMessage('x', '*');"),
        (
            "",
            "document",
            "selectionchange",
            "window.getSelection().collapse(document.body, 0);",
        ),
        (
            "const request = indexedDB.open('lifetime', 1);",
            "request",
            "success",
            "",
        ),
    ] {
        with_vm(|vm| {
            listen(vm, before, target, ty, after);
            assert_eq!(eval_string(vm, "log.join()"), ty);
        });
    }
}

#[test]
fn a_message_to_a_worker_lives_until_the_last_listener() {
    with_worker_vm("", WORKER_URL, true, |vm| {
        listen(vm, "", "self", "message", "");
        vm.inner.dispatch_worker_message("1", "");
        assert_eq!(eval_string(vm, "log.join()"), "message");
    });
}

#[test]
fn an_error_of_a_worker_lives_until_the_last_listener() {
    with_main_vm(|vm| {
        listen(
            vm,
            "const worker = new Worker(\"data:text/javascript,throw new Error('boom')\");",
            "worker",
            "error",
            "",
        );
        assert!(pump_until(vm, "log.length > 0", Duration::from_secs(5)));
        assert_eq!(eval_string(vm, "log.join()"), "error");
    });
}

#[test]
fn an_event_at_a_service_worker_lives_until_the_last_listener() {
    with_service_worker_vm(|vm| {
        listen(vm, "", "self", "install", "");
        let event = create_extendable_event(&mut vm.inner, "install");
        assert!(dispatch_event_at_sw_scope(&mut vm.inner, event).is_ok());
        assert_eq!(eval_string(vm, "log.join()"), "install");
    });
}

/// Whether `respondWith` was taken, and the number of promises of `waitUntil`.
fn taken(vm: &Vm, event: ObjectId) -> (bool, usize) {
    let fetch = &vm.inner.fetch_event_states[&event];
    let extendable = &vm.inner.extendable_event_states[&event];
    (fetch.responded, extendable.lifetime_promises.len())
}

#[test]
fn a_fetch_event_takes_promises_only_during_its_dispatch() {
    const REFUSED: &str = "InvalidStateError,InvalidStateError";
    with_service_worker_vm(|vm| {
        vm.eval(
            "globalThis.attempt = f => { try { f(); return 'taken'; } catch (e) { return e.name; } };
             globalThis.ask = e => [
                 attempt(() => e.waitUntil(Promise.resolve())),
                 attempt(() => e.respondWith(Promise.resolve(new Response('x'))))].join();
             globalThis.during = '';
             addEventListener('fetch', e => {
                 globalThis.last = e;
                 during = e.clientId === 'asks' ? ask(e) : 'nothing asked';
             });",
        )
        .unwrap();
        for (client, during, state) in [
            ("asks", "taken,taken", (true, 1)),
            ("does not", "nothing asked", (false, 0)),
        ] {
            let request = vm.eval("new Request('https://example.com/')").unwrap();
            let JsValue::Object(request_id) = request else {
                panic!("a Request is an object")
            };
            // The loop of the worker holds both until the response is there.
            let depth = vm.inner.stack.len();
            vm.inner.stack.push(request);
            let event = create_fetch_event(&mut vm.inner, request_id, client, "");
            vm.inner.stack.push(JsValue::Object(event));
            assert!(dispatch_event_at_sw_scope(&mut vm.inner, event).is_ok());
            assert_eq!(eval_string(vm, "during"), during);
            assert_eq!(taken(vm, event), state);

            assert_eq!(eval_string(vm, "ask(last)"), REFUSED, "{client}");
            assert_eq!(taken(vm, event), state, "{client}");
            vm.inner.stack.truncate(depth);
        }
    });
}
