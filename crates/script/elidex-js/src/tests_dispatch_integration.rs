//! PR3 C12: end-to-end dispatch integration tests.
//!
//! Drives the full path: register listeners via JS `addEventListener`,
//! call `script_dispatch_event` (the public dispatch entry point that
//! every shell uses), and observe both the return value (`prevented`)
//! and side-effects via JS-side global sentinels.
//!
//! These tests cover the most-load-bearing dispatch scenarios —
//! bubble / capture / stop / once / passive — on the VM engine.
//! The point is to confirm that PR3's per-commit unit
//! tests compose into spec-conforming dispatch when the shared
//! 3-phase machinery in `elidex-script-session` plays the lead.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::{EventPayload, KeyboardEventInit, MouseEventInit};
use elidex_script_session::event_dispatch::{script_dispatch_event, DispatchEvent};
use elidex_script_session::{HostDriver, ScriptContext, SessionCore};

use crate::engine::ElidexJsEngine;
use crate::tests_engine_common::with_bound_ctx;
use crate::vm::value::JsValue;

/// Construct an unbound engine + session + dom with a fresh
/// `document_root`.  Callers create their DOM tree, then bind the VM through a
/// fresh `ScriptContext` (`with_bound_ctx`, ctx first).
fn fresh_unbound() -> (ElidexJsEngine, SessionCore, EcsDom, Entity) {
    let engine = ElidexJsEngine::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (engine, session, dom, doc)
}

/// Convenience: read a boolean global the listener was supposed to set.
fn get_bool(engine: &mut ElidexJsEngine, name: &str) -> bool {
    matches!(engine.vm().get_global(name), Some(JsValue::Boolean(true)))
}

#[test]
fn listener_fires_on_at_target_phase() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    // Expose the target wrapper as a global so JS can call
    // addEventListener on it.
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "globalThis.fired = false;
             el.addEventListener('click', function () { globalThis.fired = true; });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        assert!(get_bool(engine, "fired"));
    });
}

#[test]
fn prevent_default_returns_true_from_dispatch() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("a", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval("el.addEventListener('click', function (e) { e.preventDefault(); });")
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        let prevented = script_dispatch_event(engine, &mut event, ctx, active);

        assert!(
            prevented,
            "preventDefault inside listener must propagate to dispatch return value"
        );
    });
}

#[test]
fn event_bubbles_through_parent() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let outer_w = engine.vm().inner.create_element_wrapper(outer);
        let inner_w = engine.vm().inner.create_element_wrapper(inner);
        engine.vm().set_global("outer", JsValue::Object(outer_w));
        engine.vm().set_global("inner", JsValue::Object(inner_w));

        engine
            .vm()
            .eval(
                "globalThis.outerFired = false;
             globalThis.innerFired = false;
             outer.addEventListener('click', function () { globalThis.outerFired = true; });
             inner.addEventListener('click', function () { globalThis.innerFired = true; });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", inner);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        assert!(get_bool(engine, "innerFired"), "at-target listener");
        assert!(get_bool(engine, "outerFired"), "bubble-phase listener");
    });
}

/// Codex PR327 R4 (boa parity): the post-dispatch checkpoint
/// `script_dispatch_event` runs (`drain_reactions`) must deliver same-window
/// tasks a listener enqueued — not just custom-element reactions. A `click`
/// listener that calls `window.postMessage` enqueues a task; the `message`
/// listener must observe it within the dispatch turn. Read via `get_global`
/// (NOT `eval`, which would self-drain and mask a missing post-dispatch drain).
#[test]
fn dispatch_drains_same_window_tasks_enqueued_by_listeners() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                "globalThis.msg = 0;
             window.addEventListener('message', function (e) { globalThis.msg = e.data; });
             el.addEventListener('click', function () { window.postMessage(42, '*'); });",
            )
            .unwrap();
        // The setup eval registered listeners but posted nothing.
        assert!(
            matches!(engine.vm().get_global("msg"), Some(JsValue::Number(n)) if n == 0.0),
            "no message before dispatch"
        );

        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        // The click listener enqueued a `postMessage` task (a same-window task, not
        // a microtask — the per-listener `run_microtasks` does not drain it); the
        // post-dispatch `drain_reactions` must deliver it. Read directly — `eval`
        // would self-drain and hide the gap.
        assert!(
            matches!(engine.vm().get_global("msg"), Some(JsValue::Number(n)) if n == 42.0),
            "post-dispatch drain_reactions must deliver listener-enqueued same-window tasks"
        );
    });
}

#[test]
fn stop_propagation_blocks_bubble_phase() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let outer_w = engine.vm().inner.create_element_wrapper(outer);
        let inner_w = engine.vm().inner.create_element_wrapper(inner);
        engine.vm().set_global("outer", JsValue::Object(outer_w));
        engine.vm().set_global("inner", JsValue::Object(inner_w));

        engine
            .vm()
            .eval(
                "globalThis.outerFired = false;
             globalThis.innerFired = false;
             outer.addEventListener('click', function () { globalThis.outerFired = true; });
             inner.addEventListener('click', function (e) {
                 globalThis.innerFired = true;
                 e.stopPropagation();
             });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", inner);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        assert!(get_bool(engine, "innerFired"));
        assert!(
            !get_bool(engine, "outerFired"),
            "stopPropagation must prevent bubble-phase listener"
        );
    });
}

#[test]
fn capture_phase_listener_fires_before_target() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let outer_w = engine.vm().inner.create_element_wrapper(outer);
        let inner_w = engine.vm().inner.create_element_wrapper(inner);
        engine.vm().set_global("outer", JsValue::Object(outer_w));
        engine.vm().set_global("inner", JsValue::Object(inner_w));

        // Outer is in capture phase, fires FIRST; we use a counter to
        // confirm ordering.
        engine
            .vm()
            .eval(
                "globalThis.order = '';
             outer.addEventListener('click', function () { globalThis.order += 'O'; }, true);
             inner.addEventListener('click', function () { globalThis.order += 'I'; });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", inner);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        let JsValue::String(sid) = engine.vm().get_global("order").unwrap() else {
            panic!("order must be a string");
        };
        assert_eq!(
            engine.vm().inner.strings.get_utf8(sid),
            "OI",
            "capture (outer) must fire before at-target (inner)"
        );
    });
}

/// Soundness regression for slot `#11-bound-safe-dispatch-dom-aliasing`.
///
/// Drives the BOUND dispatch path with a listener that MUTATES the DOM, under
/// the SOUND driving order the real shell uses: build the `ScriptContext`
/// ONCE, `bind` the engine THROUGH it (the bound `*mut EcsDom` is derived from
/// `ctx.dom`), and never create a fresh `&mut dom` afterward — dispatch is
/// then driven by passing `&mut ctx` through, which reborrows the `ctx` struct
/// but never `*ctx.dom`.
///
/// Before the bound-safe-dispatch fix, `script_dispatch_event_core` reborrowed
/// `&mut *ctx.dom` at the plan-build / retarget / once-removal sites,
/// invalidating the engine's bound `dom_ptr` under Stacked Borrows, so the
/// subsequent `call_listener` (which reads/mutates the DOM through that
/// now-invalidated pointer) was UB. With the fix, dispatch routes every dom
/// access through `engine.bound_dom_mut()` — the SAME `dom_ptr` — so there is
/// ONE derivation chain and no reborrow of `ctx.dom` while bound.
///
/// The assertions check BOTH halves: the listener fired (a global flag), and
/// its DOM mutations (`setAttribute` + `appendChild`) are visible when we read
/// the `EcsDom` back after `unbind` + dropping `ctx` — proving the engine
/// mutated the very `EcsDom` that `ctx.dom` aliases.
///
/// **Miri note**: this behavioral test asserts under the normal runner. It was
/// kept out of miri because the listener's DOM mutation reached a Stacked-Borrows
/// bug in `elidex_ecs::EcsDom::dispatch_event`'s take-and-restore guard. That
/// guard no longer uses raw pointers (`#11-ecs-dispatch-depth-raw-ptr-soundness`),
/// so the reason is gone; whether this test now runs clean under miri has not
/// been measured. The Stacked-Borrows validation of the bound dispatch routing
/// lives in the sibling [`bound_dispatch_routing_is_stacked_borrows_clean`].
#[test]
#[allow(unsafe_code)]
fn bound_dispatch_listener_dom_mutation_is_sound_and_visible() {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    // Build `ctx` ONCE, then bind THROUGH it: the raw `*mut EcsDom` the VM
    // stores is derived from `ctx.dom`, and from here on nothing reborrows
    // `*ctx.dom`, so that raw pointer stays valid for the whole bracket.
    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // SAFETY: `ctx` (and thus `ctx.session`/`ctx.dom`) outlives the bracket and
    // is not reborrowed until `unbind`; the dispatch below routes dom access
    // through the bound pointer via `bound_dom_mut`, per the bound-safe contract.
    unsafe { HostDriver::bind(&mut engine, &mut ctx) };

    let wrapper = engine.vm().inner.create_element_wrapper(target);
    engine.vm().set_global("el", JsValue::Object(wrapper));
    engine
        .vm()
        .eval(
            "globalThis.fired = false;
             el.addEventListener('click', function () {
                 globalThis.fired = true;
                 el.setAttribute('data-fired', 'yes');
                 el.appendChild(document.createElement('span'));
             });",
        )
        .unwrap();

    let mut event = DispatchEvent::new_composed("click", target);
    let active = engine.active_document();
    script_dispatch_event(&mut engine, &mut event, &mut ctx, active);

    assert!(
        get_bool(&mut engine, "fired"),
        "bound-path listener must fire"
    );

    HostDriver::unbind(&mut engine);
    let _ = ctx;

    // Read the mutations back through the same `EcsDom` `ctx.dom` aliased: if the
    // single-derivation-chain routing held, the engine's bound-pointer mutations
    // landed in THIS `dom`.
    assert_eq!(
        dom.get_attribute(target, "data-fired"),
        Some("yes".into()),
        "listener's setAttribute must be visible in the shared EcsDom"
    );
    assert_eq!(
        dom.children(target).len(),
        1,
        "listener's appendChild must be visible in the shared EcsDom"
    );
}

/// Focused Stacked-Borrows validation of the bound-safe DISPATCH routing
/// (slot `#11-bound-safe-dispatch-dom-aliasing`), isolated from DOM mutation.
///
/// Same sound driving order as
/// [`bound_dispatch_listener_dom_mutation_is_sound_and_visible`] (build `ctx`
/// once, `bind` through it, never reborrow `*ctx.dom`), but the listener only
/// READS the event and sets a JS global — it does not mutate the DOM. That
/// kept it clear of a Stacked-Borrows bug in `EcsDom::dispatch_event`'s
/// take-and-restore guard, since fixed
/// (`#11-ecs-dispatch-depth-raw-ptr-soundness`). This isolates the fix under test: the full bound 3-phase walk
/// (`build_propagation_path` / `call_listener`,
/// plus the handler reconcile) runs entirely through the
/// engine's bound `dom_ptr`, never a fresh `ctx.dom` reborrow. The raw
/// `onclick` content attribute on `outer` is there to exercise the
/// event-handler reconcile path (`ensure_event_handler_current` →
/// `reconcile_event_handler` → lazy compile), which `addEventListener`
/// listeners skip. Re-verified clean under
/// `cargo +nightly miri test` (Stacked Borrows) with the handler entry,
/// 2026-11-01 (miri 0.1.0 75a75c3e0a 2026-09-26). Before the fix,
/// dispatch's `&mut *ctx.dom` reborrows invalidated the bound pointer and this
/// test tripped miri at `call_listener`.
#[test]
#[allow(unsafe_code)]
fn bound_dispatch_routing_is_stacked_borrows_clean() {
    let mut engine = ElidexJsEngine::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(doc, outer));
    assert!(dom.append_child(outer, inner));

    let mut ctx = ScriptContext::new(&mut session, &mut dom, doc);
    // SAFETY: `ctx` outlives the bracket and is not reborrowed until `unbind`;
    // dispatch routes dom access through the bound pointer via `bound_dom_mut`.
    unsafe { HostDriver::bind(&mut engine, &mut ctx) };

    let outer_w = engine.vm().inner.create_element_wrapper(outer);
    let inner_w = engine.vm().inner.create_element_wrapper(inner);
    engine.vm().set_global("outer", JsValue::Object(outer_w));
    engine.vm().set_global("inner", JsValue::Object(inner_w));
    // Listeners READ the event only (no DOM mutation). A capture + bubble +
    // once listener exercises retarget + the once-removal borrow of the bound
    // dom, all off the single derivation chain.
    engine
        .vm()
        .eval(
            "globalThis.log = '';
             outer.addEventListener('click', function (e) { globalThis.log += 'C' + e.type; }, true);
             inner.addEventListener('click', function () { globalThis.log += 'T'; }, { once: true });
             outer.addEventListener('click', function () { globalThis.log += 'B'; });
             outer.setAttribute('onclick', \"globalThis.log += 'H'\");",
        )
        .unwrap();

    let mut event = DispatchEvent::new_composed("click", inner);
    let active = engine.active_document();
    script_dispatch_event(&mut engine, &mut event, &mut ctx, active);

    let JsValue::String(sid) = engine.vm().get_global("log").unwrap() else {
        panic!("log must be a string");
    };
    assert_eq!(
        engine.vm().inner.strings.get_utf8(sid),
        "CclickTBH",
        "capture → at-target(once) → bubble → bubble-phase onclick handler (lazily \
         compiled by the bound reconcile) must all fire through bound dispatch"
    );

    HostDriver::unbind(&mut engine);
    let _ = ctx;
}

#[test]
fn once_listener_auto_removed_after_first_invocation() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "globalThis.count = 0;
             el.addEventListener('click', function () { globalThis.count += 1; }, { once: true });",
            )
            .unwrap();

        let mut e1 = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut e1, ctx, active);
        let mut e2 = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut e2, ctx, active);

        let count = engine.vm().get_global("count").unwrap();
        assert_eq!(
            count,
            JsValue::Number(1.0),
            "once:true listener must fire exactly once across two dispatches"
        );
    });
}

#[test]
fn once_signal_listener_prunes_abort_back_ref() {
    // Regression for the {once, signal} interaction: when a listener
    // registered with both `{once: true}` and `{signal}` fires once,
    // the auto-removal path goes through `Engine::remove_listener`
    // (in `event_dispatch::dispatch_phase`) — not through
    // `removeEventListener`.  Both paths must scrub the AbortSignal
    // back-ref index, otherwise repeated `addEventListener({once,
    // signal})` + dispatch cycles leak entries in
    // `abort_listener_back_refs` and the per-signal back-ref
    // HashMap.
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "globalThis.c = new AbortController();
             el.addEventListener('click', function () {}, {once: true, signal: c.signal});",
            )
            .unwrap();

        // Pre-dispatch: one back-ref entry, listener registered.
        assert_eq!(
            engine.vm().inner.abort_listener_back_refs.len(),
            1,
            "back-ref should exist before the listener fires"
        );

        // Fire the event — `{once}` auto-removal triggers
        // `Engine::remove_listener`, which must also scrub the back-ref.
        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        assert_eq!(
            engine.vm().inner.abort_listener_back_refs.len(),
            0,
            "{{once,signal}} auto-removal must prune `abort_listener_back_refs`"
        );

        // The per-signal HashMap must also be empty so a subsequent
        // `controller.abort()` does no spurious detach work.
        let signal_id = match engine.vm().eval("c.signal;").unwrap() {
            JsValue::Object(id) => id,
            other => panic!("c.signal is not an object: {other:?}"),
        };
        let removals_count = engine
            .vm()
            .inner
            .abort_signal_states
            .get(&signal_id)
            .map_or(usize::MAX, |s| s.bound_listener_removals.len());
        assert_eq!(
            removals_count, 0,
            "per-signal `bound_listener_removals` must drop the entry too"
        );
    });
}

#[test]
fn passive_listener_prevent_default_does_not_propagate_to_return() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "el.addEventListener('touchstart',
                function (e) { e.preventDefault(); },
                { passive: true });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("touchstart", target);
        let active = engine.active_document();
        let prevented = script_dispatch_event(engine, &mut event, ctx, active);

        assert!(
            !prevented,
            "passive listener's preventDefault must not affect dispatch outcome"
        );
    });
}

#[test]
fn mouse_event_payload_visible_to_listener() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("button", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "globalThis.x = -1;
             globalThis.y = -1;
             el.addEventListener('click', function (e) {
                 globalThis.x = e.clientX;
                 globalThis.y = e.clientY;
             });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("click", target);
        event.payload = EventPayload::Mouse(MouseEventInit {
            client_x: 75.0,
            client_y: 99.0,
            ..Default::default()
        });
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        assert_eq!(engine.vm().get_global("x").unwrap(), JsValue::Number(75.0));
        assert_eq!(engine.vm().get_global("y").unwrap(), JsValue::Number(99.0));
    });
}

#[test]
fn keyboard_event_key_property_visible() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("input", Attributes::default());
    assert!(dom.append_child(doc, target));

    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));

        engine
            .vm()
            .eval(
                "globalThis.last_key = '';
             el.addEventListener('keydown', function (e) { globalThis.last_key = e.key; });",
            )
            .unwrap();

        let mut event = DispatchEvent::new_composed("keydown", target);
        event.payload = EventPayload::Keyboard(KeyboardEventInit {
            key: "Escape".into(),
            code: "Escape".into(),
            ..Default::default()
        });
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);

        let JsValue::String(sid) = engine.vm().get_global("last_key").unwrap() else {
            panic!("last_key must be a string");
        };
        assert_eq!(engine.vm().inner.strings.get_utf8(sid), "Escape");
    });
}

#[test]
fn invocation_snapshot_ua_dispatch_observes_additions_between_passes() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            globalThis.log=[];
            el.addEventListener('click',()=>log.push('B'));
            el.addEventListener('click',()=>{
                log.push('C');
                el.addEventListener('click',()=>log.push('late'),true);
                el.addEventListener('click',()=>log.push('new'));
            },true);
        ",
            )
            .unwrap();
        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);
        engine
            .vm()
            .eval("if(log.join(',')!=='C,B,new')throw Error(log.join(','))")
            .unwrap();
    });
}

#[test]
fn composed_path_ua_reads_return_distinct_arrays() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            globalThis.independent=false;
            el.addEventListener('click',e=>{
                const first=e.composedPath();
                first.length=0;
                const second=e.composedPath();
                globalThis.independent=first!==second && second[0]===el;
            });
        ",
            )
            .unwrap();
        let mut event = DispatchEvent::new_composed("click", target);
        let active = engine.active_document();
        script_dispatch_event(engine, &mut event, ctx, active);
        assert!(get_bool(engine, "independent"));
    });
}

#[test]
fn retained_event_ua_shares_identity_and_cleans_up() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            globalThis.saved=null;
            globalThis.shared=false;
            el.addEventListener('click',e=>{ globalThis.saved=e; e.preventDefault(); },true);
            el.addEventListener('click',e=>{
                globalThis.shared=e===saved && e.defaultPrevented && e.currentTarget===el;
                e.stopPropagation();
            });
        ",
            )
            .unwrap();
        let mut event = DispatchEvent::new_composed("click", target);
        event.cancelable = true;
        let active = engine.active_document();
        assert!(script_dispatch_event(engine, &mut event, ctx, active));
        engine.vm().eval("globalThis.cleaned=saved.target===el && saved.currentTarget===null && saved.eventPhase===0 && saved.composedPath().length===0 && saved.defaultPrevented;").unwrap();
        assert!(get_bool(engine, "shared"));
        assert!(get_bool(engine, "cleaned"));
        assert!(event.composed_path.is_empty());
        assert!(!event.flags.propagation_stopped);
    });
}

#[test]
fn retained_event_ua_focus_tracks_shadow_endpoints() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, host));
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Closed)
        .unwrap();
    let a = dom.create_element_ownerless_fixture("input", Attributes::default());
    let b = dom.create_element_ownerless_fixture("input", Attributes::default());
    assert!(dom.append_child(root, a));
    assert!(dom.append_child(root, b));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        for (name, node) in [("a", a), ("b", b), ("host", host)] {
            let wrapper = engine.vm().inner.create_element_wrapper(node);
            engine.vm().set_global(name, JsValue::Object(wrapper));
        }
        engine
            .vm()
            .eval(
                r"
            a.addEventListener('focusout',e=>{
                globalThis.saved=e;
                globalThis.inside=e.target===a && e.srcElement===a && e.relatedTarget===b;
            });
            a.addEventListener('click',e=>{ globalThis.outer=e; e.stopImmediatePropagation(); });
        ",
            )
            .unwrap();
        let active = engine.active_document();
        let mut focus = DispatchEvent::new_composed("focusout", a);
        focus.payload = EventPayload::Focus(elidex_plugin::FocusEventInit {
            related_target: Some(b.to_bits().get()),
        });
        script_dispatch_event(engine, &mut focus, ctx, active);
        let mut click = DispatchEvent::new_composed("click", a);
        script_dispatch_event(engine, &mut click, ctx, active);
        engine
            .vm()
            .eval(
                r"
            globalThis.cleared=saved.target===null && saved.srcElement===null && saved.relatedTarget===null;
            globalThis.adjusted=outer.target===host && outer.srcElement===host && outer.currentTarget===null;
        ",
            )
            .unwrap();
        assert!(get_bool(engine, "inside"));
        assert!(get_bool(engine, "cleared"));
        assert!(get_bool(engine, "adjusted"));
        assert_eq!(click.target, a);
        assert!(!click.flags.immediate_propagation_stopped);
    });
}

#[test]
fn retained_event_ua_checkpoint_and_nested_dispatch() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            globalThis.blocked=false;
            el.addEventListener('inner',e=>{ globalThis.nested=e!==outer; });
            el.addEventListener('click',e=>{
                globalThis.outer=e;
                try { el.dispatchEvent(e); } catch (_) { globalThis.blocked=true; }
                el.dispatchEvent(new Event('inner'));
                Promise.resolve().then(()=>e.preventDefault());
            },{passive:true,once:true});
            el.addEventListener('click',e=>{ globalThis.back=e===outer && !e.defaultPrevented; });
        ",
            )
            .unwrap();
        let active = engine.active_document();
        let mut event = DispatchEvent::new_composed("click", target);
        event.cancelable = true;
        assert!(!script_dispatch_event(engine, &mut event, ctx, active));
        for flag in ["blocked", "nested", "back"] {
            assert!(get_bool(engine, flag), "{flag}");
        }
        engine.vm().eval("el.dispatchEvent(outer);").unwrap();
    });
}

#[test]
fn retained_event_passive_keydown_covers_callback_cleanup() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("input", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            el.addEventListener('keydown',e=>{
                Promise.resolve().then(()=>{
                    e.preventDefault();
                    globalThis.passiveIgnored=!e.defaultPrevented;
                });
            },{passive:true});
        ",
            )
            .unwrap();
        let active = engine.active_document();
        let mut key = DispatchEvent::new_composed("keydown", target);
        key.cancelable = true;
        key.payload = EventPayload::Keyboard(KeyboardEventInit {
            key: "Tab".into(),
            ..Default::default()
        });
        assert!(!script_dispatch_event(engine, &mut key, ctx, active));
        assert!(!key.flags.default_prevented);
        assert!(get_bool(engine, "passiveIgnored"));
        engine
            .vm()
            .eval(
                r"
            el.addEventListener('keydown',e=>{
                globalThis.uncanceled=!e.defaultPrevented;
                e.preventDefault();
            });
        ",
            )
            .unwrap();
        assert!(script_dispatch_event(engine, &mut key, ctx, active));
        assert!(get_bool(engine, "uncanceled"));
    });
}

#[test]
fn retained_event_preserves_page_descriptors() {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine.vm().eval(r"
            globalThis.reads=0;
            el.addEventListener('click',e=>{
                globalThis.kept=e;
                Object.defineProperty(e,'currentTarget',{value:42,writable:false,configurable:false});
                Object.defineProperty(e,'eventPhase',{get(){reads++;return 73;},configurable:true});
            },true);
            el.addEventListener('click',e=>{
                globalThis.during=e.currentTarget===42 && e.eventPhase===73 && e.target===el;
            });
        ").unwrap();
        let active = engine.active_document();
        let mut event = DispatchEvent::new_composed("click", target);
        script_dispatch_event(engine, &mut event, ctx, active);
        engine
            .vm()
            .eval(
                r"
            globalThis.after=kept.currentTarget===42 && kept.eventPhase===73 && reads===2 &&
                kept.target===el && kept.composedPath().length===0;
        ",
            )
            .unwrap();
        assert!(get_bool(engine, "during"));
        assert!(get_bool(engine, "after"));
    });
}

/// Capture an actual trusted UA event before calling the public JS entry.
fn check_trusted_redispatch(script: &str) {
    let (mut engine, mut session, mut dom, doc) = fresh_unbound();
    let target = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(doc, target));
    with_bound_ctx(&mut engine, &mut session, &mut dom, doc, |engine, ctx| {
        let wrapper = engine.vm().inner.create_element_wrapper(target);
        engine.vm().set_global("el", JsValue::Object(wrapper));
        engine
            .vm()
            .eval(
                r"
            el.addEventListener('click', e => {
                globalThis.saved = e;
                try { el.dispatchEvent(e); }
                catch (err) {
                    globalThis.rejected = err.name === 'InvalidStateError' && e.isTrusted === true;
                }
            }, {once:true});
        ",
            )
            .unwrap();
        let active = engine.active_document();
        let mut event = DispatchEvent::new_composed("click", target);
        event.cancelable = true;
        assert!(!script_dispatch_event(engine, &mut event, ctx, active));
        assert!(get_bool(engine, "rejected"));
        engine
            .vm()
            .eval(
                r"
            globalThis.initial = saved.isTrusted === true &&
                new Event('click').isTrusted === false;
        ",
            )
            .unwrap();
        assert!(get_bool(engine, "initial"));
        engine.vm().eval(script).unwrap();
        assert!(get_bool(engine, "passed"), "{script}");
    });
}

#[test]
fn trusted_redispatch_clears_before_node_listener() {
    check_redispatch_listener("document.createElement('div')");
}

#[test]
fn trusted_redispatch_clears_before_vm_listener() {
    check_redispatch_listener("new AbortController().signal");
}

fn check_redispatch_listener(receiver: &str) {
    check_trusted_redispatch(&format!(
        r"
            const dest = {receiver};
            Object.freeze(saved);
            dest.addEventListener('click', e => {{
                globalThis.during = e === saved && e.isTrusted === false;
                e.preventDefault();
                throw 1;
            }});
            const result = dest.dispatchEvent(saved);
            globalThis.passed = during && result === false && saved.isTrusted === false;
        "
    ));
}

#[test]
fn trusted_redispatch_without_listeners() {
    check_trusted_redispatch(
        "globalThis.passed = el.dispatchEvent(saved) && saved.isTrusted === false;",
    );
}

#[test]
fn trusted_redispatch_after_dictionary_conversion() {
    check_trusted_redispatch(
        r"
        saved.extra = 1;
        delete saved.extra;
        globalThis.passed = el.dispatchEvent(saved) && saved.isTrusted === false;
    ",
    );
}

#[test]
fn trusted_redispatch_does_not_invoke_page_accessors() {
    check_trusted_redispatch(
        r"
        let calls = 0;
        let blocked = false;
        try { Object.defineProperty(saved, 'isTrusted', {
            configurable: true, get() { calls++; }, set(v) { calls++; }
        }); } catch (e) { blocked = e.name === 'TypeError'; }
        el.dispatchEvent(saved);
        const desc = Object.getOwnPropertyDescriptor(saved, 'isTrusted');
        globalThis.passed = blocked && calls === 0 && !desc.configurable && !saved.isTrusted;
    ",
    );
}
