//! PR3 C10: `PromiseRejectionEvent` direct dispatch tests.
//!
//! Verifies that an unhandled Promise rejection drained via the
//! microtask checkpoint surfaces as an `unhandledrejection` event on
//! the `window` global, with `.promise` and `.reason` populated, and
//! that calling `preventDefault()` suppresses the stderr fallback.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// Convenience wrapper: create a document root + bind — every test
/// here starts from the same two-liner.
///
/// # Safety
///
/// Inherits the contract of [`bind_vm`] (which this wraps): `session`
/// / `dom` must stay live and non-aliased until [`Vm::unbind`] — the
/// wrapper cannot enforce those lifetimes, so it is itself `unsafe`
/// to call.
#[allow(unsafe_code)]
unsafe fn bound_vm(vm: &mut Vm, session: &mut SessionCore, dom: &mut EcsDom) {
    let doc = dom.create_document_root();
    // SAFETY: forwarded from the caller — `bind_vm`'s contract is
    // identical to our own.
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
}

#[test]
fn unhandled_rejection_fires_event_with_promise_and_reason() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    // Register an unhandledrejection listener that snapshots the
    // event's `.promise` / `.reason` into globals.  Then trigger an
    // unhandled rejection.  The microtask checkpoint runs at the
    // end of `eval`, drains pending_rejections, and dispatches.
    vm.eval(
        "globalThis.captured = null;
         globalThis.captured_reason = null;
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.captured = e;
             globalThis.captured_reason = e.reason;
         });
         Promise.reject(new Error('boom'));",
    )
    .unwrap();

    // The listener must have fired during eval's terminal microtask
    // drain.  `captured` should now be the event object, and
    // `captured_reason.message === 'boom'`.
    let evt = vm
        .get_global("captured")
        .expect("captured must be assigned by listener");
    assert!(
        matches!(evt, JsValue::Object(_)),
        "captured should be the event object, got {evt:?}"
    );

    // Read .reason.message via JS.
    let msg = vm
        .eval("captured_reason.message")
        .expect("reason.message must read");
    let JsValue::String(sid) = msg else {
        panic!("expected String, got {msg:?}");
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "boom");

    vm.unbind();
}

#[test]
fn prevent_default_suppresses_stderr_fallback() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    // Registering a listener that calls preventDefault flips the
    // event's default_prevented flag — the warn fallback path is
    // then bypassed.  We can't capture stderr easily in a unit
    // test; instead verify the listener was invoked AND saw a
    // cancelable event.
    vm.eval(
        "globalThis.was_cancelable = false;
         globalThis.was_called = false;
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.was_called = true;
             globalThis.was_cancelable = e.cancelable;
             e.preventDefault();
         });
         Promise.reject('rejected');",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("was_called").unwrap(),
        JsValue::Boolean(true),
        "listener must fire on unhandled rejection"
    );
    assert_eq!(
        vm.get_global("was_cancelable").unwrap(),
        JsValue::Boolean(true),
        "PromiseRejectionEvent must be cancelable"
    );

    vm.unbind();
}

#[test]
fn rejection_event_target_is_window() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.target_is_window = false;
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.target_is_window = (e.target === window);
         });
         Promise.reject(0);",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("target_is_window").unwrap(),
        JsValue::Boolean(true),
        "PromiseRejectionEvent.target must equal window"
    );

    vm.unbind();
}

#[test]
fn listeners_share_the_dispatched_event() {
    // DOM §2.9 passes the same event to every listener of one dispatch.
    with_logging_vm(|vm| {
        vm.eval(
            "window.addEventListener('unhandledrejection', e => { globalThis.first = e; });
                 window.addEventListener('unhandledrejection', e => log.push(first === e));
                 Promise.reject(1);",
        )
        .unwrap();
        assert_eq!(log(vm), "1,true");
    });
}

#[test]
fn a_message_cannot_overtake_a_deferred_notification() {
    with_logging_vm(|vm| {
        vm.eval(
            "let p;
             window.addEventListener('message', () => { Promise.reject(3); });
             window.addEventListener('unhandledrejection', e => {
                 if (e.reason === 1) { p = Promise.reject(2); window.postMessage(0, '*'); }
                 if (e.reason === 3) p.catch(() => {});
             });
             window.addEventListener('rejectionhandled', e => log.push('handled' + e.reason));
             Promise.reject(1);",
        )
        .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(log(vm), "1");
        assert_eq!(log(vm), "1,2,3");
        assert_eq!(log(vm), "1,2,3,handled2");
        vm.inner.collect_garbage();
        assert!(vm.inner.outstanding_rejections.is_empty());
    });
}

#[test]
fn a_rejection_chain_through_messages_yields_to_a_timer() {
    for hops in [1, 2] {
        with_logging_vm(|vm| {
            // Bound the chain so a regression fails instead of hanging the suite.
            vm.eval(&format!(
                "globalThis.calls = 0;
                 window.addEventListener('unhandledrejection', e => {{
                     if (++calls < 4) window.postMessage({hops}, '*');
                 }});
                 window.addEventListener('message', e => {{
                     if (e.data > 1) window.postMessage(e.data - 1, '*');
                     else Promise.reject(calls);
                 }});
                 setTimeout(() => log.push('tick'), 0);
                 Promise.reject(0);"
            ))
            .unwrap();
            assert_eq!(vm.get_global("calls"), Some(JsValue::Number(1.0)));
            vm.inner
                .drain_timers(std::time::Instant::now() + std::time::Duration::from_secs(1));
            if hops == 2 {
                assert_eq!(log(vm), "0,tick");
            }
            assert_eq!(log(vm), "0,tick,1");
        });
    }
}

#[test]
fn worker_message_after_a_notification_preserves_fifo() {
    use super::super::host::pending_tasks::PendingTask;
    use super::tests_worker::{with_worker_vm, WORKER_URL};
    with_worker_vm("", WORKER_URL, true, |vm| {
        let JsValue::Object(start) = vm
            .eval(
                "globalThis.log = [];
             self.addEventListener('message', () => { Promise.reject(3); });
             self.addEventListener('unhandledrejection', e => {
                 e.preventDefault();
                 log.push(e.reason);
                 if (e.reason === 1) Promise.reject(2);
             });
             () => { Promise.reject(1); }",
            )
            .unwrap()
        else {
            panic!("missing starter")
        };
        vm.inner.call(start, JsValue::Undefined, &[]).unwrap();
        vm.inner.drain_microtasks();
        // Model an inbound message behind the first notification. A worker's
        // own postMessage would target its parent.
        let empty = vm.inner.strings.intern("");
        let target_window_id = vm.inner.global_object;
        vm.inner.queue_task(PendingTask::PostMessage {
            target_origin: elidex_script_session::TargetOrigin::Any,
            target_window_id,
            data: JsValue::Undefined,
            origin_sid: empty,
            last_event_id_sid: empty,
            source_window_id: None,
        });
        vm.inner.pump_once();
        assert_eq!(log(vm), "1");
        assert_eq!(log(vm), "1,2,3");
    });
}

#[test]
fn prevent_default_propagates_across_listeners() {
    // After the per-listener-rebuild fix, prior listener's
    // preventDefault still has to be visible (via DispatchFlags)
    // to subsequent listeners on the same event.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.b_saw_default_prevented = null;
         window.addEventListener('unhandledrejection', function (e) {
             e.preventDefault();
         });
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.b_saw_default_prevented = e.defaultPrevented;
         });
         Promise.reject('cross-listener');",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("b_saw_default_prevented").unwrap(),
        JsValue::Boolean(true),
        "second listener must observe prior listener's preventDefault \
         via DispatchFlags carry-forward"
    );

    vm.unbind();
}

#[test]
fn stop_immediate_propagation_breaks_listener_loop() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.b_fired = false;
         window.addEventListener('unhandledrejection', function (e) {
             e.stopImmediatePropagation();
         });
         window.addEventListener('unhandledrejection', function () {
             globalThis.b_fired = true;
         });
         Promise.reject('stop-immediate');",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("b_fired").unwrap(),
        JsValue::Boolean(false),
        "stopImmediatePropagation in first listener must skip subsequent ones"
    );

    vm.unbind();
}

#[test]
fn once_listener_fires_only_for_first_rejection() {
    // Regression: dispatch_unhandled_rejection_event used to drop
    // the per-listener `once` flag (collected only ListenerIds),
    // so `{once: true}` listeners would re-fire on every subsequent
    // rejection.  Mirrors WHATWG DOM §2.9 inner invoke step 2.5: remove BEFORE
    // invoking.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.fire_count = 0;
         window.addEventListener(
             'unhandledrejection',
             function () { globalThis.fire_count += 1; },
             { once: true });
         Promise.reject('first');",
    )
    .unwrap();
    assert_eq!(
        vm.get_global("fire_count").unwrap(),
        JsValue::Number(1.0),
        "once listener fires on first rejection"
    );

    // Second rejection — the listener has been removed, so the
    // counter must NOT advance.
    vm.eval("Promise.reject('second');").unwrap();
    assert_eq!(
        vm.get_global("fire_count").unwrap(),
        JsValue::Number(1.0),
        "once listener must NOT re-fire after first invocation"
    );

    vm.unbind();
}

#[test]
fn passive_listener_cannot_prevent_default() {
    // Regression: dispatch_unhandled_rejection_event used to call
    // `create_event_object(..., passive: false)` unconditionally,
    // so `{passive: true}` listeners could still successfully
    // invoke `e.preventDefault()`.  Now the per-listener `passive`
    // flag threads through to the event obj's internal slot, where
    // `preventDefault` no-ops it.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    // Two listeners: A is passive and tries to preventDefault, B
    // observes whether the canceled flag actually flipped.
    vm.eval(
        "globalThis.b_saw_default_prevented = null;
         window.addEventListener(
             'unhandledrejection',
             function (e) { e.preventDefault(); },
             { passive: true });
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.b_saw_default_prevented = e.defaultPrevented;
         });
         Promise.reject('passive-test');",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("b_saw_default_prevented").unwrap(),
        JsValue::Boolean(false),
        "passive listener's preventDefault must be a silent no-op"
    );

    vm.unbind();
}

#[test]
fn pending_rejections_drained_after_dispatch() {
    // The list is empty once its promises have been handed to the task that
    // reports them.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.fired = false;
         window.addEventListener('unhandledrejection', function () {
             globalThis.fired = true;
         });
         (function () { Promise.reject('drain-test'); })();",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("fired").unwrap(),
        JsValue::Boolean(true),
        "listener must fire on unhandled rejection"
    );
    assert!(
        vm.inner.pending_rejections.is_empty(),
        "pending_rejections must be empty after the report"
    );

    vm.unbind();
}

#[test]
fn rejection_event_phase_is_at_target_and_current_target_is_window() {
    // Regression: `dispatch_unhandled_rejection_event` used to leave
    // the synthetic DispatchEvent's `phase` at `EventPhase::None` and
    // `current_target` at `None`.  JS observers saw `e.eventPhase ===
    // 0` even though the event was being dispatched at the window
    // target — diverging from regular dispatch (which threads
    // AT_TARGET via `script_dispatch_event_core`).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    vm.eval(
        "globalThis.observed_phase = -1;
         globalThis.current_is_window = false;
         globalThis.path_length = -1;
         globalThis.path_zero_is_window = false;
         window.addEventListener('unhandledrejection', function (e) {
             globalThis.observed_phase = e.eventPhase;
             globalThis.current_is_window = (e.currentTarget === window);
             var p = e.composedPath();
             globalThis.path_length = p.length;
             globalThis.path_zero_is_window = (p[0] === window);
         });
         (function () { Promise.reject('phase-test'); })();",
    )
    .unwrap();

    assert_eq!(
        vm.get_global("observed_phase").unwrap(),
        JsValue::Number(2.0),
        "PromiseRejectionEvent.eventPhase must be AT_TARGET (2), \
         not NONE (0) — synthetic event needs spec-consistent phase"
    );
    assert_eq!(
        vm.get_global("current_is_window").unwrap(),
        JsValue::Boolean(true),
        "PromiseRejectionEvent.currentTarget must equal window"
    );
    assert_eq!(
        vm.get_global("path_length").unwrap(),
        JsValue::Number(1.0),
        "composedPath() must contain [window] (length 1)"
    );
    assert_eq!(
        vm.get_global("path_zero_is_window").unwrap(),
        JsValue::Boolean(true),
        "composedPath()[0] must be the window wrapper"
    );

    vm.unbind();
}

#[test]
fn no_listener_silently_falls_back_no_panic() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }

    // No listener registered — eprintln fallback fires (we don't
    // assert on stderr here, just that the path doesn't panic).
    let res = vm.eval("Promise.reject('silent');");
    assert!(res.is_ok(), "rejection without listener must not panic");

    vm.unbind();
}

/// A `window` with a listener that logs the reasons, and a `log`.
fn with_logging_vm(f: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    #[allow(unsafe_code)]
    unsafe {
        bound_vm(&mut vm, &mut session, &mut dom);
    }
    vm.eval(
        "globalThis.log = [];
         window.addEventListener('unhandledrejection', (e) => {
             e.preventDefault();
             log.push(String(e.reason));
         });",
    )
    .unwrap();
    f(&mut vm);
    vm.unbind();
}

fn log(vm: &mut Vm) -> String {
    let JsValue::String(sid) = vm.eval("log.join(',')").unwrap() else {
        panic!("log is not a string");
    };
    vm.inner.strings.get_utf8(sid)
}

/// Each listener is a page callback with nothing running below it, so its microtasks run before the next listener (HTML
/// §8.1.4.4 clean up after running script). A rejection made during the report waits for the next turn.
#[test]
fn the_report_is_a_task_with_its_own_checkpoints() {
    with_logging_vm(|vm| {
        vm.eval(
            "window.addEventListener('unhandledrejection', (e) => {
                 Promise.resolve().then(() => log.push('micro'));
                 Promise.reject('second');
             }, { once: true });
             window.addEventListener('unhandledrejection', () => log.push('last'));
             window.addEventListener('message', (e) => log.push(e.data));
             Promise.reject('first');
             window.postMessage('message', '*');",
        )
        .unwrap();
        // `message` was queued by the script, `first` at the checkpoint after it.
        assert_eq!(log(vm), "message,first,micro,last");
        // `second` waited for the next turn, which the line above was.
        assert_eq!(log(vm), "message,first,micro,last,second,last");
    });
}

/// A listener that rejects a promise every time does not keep the turn from ending, wherever in the turn it does so: in the
/// listener, in a microtask of it, or in a custom-element reaction it causes. Each turn reports one more.
#[test]
fn a_listener_that_always_rejects_does_not_hang_the_turn() {
    for body in [
        "Promise.reject('again');",
        "Promise.resolve().then(() => { Promise.reject('again'); });",
        "(async () => { missing(); })();",
        "root.appendChild(document.createElement('x-again'));",
    ] {
        with_logging_vm(|vm| {
            vm.eval(&format!(
                "customElements.define('x-again', class extends HTMLElement {{
                     connectedCallback() {{ Promise.reject('again'); }}
                 }});
                 globalThis.root = document.createElement('div');
                 document.appendChild(root);
                 globalThis.calls = 0;
                 window.addEventListener('unhandledrejection', () => {{ if (++calls < 4) {{ {body} }} }});
                 Promise.reject('first');"
            ))
            .unwrap();
            // The next turn needs no new script input.
            for expected in [1.0, 2.0, 3.0] {
                assert_eq!(
                    vm.get_global("calls").unwrap(),
                    JsValue::Number(expected),
                    "{body}"
                );
                vm.inner.pump_once();
            }
        });
    }
}

/// A promise that gets a handler before the task runs is not reported (step 4.1.1).
#[test]
fn a_promise_handled_before_the_report_is_not_reported() {
    with_logging_vm(|vm| {
        vm.eval(
            "window.addEventListener('message', () => { p.catch(() => {}); });
             window.postMessage('x', '*');
             globalThis.p = Promise.reject('late');
             Promise.reject('other');",
        )
        .unwrap();
        assert_eq!(log(vm), "other");
    });
}

/// `then` without a rejection handler passes the rejection on: the derived promise is reported, if nothing handles it, and not
/// the one it came from (ECMA-262 PerformPromiseThen step 12).
#[test]
fn a_rejection_passed_on_by_then_is_reported_once_for_the_derived_promise() {
    for (chain, expected) in [
        ("p.then().catch(() => {});", ""),
        ("globalThis.q = p.then();", "derived"),
        ("globalThis.q = p.then(() => {});", "derived"),
        ("globalThis.q = p.finally(() => {});", "derived"),
    ] {
        with_logging_vm(|vm| {
            vm.eval(&format!(
                "globalThis.q = null;
                 window.addEventListener('unhandledrejection', (e) => {{
                     log.push(e.promise === p ? 'source' : e.promise === q ? 'derived' : 'other');
                 }});
                 window.addEventListener('message', () => {{ {chain} }}, {{ once: true }});
                 globalThis.p = Promise.reject(1);
                 window.postMessage('go', '*');"
            ))
            .unwrap();
            vm.eval("0").unwrap();
            let got = log(vm);
            let got: Vec<_> = got.split(',').filter(|entry| *entry != "1").collect();
            assert_eq!(got.join(","), expected, "{chain}");
        });
    }
}

/// A queued report outlives the bracket it was queued in, but not its document (HTML "destroy a document" step 5).
#[test]
#[allow(unsafe_code)]
fn a_queued_report_stays_with_its_document() {
    for destroy in [false, true] {
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        let (mut dom_a, mut dom_b) = (EcsDom::new(), EcsDom::new());
        let (root_a, root_b) = (dom_a.create_document_root(), dom_b.create_document_root());
        unsafe { bind_vm(&mut vm, &mut session, &mut dom_a, root_a) };
        let JsValue::Object(reject) = vm
            .eval("globalThis.got = []; (() => { Promise.reject('A'); })")
            .unwrap()
        else {
            panic!("not a function");
        };
        vm.inner.call(reject, JsValue::Undefined, &[]).unwrap();
        vm.inner.drain_microtasks();
        vm.inner.call(reject, JsValue::Undefined, &[]).unwrap();
        assert_eq!(vm.inner.pending_tasks.len(), 1, "control: one is queued");
        assert_eq!(vm.inner.pending_rejections.len(), 1, "control: one waits");
        if destroy {
            vm.teardown_document();
            unsafe { bind_vm(&mut vm, &mut session, &mut dom_b, root_b) };
        } else {
            vm.unbind();
            unsafe { bind_vm(&mut vm, &mut session, &mut dom_a, root_a) };
        }
        vm.eval("window.addEventListener('unhandledrejection', (e) => { e.preventDefault(); got.push(e.reason); });")
            .unwrap();
        assert_eq!(
            vm.eval("got.length").unwrap(),
            JsValue::Number(if destroy { 0.0 } else { 2.0 }),
            "destroy: {destroy}"
        );
        vm.unbind();
    }
}

/// Nothing refers to the promises but the list, then the queued task, then the report itself. Each step survives a collection.
#[test]
fn the_rejected_promises_survive_collections_until_they_are_reported() {
    with_logging_vm(|vm| {
        vm.eval(
            "globalThis.ok = [];
             window.addEventListener('unhandledrejection', (e) => {
                 for (let i = 0; i < 2000; i++) ({ i });
                 ok.push(e.promise instanceof Promise && e.reason.tag);
             });
             window.addEventListener('message', () => { for (let i = 0; i < 2000; i++) ({ i }); });
             window.postMessage('x', '*');
             for (let i = 1; i < 4; i++) Promise.reject({ tag: i });",
        )
        .unwrap();
        assert_eq!(
            vm.eval("ok.join(',') === '1,2,3'").unwrap(),
            JsValue::Boolean(true)
        );
    });
}

/// Every way a turn of an event loop ends runs the report, also when no other task is waiting: a timer, a custom-element
/// reaction (which runs after the tasks), and the pump of the worker and service-worker loops.
#[test]
fn every_turn_runs_the_report() {
    with_logging_vm(|vm| {
        vm.eval("setTimeout(() => { Promise.reject('timer'); }, 0);")
            .unwrap();
        let later = std::time::Instant::now() + std::time::Duration::from_secs(60);
        vm.inner.drain_timers(later);
        assert_eq!(log(vm), "timer");

        vm.eval(
            "customElements.define('x-reject', class extends HTMLElement {
                 connectedCallback() { Promise.reject('reaction'); }
             });
             globalThis.log = [];
             const root = document.createElement('div');
             document.appendChild(root);
             root.appendChild(document.createElement('x-reject'));",
        )
        .unwrap();
        assert!(vm.inner.pending_tasks.is_empty(), "left for a later turn");
        assert_eq!(log(vm), "reaction");

        let JsValue::Object(f) = vm
            .eval("globalThis.log = []; (() => { Promise.reject('pump'); })")
            .unwrap()
        else {
            panic!("not a function");
        };
        vm.inner.call(f, JsValue::Undefined, &[]).unwrap();
        vm.inner.drain_microtasks();
        assert_eq!(vm.inner.pending_tasks.len(), 1, "control: queued, not run");
        vm.inner.pump_once();
        assert_eq!(log(vm), "pump");
    });
}

#[test]
fn a_custom_race_callback_throw_rejects_only_the_discarded_child() {
    with_logging_vm(|vm| {
        vm.eval(
            "
            const input = Promise.resolve(1);
            let child;
            class Child extends Promise { constructor(e) { super(e); child = this } }
            input.constructor = { [Symbol.species]: Child };
            function C(e) { e(() => { throw 42 }, () => {}) }
            C.resolve = x => x;
            window.addEventListener('unhandledrejection', e => {
                log.push(e.promise === child ? 'child' : 'other');
            });
            Promise.race.call(C, [input]);
        ",
        )
        .unwrap();
        vm.eval("0").unwrap();
        assert_eq!(log(vm), "42,child");
    });
}

#[test]
fn late_catch_reports_once_on_window() {
    with_logging_vm(|vm| {
        vm.eval("document.addEventListener('unhandledrejection', () => log.push('document'));
                 window.addEventListener('unhandledrejection', e => {
                     log.push(e.isTrusted && !e.bubbles && e.cancelable && e instanceof PromiseRejectionEvent);
                     if (e.reason === 'during') e.promise.catch(() => {});
                 });
                 window.addEventListener('rejectionhandled', e => {
                     e.preventDefault();
                     log.push(e.target === window && e.promise === p && e.reason === reason &&
                              !e.cancelable && !e.defaultPrevented && e.isTrusted);
                 });
                 globalThis.reason = {};
                 globalThis.p = Promise.reject(reason);
                 Promise.reject('during');
                 let early = Promise.reject('early');
                 Promise.resolve().then(() => early.catch(() => {}));").unwrap();
        vm.inner.collect_garbage();
        vm.eval("p.catch(() => {}); p.catch(() => {}); log.push('sync');")
            .unwrap();
        assert_eq!(log(vm), "[object Object],true,during,true,sync,true");
    });
}

#[test]
fn late_notification_keeps_the_promise_alive_until_delivery() {
    with_logging_vm(|vm| {
        let JsValue::Object(handle) = vm
            .eval(
                "window.addEventListener('rejectionhandled', e => log.push(e.reason.tag));
             globalThis.p = Promise.reject({tag: 'late'});
             () => { p.catch(() => {}); p = null; }",
            )
            .unwrap()
        else {
            panic!("missing handler")
        };
        vm.inner.call(handle, JsValue::Undefined, &[]).unwrap();
        vm.inner.drain_microtasks();
        assert!(vm.inner.outstanding_rejections.is_empty());
        vm.inner.collect_garbage();
        vm.inner.pump_once();
        assert_eq!(log(vm), "[object Object],late");
    });
}

#[test]
fn worker_reports_and_handles_on_its_global() {
    use super::tests_worker::{with_worker_vm, WORKER_URL};
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval("globalThis.log = [];
                 self.addEventListener('unhandledrejection', e => {
                     e.preventDefault();
                     log.push(e.target === self && e.cancelable && e.promise === p);
                     if (e.reason === 1) Promise.reject(2);
                 });
                 self.addEventListener('rejectionhandled', e => log.push(e.target === self && e.reason === 1));
                 globalThis.p = Promise.reject(1);").unwrap();
        vm.inner.pump_once();
        vm.eval("log.push('sync'); p.catch(() => {});").unwrap();
        assert_eq!(log(vm), "true,false,sync,true");
    });
}
