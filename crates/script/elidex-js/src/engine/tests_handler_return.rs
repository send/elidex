//! HTML §8.1.8.1, event handler processing algorithm steps 5–7.
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::EventPayload;
use elidex_script_session::event_dispatch::{script_dispatch_event, FinalTargets};
use elidex_script_session::{
    DispatchEvent, EventListeners, HostDriver, ScriptContext, ScriptEngine, SessionCore,
};

use super::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;
use crate::vm::value::JsValue;

fn page(test: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Entity, Entity)) {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let button = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, button));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let window = engine.vm().host_data().unwrap().window_entity().unwrap();
        let wrapper = engine.vm().inner.create_element_wrapper(button);
        engine.vm().set_global("button", JsValue::Object(wrapper));
        test(engine, ctx, window, button);
    });
}

fn check(engine: &mut ElidexJsEngine, expr: &str) {
    assert_eq!(
        engine.vm().eval(expr).unwrap(),
        JsValue::Boolean(true),
        "{expr}"
    );
}

#[test]
fn ua_inline_false_cancels_before_the_next_listener() {
    page(|engine, ctx, _, button| {
        engine
            .vm()
            .eval(
                r"
            button.setAttribute('onclick', 'return false');
            button.addEventListener('click', e => { globalThis.seen = e.defaultPrevented; });
        ",
            )
            .unwrap();
        let mut event = DispatchEvent::new("click", button);
        let active = engine.active_document();
        let canceled = script_dispatch_event(engine, &mut event, ctx, active);
        check(engine, "seen");
        assert!(canceled);
    });
}

#[test]
fn script_inline_false_cancels_but_listener_false_and_handler_zero_do_not() {
    page(|engine, _, _, _| {
        check(
            engine,
            r"
            button.addEventListener('click', () => false);
            button.onclick = () => 0;
            const fresh = () => new Event('click', {cancelable:true});
            const first = button.dispatchEvent(fresh());
            button.setAttribute('onclick', 'return false');
            const e = fresh();
            first && !button.dispatchEvent(e) && e.defaultPrevented
        ",
        );
    });
}

const ERROR_HANDLER: &str = r"
    globalThis.marker = {};
    globalThis.argsOK = false;
    window.onerror = function(message, file, line, column, error) {
        globalThis.argsOK = this === window && arguments.length === 5 &&
            message === 'boom' && file === 'test.js' && line === 7 &&
            column === 3 && error === marker;
        return true;
    };
    globalThis.failure = new ErrorEvent('error', {
        message:'boom', filename:'test.js', lineno:7, colno:3, error:marker, cancelable:true
    });
";

#[test]
fn script_window_error_uses_five_arguments_and_true_cancels() {
    page(|engine, _, _, _| {
        engine.vm().eval(ERROR_HANDLER).unwrap();
        check(
            engine,
            "!window.dispatchEvent(failure) && failure.defaultPrevented && argsOK",
        );
    });
}

#[test]
fn ua_window_error_uses_five_arguments_and_true_cancels() {
    page(|engine, ctx, window, _| {
        engine.vm().eval(ERROR_HANDLER).unwrap();
        let JsValue::Object(id) = engine.vm().get_global("failure").unwrap() else {
            unreachable!()
        };
        let listener = ctx
            .dom
            .world()
            .get::<&EventListeners>(window)
            .unwrap()
            .find_event_handler("error")
            .unwrap();
        let mut event = DispatchEvent::new("error", window);
        // The session payload has no ErrorEvent variant. Exercise the engine's
        // existing-object listener path with a real ErrorEvent in the frame.
        engine.with_event_dispatch(
            FinalTargets {
                clear_targets: false,
                target: Some(window),
                related_target: None,
            },
            |engine| {
                engine.vm.inner.dispatched_events.insert(id);
                *engine.dispatches.last_mut().unwrap() = Some(id);
                engine
                    .call_listener(listener, &mut event, window, false, true, ctx)
                    .unwrap();
                engine.finish_event_listener(&mut event);
            },
        );
        check(engine, "argsOK && failure.defaultPrevented");
        assert!(event.flags.default_prevented);
    });
}

#[test]
fn error_special_case_needs_both_the_interface_and_global_target() {
    page(|engine, _, _, _| {
        check(
            engine,
            r"
            const opts = {cancelable:true};
            window.onerror = () => false;
            button.onerror = () => false;
            window.dispatchEvent(new ErrorEvent('error', opts)) &&
            !window.dispatchEvent(new Event('error', opts)) &&
            !button.dispatchEvent(new ErrorEvent('error', opts))
        ",
        );
    });
}

fn before_unload(window: Entity) -> DispatchEvent {
    let mut event = DispatchEvent::new("beforeunload", window);
    event.bubbles = false;
    event.payload = EventPayload::BeforeUnload {
        return_value: String::new(),
    };
    event
}

fn fire_before_unload(
    engine: &mut ElidexJsEngine,
    ctx: &mut ScriptContext<'_>,
    window: Entity,
) -> bool {
    let active = engine.active_document();
    script_dispatch_event(engine, &mut before_unload(window), ctx, active)
}

/// C7d of `docs/plans/2026-12-beforeunload-prompt.md`: the payload has what the listeners
/// left in `returnValue`.
#[test]
fn ua_beforeunload_leaves_the_return_value_in_the_payload() {
    for (listeners, expected) in [
        ("", ""),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = 'x'; });",
            "x",
        ),
        ("window.onbeforeunload = () => 'x';", "x"),
        (
            r"window.addEventListener('beforeunload', e => { e.returnValue = '\uD800'; });",
            "\u{FFFD}",
        ),
        (
            "window.addEventListener('beforeunload', e => { e.returnValue = 'x'; });
             window.addEventListener('beforeunload', e => { e.returnValue = ''; });",
            "",
        ),
        (
            "window.addEventListener('beforeunload', e => {
                 Promise.resolve().then(() => { e.returnValue = 'x'; });
             });",
            "x",
        ),
    ] {
        page(|engine, ctx, window, _| {
            engine.vm().eval(listeners).unwrap();
            let mut event = before_unload(window);
            let active = engine.active_document();
            script_dispatch_event(engine, &mut event, ctx, active);
            let EventPayload::BeforeUnload { return_value } = &event.payload else {
                panic!("the payload keeps its kind")
            };
            assert_eq!(return_value, expected, "{listeners}");
        });
    }
}

#[test]
fn ua_beforeunload_coerces_false_to_a_string_and_cancels() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval("window.onbeforeunload = e => { globalThis.saved = e; return false; };")
            .unwrap();
        let canceled = fire_before_unload(engine, ctx, window);
        check(
            engine,
            "saved.returnValue === 'false' && saved.defaultPrevented",
        );
        assert!(canceled);
    });
}

#[test]
fn script_beforeunload_redispatch_keeps_an_explicit_value() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval("window.onbeforeunload = e => { globalThis.saved = e; return null; };")
            .unwrap();
        assert!(!fire_before_unload(engine, ctx, window));
        check(
            engine,
            r"
            window.onbeforeunload = e => { e.returnValue = 'first'; return 'second'; };
            !window.dispatchEvent(saved) && saved.returnValue === 'first' && saved.defaultPrevented
        ",
        );
    });
}

#[test]
fn script_beforeunload_distinguishes_plain_event_and_empty_string() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval("window.onbeforeunload = e => { globalThis.saved = e; };")
            .unwrap();
        assert!(!fire_before_unload(engine, ctx, window));
        check(
            engine,
            r"
            window.onbeforeunload = () => false;
            const plain = window.dispatchEvent(new Event('beforeunload', {cancelable:true}));
            window.onbeforeunload = () => '';
            plain && !window.dispatchEvent(saved) && saved.returnValue === '' && saved.defaultPrevented
        ",
        );
    });
}

#[test]
fn ua_ignores_non_boolean_results_and_listener_returns() {
    page(|engine, ctx, _, button| {
        engine
            .vm()
            .eval(
                r"
            button.onclick = () => 0;
            button.addEventListener('click', () => false);
        ",
            )
            .unwrap();
        let active = engine.active_document();
        let mut event = DispatchEvent::new("click", button);
        assert!(!script_dispatch_event(engine, &mut event, ctx, active));
        engine.vm().eval("button.onclick = () => false").unwrap();
        // HTML step 7 sets the flag directly.
        event.cancelable = false;
        assert!(script_dispatch_event(engine, &mut event, ctx, active));
    });
}

#[test]
fn beforeunload_converts_before_reading_the_internal_return_value() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval(
                r"
            window.onbeforeunload = e => {
                globalThis.saved = e;
                return { toString() { e.returnValue = 'during conversion'; return 'later'; } };
            };
        ",
            )
            .unwrap();
        assert!(fire_before_unload(engine, ctx, window));
        check(engine, "saved.returnValue === 'during conversion'");
    });
}

#[test]
fn beforeunload_conversion_can_throw_without_canceling_or_skipping_listeners() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval(
                r"
            globalThis.log = '';
            window.onbeforeunload = e => ({
                toString() { globalThis.log += 'convert'; throw 1; }
            });
            window.addEventListener('beforeunload', e => {
                if (!e.defaultPrevented && e.returnValue === '') globalThis.log += 'next';
            });
        ",
            )
            .unwrap();
        assert!(!fire_before_unload(engine, ctx, window));
        check(engine, "log === 'convertnext'");
    });
}

#[test]
fn global_error_ignores_truthy_values_and_ordinary_listener_results() {
    page(|engine, _, _, _| {
        check(
            engine,
            r"
            const make = () => new ErrorEvent('error', {cancelable:true});
            window.addEventListener('error', () => true);
            window.onerror = () => 1;
            const first = window.dispatchEvent(make());
            window.onerror = () => false;
            first && window.dispatchEvent(make())
        ",
        );
    });
}

#[test]
fn handler_return_sets_the_flag_even_when_prevent_default_cannot() {
    page(|engine, _, _, _| {
        check(
            engine,
            r"
            const control = new Event('click');
            button.onclick = e => e.preventDefault();
            const allowed = button.dispatchEvent(control) && !control.defaultPrevented;
            button.onclick = () => false;
            const click = new Event('click');
            const canceled = !button.dispatchEvent(click) && click.defaultPrevented;
            window.onerror = () => true;
            const error = new ErrorEvent('error');
            allowed && canceled && !window.dispatchEvent(error) && error.defaultPrevented
        ",
        );
    });
}

#[test]
fn noncancelable_beforeunload_still_records_the_handler_result() {
    page(|engine, ctx, window, _| {
        engine
            .vm()
            .eval("window.onbeforeunload = e => { globalThis.saved = e; return 'x'; };")
            .unwrap();
        let mut event = before_unload(window);
        event.cancelable = false;
        let active = engine.active_document();
        assert!(script_dispatch_event(engine, &mut event, ctx, active));
        check(
            engine,
            "!saved.cancelable && saved.defaultPrevented && saved.returnValue === 'x'",
        );
    });
}

#[test]
fn message_and_error_family_window_error_ignores_shadowing_descriptors() {
    page(|engine, _, _, _| {
        engine.vm().eval(ERROR_HANDLER).unwrap();
        check(
            engine,
            r"
            let reads = 0;
            for (const key of ['message','filename','lineno','colno','error']) {
                Object.defineProperty(failure, key, {get() {reads++; throw 1;}});
            }
            Object.freeze(failure);
            !window.dispatchEvent(failure) && argsOK && reads === 0
        ",
        );
    });
}

/// A `beforeunload` handler that queues a microtask and returns an object whose
/// `toString` marks, and then runs `after`. `fire` dispatches; returns the lines.
fn beforeunload_lines(
    after: &str,
    fire: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Entity),
) -> Vec<String> {
    let mut lines = Vec::new();
    page(|engine, ctx, window, _| {
        engine.vm().inner.install_console_mark();
        engine
            .vm()
            .eval(&format!(
                "window.onbeforeunload = (e) => {{
                     globalThis.saved = e;
                     queueMicrotask(() => mark('micro'));
                     return {{ toString() {{ mark('toString'); {after} }} }};
                 }};"
            ))
            .unwrap();
        fire(engine, ctx, window);
        lines = engine.vm().inner.take_console_lines();
    });
    lines
}

/// Web IDL §3.12: the conversion of the result is a step of the call, before
/// the cleanup.
#[test]
fn ua_beforeunload_converts_before_the_microtasks() {
    let lines = beforeunload_lines("return 'text';", |engine, ctx, window| {
        assert!(fire_before_unload(engine, ctx, window));
    });
    assert_eq!(lines, ["toString", "micro"]);
}

#[test]
fn ua_beforeunload_reports_a_failed_conversion_after_the_microtasks() {
    let lines = beforeunload_lines("throw new Error('boom');", |engine, ctx, window| {
        assert!(!fire_before_unload(engine, ctx, window));
    });
    assert_eq!(
        lines,
        [
            "toString",
            "micro",
            "[JS Listener Error] Uncaught Error: boom"
        ]
    );
}

/// The script that dispatches is on the stack, so its end runs the microtasks.
#[test]
fn script_beforeunload_reports_a_failed_conversion_before_the_microtasks() {
    let lines = beforeunload_lines("throw new Error('boom');", |engine, ctx, window| {
        fire_before_unload(engine, ctx, window);
        engine.vm().inner.take_console_lines();
        engine.vm().eval("window.dispatchEvent(saved);").unwrap();
    });
    assert_eq!(
        lines,
        [
            "toString",
            "[JS Listener Error] Uncaught Error: boom",
            "micro"
        ]
    );
}
