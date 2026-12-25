//! R-JS-1 cells (`docs/plans/2026-11-vm-native-construct-r-js.md` §4.1,
//! "Cells"): the this-environment record shared by a non-arrow frame and the
//! arrows created in it.
//!
//! Written first (the #650 practice): the cells that exercise the observable
//! behaviour compiled and ran against the base; the cells that inspect the
//! new types (`FunctionObject::this_env`, `FrameThisEnv::gc_edge`, §1.3.1)
//! were enabled with them (stage 2).
//!
//! Expectations at the base (plan §2.2 / §4.1): C1-1, C1-2, C1-3, C1-10
//! red -> green (umbrella E-4: an arrow created before `super()` holds the
//! pre-allocated receiver, not the value `super()` rebinds); C1-3c, C1-7,
//! C1-9, C1-12, C1-13 "both" (green before and after); C1-8, C1-11 green
//! after only.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};

use super::super::frame::ThisEnvEdge;
use super::super::test_helpers::{bind_vm, with_bound_vm};
use super::super::value::{JsValue, NativeContext, Object, ObjectKind, ThisMode, VmError};
use super::super::Vm;
use super::{arm_gc_at_alloc, armed_gc_fired, POOL};

/// Append the minimal `html` / `body` tree under the document root `doc`.
fn build_doc(dom: &mut EcsDom, doc: elidex_ecs::Entity) {
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
}

/// Run `body` against a VM bound to a minimal document (`HTMLElement`,
/// `document` and the host constructors need the binding); unbinds afterwards
/// (also on panic, through [`with_bound_vm`]'s guard).
fn with_vm(body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            build_doc(dom, doc);
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference after this
            // call returns (the closure's `&mut` borrows end here).
            unsafe {
                bind_vm(vm, session, dom, doc);
            }
        },
        body,
    );
}

/// Evaluate `script` and assert it yields boolean `true`.
fn assert_true(script: &str, what: &str) {
    let mut r = None;
    with_vm(|vm| r = Some(vm.eval(script)));
    let r = r.expect("with_vm ran the body");
    match r {
        Ok(JsValue::Boolean(true)) => {}
        other => panic!("{what}: expected true, got {other:?}\n  script: {script}"),
    }
}

/// Number of live arrow-function objects (`ThisMode::Lexical` functions).
fn live_arrow_count(vm: &Vm) -> usize {
    vm.inner
        .objects
        .iter()
        .flatten()
        .filter(|o: &&Object| {
            matches!(&o.kind, ObjectKind::Function(fo) if fo.this_mode == ThisMode::Lexical)
        })
        .count()
}

// ---------------------------------------------------------------------
// E-4: an arrow created before `super()` sees the value `super()` binds
// ---------------------------------------------------------------------

/// C1-1 (red -> green): `HTMLElement`.
#[test]
fn c1_1_arrow_before_super_html_element() {
    assert_true(
        "class X extends HTMLElement { constructor(){ const f = () => this; super(); \
         this.same = f() === this } } \
         customElements.define('x-one', X); new X().same",
        "C1-1",
    );
}

/// C1-2 (red -> green): `DataTransfer` (`native_data_transfer_constructor`),
/// a valid (empty) init.
#[test]
fn c1_2_arrow_before_super_data_transfer() {
    assert_true(
        "class X extends DataTransfer { constructor(){ const f = () => this; super(); \
         this.same = f() === this } } new X().same",
        "C1-2",
    );
}

/// C1-3 (red -> green): `Touch`, a minimal valid init.
#[test]
fn c1_3_arrow_before_super_touch() {
    assert_true(
        "class X extends Touch { constructor(){ const f = () => this; \
         super({ identifier: 1, target: document.body }); this.same = f() === this } } \
         new X().same",
        "C1-3",
    );
}

/// C1-10 (red -> green): pure JS, the parent returns another object.
#[test]
fn c1_10_arrow_before_super_parent_returns_object() {
    assert_true(
        "class A { constructor(){ return {tag: 1} } } \
         class B extends A { constructor(){ const f = () => this; super(); this.r = f() } } \
         const b = new B(); b.tag === 1 && b.r === b",
        "C1-10",
    );
}

/// C1-3c (both): controls.  Base arrow; nested arrows; and the negative
/// control — an ordinary nested function has its own this-environment.
#[test]
fn c1_3c_controls() {
    assert_true(
        "class A { constructor(){ const f = () => this; this.ok = f() === this } } \
         new A().ok",
        "C1-3c base",
    );
    assert_true(
        "class A { m(){ return () => () => this } } const a = new A(); a.m()()() === a",
        "C1-3c nested arrows",
    );
    assert_true(
        "let g; function C(){ g = function(){ return this } } new C(); g() === undefined",
        "C1-3c negative control (ordinary nested function)",
    );
}
// Mutant (C1-3c, plan §4.1 C1-15): `Op::reads_this_environment(PushThis) = No`
// turns the base and nested-arrow controls red.

// ---------------------------------------------------------------------
// C1-6 (Rust): which arrows capture the record
// ---------------------------------------------------------------------

std::thread_local! {
    /// What `__thisEdge()` saw, in call order (test-only probe).
    static EDGES: std::cell::RefCell<Vec<ThisEnvEdge>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Test-only native `__thisEdge()`: records the calling JS frame's
/// `this_env.gc_edge()` (a native call pushes no frame, so the top frame is
/// the caller's, live).  Registered by this file only, never by host code.
fn native_this_edge(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let edge = ctx
        .vm
        .frames
        .last()
        .map(|f| f.this_env.gc_edge())
        .ok_or_else(|| VmError::internal("__thisEdge: no calling frame"))?;
    EDGES.with(|e| e.borrow_mut().push(edge));
    Ok(JsValue::Undefined)
}

fn take_edges() -> Vec<ThisEnvEdge> {
    EDGES.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

/// The `this_env` of the arrow function `v` names.
fn arrow_this_env(vm: &Vm, v: JsValue) -> Option<super::super::frame::ThisEnvId> {
    let JsValue::Object(id) = v else {
        panic!("not an object: {v:?}")
    };
    let ObjectKind::Function(fo) = &vm.inner.get_object(id).kind else {
        panic!("not a JS function")
    };
    assert_eq!(fo.this_mode, ThisMode::Lexical, "not an arrow");
    fo.this_env
}

/// C1-6 (Rust): an arrow whose body has no GetThisEnvironment consumer
/// leaves its `this_env` `None` and the creating frame's `gc_edge()`
/// `Value(_)`; observing arrows box the record once (`Cell(id)`), and two
/// of them share one `id` — the frame's.
#[test]
fn c1_6_observing_arrow_captures_once() {
    with_vm(|vm| {
        take_edges();
        let probe = vm
            .inner
            .create_native_function("__thisEdge", native_this_edge);
        vm.set_global("__thisEdge", JsValue::Object(probe));

        let no = vm
            .eval(
                "globalThis.mkNo = function(){ const n = () => 1; __thisEdge(); return n }; \
                 mkNo.call({})",
            )
            .unwrap();
        assert!(
            arrow_this_env(vm, no).is_none(),
            "C1-6: no consumer -> this_env None"
        );
        let edges = take_edges();
        assert!(
            matches!(edges.as_slice(), [ThisEnvEdge::Value(JsValue::Object(_))]),
            "C1-6: no observing arrow -> frame stays inline: {edges:?}"
        );

        vm.eval(
            "globalThis.mkYes = function(){ __thisEdge(); const a = () => this; __thisEdge(); \
             const b = () => this; __thisEdge(); return [a, b] }; \
             globalThis.pair = mkYes.call({});",
        )
        .unwrap();
        let ids: Vec<_> = (0..2)
            .map(|i| {
                let f = vm.eval(&format!("pair[{i}]")).unwrap();
                arrow_this_env(vm, f).expect("C1-6: observing arrow has a cell")
            })
            .collect();
        assert!(ids[0] == ids[1], "C1-6: one cell per frame");
        let edges = take_edges();
        match edges.as_slice() {
            [ThisEnvEdge::Value(_), ThisEnvEdge::Cell(c1), ThisEnvEdge::Cell(c2)] => {
                assert!(
                    *c1 == ids[0] && *c2 == ids[0],
                    "C1-6: the frame holds the arrows' cell"
                );
            }
            other => panic!("C1-6: expected Value, Cell, Cell; got {other:?}"),
        }
    });
}

// ---------------------------------------------------------------------
// GC cells
// ---------------------------------------------------------------------

/// C1-7 (both; a guard for the new trace edge): the arrow's cell after the
/// constructor returns.
/// Mutant: dropping the Function arm's `this_env` mark in `vm/gc/trace.rs`
/// turns it red (same commit as R-JS-1's stage 2).
#[test]
fn c1_7_arrow_cell_survives_after_constructor_returns() {
    with_vm(|vm| {
        // The collection runs between the two scripts.
        vm.eval("let f; class A { constructor(){ this.tag = 42; f = () => this } } new A();")
            .expect("setup");
        vm.inner.collect_garbage();
        assert_eq!(
            vm.eval("f().tag === 42").unwrap(),
            JsValue::Boolean(true),
            "C1-7"
        );
    });
}

/// C1-8 (GC; green after only — new code, no "before"): the box allocation.
/// `mk()` hands out an object reachable only through the call; the method
/// creates an observing arrow; the collection is placed at the first
/// allocation of the expression (the cell's allocation after stage 2).
#[test]
fn c1_8_box_allocation_under_gc() {
    with_vm(|vm| {
        vm.eval(&format!(
            "{POOL} pool.push({{ x: 7, m() {{ const a = () => this.x; return a() }} }});"
        ))
        .expect("setup");
        arm_gc_at_alloc(vm, 1);
        let r = vm.eval("mk().m()");
        assert!(armed_gc_fired(vm, 1), "C1-8: no collection was placed");
        assert_eq!(r.unwrap(), JsValue::Number(7.0), "C1-8");
    });
}
// Note (C1-8): at the base the first allocation is the arrow's function
// object, so the cell is also green there; it constrains stage 2's new
// allocation (the cell, rooting order §1.3.3).

/// C1-9 (GC, sole root; design invariant I-7): the suspended generator
/// frame's `Cell` is the only holder of the record and of the receiver.
/// The arrow is created (boxing the record) and dropped.
/// Mutant: the frame classifier's `Cell` arm skipped in `mark_frame` turns
/// it red (the path suspended frames go through, R-0b).
#[test]
fn c1_9_suspended_generator_cell_is_sole_root() {
    with_vm(|vm| {
        vm.eval(&format!("{POOL} pool.push({{ tag: 42 }});"))
            .unwrap();
        vm.inner.collect_garbage();
        let arrows_before = live_arrow_count(vm);
        vm.eval(
            "globalThis.it = (function* () { void (() => this); yield 1; yield this.tag }) \
             .call(mk());",
        )
        .expect("generator");
        assert_eq!(
            vm.eval("it.next().value").unwrap(),
            JsValue::Number(1.0),
            "C1-9: first resume creates and drops the arrow"
        );
        vm.inner.collect_garbage();
        // Control: the arrow is unreachable (no holder but the dropped temp).
        assert_eq!(
            live_arrow_count(vm),
            arrows_before,
            "C1-9 control: the dropped arrow must be collected"
        );
        // Enough allocations to reuse a freed slot (the
        // `tests_coroutine_creation_gc.rs` pattern), then collect again.
        vm.eval("for (let i = 0; i < 200; i++) { globalThis.junk = { i, j: [i] }; }")
            .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(
            vm.eval("it.next().value").unwrap(),
            JsValue::Number(42.0),
            "C1-9: receiver read through the cell after GC and slot reuse"
        );
    });
}

// ---------------------------------------------------------------------
// C1-11 sharing
// ---------------------------------------------------------------------

/// C1-11 (green after only; red under a per-arrow copy — mutant): two arrows
/// created before `super()` share one record, so after the constructor
/// returns both read the same object installed by BindThisValue.
#[test]
fn c1_11_two_arrows_share_one_cell() {
    assert_true(
        "globalThis.f1 = null; globalThis.f2 = null; \
         class A { constructor(){ return {tag: 1} } } \
         class B extends A { constructor(){ globalThis.f1 = () => this; \
         globalThis.f2 = () => this; super(); } } \
         const b = new B(); f1() === f2() && f1() === b && b.tag === 1",
        "C1-11",
    );
}
// Mutant (C1-11): `create_closure` copying the record per arrow instead of
// sharing one cell turns this red.

// ---------------------------------------------------------------------
// R-9: observation is defined at emission (C1-12 .. C1-15)
// ---------------------------------------------------------------------

/// C1-12 (both): computed member key — read in the arrow's own bytecode.
#[test]
fn c1_12_computed_member_key() {
    assert_true(
        "function o(){ return (() => class { [this.k]() { return 1 } })() } \
         new (o.call({k: 'm'}))().m() === 1",
        "C1-12",
    );
}

/// C1-13 (both): static computed key.
#[test]
fn c1_13_static_computed_key() {
    assert_true(
        "function p(){ return (() => class { static [this.k]() { return 2 } })() } \
         p.call({k: 's'}).s() === 2",
        "C1-13",
    );
}

/// C1-14 (JS part): a static field initializer is a function of its own with
/// the class as `this` (ECMA-262 §7.3.32 DefineField step 3.a), so the arrow
/// around the class neither provides nor captures it.
#[test]
fn c1_14_static_field_initializer_this_is_the_class() {
    assert_true(
        "function q(){ return (() => class { static x = this })() } \
         const C = q.call({}); C.x === C",
        "C1-14",
    );
}

/// C1-14 (Rust part).
#[test]
fn c1_14_instance_field_arrow_is_unobserved() {
    // In `() => class { x = this }` the read is in the initializers' own
    // function, not in the arrow: the arrow's `this_env` is `None`.
    with_vm(|vm| {
        let f = vm
            .eval("globalThis.mkI = function(){ return () => class { x = this } }; mkI()")
            .unwrap();
        assert!(
            arrow_this_env(vm, f).is_none(),
            "C1-14: instance field -> Unobserved"
        );
    });
}

/// C1-15 (Rust): controls of the emission rule.
#[test]
fn c1_15_controls_emission_rule() {
    // `() => class { static { this } }` and `() => ({ m(){ return this } })`
    // leave the arrow Unobserved (the read is in a non-arrow child);
    // `() => () => this` marks both arrows.
    // Mutant: `Op::reads_this_environment(PushThis) = No` turns C1-3c red;
    // mutant: the `Closure` arm ignoring the child's flag leaves the outer
    // arrow of `() => () => this` unmarked (C1-3c nested arrows red).
    // Raw-byte default constructors (`synthesize_default_class_ctor`) are
    // non-arrow functions, whose flag is `false` by definition.
    with_vm(|vm| {
        for (src, observed) in [
            ("() => class { static { this } }", false),
            ("() => ({ m(){ return this } })", false),
            ("() => () => this", true),
        ] {
            let v = vm
                .eval(&format!(
                    "globalThis.mkC = function(){{ return {src} }}; mkC()"
                ))
                .unwrap();
            assert_eq!(arrow_this_env(vm, v).is_some(), observed, "C1-15: `{src}`");
        }
    });
}

#[test]
fn second_super_preserves_dispatched_event_and_its_brand() {
    for parent in ["AbortController", "Event", "Array", "Map"] {
        assert_true(
            &format!(
                r"
            const dest = new AbortController().signal;
            const ev = new Event('x');
            let rejected = false, next = false;
            ev.keep = 42;
            dest.addEventListener('x', e => {{
                class A {{ constructor() {{return e;}} }}
                class B extends A {{ constructor() {{
                    super();
                    Object.setPrototypeOf(B,{parent});
                    try {{ super({}); }} catch(err) {{ rejected = err.name === 'ReferenceError' && this === e; }}
                }} }}
                new B();
            }});
            dest.addEventListener('x', e => {{ next = e === ev && e.currentTarget === dest; }});
            dest.dispatchEvent(ev);
            rejected && next && ev.type === 'x' && ev.keep === 42 && ev.currentTarget === null &&
                ev.target === dest && !('signal' in ev)
        ",
                if parent == "Event" { "'other'" } else { "" }
            ),
            parent,
        );
    }
}
