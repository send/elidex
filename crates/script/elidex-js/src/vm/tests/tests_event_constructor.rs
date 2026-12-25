//! Tests for `new Event(type, init)` / `new CustomEvent(type, init)`
//! (DOM §2.5 Constructing events and §2.4 Interface CustomEvent).
//!
//! Covers:
//! - EventInit dictionary parsing (bubbles / cancelable / composed)
//! - `new` gate (call-mode throws TypeError)
//! - Required first argument (absent → TypeError)
//! - Non-string type coercion (Symbol throws, others coerce)
//! - Default values (null target/currentTarget, eventPhase 0, isTrusted false)
//! - Prototype chain: `instance → Event.prototype → Object.prototype`
//! - `CustomEvent.prototype → Event.prototype`
//! - Event member receiver checks and property descriptors
//! - `timeStamp` is non-zero (monotonic origin shared with
//!   `performance.now()`)
//! - Core-9 shape slot layout invariant (S2 lock-in test)

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::{eval_bool, eval_number, eval_string};

// ---------------------------------------------------------------------------
// Constructor basics
// ---------------------------------------------------------------------------

#[test]
fn new_event_type_is_first_arg() {
    assert_eq!(eval_string("new Event('click').type"), "click");
}

#[test]
fn new_event_defaults_bubbles_cancelable_composed_false() {
    assert!(!eval_bool("new Event('click').bubbles"));
    assert!(!eval_bool("new Event('click').cancelable"));
    assert!(!eval_bool("new Event('click').composed"));
}

#[test]
fn new_event_init_bubbles_read() {
    assert!(eval_bool("new Event('x', {bubbles: true}).bubbles"));
}

#[test]
fn new_event_init_cancelable_and_bubbles() {
    assert!(eval_bool(
        "new Event('x', {bubbles: true, cancelable: true}).cancelable"
    ));
    assert!(eval_bool(
        "new Event('x', {bubbles: true, cancelable: true}).bubbles"
    ));
}

#[test]
fn new_event_default_target_and_phase_are_null_zero() {
    // WHATWG §2.2: a freshly-constructed event has no target yet;
    // eventPhase is NONE (0).  Both are mutated when dispatchEvent
    // starts walking the propagation path.
    assert!(matches!(
        Vm::new().eval("new Event('x').target").unwrap(),
        JsValue::Null
    ));
    assert!(matches!(
        Vm::new().eval("new Event('x').currentTarget").unwrap(),
        JsValue::Null
    ));
    assert_eq!(eval_number("new Event('x').eventPhase"), 0.0);
}

#[test]
fn new_event_is_trusted_is_false() {
    // WHATWG §2.1: script-dispatched events are NOT trusted (UA-
    // generated events set isTrusted=true; script construction does
    // not).
    assert!(!eval_bool("new Event('x').isTrusted"));
}

#[test]
fn new_event_timestamp_is_positive_number() {
    // DOM §2.5 / HR-Time §7.1: timeStamp is monotonic ms since the time origin
    // (shared with performance.now via VmInner::start_instant).  Two
    // events in quick succession should still both be non-negative
    // finite numbers; ordering is not tested here.
    assert!(eval_bool("new Event('x').timeStamp >= 0"));
    assert!(eval_bool("isFinite(new Event('x').timeStamp)"));
}

// ---------------------------------------------------------------------------
// `new` gate (WebIDL [Constructor])
// ---------------------------------------------------------------------------

#[test]
fn event_call_without_new_throws_type_error() {
    let mut vm = Vm::new();
    let check = vm
        .eval(
            "var caught = null; \
             try { Event('click'); } catch (e) { caught = e.name; } caught;",
        )
        .unwrap();
    match check {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected string, got {other:?}"),
    }
}

#[test]
fn event_no_args_throws_type_error() {
    let mut vm = Vm::new();
    let check = vm
        .eval(
            "var caught = null; \
             try { new Event(); } catch (e) { caught = e.name; } caught;",
        )
        .unwrap();
    match check {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected string, got {other:?}"),
    }
}

#[test]
fn event_symbol_type_throws_type_error() {
    // ToString on a Symbol throws (existing `coerce::to_string`
    // behaviour).  We assert the error name only; the message
    // contains "Symbol" (implementation detail) but tests tie to
    // `name === 'TypeError'` to stay robust across minor phrasing
    // changes.
    let mut vm = Vm::new();
    let check = vm
        .eval(
            "var caught = null; \
             try { new Event(Symbol.iterator); } catch (e) { caught = e.name; } caught;",
        )
        .unwrap();
    match check {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected string, got {other:?}"),
    }
}

#[test]
fn event_init_getter_throw_propagates() {
    // WHATWG dictionary coercion: getters on the init object may
    // fire and their exceptions propagate out of the constructor.
    let mut vm = Vm::new();
    let check = vm
        .eval(
            "var caught = null; \
             try { \
                new Event('x', { get bubbles() { throw new Error('boom'); } }); \
             } catch (e) { caught = e.message; } caught;",
        )
        .unwrap();
    match check {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "boom"),
        other => panic!("expected string, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Prototype chain (WHATWG §2.2)
// ---------------------------------------------------------------------------

#[test]
fn event_prototype_chain_ends_at_object_prototype() {
    // Instance → Event.prototype direct hop.
    assert!(eval_bool(
        "Object.getPrototypeOf(new Event('x')) === Event.prototype",
    ));
    // Event.prototype → Object.prototype (second hop).  The `Object`
    // global in this VM is a methods bag without a `.prototype` own
    // property, so `Object.prototype` literally evaluates to
    // `undefined`; reaching the real Object.prototype requires
    // allocating a plain object and peeking its `__proto__` (which
    // goes through the same chain the instance uses).
    assert!(eval_bool(
        "Object.getPrototypeOf(Event.prototype) === Object.getPrototypeOf({})",
    ));
}

#[test]
fn event_global_has_prototype_property() {
    // Diagnostic: Event constructor exposes `.prototype` referencing
    // the same object an instance inherits from.  Pinpoints broken
    // ctor wiring vs broken prototype chain.
    assert!(eval_bool(
        "Event.prototype === Object.getPrototypeOf(new Event('x'))",
    ));
    assert!(eval_bool("typeof Event.prototype === 'object'"));
}

#[test]
fn event_instance_constructor_is_event() {
    assert!(eval_bool("new Event('x').constructor === Event"));
}

#[test]
fn event_prototype_preventdefault_brand_check() {
    assert!(eval_bool(
        r#"
        const e = new Event("x", {cancelable:true});
        ["preventDefault","stopPropagation","stopImmediatePropagation","composedPath"].every(k => {
            const f = Event.prototype[k];
            f.call(e);
            try { f.call({}); } catch (err) { return err.name === "TypeError"; }
            return false;
        }) && e.defaultPrevented
    "#
    ));
}

// ---------------------------------------------------------------------------
// CustomEvent (WHATWG §2.4)
// ---------------------------------------------------------------------------

#[test]
fn new_custom_event_detail_default_null() {
    // WHATWG §2.4 `any detail = null;` — missing init or missing
    // `detail` key both default to JS null.
    assert!(matches!(
        Vm::new().eval("new CustomEvent('x').detail").unwrap(),
        JsValue::Null
    ));
    assert!(matches!(
        Vm::new().eval("new CustomEvent('x', {}).detail").unwrap(),
        JsValue::Null
    ));
}

#[test]
fn new_custom_event_detail_passthrough() {
    // Object detail is preserved as an own-property (first payload key of the
    // custom_event shape).  Deep property access confirms the slot
    // value is the original object, not a clone or toString'd form.
    assert_eq!(
        eval_number("new CustomEvent('x', {detail: {foo: 42}}).detail.foo"),
        42.0,
    );
    // Primitive detail (number) flows through untouched.
    assert_eq!(eval_number("new CustomEvent('x', {detail: 7}).detail"), 7.0,);
}

#[test]
fn custom_event_prototype_chains_to_event_prototype() {
    assert!(eval_bool(
        "Object.getPrototypeOf(CustomEvent.prototype) === Event.prototype",
    ));
    assert!(eval_bool(
        "new CustomEvent('x').constructor === CustomEvent",
    ));
}

#[test]
fn custom_event_inherits_event_members() {
    // CustomEvent instance reaches Event's own methods/accessors via
    // its prototype chain.  `preventDefault()` on a non-cancelable
    // event is a no-op; `defaultPrevented` then stays false — the
    // point of the test is method REACHABILITY, not semantics.
    assert_eq!(eval_string("new CustomEvent('x').type"), "x");
    assert!(eval_bool(
        "typeof new CustomEvent('x').preventDefault === 'function'",
    ));
    assert!(eval_bool(
        "typeof new CustomEvent('x').stopPropagation === 'function'",
    ));
}

#[test]
fn custom_event_without_new_throws() {
    let mut vm = Vm::new();
    let check = vm
        .eval(
            "var caught = null; \
             try { CustomEvent('x'); } catch (e) { caught = e.name; } caught;",
        )
        .unwrap();
    match check {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "TypeError"),
        other => panic!("expected string, got {other:?}"),
    }
}

#[test]
fn event_attributes_are_prototype_getters_except_trust() {
    assert!(eval_bool(
        r#"
        const e = new Event("x");
        const d = Object.getOwnPropertyDescriptor(e, "isTrusted");
        Object.getOwnPropertyNames(e).join() === "isTrusted" &&
        d.enumerable && !d.configurable && d.set === undefined &&
        d.get === Object.getOwnPropertyDescriptor(new CustomEvent("y"), "isTrusted").get &&
        ["type","target","srcElement","currentTarget","eventPhase","bubbles","cancelable",
         "defaultPrevented","composed","timeStamp","isTrusted"].every(k => {
            const desc = k === "isTrusted" ? d : Object.getOwnPropertyDescriptor(Event.prototype,k);
            if (!desc.enumerable || desc.configurable !== (k !== "isTrusted") ||
                desc.set !== undefined || desc.get.call(e) !== e[k]) return false;
            try { desc.get.call(Object.create(Event.prototype)); }
            catch (err) { return err.name === "TypeError"; }
            return false;
        })
    "#
    ));
}

#[test]
fn event_member_and_instance_key_order() {
    // Web IDL §3.7.3 and DOM §2.2, supported members in IDL order.
    assert!(eval_bool(
        r"
        const attrs = 'type,target,srcElement,currentTarget,eventPhase,bubbles,cancelable,defaultPrevented,composed,timeStamp';
        const e = new Event('x'), sym = Symbol();
        e.a = 1; e[sym] = 2; e[2] = 3;
        const keys = [];
        for (const k in e) keys.push(k);
        Object.getOwnPropertyNames(Event.prototype).join() === attrs +
            ',composedPath,stopPropagation,stopImmediatePropagation,preventDefault,constructor' &&
        Object.keys(e).join() === '2,isTrusted,a' && Object.getOwnPropertySymbols(e)[0] === sym &&
        keys.slice(0,13).join() === '2,isTrusted,a,' + attrs
    "
    ));
}

#[test]
fn event_constructor_never_promotes_a_previous_super_result() {
    assert!(eval_bool(
        r"
        const kept = {k:7};
        class B {constructor(){return kept}}
        class X extends B {constructor(){super(); Object.setPrototypeOf(X,Event); super('x')}}
        let refused = false;
        try { new X() } catch (err) { refused = err.name === 'ReferenceError'; }
        let rejected = false;
        try { Event.prototype.preventDefault.call(kept); }
        catch (e) { rejected = e.name === 'TypeError'; }
        refused && rejected && kept.k === 7 && Object.keys(kept).join() === 'k'
    "
    ));
}

#[test]
fn event_accessors_reject_strict_assignment_and_trust_deletion() {
    assert!(eval_bool(
        r"
        const e = new Event('x');
        function write(k) { 'use strict'; e[k] = 7; }
        const ok = ['target','type','defaultPrevented','isTrusted'].every(k => {
            try { write(k); } catch (ex) { return ex.name === 'TypeError'; }
            return false;
        });
        function remove() { 'use strict'; delete e.isTrusted; }
        let blocked = false;
        try { remove(); } catch (ex) { blocked = ex.name === 'TypeError'; }
        ok && blocked && e.srcElement === null && e.target === null &&
            e.type === 'x' && !e.isTrusted
    "
    ));
}

#[test]
fn prototype_replacement_does_not_change_the_interface() {
    assert!(eval_bool(
        r"
        class Derived extends InputEvent {}
        const e = new Derived('input');
        const get = InputEvent.prototype.getTargetRanges;
        const derived = Object.getPrototypeOf(e) === Derived.prototype;
        Object.setPrototypeOf(e, null);
        const fake = new Event('input');
        Object.setPrototypeOf(fake, InputEvent.prototype);
        let blocked = false;
        try { get.call(fake); } catch(ex) { blocked = ex.name === 'TypeError'; }
        blocked && derived && get.call(e).length === 0
    "
    ));
}
