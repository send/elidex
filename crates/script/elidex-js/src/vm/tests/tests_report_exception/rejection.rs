//! HTML §8.1.6.4 *HostPromiseRejectionTracker* step 2: a rejection made while a
//! script with muted errors is the active one, or with an exception of it, is
//! not reported.

use std::cell::Cell;

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::event_dispatch::{script_dispatch_event, DispatchEvent};
use elidex_script_session::{HostDriver, SessionCore};

use super::script::run;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;
use crate::vm::natives_promise_reaction::HANDLE_CALLS;
use crate::vm::test_helpers;
use crate::vm::value::{JsValue, NativeContext, VmError};
use crate::vm::Vm;

const LISTENERS: &str = "globalThis.log = []; \
     addEventListener('unhandledrejection', (e) => { \
         e.preventDefault(); log.push(String(e.reason)); }); \
     addEventListener('rejectionhandled', () => log.push('handled'));";

fn with_page(test: impl FnOnce(&mut Vm)) {
    test_helpers::with_page(|vm| {
        vm.eval(LISTENERS).unwrap();
        test(vm);
    });
}

fn log(vm: &mut Vm) -> String {
    let JsValue::String(text) = vm.eval("log.join()").unwrap() else {
        panic!("log is not a string");
    };
    vm.inner.strings.get_utf8(text)
}

/// Run `counts` in one script, then `other` in the other one, in both orders of
/// the two flags. The rejection belongs to the script of `counts`.
fn belongs_to_the_first(counts: &str, other: &str) {
    for muted in [true, false] {
        with_page(|vm| {
            run(vm, muted, counts).unwrap();
            run(vm, !muted, other).unwrap();
            assert_eq!(log(vm), if muted { "" } else { "x" }, "{counts} / {other}");
        });
    }
}

const BOOM: &str = "function boom() { throw 'x' }";

#[test]
fn a_rejection_made_by_a_muted_script_is_not_reported() {
    for source in [
        "(async () => { throw 'x' })()",
        "Promise.reject('x')",
        "Promise.resolve().then(() => { throw 'x' })",
        "new Promise(() => { throw 'x' })",
    ] {
        belongs_to_the_first(source, "0");
    }
}

#[test]
fn a_rejection_with_an_exception_has_the_script_of_the_exception() {
    for (counts, other) in [
        // Through a built-in function.
        (BOOM, "Promise.resolve().finally(boom)"),
        (BOOM, "Promise.resolve().then(boom.bind())"),
        (
            BOOM,
            "Promise.resolve().then(Function.prototype.call.bind(boom))",
        ),
        // From a function of the other script.
        (BOOM, "Promise.resolve().then(() => boom())"),
        (BOOM, "class P extends Promise {} P.resolve().then(boom)"),
        (
            BOOM,
            "Promise.all({ [Symbol.iterator]() { return { next() { boom() } } } })",
        ),
        (BOOM, "Promise.try(boom)"),
        (BOOM, "class P extends Promise {} P.try(boom)"),
        // The getter runs in a handler of the other script.
        (
            "var o = { get then() { throw 'x' } }",
            "Promise.resolve().then(() => o)",
        ),
        ("async function f() { throw 'x' }", "f()"),
        ("async function f() { await 0; throw 'x' }", "f()"),
        ("async function f(p) { await p }", "f(Promise.reject('x'))"),
        // The `return` of the iterator throws, or its promise is rejected.
        (
            BOOM,
            "var it = { [Symbol.asyncIterator]() { return this }, \
                 next() { return { value: 1, done: false } }, return() { throw 'other' } }; \
             (async () => { for await (const v of it) boom() })()",
        ),
        (
            BOOM,
            "var it = { [Symbol.asyncIterator]() { return this }, \
                 next() { return { value: 1, done: false } }, \
                 return() { return Promise.reject('other') } }; \
             (async () => { for await (const v of it) boom() })()",
        ),
        // The active script is that of the function which runs.
        ("function f() { Promise.reject('x') }", "f()"),
    ] {
        belongs_to_the_first(counts, other);
    }
    // Control: `throw e` makes a new exception.
    for muted in [true, false] {
        with_page(|vm| {
            run(vm, !muted, BOOM).unwrap();
            let source = "Promise.resolve().then(() => { try { boom() } catch (e) { throw e } })";
            run(vm, muted, source).unwrap();
            assert_eq!(log(vm), if muted { "" } else { "x" });
        });
    }
}

/// HTML *HostMakeJobCallback* keeps the script for a callback that has no frame
/// of its own: a built-in function, and a class constructor, which is refused
/// before it has one.
#[test]
fn a_callback_without_a_frame_fails_with_the_script_that_registered_it() {
    for source in [
        "Promise.resolve().then(Function.prototype.toString)",
        "Promise.resolve({ then: Function.prototype.toString })",
        "Promise.resolve().then(K)",
        "Promise.resolve({ then: K })",
    ] {
        for muted in [true, false] {
            with_page(|vm| {
                // The class is one of the other script.
                run(vm, !muted, "var K = class {}").unwrap();
                run(vm, muted, source).unwrap();
                let log = log(vm);
                assert_eq!(log.is_empty(), muted, "{source}: {log}");
                assert!(muted || log.starts_with("TypeError"), "{source}: {log}");
            });
        }
    }
}

/// No page function runs in the job, and none is kept for it.
#[test]
fn a_rejection_passed_on_without_a_handler_is_reported() {
    for muted in [true, false] {
        with_page(|vm| {
            run(vm, muted, "Promise.reject('x').then(() => {})").unwrap();
            assert_eq!(log(vm), "x");
        });
    }
}

/// The capability of a constructor of the page: a page function as its reject
/// function is called with the value; a built-in resolve function fulfills.
#[test]
fn a_reject_function_that_is_not_built_in_is_called_with_the_value() {
    for reject in ["(e) => { globalThis.got = e }", "resolve"] {
        with_page(|vm| {
            let setup = format!(
                "{BOOM} \
                 function C(executor) {{ \
                     let resolve; \
                     const p = new Promise((r) => {{ resolve = r }}); \
                     p.then((v) => {{ globalThis.got = v }}); \
                     executor(() => {{}}, {reject}); }} \
                 var p = Promise.resolve(); \
                 p.constructor = {{ [Symbol.species]: C }}; \
                 p.then(boom)"
            );
            run(vm, false, &setup).unwrap();
            assert_eq!(vm.eval("got === 'x'").unwrap(), JsValue::Boolean(true));
            assert_eq!(log(vm), "");
        });
    }
}

thread_local! {
    static JOB_SCRIPTS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

/// Count the calls, and those with an active script.
#[allow(clippy::unnecessary_wraps)] // `NativeFn`
fn probe(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let active = u32::from(ctx.vm.active_script().is_some());
    JOB_SCRIPTS.with(|seen| {
        let (calls, with_script) = seen.get();
        seen.set((calls + 1, with_script + active));
    });
    Ok(JsValue::Undefined)
}

/// The script kept for a handler is there for the call of the handler only.
#[test]
fn the_script_of_a_job_ends_with_the_call_of_its_callback() {
    // `then` of the object that the built-in handler returns, and the reject
    // function of a capability after a built-in handler failed.
    for source in [
        "Promise.resolve({ then: probe }).valueOf; \
         Promise.resolve().then(Object.bind(null, { then: probe }))",
        "function C(executor) { executor(probe, probe) } \
         var p = Promise.resolve(); p.constructor = { [Symbol.species]: C }; \
         p.then(Function.prototype.toString)",
    ] {
        with_page(|vm| {
            let native = vm.inner.create_native_function("probe", probe);
            vm.set_global("probe", JsValue::Object(native));
            JOB_SCRIPTS.with(|seen| seen.set((0, 0)));
            run(vm, true, source).unwrap();
            let (calls, with_script) = JOB_SCRIPTS.with(Cell::get);
            // The first source registers one `probe` itself: the control.
            let control = u32::from(source.starts_with("Promise"));
            assert_eq!((calls, with_script), (1 + control, control), "{source}");
        });
    }
}

#[test]
fn a_promise_handled_by_a_muted_script_is_not_reported_as_handled() {
    for (scripts, expected) in [
        (&[false][..], "x,handled"),
        (&[true], "x"),
        // It is handled when the second script comes.
        (&[true, false], "x"),
    ] {
        with_page(|vm| {
            run(vm, false, "var p = Promise.reject('x')").unwrap();
            for muted in scripts {
                run(vm, *muted, "p.catch(() => {})").unwrap();
            }
            assert_eq!(log(vm), expected, "{scripts:?}");
        });
    }
}

/// ECMA-262 *Await* step 7: *PerformPromiseThen* runs while the async function
/// is the running execution context, so its script handles the promise.
#[test]
fn an_await_handles_the_promise_with_the_script_of_the_async_function() {
    for muted in [true, false] {
        with_page(|vm| {
            run(vm, false, "var p = Promise.reject('x')").unwrap();
            let define = "async function f() { try { await p } catch {} }";
            run(vm, muted, define).unwrap();
            run(vm, !muted, "f()").unwrap();
            let expected = if muted { "x" } else { "x,handled" };
            assert_eq!(log(vm), expected, "{muted}");
        });
    }
}

/// An async function resolves its promise as its own script, in the first run of
/// the body and in the continuation of an `await`.
#[test]
fn an_async_function_resolves_its_promise_with_its_own_script() {
    for start in ["", "await 0; "] {
        for muted in [true, false] {
            with_page(|vm| {
                let define = format!(
                    "async function f() {{ \
                     {start}return {{ then: Function.prototype.toString }} }}"
                );
                run(vm, muted, &define).unwrap();
                run(vm, !muted, "f()").unwrap();
                let log = log(vm);
                assert_eq!(log.is_empty(), muted, "{start}: {log}");
                assert!(muted || log.starts_with("TypeError"), "{start}: {log}");
            });
        }
    }
}

/// The body is over when its value resolves the promise: a `then` getter that
/// throws rejects the promise, and no `catch` or `finally` of the body runs.
#[test]
fn a_then_getter_that_throws_does_not_enter_the_async_function() {
    for start in ["", "await 0; "] {
        for (finally, expected) in [
            ("", "then,x"),
            ("finally { steps.push('finally') }", "finally,then,x"),
        ] {
            with_page(|vm| {
                let source = format!(
                    "var steps = []; \
                     var value = {{ get then() {{ steps.push('then'); throw 'x' }} }}; \
                     async function f() {{ \
                         try {{ {start}return value }} \
                         catch {{ steps.push('catch') }} {finally} }} \
                     f().catch((e) => steps.push(e))"
                );
                run(vm, false, &source).unwrap();
                let holds = vm.eval(&format!("steps.join() === '{expected}'"));
                assert_eq!(holds.unwrap(), JsValue::Boolean(true), "{start}{finally}");
            });
        }
    }
}

/// ECMA-262 *PerformPromiseThen* 11.3: only a rejected promise that nothing has
/// handled.
#[test]
fn the_tracker_is_told_once_that_a_rejected_promise_is_handled() {
    for (source, calls) in [
        (
            "var r; new Promise((_, f) => r = f).catch(() => {}); r()",
            0,
        ),
        ("Promise.resolve().then(() => {})", 0),
        (
            "var p = Promise.reject(); p.catch(() => {}); p.catch(() => {})",
            1,
        ),
    ] {
        with_page(|vm| {
            HANDLE_CALLS.with(|seen| seen.set(0));
            run(vm, false, source).unwrap();
            assert_eq!(HANDLE_CALLS.with(Cell::get), calls, "{source}");
        });
    }
}

/// The code of an event handler content attribute belongs to no script, so the
/// active one is that of the code which dispatches.
#[test]
fn attribute_code_has_the_script_that_dispatches() {
    for (dispatcher, expected) in [(None, "x"), (Some(true), ""), (Some(false), "x")] {
        let mut engine = ElidexJsEngine::new();
        let mut session = SessionCore::new();
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let el = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(doc, el));
        with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
            let wrapper = engine.vm().inner.create_element_wrapper(el);
            engine.vm().set_global("el", JsValue::Object(wrapper));
            engine.vm().eval(LISTENERS).unwrap();
            let setup = "el.setAttribute('onclick', 'Promise.reject(\"x\")')";
            run(engine.vm(), true, setup).unwrap();
            if let Some(muted) = dispatcher {
                run(engine.vm(), muted, "el.dispatchEvent(new Event('click'))").unwrap();
            } else {
                let mut event = DispatchEvent::new("click", el);
                let active = engine.active_document();
                script_dispatch_event(engine, &mut event, ctx, active);
                engine.vm().eval("0").unwrap();
            }
            assert_eq!(log(engine.vm()), expected, "{dispatcher:?}");
        });
    }
}
