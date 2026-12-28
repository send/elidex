//! `slotchange` microtask delivery + lifecycle (unbind clear of
//! wrappers / pending microtask) + R-loop regression
//! tests for the safety / spec edges Copilot surfaced.  See
//! [`super`] for shared helpers.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_script_session::SessionCore;

use super::super::super::test_helpers::bind_vm;
use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::{build_doc, MANUAL_SLOT_PRELUDE};

/// Run `setup_and_signal` (which must call `slot.assign(...)` and
/// install a listener bumping `globalThis.fired`), then read
/// `globalThis.fired` from a SECOND eval so the post-eval microtask
/// drain has a chance to dispatch.  Returns the observed counter.
fn fired_count_after_eval_boundary(setup_and_signal: &str) -> f64 {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let script = format!("globalThis.fired = 0; {MANUAL_SLOT_PRELUDE}{setup_and_signal}");
    vm.eval(&script).unwrap();
    let count = vm.eval("globalThis.fired").unwrap();
    vm.unbind();
    let JsValue::Number(n) = count else {
        panic!("expected number, got {count:?}");
    };
    n
}

#[test]
fn slotchange_fired_state_observable_after_eval_boundary() {
    // First eval signals slot + returns; post-eval `drain_microtasks`
    // fires slotchange.  Second eval reads `globalThis.fired`.
    let n = fired_count_after_eval_boundary(
        "globalThis.slot.addEventListener('slotchange', function () { globalThis.fired += 1; }); \
         globalThis.slot.assign(globalThis.child);",
    );
    assert!(
        (n - 1.0).abs() < f64::EPSILON,
        "expected slotchange to fire once, got {n}"
    );
}

#[test]
fn slotchange_dedup_per_drain() {
    // Multiple `slot.assign()` calls before the microtask checkpoint
    // collapse to a single `slotchange` per signal-slots set
    // membership rule (no duplicate entries).
    let n = fired_count_after_eval_boundary(
        "var c2 = document.createElement('span'); globalThis.host.appendChild(c2); \
         globalThis.slot.addEventListener('slotchange', function () { globalThis.fired += 1; }); \
         globalThis.slot.assign(globalThis.child); globalThis.slot.assign(c2);",
    );
    assert!(
        (n - 1.0).abs() < f64::EPSILON,
        "expected exactly one slotchange across two assigns, got {n}"
    );
}

#[test]
fn named_assignment_with_unchanged_membership_does_not_signal() {
    // Named distribution already published the default slot's member.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.fired = 0; \
         var host = document.createElement('div'); \
         document.body.appendChild(host); \
         var c = document.createElement('span'); \
         host.appendChild(c); \
         var sr = host.attachShadow({mode: 'open'}); \
         var slot = document.createElement('slot'); \
         sr.append(slot);",
    )
    .unwrap();
    // Finish the initial named assignment before testing the no-op.
    vm.eval(
        "slot.addEventListener('slotchange', function () { globalThis.fired += 1; }); \
         slot.assign(c);",
    )
    .unwrap();
    let count = vm.eval("globalThis.fired").unwrap();
    let JsValue::Number(n) = count else {
        panic!("expected number, got {count:?}");
    };
    assert_eq!(n, 0.0);
    vm.unbind();
}

#[test]
fn slotchange_listener_promise_then_runs_in_same_checkpoint() {
    // R1 finding #3: a microtask queued by a slotchange listener
    // body must run within the same `drain_microtasks` pass, not
    // be deferred to the next checkpoint.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.slot_fired = 0; globalThis.then_fired = 0; \
         var host = document.createElement('div'); \
         document.body.appendChild(host); \
         var c = document.createElement('span'); \
         host.appendChild(c); \
         var sr = host.attachShadow({mode: 'open', slotAssignment: 'manual'}); \
         var slot = document.createElement('slot'); \
         sr.append(slot); \
         slot.addEventListener('slotchange', function () { \
             globalThis.slot_fired += 1; \
             Promise.resolve().then(function () { globalThis.then_fired += 1; }); \
         }); \
         slot.assign(c);",
    )
    .unwrap();
    let slot_fired = vm.eval("globalThis.slot_fired").unwrap();
    let then_fired = vm.eval("globalThis.then_fired").unwrap();
    vm.unbind();
    let JsValue::Number(s) = slot_fired else {
        panic!("expected number, got {slot_fired:?}");
    };
    let JsValue::Number(t) = then_fired else {
        panic!("expected number, got {then_fired:?}");
    };
    assert_eq!(s, 1.0, "slotchange should fire once");
    assert_eq!(
        t, 1.0,
        "then() callback queued by listener should run in same checkpoint"
    );
}

#[test]
fn slotchange_signal_during_dispatch_runs_in_same_drain() {
    // Per WHATWG DOM §4.3: each "notify mutation observers"
    // microtask snapshots the signal-slots set before dispatching
    // its slotchange events.  A `slot.assign()` from inside a
    // listener body re-arms the coalescing flag and enqueues a NEW
    // `NotifyMutationObservers` microtask in the same drain pass —
    // so both slot1 and slot2 fire within the same eval boundary,
    // each through its own microtask checkpoint.  Earlier impl
    // (R1 snapshot-only at drain tail) incorrectly deferred slot2
    // to the next eval; R5 microtask-queue-ordering fix made the
    // spec-correct behavior observable.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.fired = []; globalThis.reentered = false; \
         var host = document.createElement('div'); \
         document.body.appendChild(host); \
         var c1 = document.createElement('span'); host.appendChild(c1); \
         var c2 = document.createElement('span'); host.appendChild(c2); \
         var sr = host.attachShadow({mode: 'open', slotAssignment: 'manual'}); \
         globalThis.slot1 = document.createElement('slot'); \
         globalThis.slot2 = document.createElement('slot'); \
         sr.append(globalThis.slot1); sr.append(globalThis.slot2); \
         globalThis.slot1.addEventListener('slotchange', function () { \
             globalThis.fired.push('s1'); \
             if (!globalThis.reentered) { \
                 globalThis.reentered = true; \
                 globalThis.slot2.assign(c2); \
             } \
         }); \
         globalThis.slot2.addEventListener('slotchange', function () { \
             globalThis.fired.push('s2'); \
         }); \
         globalThis.slot1.assign(c1);",
    )
    .unwrap();
    let observed = vm.eval("globalThis.fired.join(',')").unwrap();
    vm.unbind();
    let JsValue::String(sid) = observed else {
        panic!("expected string, got {observed:?}");
    };
    let s = vm.inner.strings.get_utf8(sid);
    assert_eq!(
        s, "s1,s2",
        "snapshot-and-re-enqueue: slot1 fires first, listener signals \
         slot2 which queues a fresh notify-MO microtask in same drain"
    );
}

#[test]
fn slotchange_ordered_in_microtask_queue_at_signal_time() {
    // R5 finding #4: the `NotifyMutationObservers` microtask is
    // enqueued at signal time, not at
    // drain-tail.  A `Promise.then(cb)` registered AFTER the
    // `slot.assign()` observes the post-slotchange state; one
    // registered BEFORE the assign still fires first.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.order = []; \
         var host = document.createElement('div'); \
         document.body.appendChild(host); \
         var c = document.createElement('span'); host.appendChild(c); \
         var sr = host.attachShadow({mode: 'open', slotAssignment: 'manual'}); \
         var slot = document.createElement('slot'); sr.append(slot); \
         slot.addEventListener('slotchange', function () { globalThis.order.push('sc'); }); \
         Promise.resolve().then(function () { globalThis.order.push('before'); }); \
         slot.assign(c); \
         Promise.resolve().then(function () { globalThis.order.push('after'); });",
    )
    .unwrap();
    let observed = vm.eval("globalThis.order.join(',')").unwrap();
    vm.unbind();
    let JsValue::String(sid) = observed else {
        panic!("expected string, got {observed:?}");
    };
    let s = vm.inner.strings.get_utf8(sid);
    assert_eq!(
        s, "before,sc,after",
        "notify-MO microtask interleaves with Promise reactions at signal time"
    );
}

#[test]
fn slot_assign_unchanged_list_does_not_signal_slotchange() {
    // R2 finding #2: WHATWG DOM §4.2.2.5 "assign slottables" step 2
    // — only signal a slot change when the resulting assigned-nodes
    // list differs from the prior list.  Repeated `slot.assign(c)`
    // with the SAME nodes across separate microtask checkpoints
    // must fire `slotchange` exactly once (initial change), not
    // twice.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // First eval: install listener, perform first assign (fires).
    vm.eval(&format!(
        "globalThis.fired = 0; {MANUAL_SLOT_PRELUDE} \
         globalThis.slot.addEventListener('slotchange', function () {{ globalThis.fired += 1; }}); \
         globalThis.slot.assign(globalThis.child);"
    ))
    .unwrap();
    let after_first = vm.eval("globalThis.fired").unwrap();
    let JsValue::Number(n1) = after_first else {
        panic!("expected number, got {after_first:?}");
    };
    assert!(
        (n1 - 1.0).abs() < f64::EPSILON,
        "first assign should fire once, got {n1}"
    );
    // Second eval: re-assign SAME node, then read counter.
    vm.eval("globalThis.slot.assign(globalThis.child);")
        .unwrap();
    let after_second = vm.eval("globalThis.fired").unwrap();
    vm.unbind();
    let JsValue::Number(n2) = after_second else {
        panic!("expected number, got {after_second:?}");
    };
    assert!(
        (n2 - 1.0).abs() < f64::EPSILON,
        "no-op re-assign should leave counter at 1, got {n2}"
    );
}

#[test]
fn slot_assign_empty_initial_does_not_signal() {
    // R6 finding #1: `slot.assign()` (no args) on a slot that has
    // never had a `SlotAssignment` component is a no-op vs. the
    // implicit-empty initial state.  No `slotchange` should fire.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(&format!(
        "globalThis.fired = 0; {MANUAL_SLOT_PRELUDE} \
         globalThis.slot.addEventListener('slotchange', function () {{ globalThis.fired += 1; }}); \
         globalThis.slot.assign();"
    ))
    .unwrap();
    let count = vm.eval("globalThis.fired").unwrap();
    vm.unbind();
    let JsValue::Number(n) = count else {
        panic!("expected number, got {count:?}");
    };
    assert_eq!(n, 0.0, "empty initial assign should not signal");
}

#[test]
fn slot_assign_cross_slot_dedup_fires_slotchange_at_both() {
    // R7 finding #3: WHATWG DOM §4.2.2.5 step 3 — assigning a node
    // to a second slot removes it from the first slot's assigned
    // list, and slotchange fires at BOTH slots.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.s1_fires = 0; globalThis.s2_fires = 0; \
         var host = document.createElement('div'); \
         document.body.appendChild(host); \
         globalThis.child = document.createElement('span'); host.appendChild(globalThis.child); \
         var sr = host.attachShadow({mode: 'open', slotAssignment: 'manual'}); \
         globalThis.s1 = document.createElement('slot'); \
         globalThis.s2 = document.createElement('slot'); \
         sr.append(globalThis.s1); sr.append(globalThis.s2); \
         globalThis.s1.addEventListener('slotchange', function () { globalThis.s1_fires += 1; }); \
         globalThis.s2.addEventListener('slotchange', function () { globalThis.s2_fires += 1; }); \
         globalThis.s1.assign(globalThis.child);",
    )
    .unwrap();
    let s1a = vm.eval("globalThis.s1_fires").unwrap();
    let s2a = vm.eval("globalThis.s2_fires").unwrap();
    vm.eval("globalThis.s2.assign(globalThis.child);").unwrap();
    let s1b = vm.eval("globalThis.s1_fires").unwrap();
    let s2b = vm.eval("globalThis.s2_fires").unwrap();
    let an1 = vm.eval("globalThis.s1.assignedNodes().length").unwrap();
    let an2 = vm
        .eval(
            "var arr = globalThis.s2.assignedNodes(); \
         (arr.length === 1 && arr[0] === globalThis.child) ? 1 : 0",
        )
        .unwrap();
    vm.unbind();
    let JsValue::Number(s1_first) = s1a else {
        panic!()
    };
    let JsValue::Number(s2_first) = s2a else {
        panic!()
    };
    let JsValue::Number(s1_second) = s1b else {
        panic!()
    };
    let JsValue::Number(s2_second) = s2b else {
        panic!()
    };
    let JsValue::Number(s1_len) = an1 else {
        panic!()
    };
    let JsValue::Number(s2_len) = an2 else {
        panic!()
    };
    assert_eq!(s1_first, 1.0, "s1 first assign should fire once");
    assert_eq!(s2_first, 0.0, "s2 no fire before its assign");
    assert_eq!(
        s1_second, 2.0,
        "s1 fires again on second eval (cross-slot removal)"
    );
    assert_eq!(s2_second, 1.0, "s2 fires from its own assignment");
    assert_eq!(s1_len, 0.0, "s1 list now empty (child moved to s2)");
    assert_eq!(s2_len, 1.0, "s2 list contains child");
}

// -------------------------------------------------------------------------
// Lifecycle / unbind regression
// -------------------------------------------------------------------------

/// Bind `vm`, attach a shadow root to a `<div>`, keep it in `globalThis.sr`,
/// unbind, and return the shadow root's entity.
fn retained_shadow_root(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
) -> Entity {
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
    let wrapper = vm.inner.create_element_wrapper(host);
    vm.set_global("host", JsValue::Object(wrapper));
    vm.eval("globalThis.sr = host.attachShadow({mode: 'open'});")
        .unwrap();
    vm.unbind();
    dom.get_shadow_root(host).expect("a shadow root")
}

/// Rebind to the same World and require `access` to throw a `TypeError`.
fn assert_throws_type_error_after_rebind(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
    access: &str,
) {
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
    let out = vm
        .eval(&format!(
            "var caught = null; \
             try {{ {access}; }} \
             catch (e) {{ caught = e; }} \
             (caught !== null && caught.name === 'TypeError') \
               ? 'ok' : 'fail:' + (caught && caught.name);"
        ))
        .unwrap();
    vm.unbind();
    let JsValue::String(sid) = out else {
        panic!("expected string, got {out:?}");
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "ok", "{access}");
}

#[test]
fn shadow_root_accessor_throws_after_unbind_and_rebind() {
    // The brand check looks up the `elidex_ecs::ShadowRoot` component on the
    // wrapper's entity: once that entity is destroyed, its index reused by
    // another node does not make the retained wrapper resolve.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let shadow_root = retained_shadow_root(&mut vm, &mut session, &mut dom, doc);
    assert!(dom.destroy_entity(shadow_root));
    let reuse = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert_eq!(reuse.id(), shadow_root.id());
    assert_ne!(reuse, shadow_root);
    assert_throws_type_error_after_rebind(&mut vm, &mut session, &mut dom, doc, "sr.host");
}

#[test]
fn require_node_arg_rejects_shadow_root_with_destroyed_entity() {
    // A retained ShadowRoot wrapper whose entity is destroyed is not a Node to
    // the IDL methods that take one.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let shadow_root = retained_shadow_root(&mut vm, &mut session, &mut dom, doc);
    assert!(dom.destroy_entity(shadow_root));
    assert_throws_type_error_after_rebind(
        &mut vm,
        &mut session,
        &mut dom,
        doc,
        "document.createElement('div').contains(sr)",
    );
}

#[test]
fn shadow_root_wrapper_survives_gc_while_host_alive() {
    // Post-H-migration: ShadowRoot wrappers live in the unified
    // `HostData::wrapper_cache` keyed by the shadow root's own
    // entity.  The cache pins the wrapper as long as the shadow
    // root entity is reachable in the ECS world; an unreferenced
    // `host.shadowRoot` therefore survives long enough for the next
    // read to return the SAME wrapper (identity + expando-property
    // continuity preserved).  Setup: attach, write an expando, drop
    // the local reference, force GC, re-read.  The expando must
    // survive.  Pre-H this invariant was carried by a dedicated
    // weak-through-owner `shadow_root_wrappers` cache; H-migration
    // (Lesson #276) folds that path into the standard wrapper-cache
    // mark.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.host = document.createElement('div'); \
         var sr1 = globalThis.host.attachShadow({mode: 'open'}); \
         sr1.expando = 42; \
         sr1 = null;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    let out = vm
        .eval(
            "var sr2 = globalThis.host.shadowRoot; \
         (sr2 !== null && sr2.expando === 42) ? 'ok' : 'fail:' + (sr2 && sr2.expando);",
        )
        .unwrap();
    vm.unbind();
    let JsValue::String(sid) = out else {
        panic!("expected string, got {out:?}");
    };
    assert_eq!(
        vm.inner.strings.get_utf8(sid),
        "ok",
        "expando on cached ShadowRoot wrapper should survive GC while host is alive"
    );
}

/// C1-pre G2 (PM 574): wrapping a never-wrapped entity while unbound is an
/// invariant violation (the prototype is chosen from `NodeKind` once, at first
/// allocation, and `NodeKind` is unreadable unbound).
#[test]
#[should_panic(expected = "create_element_wrapper allocates only while bound")]
fn create_element_wrapper_unbound_cache_miss_panics() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let some_entity =
        dom.create_element_ownerless_fixture("span", elidex_ecs::Attributes::default());
    vm.unbind();
    let _ = vm.inner.create_element_wrapper(some_entity);
}

/// A wrapper retained across `unbind` is a cache HIT and keeps working
/// (PM 556 D2); only the allocating miss is bound-only.
#[test]
fn create_element_wrapper_unbound_cache_hit_returns_the_retained_wrapper() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let e = dom.create_element_ownerless_fixture("span", elidex_ecs::Attributes::default());
    let bound = vm.inner.create_element_wrapper(e);
    vm.unbind();
    assert_eq!(vm.inner.create_element_wrapper(e), bound);
}

#[test]
fn slotchange_options_index_write_during_checkpoint() {
    super::super::super::test_helpers::with_page(|vm| {
        vm.eval(r"
            var host = document.createElement('div'), slot = document.createElement('slot');
            var option = document.createElement('option'), opts = document.createElement('select').options;
            host.attachShadow({mode:'open'}).appendChild(slot);
            host.appendChild(option);
            if (slot.assignedNodes()[0] !== option) throw Error('initial');
        ").unwrap();
        vm.eval(
            r"
            var count = 0;
            slot.addEventListener('slotchange', () => count++);
            queueMicrotask(() => { opts[0] = option; });
        ",
        )
        .unwrap();
        assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
        assert_eq!(
            vm.eval("opts[0] === option").unwrap(),
            JsValue::Boolean(true)
        );
    });
}

#[test]
fn slotchange_preserves_position_across_rebind() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(&format!(
        "{MANUAL_SLOT_PRELUDE}
        globalThis.log = '';
        slot.addEventListener('slotchange', () => log += 'S');
        globalThis.change = () => {{
            slot.assign(child);
            Promise.resolve().then(() => log += 'P');
        }};"
    ))
    .unwrap();
    let JsValue::Object(change) = vm.eval("change").unwrap() else {
        panic!()
    };
    vm.call(change, JsValue::Undefined, &[]).unwrap();
    vm.unbind();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner.drain_microtasks();
    let JsValue::String(log) = vm.eval("log").unwrap() else {
        panic!()
    };
    assert_eq!(vm.inner.strings.get_utf8(log), "SP");
    vm.unbind();
    assert!(!dom.has_signal_slots());
}

#[test]
fn slotchange_named_and_fallback_reserve_in_order() {
    super::super::super::test_helpers::with_page(|vm| {
        vm.eval(
            r#"
            var log = "", host = document.createElement("div");
            document.body.appendChild(host);
            var shadow = host.attachShadow({mode:"open"});
            var named = document.createElement("slot"), fallback = document.createElement("slot");
            named.name = "one"; shadow.appendChild(named); shadow.appendChild(fallback);
            named.addEventListener("slotchange", () => log += "N");
            fallback.addEventListener("slotchange", () => log += "F");
            var x = document.createElement("span"); x.setAttribute("slot","one");
            Promise.resolve().then(() => log += "P");
            host.appendChild(x);
            Promise.resolve().then(() => log += "Q");
            fallback.appendChild(document.createTextNode("fallback"));
            host.removeChild(x); host.appendChild(x);
        "#,
        )
        .unwrap();
        assert_eq!(vm.eval("log === 'PNFQ'").unwrap(), JsValue::Boolean(true));
    });
}

#[test]
fn slotchange_mixed_sources_share_one_ordered_set() {
    for (writes, expected) in [
        ("slot.assign(child); other.appendChild(x);", "MA"),
        ("other.appendChild(x); slot.assign(child);", "AM"),
    ] {
        super::super::super::test_helpers::with_page(|vm| {
            vm.eval(&format!(
                r#"{MANUAL_SLOT_PRELUDE}
                var other = document.createElement("div"), x = document.createElement("span");
                var auto = document.createElement("slot"), log = "";
                other.attachShadow({{mode:"open"}}).appendChild(auto);
                auto.addEventListener("slotchange", () => log += "A");
                slot.addEventListener("slotchange", () => log += "M");
                {writes}
                slot.assign(child);
                if (slot.assignedNodes()[0] !== child) throw Error("assignment");
            "#
            ))
            .unwrap();
            assert_eq!(
                vm.eval(&format!("log === '{expected}'")).unwrap(),
                JsValue::Boolean(true)
            );
        });
    }
}

#[test]
fn slotchange_snapshot_precedes_observer_reentry() {
    super::super::super::test_helpers::with_page(|vm| {
        vm.eval(
            r#"
            var log = "", host = document.createElement("div");
            var slot = document.createElement("slot");
            host.attachShadow({mode:"open"}).appendChild(slot);
            slot.addEventListener("slotchange", () => log += "S");
            var mo = new MutationObserver(() => {
                log += "M"; mo.disconnect(); host.innerHTML = "<b></b>";
            });
            mo.observe(host, { childList:true });
            Promise.resolve().then(() => log += "P");
            host.appendChild(document.createElement("i"));
            Promise.resolve().then(() => log += "Q");
        "#,
        )
        .unwrap();
        assert_eq!(vm.eval("log === 'PMSQS'").unwrap(), JsValue::Boolean(true));
    });
}

#[test]
fn slotchange_checkpoint_and_release_cover_direct_writes() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        r#"
        var host = document.createElement("section"), count = 0;
        document.body.appendChild(host);
        var slot = document.createElement("slot");
        host.attachShadow({mode:"open"}).appendChild(slot);
        slot.addEventListener("slotchange", () => count++);
    "#,
    )
    .unwrap();
    vm.unbind();
    let host = dom.query_by_tag("section")[0];
    let write = |dom: &mut EcsDom| {
        let child = dom.create_element_ownerless_fixture("b", Attributes::default());
        assert!(dom.append_child(host, child));
        assert!(dom.has_signal_slots());
    };
    write(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner.drain_microtasks();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    write(vm.inner.host_data.as_deref_mut().unwrap().dom());
    assert!(!vm.inner.mutation_observer_microtask_queued);
    vm.inner.drain_microtasks();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(2.0));
    write(vm.inner.host_data.as_deref_mut().unwrap().dom());
    vm.inner.schedule_pending_notifications();
    vm.unbind();
    assert!(vm.inner.mutation_observer_microtask_queued);
    vm.inner.drain_microtasks();
    assert!(!vm.inner.mutation_observer_microtask_queued);
    assert!(dom.has_signal_slots());
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert!(vm.inner.mutation_observer_microtask_queued);
    vm.inner.drain_microtasks();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(3.0));
    write(vm.inner.host_data.as_deref_mut().unwrap().dom());
    vm.inner.schedule_pending_notifications();
    vm.teardown_document();
    assert!(!vm.inner.mutation_observer_microtask_queued);
    assert!(!vm.inner.microtask_queue.iter().any(|task| matches!(
        task,
        super::super::super::natives_promise::Microtask::NotifyMutationObservers
    )));
    assert!(!dom.has_signal_slots());
}

#[test]
fn slotchange_range_and_markup_reserve_before_later_promises() {
    super::super::super::test_helpers::with_page(|vm| {
        vm.eval(
            r#"
            var host = document.createElement("section"), log = "";
            document.body.appendChild(host);
            var slot = document.createElement("slot");
            host.attachShadow({mode:"open"}).appendChild(slot);
            slot.addEventListener("slotchange", () => log += "S");
            var range = document.createRange();
            range.setStart(host, 0);
            Promise.resolve().then(() => log += "P");
            range.insertNode(document.createElement("b"));
            Promise.resolve().then(() => log += "Q");
        "#,
        )
        .unwrap();
        assert_eq!(vm.eval("log === 'PSQ'").unwrap(), JsValue::Boolean(true));
        vm.eval(
            r#"
            log = "";
            Promise.resolve().then(() => log += "P");
            host.innerHTML = "<i></i>";
            Promise.resolve().then(() => log += "Q");
        "#,
        )
        .unwrap();
        assert_eq!(vm.eval("log === 'PSQ'").unwrap(), JsValue::Boolean(true));
    });
}

#[test]
fn slotchange_skips_destroyed_slots_after_index_reuse() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let root = retained_shadow_root(&mut vm, &mut session, &mut dom, doc);
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    assert!(dom.append_child(root, slot));
    let child = dom.create_element_ownerless_fixture("i", Attributes::default());
    assert!(dom.append_child(slot, child));
    assert!(dom.has_signal_slots());
    assert!(dom.destroy_entity(slot));
    let reuse = dom.create_element_ownerless_fixture("slot", Attributes::default());
    assert_eq!(reuse.id(), slot.id());
    assert_ne!(reuse, slot);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eq!(
        super::super::super::host::html_slot_proto::fire_slot_change_signals(
            &mut vm.inner,
            vec![slot],
        ),
        0
    );
    let wrapper = vm.inner.create_element_wrapper(reuse);
    vm.set_global("replacement", JsValue::Object(wrapper));
    vm.eval("var count = 0; replacement.addEventListener('slotchange', () => count++);")
        .unwrap();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(0.0));
    vm.unbind();
    assert!(!dom.has_signal_slots());
}

#[test]
fn slotchange_throws_preserve_later_slots_and_reentrant_delivery() {
    super::super::super::test_helpers::with_page(|vm| {
        vm.eval(
            r"
            var log = '', host = document.createElement('div');
            var root = host.attachShadow({mode:'open'});
            var a = document.createElement('slot'), b = document.createElement('slot');
            b.name = 'b';
            root.appendChild(a); root.appendChild(b);
            a.addEventListener('slotchange', () => { log += 'A'; throw Error('slot'); });
            b.addEventListener('slotchange', () => log += 'B');
            var mo = new MutationObserver(() => {
                log += 'M'; mo.disconnect();
                host.appendChild(document.createElement('span'));
                throw Error('observer');
            });
            mo.observe(host, {childList:true});
            host.appendChild(document.createElement('i'));
            var child = document.createElement('b');
            child.setAttribute('slot', 'b');
            host.appendChild(child);
            Promise.resolve().then(() => log += 'P');
        ",
        )
        .unwrap();
        let JsValue::String(log) = vm.eval("log").unwrap() else {
            panic!()
        };
        assert_eq!(vm.inner.strings.get_utf8(log), "MABPA");
    });
}
