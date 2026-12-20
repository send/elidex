//! An event handler content attribute's source at its first compile (HTML
//! §8.1.8.1 *get the current value of the event handler*), and the report of a
//! listener's error in the VM dispatch loop (DOM §2.9 *inner invoke* step
//! 2.13.1).
//!
//! The resource limit is neither a parse error (step 3.7) nor a value (step
//! 3.12): no step writes the handler's value, so the source stays and the next
//! read compiles it.

use super::super::super::test_helpers::entity_of;
use super::super::click_source;
use super::boundary::{dispatch_recorded_type, fixture};
use super::*;
use crate::tests_engine_common::with_bound_ctx;
use elidex_script_session::ScriptFailure;

/// `el` with `onclick` set to `source`, `ran` at 0.
fn with_handler(source: &str, body: impl FnOnce(&mut Vm)) {
    with_doc_vm(|vm| {
        vm.eval("globalThis.ran = 0; globalThis.el = document.createElement('div');")
            .unwrap();
        set_handler(vm, source);
        body(vm);
    });
}

fn set_handler(vm: &mut Vm, source: &str) {
    vm.eval(&format!("el.setAttribute('onclick', {source:?});"))
        .unwrap();
}

fn source_of(vm: &mut Vm) -> Option<String> {
    let el = vm.get_global("el").expect("the fixture sets `el`");
    let el = entity_of(vm, el);
    click_source(vm, el)
}

const DISPATCH: &str = "el.dispatchEvent(new Event('click')); ran";

fn dispatch(vm: &mut Vm) -> f64 {
    match vm.eval(DISPATCH).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected a number, got {other:?}"),
    }
}

/// The two checks a handler's compile performs inside `DISPATCH`: the
/// compiler's (after `eval`'s own) and the entry that evaluates the function
/// expression (before the handler's call, the last entry).
fn compile_failures() -> [InjectAt; 2] {
    let mut entries = 0;
    with_handler("ran++", |vm| {
        entries = dry_run(CheckKind::Entry(EntryKind::Call), || {
            assert_eq!(dispatch(vm), 1.0);
        });
    });
    assert!(entries >= 3, "eval, the function expression, the handler");
    [
        InjectAt::Compile(2),
        InjectAt::Entry(EntryKind::Call, entries - 1),
    ]
}

#[test]
fn rl_handler_compile_failure_in_vm_dispatch_keeps_the_source() {
    for at in compile_failures() {
        with_handler("ran++", |vm| {
            let (ran, reports) = count_reports(|| {
                let armed = inject(at);
                let ran = dispatch(vm);
                assert!(armed.fired(), "{at:?}");
                ran
            });
            assert_eq!(ran, 0.0, "{at:?}: the handler did not run");
            assert_eq!(reports, 1, "{at:?}: reported once");
            assert_eq!(source_of(vm).as_deref(), Some("ran++"), "{at:?}");

            assert_eq!(dispatch(vm), 1.0, "{at:?}: the next event runs it");
            assert_eq!(source_of(vm), None, "{at:?}: compiled");
        });
    }
}

/// The listeners after the handler still run.
#[test]
fn rl_handler_compile_failure_does_not_end_the_dispatch() {
    with_handler("ran += 10", |vm| {
        vm.eval("el.addEventListener('click', function () { ran += 1 });")
            .unwrap();
        let armed = inject(InjectAt::Compile(2));
        assert_eq!(dispatch(vm), 1.0);
        assert!(armed.fired());
    });
}

/// A new source replaces the old callable even when it cannot be compiled.
#[test]
fn rl_handler_compile_failure_does_not_run_the_previous_handler() {
    with_handler("ran += 10", |vm| {
        assert_eq!(dispatch(vm), 10.0);
        set_handler(vm, "ran += 1");
        {
            let armed = inject(InjectAt::Compile(2));
            assert_eq!(dispatch(vm), 10.0, "neither handler ran");
            assert!(armed.fired());
        }
        assert_eq!(dispatch(vm), 11.0);
    });
}

#[test]
fn rl_handler_compile_failure_in_the_getter_throws() {
    with_handler("ran++", |vm| {
        let (caught, reports) = count_reports(|| {
            let armed = inject(InjectAt::Compile(2));
            let caught = eval_bool(
                vm,
                "try { el.onclick; false } catch (e) { e instanceof RangeError }",
            );
            assert!(armed.fired());
            caught
        });
        assert!(caught, "the getter throws a RangeError");
        assert_eq!(reports, 0, "thrown, so not reported");
        assert!(eval_bool(vm, "typeof el.onclick === 'function'"));
        assert_eq!(dispatch(vm), 1.0);
    });
}

/// The UA dispatch path (`ScriptEngine::call_listener`).
#[test]
fn rl_handler_compile_failure_in_ua_dispatch_keeps_the_source() {
    let (mut engine, mut session, mut dom, doc, target) = fixture();
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval("globalThis.ran = 0; el.setAttribute('onclick', 'ran++');")
            .unwrap();
        let (calls, reports) = count_reports(|| {
            let armed = inject(InjectAt::Compile(1));
            let calls = dispatch_recorded_type(engine, "click", target, ctx);
            assert!(armed.fired());
            calls
        });
        assert_eq!(calls, vec![Err(ScriptFailure)]);
        assert_eq!(reports, 1);

        let calls = dispatch_recorded_type(engine, "click", target, ctx);
        assert_eq!(calls, vec![Ok(())]);
        assert!(eval_bool(engine.vm(), "ran === 1"));
    });
}

/// Step 3.7: null, the SyntaxError reported once, the handler not deactivated.
/// The last two bodies close the function and open another: the text around
/// them is a valid script, the body alone is not a FunctionBody.
#[test]
fn handler_body_that_does_not_parse_is_reported_once_and_null() {
    for body in [
        "(((",
        "}), ran++, (function () {",
        "}); ran++; (function () {",
    ] {
        with_handler(body, |vm| {
            vm.eval("el.addEventListener('click', function () { ran += 10 });")
                .unwrap();
            let (ran, reports) = count_reports(|| dispatch(vm));
            assert_eq!(ran, 10.0, "{body}");
            assert_eq!(reports, 1, "{body}");
            let (null, reports) = count_reports(|| eval_bool(vm, "el.onclick === null"));
            assert!(null, "{body}");
            assert_eq!(reports, 0, "{body}: not compiled again");

            // The entry kept its place: a new handler runs before the listener.
            vm.eval("el.onclick = function () { ran = 1 };").unwrap();
            assert_eq!(dispatch(vm), 11.0, "{body}");
        });
    }
}

/// Bodies that are function bodies although they hold what the check looks at.
#[test]
fn handler_bodies_with_functions_and_parentheses_compile() {
    for body in [
        "(function () { ran++ })()",
        "ran++ // })",
        "ran++; return; (0)",
        "",
    ] {
        with_handler(body, |vm| {
            let (_, reports) = count_reports(|| dispatch(vm));
            assert_eq!(reports, 0, "{body}");
            assert!(eval_bool(vm, "typeof el.onclick === 'function'"), "{body}");
        });
    }
}

/// A listener's error is reported and the next listener runs: a throw, and an
/// entry that hits the limit (whose `once` removal stands, DOM §2.9 *inner
/// invoke* step 2.5).
#[test]
fn rl_vm_dispatch_reports_a_listener_error_once() {
    with_doc_vm(|vm| {
        vm.eval(
            "globalThis.ran = 0; globalThis.el = document.createElement('div'); \
             el.addEventListener('click', function () { throw new Error('x') }); \
             el.addEventListener('click', function () { ran += 1 });",
        )
        .unwrap();
        let (ran, reports) = count_reports(|| dispatch(vm));
        assert_eq!((ran, reports), (1.0, 1));
    });
    with_doc_vm(|vm| {
        vm.eval(
            "globalThis.ran = 0; globalThis.el = document.createElement('div'); \
             el.addEventListener('click', function () { ran += 10 }, { once: true });",
        )
        .unwrap();
        let n = dry_run(CheckKind::Entry(EntryKind::Call), || {
            assert_eq!(dispatch(vm), 10.0);
        });
        vm.eval("el.addEventListener('click', function () { ran += 10 }, { once: true });")
            .unwrap();
        let (ran, reports) = count_reports(|| {
            let armed = inject(InjectAt::Entry(EntryKind::Call, n));
            let ran = dispatch(vm);
            assert!(armed.fired());
            ran
        });
        assert_eq!((ran, reports), (10.0, 1), "did not run, reported");
        assert_eq!(dispatch(vm), 10.0, "consumed");
    });
}
