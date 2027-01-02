//! One dispatch (DOM §2.9) at the VM's targets, and the same one from the shell.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::{script_dispatch_event_core, HostDriver, ScriptContext, SessionCore};

use super::*;
use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;

mod scope;

/// A document with `<div><button>`, which script has as `outer` and `inner`.
#[derive(Clone, Copy)]
struct Page {
    outer: Entity,
    inner: Entity,
}

fn page<R>(test: impl FnOnce(&mut ElidexJsEngine, &mut ScriptContext<'_>, Page) -> R) -> R {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        for (name, entity) in [("outer", outer), ("inner", inner)] {
            let wrapper = engine.vm().inner.create_element_wrapper(entity);
            engine.vm().set_global(name, JsValue::Object(wrapper));
        }
        test(engine, ctx, Page { outer, inner })
    })
}

fn run(engine: &mut ElidexJsEngine, source: &str) {
    engine.vm().eval(source).expect(source);
}

fn global_object(engine: &mut ElidexJsEngine, name: &str) -> ObjectId {
    match engine.vm().get_global(name) {
        Some(JsValue::Object(id)) => id,
        other => panic!("{name} is {other:?}"),
    }
}

#[test]
fn an_entry_is_reported_as_removed_once_for_both_homes() {
    page(|engine, _, page| {
        run(
            engine,
            "globalThis.signal = new AbortController().signal;
             for (const t of [inner, outer, signal]) t.addEventListener('x', () => {});",
        );
        let signal = global_object(engine, "signal");
        let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
        for home in [
            DispatchTarget::Node(page.inner),
            DispatchTarget::Node(page.outer),
            DispatchTarget::VmObject(signal),
        ] {
            let id = home
                .with_listeners(&mut ctx, |listeners| listeners.ids().next())
                .flatten()
                .expect("registered");
            assert!(home.remove_listener_entry(&mut ctx, id), "{home:?}");
            assert!(!home.remove_listener_entry(&mut ctx, id), "{home:?}");
        }
    });
}

fn object_entity(engine: &mut ElidexJsEngine, expression: &str) -> Option<Entity> {
    let JsValue::Object(id) = engine.vm().eval(expression).expect(expression) else {
        return None;
    };
    let ObjectKind::HostObject { entity_bits } = engine.vm().inner.get_object(id).kind else {
        panic!("{expression} has no entity")
    };
    Entity::from_bits(entity_bits)
}

/// One dispatch of a `mouseover` that bubbles.
struct Case {
    name: &'static str,
    /// Builds the tree and registers the listeners.
    tree: &'static str,
    target: &'static str,
    related: &'static str,
    composed: bool,
    legacy_target_override: bool,
    /// Target, currentTarget, phase and composedPath() in each listener.
    listeners: &'static [&'static str],
    /// Target, relatedTarget, phase, currentTarget and the length of
    /// composedPath() after the dispatch.
    after: &'static str,
}

const LOG: &str = "
    globalThis.labels = new Map([
        [window, 'window'], [document, 'document'], [outer, 'outer'], [inner, 'inner']]);
    globalThis.label = node => node === null ? 'null' : labels.get(node);
    globalThis.named = (tag, text) => {
        const node = document.createElement(tag); labels.set(node, text); return node; };
    globalThis.lines = [];
    globalThis.listener = e => {
        globalThis.last = e;
        lines.push([label(e.target), label(e.currentTarget), e.eventPhase,
            e.composedPath().map(label).join('>')].join(' ')); };
    globalThis.watch = (...nodes) => {
        for (const node of nodes)
            for (const capture of [true, false])
                node.addEventListener('mouseover', listener, capture); };
    globalThis.shadow = (host, mode) => {
        const root = host.attachShadow({mode}); labels.set(root, 'root'); return root; };";

const AFTER: &str = "[label(last.target), label(last.relatedTarget), last.eventPhase,
    label(last.currentTarget), last.composedPath().length].join(' ')";

const CASES: &[Case] = &[
    Case {
        name: "flat",
        tree: "watch(outer, inner);",
        target: "inner",
        related: "null",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "inner outer 1 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
            "inner outer 3 inner>outer>document>window",
        ],
        after: "inner null 0 null 0",
    },
    Case {
        name: "open shadow tree",
        tree: "globalThis.child = named('i', 'child');
               shadow(outer, 'open').appendChild(child); watch(outer, child);",
        target: "child",
        related: "null",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "outer outer 2 child>root>outer>document>window",
            "child child 2 child>root>outer>document>window",
            "child child 2 child>root>outer>document>window",
            "outer outer 2 child>root>outer>document>window",
        ],
        after: "outer null 0 null 0",
    },
    Case {
        name: "closed shadow tree",
        tree: "globalThis.child = named('i', 'child');
               shadow(outer, 'closed').appendChild(child); watch(outer, child);",
        target: "child",
        related: "null",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "outer outer 2 outer>document>window",
            "child child 2 child>root>outer>document>window",
            "child child 2 child>root>outer>document>window",
            "outer outer 2 outer>document>window",
        ],
        after: "outer null 0 null 0",
    },
    Case {
        name: "an event that stays in its shadow tree",
        tree: "globalThis.child = named('i', 'child');
               shadow(outer, 'open').appendChild(child); watch(outer, child);",
        target: "child",
        related: "inner",
        composed: false,
        legacy_target_override: false,
        listeners: &["child child 2 child>root", "child child 2 child>root"],
        after: "null null 0 null 0",
    },
    Case {
        name: "slotted target",
        tree: "const slot = named('slot', 'slot');
               shadow(outer, 'open').appendChild(slot); watch(outer, slot, inner);",
        target: "inner",
        related: "null",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "inner outer 1 inner>slot>root>outer>document>window",
            "inner slot 1 inner>slot>root>outer>document>window",
            "inner inner 2 inner>slot>root>outer>document>window",
            "inner inner 2 inner>slot>root>outer>document>window",
            "inner slot 3 inner>slot>root>outer>document>window",
            "inner outer 3 inner>slot>root>outer>document>window",
        ],
        after: "inner null 0 null 0",
    },
    Case {
        name: "a listener removes the target",
        tree: "outer.addEventListener('mouseover', () => inner.remove(), true);
               watch(outer, inner);",
        target: "inner",
        related: "null",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "inner outer 1 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
            "inner outer 3 inner>outer>document>window",
        ],
        after: "inner null 0 null 0",
    },
    Case {
        name: "the related target is the target",
        tree: "watch(inner);",
        target: "inner",
        related: "inner",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "inner inner 2 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
        ],
        after: "inner inner 0 null 0",
    },
    Case {
        name: "Window with the legacy target override",
        tree: "watch(window);",
        target: "window",
        related: "null",
        composed: true,
        legacy_target_override: true,
        listeners: &["document window 2 window", "document window 2 window"],
        after: "document null 0 null 0",
    },
    Case {
        name: "a listener moves the related target into a shadow tree",
        tree: "globalThis.b = named('b', 'b'); const host = named('div', 'host');
               outer.append(b, host); const root = shadow(host, 'open');
               outer.addEventListener('mouseover', () => root.appendChild(b), true);
               watch(inner);",
        target: "inner",
        related: "b",
        composed: true,
        legacy_target_override: false,
        listeners: &[
            "inner inner 2 inner>outer>document>window",
            "inner inner 2 inner>outer>document>window",
        ],
        after: "inner b 0 null 0",
    },
];

fn check_case(
    case: &Case,
    entry: &str,
    send: fn(&mut ElidexJsEngine, &mut ScriptContext<'_>, &Case, Entity),
) {
    page(|engine, ctx, _| {
        run(engine, LOG);
        run(engine, case.tree);
        let target = object_entity(engine, case.target).expect("a target");
        send(engine, ctx, case, target);
        assert_eq!(
            engine.eval_string("lines.join('\\n')"),
            case.listeners.join("\n"),
            "{}, {entry}",
            case.name
        );
        assert_eq!(
            engine.eval_string(AFTER),
            case.after,
            "{}, {entry}",
            case.name
        );
    });
}

/// DOM §2.9: the walk, and what the event has after it.
#[test]
fn a_dispatch_from_script_shows_each_listener_the_path() {
    for case in CASES {
        check_case(case, "VM entry", |engine, _, case, target| {
            let (related, composed) = (case.related, case.composed);
            run(
                engine,
                &format!(
                    "globalThis.sent = new MouseEvent('mouseover',
                         {{bubbles: true, composed: {composed}, relatedTarget: {related}}});"
                ),
            );
            let sent = global_object(engine, "sent");
            let mut ctx = NativeContext::new_call(&mut engine.vm().inner);
            let outcome = dispatch_at(&mut ctx, sent, target, case.legacy_target_override);
            assert_eq!(outcome, DispatchOutcome::NotCanceled);
        });
    }
}

#[test]
fn a_dispatch_from_the_shell_shows_each_listener_the_path() {
    for case in CASES {
        check_case(case, "shell entry", |engine, ctx, case, target| {
            let mut event = DispatchEvent::new_composed("mouseover", target);
            event.payload = EventPayload::Mouse(elidex_plugin::MouseEventInit::default());
            event.composed = case.composed;
            event.related_target = object_entity(engine, case.related);
            event.legacy_target_override = case.legacy_target_override;
            let active = engine.active_document();
            assert!(!script_dispatch_event_core(engine, &mut event, ctx, active));
            assert_eq!(event.target, target, "the routing target is back");
        });
    }
}
