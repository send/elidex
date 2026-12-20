//! GC-window pins for what an inlined JS call hands to its frame
//! (`#11-vm-receiver-unrooted-before-frame`).
//!
//! `push_js_call_frame` allocates the array of a rest parameter.  The object
//! that `do_new` made for `new F` is on no stack slot: the frame is its only
//! holder, so the frame has to be registered before that allocation.  In the
//! other calls here something else holds the receiver too (the operand stack
//! for a method, the caller's frame for `super()`); they pin that it stays so.
//!
//! Placement: `setup` makes every object the case needs, then the collection
//! is placed at the first `alloc_object` of `expr` that may collect, which is
//! the array (`do_new` disables GC around its instance).  Each case is first
//! evaluated without a collection to pin the expected value.

use super::helpers::arm_gc_at_alloc;
use super::POOL;
use crate::vm::{JsValue, Vm};

fn assert_survives(setup: &str, expr: &str, expected: f64) {
    for gc in [false, true] {
        let mut vm = Vm::new();
        vm.eval(&format!("{POOL} {setup}"))
            .expect("setup must succeed");
        if gc {
            arm_gc_at_alloc(&mut vm, 1);
        }
        let result = vm.eval(expr);
        assert!(
            !vm.inner.force_gc_before_next_alloc,
            "no collection was placed — `{expr}` never allocated"
        );
        match result {
            Ok(JsValue::Number(n)) if n == expected => {}
            other => panic!("{setup} {expr} (gc = {gc}): expected {expected}, got {other:?}"),
        }
    }
}

/// `-1` when the freed instance's id went to the array.
const NEW_C: &str = "var c = new C(1, 2); c instanceof C && !Array.isArray(c) ? c.n : -1";

#[test]
fn instance_survives_the_rest_array_of_a_class_constructor() {
    assert_survives(
        "class C { constructor(...r) { this.n = r.length } } globalThis.C = C;",
        NEW_C,
        2.0,
    );
}

#[test]
fn instance_survives_the_rest_array_of_a_function() {
    assert_survives(
        "globalThis.C = function (...r) { this.n = r.length };",
        NEW_C,
        2.0,
    );
}

/// A constructor the compiler makes for `extends` has a rest parameter.
#[test]
fn instance_survives_the_rest_array_of_a_default_derived_constructor() {
    assert_survives(
        "class A { constructor(a, b) { this.n = a + b } } \
         class C extends A {} globalThis.C = C;",
        NEW_C,
        3.0,
    );
}

#[test]
fn instance_survives_the_rest_array_of_a_super_call() {
    assert_survives(
        "class A { constructor(...r) { this.n = r.length } } \
         class C extends A { constructor(a, b) { super(a, b) } } globalThis.C = C;",
        NEW_C,
        2.0,
    );
}

/// The target of a bound constructor, and with it `new.target`, hangs on the
/// bound function alone, or on the operand stack once `do_new` has put the
/// bound arguments in front.
#[test]
fn new_target_survives_the_rest_array_of_a_bound_constructor() {
    for (bound, expected) in [("F.bind(null)", 8.0), ("F.bind(null, 0)", 9.0)] {
        assert_survives(
            &format!(
                "pool.push((function () {{ \
                   function F(...r) {{ this.n = new.target.k + r.length }} \
                   F.k = 7; return {bound} }})());"
            ),
            "var c = new (mk())(1); Array.isArray(c) ? -1 : c.n",
            expected,
        );
    }
}

/// The method is reachable through its receiver alone.
#[test]
fn receiver_and_method_survive_the_rest_array_of_a_method_call() {
    assert_survives(
        "pool.push({ t: 7, m(...r) { return this.t + r.length } });",
        "mk().m(1, 2)",
        9.0,
    );
}

#[test]
fn receiver_survives_the_rest_array_of_a_generator_method_call() {
    assert_survives(
        "pool.push({ t: 7, *m(...r) { yield this.t + r.length } });",
        "mk().m(1, 2).next().value",
        9.0,
    );
}

#[test]
fn receiver_survives_the_rest_array_of_an_async_method_call() {
    assert_survives(
        "pool.push({ t: 7, async m(...r) { globalThis.out = this.t + r.length } });",
        "mk().m(1, 2); out",
        9.0,
    );
}

/// `arguments` keeps an argument that the rest array also takes, and the one
/// before it.
#[test]
fn arguments_survive_the_rest_array() {
    assert_survives(
        "pool.push({ t: 2 }); pool.push({ t: 40 }); \
         globalThis.C = function (a, ...r) { this.n = arguments[0].t + arguments[1].t + r[0].t };",
        "var c = new C(mk(), mk()); c instanceof C && !Array.isArray(c) ? c.n : -1",
        44.0,
    );
}

/// `arguments` is made with GC off; the collection comes at the next object.
#[test]
fn instance_survives_the_creation_of_arguments() {
    assert_survives(
        "pool.push({ t: 2 }); \
         globalThis.C = function () { this.n = arguments[0].t; this.o = {} };",
        "var c = new C(mk()); c instanceof C && typeof c.o === 'object' ? c.n : -1",
        2.0,
    );
}
