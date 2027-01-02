//! The dispatch flag of an event (DOM §2.9 steps 1 and 10) and how long the event lives.

use std::panic::{catch_unwind, AssertUnwindSafe};

use elidex_script_session::ScriptEngine;

use super::*;
use crate::vm::host::event_target::native_event_target_dispatch_event;
use crate::vm::host::event_target_dispatch_vm::fire_vm_event;
use crate::vm::resource_limit::with_slot_limit;
use crate::vm::value::VmError;

/// Who sends a `click`. Its target is `first`, and `second` is on its path.
#[derive(Clone, Copy, Debug)]
enum Entry {
    /// The shell, at the button; `second` is the parent.
    Shell,
    /// The VM, at the button.
    Node,
    /// The VM, at an AbortSignal, which is `second` too.
    Object,
}

const ENTRIES: [Entry; 3] = [Entry::Shell, Entry::Node, Entry::Object];

/// [`page`] with the targets of `entry` and an empty `log`.
fn page_for(entry: Entry, test: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Page)) {
    page(|engine, ctx, page| {
        run(
            engine,
            match entry {
                Entry::Shell | Entry::Node => {
                    "globalThis.first = inner; globalThis.second = outer;"
                }
                Entry::Object => {
                    "globalThis.first = globalThis.second = new AbortController().signal;"
                }
            },
        );
        run(engine, "globalThis.log = [];");
        test(engine, ctx, page);
    });
}

const CANCELABLE: EventInit = EventInit {
    bubbles: true,
    cancelable: true,
    composed: false,
};

fn fire(engine: &mut ElidexJsEngine, ctx: &mut ScriptContext<'_>, page: Page, entry: Entry) {
    let click = engine.vm().inner.strings.intern("click");
    match entry {
        Entry::Shell => {
            let mut event = DispatchEvent::new("click", page.inner);
            let active = engine.active_document();
            let _ = script_dispatch_event_core(engine, &mut event, ctx, active);
        }
        Entry::Node => {
            let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
            let _ = dispatch_simple_event(&mut ctx, page.inner, click, true, true);
        }
        Entry::Object => {
            let first = global_object(engine, "first");
            let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
            let interface = EventInterface::Event;
            let data = crate::vm::event_state::EventData::None;
            let fired = fire_vm_event(&mut ctx, first, click, CANCELABLE, interface, data);
            assert!(fired.is_ok());
        }
    }
}

/// The lengths of the value stack and of the frame stack.
fn depth(engine: &mut ElidexJsEngine) -> (usize, usize) {
    let vm = &engine.vm().inner;
    (vm.stack.len(), vm.frames.len())
}

fn is_dispatching(engine: &mut ElidexJsEngine, name: &str) -> bool {
    let event = global_object(engine, name);
    engine.vm().inner.is_event_dispatching(event)
}

fn is_alive(engine: &mut ElidexJsEngine, id: ObjectId) -> bool {
    engine.vm().inner.objects[id.0 as usize].is_some()
}

fn event_objects(engine: &mut ElidexJsEngine) -> usize {
    let objects = engine.vm().inner.objects.iter().flatten();
    objects
        .filter(|object| matches!(object.kind, ObjectKind::Event { .. }))
        .count()
}

fn first_listener(engine: &mut ElidexJsEngine, node: Entity) -> Option<ListenerId> {
    let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
    DispatchTarget::Node(node)
        .with_listeners(&mut ctx, |listeners| listeners.ids().next())
        .flatten()
}

#[test]
fn a_listener_cannot_send_its_own_event_but_the_page_can_later() {
    for entry in ENTRIES {
        page_for(entry, |engine, ctx, page| {
            run(
                engine,
                "first.addEventListener('click', e => {
                     globalThis.kept = e;
                     try { first.dispatchEvent(e); log.push('sent'); }
                     catch (error) { log.push(error.name, e.isTrusted); }
                 });",
            );
            let before = depth(engine);
            fire(engine, ctx, page, entry);
            assert_eq!(
                engine.eval_string("log.join()"),
                "InvalidStateError,true",
                "{entry:?}"
            );
            assert!(!is_dispatching(engine, "kept"), "{entry:?}");
            assert_eq!(depth(engine), before, "{entry:?}");
            run(
                engine,
                "log.length = 0; first.dispatchEvent(kept); first.dispatchEvent(kept);",
            );
            assert_eq!(
                engine.eval_string("log.join()"),
                "InvalidStateError,false,InvalidStateError,false",
                "{entry:?}"
            );
            assert!(!is_dispatching(engine, "kept"), "{entry:?}");
        });
    }
}

#[test]
fn the_flag_ends_with_a_dispatch_that_throws_or_calls_nothing() {
    for (name, send) in [
        (
            "a listener throws",
            "inner.addEventListener('click', () => { log.push('called'); throw 1; });
             inner.dispatchEvent(sent = new Event('click'));",
        ),
        (
            "a listener of an object throws",
            "const signal = new AbortController().signal;
             signal.addEventListener('click', () => { log.push('called'); throw 1; });
             signal.dispatchEvent(sent = new Event('click'));",
        ),
        (
            "the path is empty",
            "const child = document.createElement('i');
             outer.attachShadow({mode: 'open'}).appendChild(child);
             outer.addEventListener('click', () => { throw 'the path is not empty'; });
             outer.dispatchEvent(sent = new MouseEvent('click', {relatedTarget: child}));
             log.push('called');",
        ),
        (
            "no listener",
            "inner.dispatchEvent(sent = new Event('click')); log.push('called');",
        ),
        (
            "no listener of an object",
            "new AbortController().signal.dispatchEvent(sent = new Event('click'));
             log.push('called');",
        ),
    ] {
        page_for(Entry::Node, |engine, _, _| {
            let before = depth(engine);
            run(engine, "globalThis.sent = null;");
            run(engine, send);
            assert_eq!(engine.eval_string("log.join()"), "called", "{name}");
            assert!(!is_dispatching(engine, "sent"), "{name}");
            assert_eq!(depth(engine), before, "{name}");
        });
    }
}

/// `first` has a listener that allocates, and `second` one that reads the event.
const ALLOCATE_THEN_READ: &str = "
    first.addEventListener('click', () => { globalThis.made = {}; });
    second.addEventListener('click', e => { log.push(e.type); });";

/// Runs `send` with a collection before every allocation.
fn assert_second_listener_reads_the_type(
    engine: &mut ElidexJsEngine,
    send: impl FnOnce(&mut ElidexJsEngine),
) {
    engine.vm().inner.gc_every_allocation = true;
    assert!(engine.vm().inner.gc_enabled);
    let unreachable = engine.vm().inner.create_array_object(Vec::new());
    send(engine);
    assert!(!is_alive(engine, unreachable), "a collection ran");
    assert_eq!(engine.eval_string("log.join()"), "click");
}

#[test]
fn an_event_without_another_reference_lives_until_the_last_listener() {
    for entry in ENTRIES {
        page_for(entry, |engine, ctx, page| {
            run(engine, ALLOCATE_THEN_READ);
            assert_second_listener_reads_the_type(engine, |engine| {
                fire(engine, ctx, page, entry);
            });
        });
    }
}

#[test]
fn the_event_lives_while_an_event_handler_attribute_is_compiled() {
    for entry in [Entry::Shell, Entry::Node] {
        page_for(entry, |engine, ctx, page| {
            run(
                engine,
                "first.addEventListener('click', () => {});
                 second.setAttribute('onclick', 'log.push(event.type)');",
            );
            assert_second_listener_reads_the_type(engine, |engine| {
                fire(engine, ctx, page, entry);
            });
        });
    }
}

/// The method is called from here, because a native called by script runs without
/// collections.
#[test]
fn the_event_of_dispatch_event_lives_until_the_last_listener() {
    for entry in [Entry::Node, Entry::Object] {
        page_for(entry, |engine, _, _| {
            run(engine, ALLOCATE_THEN_READ);
            let first = JsValue::Object(global_object(engine, "first"));
            assert_second_listener_reads_the_type(engine, |engine| {
                let vm = &mut engine.vm().inner;
                let click = vm.strings.intern("click");
                let data = crate::vm::event_state::EventData::None;
                let event = vm.ua_event(click, CANCELABLE, EventInterface::Event, data);
                let mut ctx = NativeContext::new_call(vm);
                let event = [JsValue::Object(event)];
                assert!(native_event_target_dispatch_event(&mut ctx, first, &event).is_ok());
            });
        });
    }
}

#[test]
fn a_shell_dispatch_makes_no_object_before_a_listener_is_called() {
    page(|engine, ctx, page| {
        let (objects, before) = (event_objects(engine), depth(engine));
        engine.with_event_dispatch(|engine| {
            assert_eq!(event_objects(engine), objects);
            assert_eq!(depth(engine), before);
        });
        fire(engine, ctx, page, Entry::Shell);
        assert_eq!(event_objects(engine), objects, "no listener");

        run(
            engine,
            "globalThis.f = () => {}; inner.addEventListener('click', f);",
        );
        let removed = first_listener(engine, page.inner).expect("registered");
        run(engine, "inner.removeEventListener('click', f);");
        let mut event = DispatchEvent::new("click", page.inner);
        engine.with_event_dispatch(|engine| {
            let called = engine.call_listener(removed, &mut event, page.inner, false, false, ctx);
            assert!(called.is_ok());
            assert_eq!(event_objects(engine), objects, "a removed listener");
            assert_eq!(depth(engine), before);
        });
    });
}

/// Calls the listener of `node`, which puts the event into the global `name`.
fn call_and_take(
    engine: &mut ElidexJsEngine,
    ctx: &mut ScriptContext<'_>,
    node: Entity,
    name: &str,
) -> ObjectId {
    let listener = first_listener(engine, node).expect("registered");
    let mut event = DispatchEvent::new("click", node);
    let called = engine.call_listener(listener, &mut event, node, false, false, ctx);
    assert!(called.is_ok());
    engine.finish_event_listener(&mut event);
    let taken = global_object(engine, name);
    run(engine, &format!("{name} = null;"));
    taken
}

fn finish_at(engine: &mut ElidexJsEngine, node: Entity) {
    engine.finish_event_dispatch(Some(FinalTargets {
        clear_targets: false,
        target: Some(node),
        related_target: None,
    }));
}

#[test]
fn a_nested_shell_dispatch_ends_alone() {
    page(|engine, ctx, page| {
        run(
            engine,
            "outer.addEventListener('click', e => { globalThis.a = e; });
             inner.addEventListener('click', e => { globalThis.b = e; });",
        );
        let before = depth(engine);
        engine.with_event_dispatch(|engine| {
            let a = call_and_take(engine, ctx, page.outer, "a");
            let b = engine.with_event_dispatch(|engine| {
                let b = call_and_take(engine, ctx, page.inner, "b");
                engine.vm().inner.collect_garbage();
                assert!(engine.vm().inner.is_event_dispatching(a));
                assert!(engine.vm().inner.is_event_dispatching(b));
                finish_at(engine, page.inner);
                assert!(!engine.vm().inner.is_event_dispatching(b));
                b
            });
            engine.vm().inner.collect_garbage();
            assert!(!is_alive(engine, b));
            assert!(engine.vm().inner.is_event_dispatching(a));
            finish_at(engine, page.outer);
        });
        assert_eq!(depth(engine), before);
    });
}

fn panics(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm.stack.push(JsValue::Null);
    panic!("a listener that panics")
}

#[test]
fn a_panic_in_a_listener_ends_the_dispatch() {
    for entry in ENTRIES {
        page_for(entry, |engine, ctx, page| {
            let boom = engine.vm().inner.create_native_function("boom", panics);
            engine.vm().set_global("boom", JsValue::Object(boom));
            run(
                engine,
                "first.addEventListener('click', e => { globalThis.kept = e; });
                 first.addEventListener('click', boom);",
            );
            let before = depth(engine);
            let sent = catch_unwind(AssertUnwindSafe(|| fire(engine, ctx, page, entry)));
            assert!(sent.is_err(), "{entry:?}");
            assert!(!is_dispatching(engine, "kept"), "{entry:?}");
            assert_eq!(depth(engine), before, "{entry:?}");
            engine.vm().inner.collect_garbage();
            run(
                engine,
                "first.removeEventListener('click', boom);
                 log.push(first.dispatchEvent(kept));",
            );
            assert_eq!(engine.eval_string("log.join()"), "true", "{entry:?}");
        });
    }
}

/// DOM §2.9 inner invoke: the removed of a registration is asked before each call.
#[test]
fn a_once_listener_that_an_earlier_listener_ended_is_not_called() {
    for (name, options, earlier, log) in [
        (
            "removeEventListener",
            "{once: true}",
            "first.removeEventListener('click', later);",
            "",
        ),
        (
            "abort",
            "{once: true, signal: controller.signal}",
            "controller.abort();",
            "",
        ),
        (
            "a nested dispatch calls it",
            "{once: true}",
            "if (!nested) { nested = true; first.dispatchEvent(new Event('click')); }",
            "later",
        ),
    ] {
        for entry in ENTRIES {
            page_for(entry, |engine, ctx, page| {
                run(
                    engine,
                    &format!(
                        "globalThis.controller = new AbortController();
                         globalThis.nested = false;
                         globalThis.later = () => {{ log.push('later'); }};
                         first.addEventListener('click', () => {{ {earlier} }});
                         first.addEventListener('click', later, {options});"
                    ),
                );
                fire(engine, ctx, page, entry);
                assert_eq!(engine.eval_string("log.join()"), log, "{name}, {entry:?}");
            });
        }
    }
}

/// VM-defined: a dispatch has one slot of the value stack for its event, and one for
/// the callback while it calls a `once` listener.
#[test]
fn a_listener_without_room_for_its_frame_is_not_called() {
    page(|engine, _, page| {
        run(
            engine,
            "globalThis.ran = false;
             globalThis.listener = e => { ran = true; e.preventDefault(); };
             globalThis.sent = new Event('click', {cancelable: true});",
        );
        let [inner, listener, sent] =
            ["inner", "listener", "sent"].map(|name| global_object(engine, name));
        // The lowest limit for the same call outside a dispatch.
        let alone = (1..100)
            .find(|&limit| {
                let vm = &mut engine.vm().inner;
                with_slot_limit(limit, || {
                    vm.call_event_listener(listener, inner, sent, false)
                })
                .is_ok()
            })
            .expect("a limit that lets the listener run");
        for (limit, runs) in [(alone + 2, true), (alone + 1, false)] {
            run(
                engine,
                "ran = false; sent = new Event('click', {cancelable: true});
                 inner.addEventListener('click', listener, {once: true});",
            );
            let (event, before) = (global_object(engine, "sent"), depth(engine));
            let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
            let (this, args) = (JsValue::Object(inner), [JsValue::Object(event)]);
            let sent = with_slot_limit(limit, || {
                native_event_target_dispatch_event(&mut ctx, this, &args)
            });
            assert!(matches!(sent, Ok(JsValue::Boolean(result)) if result != runs));
            assert_eq!(
                engine.vm().get_global("ran"),
                Some(JsValue::Boolean(runs)),
                "limit {limit}"
            );
            assert_eq!(first_listener(engine, page.inner), None, "limit {limit}");
            assert!(!is_dispatching(engine, "sent"), "limit {limit}");
            assert_eq!(depth(engine), before, "limit {limit}");
        }
    });
}
