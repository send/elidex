//! B1.2d-i — **transient registered observers** (WHATWG DOM §4.3 / §4.2.3
//! "remove" step 15) end-to-end through real JS DOM mutations.
//!
//! A node removed from a subtree observed by an ancestor's `subtree:true`
//! observer keeps delivering records for mutations inside the now-detached
//! subtree until the next microtask delivery clears the transient (§4.3 "notify
//! mutation observers" step 6.3). These tests drive the full path: real
//! `removeChild` / move-adopt → `notify_one` creation hook → microtask delivery
//! → per-observer clear.
//!
//! Companion to [`super::integration`] (the B1 childList delivery wiring).

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::setup_with_root;

/// Create a detached element of `tag` and expose its wrapper as the JS global
/// `name`, returning the entity (registered in the identity map so the bridge
/// can resolve it back).
fn expose_detached(vm: &mut Vm, dom: &mut EcsDom, tag: &str, name: &str) -> elidex_ecs::Entity {
    let e = dom.create_element_ownerless_fixture(tag, Attributes::default());
    let wrapper = vm.inner.create_element_wrapper(e);
    vm.set_global(name, JsValue::Object(wrapper));
    e
}

#[test]
fn transient_delivers_detached_subtree_mutation_then_is_cleared() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    expose_detached(&mut vm, &mut dom, "div", "mid");
    expose_detached(&mut vm, &mut dom, "span", "child");
    expose_detached(&mut vm, &mut dom, "span", "child2");

    // `midHits` counts delivered records whose target is `mid` — i.e. mutations
    // inside the detached subtree that only a transient observer can carry.
    // All four mutations below run in ONE eval (one microtask window), so the
    // transient created by `removeChild(mid)` is still live when
    // `mid.appendChild(child)` runs.
    vm.eval(
        "globalThis.midHits = 0; \
         var mo = new MutationObserver(function(r){ \
           for (var i = 0; i < r.length; i++) { if (r[i].target === mid) globalThis.midHits++; } \
         }); \
         mo.observe(root, {childList:true, subtree:true}); \
         root.appendChild(mid); \
         root.removeChild(mid); \
         mid.appendChild(child);",
    )
    .unwrap();

    assert_eq!(
        vm.eval("midHits").unwrap(),
        JsValue::Number(1.0),
        "the detached-subtree mutation reached the ancestor observer via a transient"
    );

    // Next microtask window: the transient was cleared at the previous delivery
    // (step 6.3), and there is no re-observe — a further detached-subtree
    // mutation reaches no observer.
    vm.eval("mid.appendChild(child2);").unwrap();
    assert_eq!(
        vm.eval("midHits").unwrap(),
        JsValue::Number(1.0),
        "after the transient is cleared, the detached subtree is no longer observed"
    );
    vm.unbind();
}

#[test]
fn move_adopt_creates_transient_on_moved_node() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    expose_detached(&mut vm, &mut dom, "div", "mid");
    expose_detached(&mut vm, &mut dom, "div", "otherParent");
    expose_detached(&mut vm, &mut dom, "span", "child");

    // `mid` starts under the observed `root`, then is adopted by an unobserved
    // parent (move). The move's source-parent removal (target = old parent
    // `root`, §4.5 adopt) creates a transient on `mid`, so the subsequent
    // mutation inside `mid` still reaches `root`'s subtree observer.
    vm.eval(
        "globalThis.midHits = 0; \
         var mo = new MutationObserver(function(r){ \
           for (var i = 0; i < r.length; i++) { if (r[i].target === mid) globalThis.midHits++; } \
         }); \
         mo.observe(root, {childList:true, subtree:true}); \
         root.appendChild(mid); \
         otherParent.appendChild(mid); \
         mid.appendChild(child);",
    )
    .unwrap();

    assert_eq!(
        vm.eval("midHits").unwrap(),
        JsValue::Number(1.0),
        "move-adopt source removal created a transient that delivered the moved node's mutation"
    );
    vm.unbind();
}

#[test]
fn take_records_before_microtask_still_clears_transient() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    expose_detached(&mut vm, &mut dom, "div", "mid");
    expose_detached(&mut vm, &mut dom, "span", "child");
    expose_detached(&mut vm, &mut dom, "span", "child2");

    // Within one microtask window: remove `mid` (transient created), mutate the
    // detached subtree (one record for the observer via the transient), then call
    // `mo.takeRecords()` — which drains the record queue but must NOT drop the
    // observer from the pending notifySet, so the microtask still clears the
    // transient (step 6.3).
    vm.eval(
        "globalThis.midHits = 0; \
         var mo = new MutationObserver(function(r){ \
           for (var i = 0; i < r.length; i++) { if (r[i].target === mid) globalThis.midHits++; } \
         }); \
         mo.observe(root, {childList:true, subtree:true}); \
         root.appendChild(mid); \
         root.removeChild(mid); \
         mid.appendChild(child); \
         var taken = mo.takeRecords(); \
         globalThis.takenMid = 0; \
         for (var i = 0; i < taken.length; i++) { if (taken[i].target === mid) globalThis.takenMid++; }",
    )
    .unwrap();

    assert_eq!(
        vm.eval("takenMid").unwrap(),
        JsValue::Number(1.0),
        "the detached-subtree mutation was observed via the transient and taken synchronously"
    );

    // Next microtask window: the transient must have been cleared despite the
    // takeRecords() drain, so a further detached-subtree mutation reaches nothing.
    vm.eval("mid.appendChild(child2);").unwrap();
    assert_eq!(
        vm.eval("midHits").unwrap(),
        JsValue::Number(0.0),
        "transient cleared at the microtask even though takeRecords() drained the queue"
    );
    vm.unbind();
}

#[test]
fn reobserve_clears_outstanding_transient() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    expose_detached(&mut vm, &mut dom, "div", "mid");
    expose_detached(&mut vm, &mut dom, "span", "child");

    // Within one microtask window: remove `mid` (creates a transient), then
    // re-observe `root` — §4.3.1 observe step 8.1 clears the observer's
    // outstanding transients, so the detached-subtree mutation that follows is
    // no longer carried.
    vm.eval(
        "globalThis.midHits = 0; \
         var mo = new MutationObserver(function(r){ \
           for (var i = 0; i < r.length; i++) { if (r[i].target === mid) globalThis.midHits++; } \
         }); \
         mo.observe(root, {childList:true, subtree:true}); \
         root.appendChild(mid); \
         root.removeChild(mid); \
         mo.observe(root, {childList:true, subtree:true}); \
         mid.appendChild(child);",
    )
    .unwrap();

    assert_eq!(
        vm.eval("midHits").unwrap(),
        JsValue::Number(0.0),
        "re-observe cleared the transient before the detached-subtree mutation"
    );
    vm.unbind();
}

// Each eval ends at a real checkpoint. Keep setup free of observed writes.
fn check_text_detachment(action: &str, after: &str) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    setup_with_root(&mut vm, &mut session, &mut dom);
    vm.eval(
        r"
        globalThis.p = root.appendChild(document.createElement('p'));
        globalThis.e = p.appendChild(document.createTextNode(''));
        globalThis.options = {subtree:true, characterData:true, characterDataOldValue:true};
        globalThis.calls = 0; globalThis.hits = 0;
        globalThis.receive = function(records) {
            calls++;
            if (records.length === 1 && records[0].target === e &&
                records[0].type === 'characterData' && records[0].oldValue === '') hits++;
        }
    ",
    )
    .unwrap();
    assert_eq!(vm.eval(action).unwrap(), JsValue::Boolean(true), "{action}");
    assert_eq!(vm.eval(after).unwrap(), JsValue::Boolean(true), "{after}");
    vm.unbind();
}

#[test]
fn transient_without_records_expires_at_the_first_checkpoint() {
    check_text_detachment(
        "globalThis.mo = new MutationObserver(receive); mo.observe(p, options);
         p.removeChild(e); mo.takeRecords().length === 0",
        "e.data = 'late'; calls === 0 && mo.takeRecords().length === 0",
    );
}

#[test]
fn transient_edit_before_checkpoint_is_delivered_or_consumed_once() {
    for (read, expected) in [
        ("true", "calls === 1 && hits === 1"),
        (
            "var q = mo.takeRecords(); q.length === 1 && q[0].target === e && q[0].oldValue === ''",
            "calls === 0",
        ),
    ] {
        check_text_detachment(
            &format!(
                "globalThis.mo = new MutationObserver(receive); mo.observe(p, options);
                      p.removeChild(e); e.data = 'early'; {read}"
            ),
            &format!("e.data = 'late'; {expected} && mo.takeRecords().length === 0"),
        );
    }
}

#[test]
fn chained_transient_tracks_original_source_until_reobserve() {
    for (edit, expected) in [
        ("e.data = 'first'", 1),
        ("mo.observe(root, options); e.data = 'late'", 0),
        (
            "e.data = 'first'; mo.observe(root, options); e.data = 'late'",
            1,
        ),
    ] {
        check_text_detachment(
            &format!(
                "globalThis.mo = new MutationObserver(receive); mo.observe(root, options);
                      root.removeChild(p); p.removeChild(e); {edit}; calls === 0"
            ),
            &format!("calls === {expected} && hits === {expected}"),
        );
    }
}

#[test]
fn creation_order_decides_whether_callback_edit_precedes_transient_cleanup() {
    for (construct, expected) in [
        (
            "var a = new MutationObserver(edit), b = new MutationObserver(receive)",
            1,
        ),
        (
            "var b = new MutationObserver(receive), a = new MutationObserver(edit)",
            0,
        ),
    ] {
        check_text_detachment(
            &format!(
                "function edit() {{ e.data = 'inside'; }}
                      {construct}; b.observe(p, options); a.observe(root, {{childList:true}});
                      p.removeChild(e); root.removeChild(p); calls === 0"
            ),
            &format!("e.data === 'inside' && calls === {expected} && hits === {expected}"),
        );
    }
}

#[test]
fn callback_removal_schedules_another_cleanup_without_a_record() {
    check_text_detachment(
        "globalThis.mo = new MutationObserver(function(records) {
             receive(records);
             p.removeChild(e);
         });
         mo.observe(p, options); e.data = 'trigger'; calls === 0",
        "e.data = 'late'; calls === 1 && hits === 1 && mo.takeRecords().length === 0",
    );
}

#[test]
fn external_removal_clears_transients_at_the_embedder_checkpoint() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_, root) = setup_with_root(&mut vm, &mut session, &mut dom);
    let mid = expose_detached(&mut vm, &mut dom, "div", "mid");
    assert!(dom.append_child(root, mid));
    vm.eval(
        "globalThis.calls = 0;
             globalThis.mo = new MutationObserver(function() { calls++; });
             mo.observe(root, {attributes:true, subtree:true});",
    )
    .unwrap();
    let removal = elidex_script_session::apply_remove_child(&mut dom, root, mid).unwrap();
    vm.deliver_mutation_records(&[removal]);
    assert_eq!(
        vm.eval("mid.setAttribute('title', 'late'); calls === 0 && mo.takeRecords().length === 0")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// DOM §4.3 notify step 2 orders delivery by creation, even when the
/// characterData write makes Y pending before the removal makes X pending.
#[test]
fn later_observer_cannot_take_the_earlier_observers_removal() {
    check_text_detachment(
        "globalThis.order = '';
         globalThis.stolen = -1;
         var b = p.appendChild(document.createTextNode('B'));
         e.data = 'A';
         var x = new MutationObserver(function(records) {
             if (records.length === 1 && records[0].type === 'childList' &&
                 records[0].target === p && records[0].removedNodes[0] === b) order += 'X';
         });
         var y = new MutationObserver(function(records) {
             stolen = x.takeRecords().length;
             if (records.length === 1 && records[0].type === 'characterData' &&
                 records[0].target === e && records[0].oldValue === 'A') order += 'Y';
         });
         x.observe(p, {childList:true});
         y.observe(e, {characterData:true, characterDataOldValue:true});
         e.data = 'AB'; p.removeChild(b); order === ''",
        "order === 'XY' && stolen === 0",
    );
}

#[test]
fn normalize_transient_expires_after_the_checkpoint() {
    check_text_detachment(
        "globalThis.mo = new MutationObserver(receive); mo.observe(p, options);
         p.normalize(); e.data = 'immediate';
         var q = mo.takeRecords();
         q.length === 1 && q[0].type === 'characterData' && q[0].target === e &&
         q[0].oldValue === '' && calls === 0",
        "e.data = 'late'; calls === 0 && mo.takeRecords().length === 0",
    );
}
