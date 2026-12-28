//! Listeners that the event loop calls, and observers.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::Rect;
use elidex_script_session::event_dispatch::{script_dispatch_event, DispatchEvent};
use elidex_script_session::{HostDriver, ScriptContext, ScriptEngine, SessionCore};

use super::set_up;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;
use crate::vm::test_helpers::set_layout_box;
use crate::vm::value::JsValue;

/// A document with the element `el`; `setup` has run.
fn page(setup: &str, test: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Entity)) {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let el = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, el));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(el);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        set_up(engine.vm(), setup);
        test(engine, ctx, el);
    });
}

/// Dispatch a cancelable `x` at `el` as the event loop does. Returns whether it
/// was canceled, and the lines.
fn dispatch(
    engine: &mut ElidexJsEngine,
    ctx: &mut ScriptContext<'_>,
    el: Entity,
) -> (bool, Vec<String>) {
    let mut event = DispatchEvent::new("x", el);
    event.cancelable = true;
    let active = engine.active_document();
    let canceled = script_dispatch_event(engine, &mut event, ctx, active);
    (canceled, engine.vm().inner.take_console_lines())
}

/// The control of `no_microtask_runs_between_listeners_of_a_dispatch_made_by_script`:
/// here the stack is empty after each listener.
#[test]
fn microtasks_run_between_listeners_of_a_dispatch_made_by_the_event_loop() {
    page(
        "el.addEventListener('x', () => { mark('a'); queueMicrotask(() => mark('micro')); }); \
         el.addEventListener('x', () => mark('b'));",
        |engine, ctx, el| {
            assert_eq!(dispatch(engine, ctx, el).1, ["a", "micro", "b"]);
        },
    );
}

#[test]
fn the_microtasks_of_a_listener_run_before_its_exception_is_reported() {
    page(
        "el.addEventListener('x', () => { \
             queueMicrotask(() => mark('micro')); throw new Error('boom'); }); \
         el.addEventListener('x', () => mark('b'));",
        |engine, ctx, el| {
            assert_eq!(
                dispatch(engine, ctx, el).1,
                ["micro", "[JS Listener Error] Uncaught Error: boom", "b"]
            );
        },
    );
}

/// The event's state is read back after the checkpoint.
#[test]
fn a_microtask_of_a_listener_can_cancel_and_stop_the_event() {
    page(
        "el.addEventListener('x', (e) => { queueMicrotask(() => { \
             e.preventDefault(); e.stopImmediatePropagation(); mark('micro'); }); }); \
         el.addEventListener('x', () => mark('b'));",
        |engine, ctx, el| {
            let (canceled, lines) = dispatch(engine, ctx, el);
            assert!(canceled);
            assert_eq!(lines, ["micro"]);
        },
    );
}

/// The same without a dispatch frame, where `call_listener` reads it back.
#[test]
fn a_microtask_of_a_listener_called_directly_can_cancel_the_event() {
    page(
        "el.addEventListener('x', (e) => { queueMicrotask(() => e.preventDefault()); });",
        |engine, ctx, el| {
            let id = ctx
                .dom
                .world()
                .get::<&elidex_script_session::EventListeners>(el)
                .unwrap()
                .matching("x", false)[0];
            let mut event = DispatchEvent::new("x", el);
            event.cancelable = true;
            engine
                .call_listener(id, &mut event, el, false, false, ctx)
                .unwrap();
            assert!(event.flags.default_prevented);
        },
    );
}

#[test]
fn the_microtasks_of_an_observer_run_before_its_exception_is_reported() {
    page(
        "globalThis.a = new ResizeObserver(() => { \
             queueMicrotask(() => mark('micro')); throw 'boom'; }); \
         globalThis.b = new ResizeObserver(() => mark('b')); \
         a.observe(el); b.observe(el);",
        |engine, _, el| {
            set_layout_box(engine.vm(), el, Rect::new(0.0, 0.0, 100.0, 50.0));
            engine.vm().deliver_resize_observations();
            let lines = engine.vm().inner.take_console_lines();
            assert_eq!(lines.len(), 3, "{lines:?}");
            assert_eq!(lines[0], "micro");
            assert!(lines[1].starts_with("[JS Observer Error] "), "{lines:?}");
            assert_eq!(lines[2], "b");
        },
    );
}
