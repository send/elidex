//! Web IDL §3.7.7 Operations: an operation called with a null or undefined
//! `this` acts on the realm's global object.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::Vm;
use super::assert_eval_string;
use super::tests_worker::{with_service_worker_vm, with_worker_vm, WORKER_URL};

fn with_window(f: impl FnOnce(&mut Vm)) {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new();
    // SAFETY: `session` and `dom` outlive the bind, which `unbind` ends.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    f(&mut vm);
    vm.unbind();
}

/// Run `check` in a window, a dedicated worker and a service worker.
fn in_each_global(check: impl Fn(&mut Vm)) {
    with_window(&check);
    with_worker_vm("", WORKER_URL, true, &check);
    with_service_worker_vm(&check);
}

/// Adds a listener, dispatches, removes it and dispatches again, through `add`,
/// `dispatch` and `remove` as the three calls are spelled. The listener's
/// `this`, the target and the return value of a canceled event are recorded.
fn round_trip(add: &str, dispatch: &str, remove: &str) -> String {
    format!(
        "{{ const log = [];
            const f = function (e) {{
                log.push(this === globalThis && e.target === globalThis);
                e.preventDefault();
            }};
            const fire = () => {{
                const event = new Event('x', {{ cancelable: true }});
                log.push({dispatch});
            }};
            {add}; fire(); {remove}; fire();
            log.join() }}"
    )
}

const RAN_ONCE: &str = "true,false,true";

#[test]
fn bare_listener_calls_act_on_the_global_object() {
    in_each_global(|vm| {
        for (add, dispatch, remove) in [
            (
                "addEventListener('x', f)",
                "dispatchEvent(event)",
                "removeEventListener('x', f)",
            ),
            (
                "(0, addEventListener)('x', f)",
                "(0, dispatchEvent)(event)",
                "(0, removeEventListener)('x', f)",
            ),
            (
                "EventTarget.prototype.addEventListener.call(null, 'x', f)",
                "EventTarget.prototype.dispatchEvent.call(null, event)",
                "EventTarget.prototype.removeEventListener.call(null, 'x', f)",
            ),
            (
                "(function () { 'use strict'; addEventListener('x', f); })()",
                "(function () { 'use strict'; return dispatchEvent(event); })()",
                "(function () { 'use strict'; removeEventListener('x', f); })()",
            ),
        ] {
            assert_eval_string(vm, &round_trip(add, dispatch, remove), RAN_ONCE);
        }
    });
}

/// A bare call and one on the global object name the same listener.
#[test]
fn a_bare_call_and_a_qualified_call_share_the_listener() {
    in_each_global(|vm| {
        for (add, dispatch, remove) in [
            (
                "addEventListener('x', f); globalThis.addEventListener('x', f)",
                "dispatchEvent(event)",
                "globalThis.removeEventListener('x', f)",
            ),
            (
                "globalThis.addEventListener('x', f)",
                "globalThis.dispatchEvent(event)",
                "removeEventListener('x', f)",
            ),
        ] {
            assert_eval_string(vm, &round_trip(add, dispatch, remove), RAN_ONCE);
        }
    });
}

/// Only null and undefined stand for the global object.
#[test]
fn another_receiver_does_not_reach_the_global_object() {
    in_each_global(|vm| {
        for receiver in ["{}", "1", "''", "false"] {
            assert_eval_string(
                vm,
                &round_trip(
                    &format!("EventTarget.prototype.addEventListener.call({receiver}, 'x', f)"),
                    "dispatchEvent(event)",
                    "0",
                ),
                "true,true",
            );
        }
    });
}

/// After `unbind` there is no Window entity, and a bare call does nothing, as
/// one on the global object does.
#[test]
fn a_bare_call_after_unbind_does_nothing() {
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new();
    // SAFETY: `session` and `dom` outlive the bind, which `unbind` ends.
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    vm.eval("globalThis.event = new Event('x')").unwrap();
    vm.unbind();
    for call in [
        "[addEventListener('x', () => {}), removeEventListener('x', () => {}), \
          dispatchEvent(event)].join()",
        "[window.addEventListener('x', () => {}), window.removeEventListener('x', () => {}), \
          window.dispatchEvent(event)].join()",
    ] {
        assert_eval_string(&mut vm, call, ",,true");
    }
}

/// The other operations of the globals answer a bare call as a qualified one.
#[test]
fn other_operations_run_without_a_receiver() {
    with_window(|vm| {
        assert_eval_string(
            vm,
            "{ scrollTo(0, 0); scroll(0, 0); scrollBy(0, 0); focus(); postMessage('m', '*');
               clearTimeout(setTimeout(() => {}, 1)); clearInterval(setInterval(() => {}, 1));
               queueMicrotask(() => {});
               [getSelection() === window.getSelection(),
                matchMedia('(min-width: 1px)').matches,
                structuredClone(1)].join() }",
            "true,true,1",
        );
    });
}
