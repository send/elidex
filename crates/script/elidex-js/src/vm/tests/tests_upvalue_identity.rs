//! Upvalue identity: one binding = one cell (ECMA-262 §9.1 environment
//! record identity, observed through closure capture).
//!
//! Closures over one binding share one cell, while the frame is live and after it exits. A scope entered again (in a loop)
//! holds a new binding, with a cell of its own.

use super::eval_number;

#[test]
fn share_after_frame_exit() {
    // P10 shape.
    assert_eq!(
        eval_number(
            "const mk = function () { let x = 0; return [() => ++x, () => x]; }; \
             const p = mk(); p[0](); p[1]();"
        ),
        1.0
    );
}

#[test]
fn share_while_frame_live() {
    assert_eq!(
        eval_number(
            "const f = function () { let x = 0; \
               const a = () => ++x; const b = () => x; \
               a(); a(); return b(); }; f();"
        ),
        2.0
    );
}

#[test]
fn share_three_closures_after_exit() {
    assert_eq!(
        eval_number(
            "const mk = function () { let x = 0; \
               return [() => ++x, () => x, () => (x += 10)]; }; \
             const p = mk(); p[0](); p[2](); p[1]();"
        ),
        11.0
    );
}

#[test]
fn share_nested_transitive_capture() {
    // The inner function captures `x` through the middle function's
    // upvalue; all three observers must see one cell after exit.
    assert_eq!(
        eval_number(
            "const mk = function () { let x = 0; \
               const mid = () => () => ++x; \
               return [mid(), () => x, mid()]; }; \
             const p = mk(); p[0](); p[2](); p[1]();"
        ),
        2.0
    );
}

#[test]
fn share_across_generator_yield() {
    assert_eq!(
        eval_number(
            "function* g() { let x = 0; \
               const a = () => ++x; const b = () => x; \
               yield [a, b]; a(); yield 0; a(); } \
             const it = g(); const p = it.next().value; \
             it.next(); it.next(); p[1]();"
        ),
        2.0
    );
}

#[test]
fn share_generator_closure_created_after_resume() {
    // Second closure is created after a yield/resume cycle: it must reuse
    // the cell the first closure created before the yield.
    assert_eq!(
        eval_number(
            "function* g() { let x = 0; \
               const a = () => ++x; yield a; \
               const b = () => x; yield b; } \
             const it = g(); const a = it.next().value; const b = it.next().value; \
             a(); it.next(); b();"
        ),
        1.0
    );
}

#[test]
fn independent_calls_do_not_share() {
    // Control: separate frames, separate cells.
    assert_eq!(
        eval_number(
            "const mk = function () { let x = 0; return [() => ++x, () => x]; }; \
             const p1 = mk(); const p2 = mk(); p1[0](); p2[1]();"
        ),
        0.0
    );
}

#[test]
fn distinct_locals_do_not_share() {
    // Control: two different slots in one frame stay independent.
    assert_eq!(
        eval_number(
            "const mk = function () { let x = 0; let y = 100; \
               return [() => ++x, () => y]; }; \
             const p = mk(); p[0](); p[1]();"
        ),
        100.0
    );
}

#[test]
fn live_caller_frame_cell_is_not_reused_by_callee() {
    // Control: while the outer frame's cell for slot N is still Open, a
    // callee capturing *its own* slot N must get a distinct cell.
    assert_eq!(
        eval_number(
            "const outer = function () { let x = 1; const ox = () => x; \
               const inner = function () { let y = 2; const iy = () => y; return iy(); }; \
               return inner() * 10 + ox(); }; outer();"
        ),
        21.0
    );
}

/// `[expression, expected]`; every one reads a binding through another closure than the one that wrote it.
fn check(cases: &[(&str, f64)]) {
    for (source, expected) in cases {
        let got = eval_number(source);
        assert!(
            (got - expected).abs() < f64::EPSILON,
            "{got} != {expected}: {source}"
        );
    }
}

#[test]
fn share_every_binding_outside_a_loop() {
    check(&[
        // A getter and a setter; the module pattern; two levels.
        ("const o = (() => { let v = 1; return { get v() { return v; }, set v(n) { v = n; } }; })(); o.v = 5; o.v;", 5.0),
        ("const m = (() => { let n = 0; const inc = () => { n++; }; return { inc, read: () => n }; })(); m.inc(); m.inc(); m.read();", 2.0),
        ("const f = () => { let n = 0; return { on: () => () => { n += 1; }, read: () => () => n }; }; const o = f(); o.on()(); o.read()();", 1.0),
        // Parameters (plain, default, pattern), `var`, a function declaration.
        ("const p = ((x) => [() => ++x, () => x])(1); p[0](); p[1]();", 2.0),
        ("const p = ((x = 1) => [() => ++x, () => x])(); p[0](); p[1]();", 2.0),
        ("const p = (({ x }) => [() => ++x, () => x])({ x: 1 }); p[0](); p[1]();", 2.0),
        ("const p = (() => { var x = 1; return [() => ++x, () => x]; })(); p[0](); p[1]();", 2.0),
        ("const p = (() => { let g = f; function f() { return 1; } return [() => { f = () => 7; }, () => f()]; })(); p[0](); p[1]();", 7.0),
        // A `var` in a loop is the function's binding.
        ("const p = (() => { const r = []; for (var i = 0; i < 2; i++) r.push(() => ++i, () => i); return r; })(); p[0](); p[3]();", 3.0),
        // A block, a labelled block, `if`, `switch`, `catch`, a `try` body that is left early, `finally`.
        ("let p; a: { let x = 1; p = [() => ++x, () => x]; break a; } p[0](); p[1]();", 2.0),
        ("let p; { let x = 1; p = [() => ++x, () => x]; } p[0](); p[1]();", 2.0),
        ("const p = ((c) => { if (c) { let x = 1; return [() => ++x, () => x]; } })(true); p[0](); p[1]();", 2.0),
        ("const p = ((c) => { switch (c) { case 1: let x = 1; return [() => ++x, () => x]; } })(1); p[0](); p[1]();", 2.0),
        ("const p = ((c) => { try { throw c; } catch (x) { return [() => ++x, () => x]; } })(1); p[0](); p[1]();", 2.0),
        ("const p = (() => { try { let x = 1; return [() => ++x, () => x]; } finally {} })(); p[0](); p[1]();", 2.0),
        ("const p = (() => { let r; try {} finally { let x = 1; r = [() => ++x, () => x]; } return r; })(); p[0](); p[1]();", 2.0),
        // A function inside a loop: each call has a frame of its own, and shares within it.
        ("const r = []; for (let i = 0; i < 2; i++) r.push((() => { let x = i; return [() => ++x, () => x]; })()); r[0][0](); r[0][0](); r[1][0](); r[0][1]() * 10 + r[1][1]();", 22.0),
    ]);
}

/// The compiler emits a `finally` body once per way into it.  Whichever way is taken, its closures share a binding of the
/// function, and one of the body itself.
#[test]
fn share_in_a_finally_body_on_every_way_into_it() {
    for way in ["", "return 0;", "throw 0;"] {
        for (outside, inside) in [("let x = 1;", ""), ("", "let x = 1;")] {
            let source = format!(
                "let p; try {{ (() => {{ {outside} try {{ {way} }} finally {{ {inside} p = [() => ++x, () => x]; }} }})(); }} \
                 catch (e) {{}} p[0](); p[1]();"
            );
            check(&[(source.as_str(), 2.0)]);
        }
    }
}

/// `arguments` has its own elements (it is unmapped in all code, until
/// `#11-vm-legacy-mapped-arguments`), and is itself one binding.
#[test]
fn arguments_is_one_binding_apart_from_the_parameters() {
    check(&[
        ("const p = (function (x) { return [() => ++x, () => arguments[0]]; })(1); p[0](); p[1]();", 1.0),
        ("const p = (function () { return [() => { arguments[0] = 7; }, () => arguments[0]]; })(1); p[0](); p[1]();", 7.0),
    ]);
}

/// The frame of an async function comes back from `await` at another place on the stack.
#[test]
fn share_across_await() {
    let mut vm = super::super::Vm::new();
    vm.eval(
        "globalThis.p = null;
         (async () => {
             let x = 0;
             const inc = () => ++x;
             await null;
             inc();
             p = [inc, () => x];
             await null;
             inc();
         })();",
    )
    .unwrap();
    assert_eq!(
        vm.eval("p[0](); p[1]();").unwrap(),
        super::super::value::JsValue::Number(3.0)
    );
}

/// A collection while the cell is open, and one after it is closed, with only one of the two closures left.
#[test]
fn a_shared_cell_survives_collections() {
    check(&[(
        "const junk = () => { for (let i = 0; i < 5000; i++) ({ i }); }; \
         const mk = () => { \
             let x = { n: 0 }; const a = () => { x = { n: 1 }; }; junk(); return [a, () => x.n]; \
         }; \
         let p = mk(); junk(); p[0](); const read = p[1]; p = null; junk(); read();",
        1.0,
    )]);
}

/// With a closure in the parameter list, a `var` of the body with a parameter's name is another binding (ECMA-262 §10.2.11
/// step 30), although both have one slot today. Without that `var` there is one binding, and it is shared.
#[test]
fn a_parameter_and_a_body_var_of_its_name_stay_apart() {
    check(&[
        (
            "function f(x, read = () => x) { var x; return [read, () => ++x]; } \
             const p = f(1); p[1](); p[0]();",
            1.0,
        ),
        (
            "const f = (x, read = () => x) => { if (x) { var x; } return [read, () => ++x]; }; \
             const p = f(1); p[1](); p[0]();",
            1.0,
        ),
        (
            "function f([x], { read = () => x }) { var x; return [read, () => ++x]; } \
             const p = f([1], {}); p[1](); p[0]();",
            1.0,
        ),
        // One binding: no second declaration, or no closure in the list that could tell.
        (
            "function f(x, read = () => x) { return [read, () => ++x]; } \
             const p = f(1); p[1](); p[0]();",
            2.0,
        ),
        (
            "function f(x, y = 1) { var x; return [() => x, () => ++x]; } \
             const p = f(1); p[1](); p[0]();",
            2.0,
        ),
        (
            "function f(x, read = () => x) { var y = 1; return [() => y, () => ++y]; } \
             const p = f(1); p[1](); p[0]();",
            2.0,
        ),
    ]);
}

/// A slot in a loop holds a new binding in each iteration. Counters made in different iterations are independent after the
/// exit; sharing the slot's cell would join them (PM 421).
#[test]
fn counters_of_different_iterations_stay_apart() {
    for body in [
        "let n = 0; while (n < 3) { let y = 0; n++; r.push(() => ++y); }",
        "let n = 0; do { let y = 0; n++; r.push(() => ++y); } while (n < 3);",
        "for (let i = 0; i < 3; i++) { let y = 0; r.push(() => ++y); }",
        "for (const i of [0, 1, 2]) { let y = 0; r.push(() => ++y); }",
        "for (const i in { a: 0, b: 0, c: 0 }) { let y = 0; r.push(() => ++y); }",
        "for (const i of [0, 1, 2]) { if (r) { let y = 0; r.push(() => ++y); } }",
        "for (const i of [0, 1, 2]) { try { throw 0; } catch (y) { r.push(() => ++y); } }",
        "for (const i of [0, 1, 2]) { switch (0) { case 0: let y = 0; r.push(() => ++y); } }",
        "for (const i of [0, 1, 2]) { try {} finally { let y = 0; r.push(() => ++y); } }",
        // The binding of the loop's head.
        "for (let y of [0, 0, 0]) r.push(() => ++y);",
        // A function declared in the body's block.
        "let n = 0; while (n++ < 3) { function g(){} g = 0; r.push(() => ++g); }",
    ] {
        let source = format!(
            "const r = (() => {{ const r = []; {body} return r; }})(); r[0](); r[1](); r[2]();"
        );
        check(&[(source.as_str(), 1.0)]);
    }
}
