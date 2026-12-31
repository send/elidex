//! One binding per loop iteration and per scope entry (ECMA-262 §14.7.4.4
//! CreatePerIterationEnvironment, §14.7.5.7 ForIn/OfBodyEvaluation, §14.2.2
//! Block evaluation, §14.2.3 BlockDeclarationInstantiation).
//!
//! A captured binding read before its initialization is not tested here
//! (`#11-vm-upvalue-tdz-check`).

use std::fmt::Write as _;

use super::super::value::{JsValue, ObjectKind, UpvalueId};
use super::super::Vm;
use super::tests_scope_entry::{check_bodies, check_scripts};
use crate::bytecode::compiled::Constant;
use crate::bytecode::opcode::Op;

/// `[setup, later steps, expected]`: run `setup`, then `later`, each with its
/// microtasks, then compare the global `out` as a string. All cases are
/// compared before failing.
fn check_steps(cases: &[(&str, &str, &str)]) {
    let mut wrong = Vec::new();
    for (setup, later, expected) in cases {
        let mut vm = Vm::new();
        let got = vm
            .eval(setup)
            .and_then(|_| vm.eval(later))
            .and_then(|_| {
                vm.inner.collect_garbage();
                vm.eval("'' + out")
            })
            .map_or_else(
                |e| format!("{:?}: {}", e.kind, e.message),
                |value| match value {
                    JsValue::String(id) => vm.get_string(id),
                    other => format!("{other:?}"),
                },
            );
        if got != *expected {
            wrong.push(format!(
                "got {got:?}, expected {expected:?}: {setup} {later}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---------------------------------------------------------------- `for`

#[test]
fn for_let_has_a_binding_per_iteration() {
    check_bodies(&[
        (
            "const r = []; for (let i = 0; i < 2; i++) r.push(() => i); return [r[0](), r[1]()];",
            "0,1",
        ),
        // A write reaches the binding of its own iteration only.
        (
            "const r = [], w = []; for (let i = 0; i < 2; i++) { r.push(() => i); w.push(() => { i += 10; }); } \
             w[0](); return [r[0](), r[1]()];",
            "10,1",
        ),
        // Two closures of one iteration, called between the two captures.
        (
            "const r = []; for (let i = 0; i < 2; i++) { const a = () => i; const first = a(); \
             const b = () => i; r.push(() => [first, a(), b()]); } return [r[0](), r[1]()];",
            "0,0,0,1,1,1",
        ),
    ]);
}

#[test]
fn for_var_and_outer_binding_are_one_binding() {
    check_bodies(&[
        (
            "const r = []; for (var i = 0; i < 2; i++) r.push(() => i); return [r[0](), r[1]()];",
            "2,2",
        ),
        (
            "const r = []; let i; for (i = 0; i < 2; i++) r.push(() => i); return [r[0](), r[1]()];",
            "2,2",
        ),
    ]);
}

#[test]
fn for_head_closures_see_the_binding_of_their_step() {
    check_bodies(&[(
        "let a, b, c; for (let i = 0, f = () => i; i < 2; i++, c = () => i) { a = f; i = 1; b = () => i; } \
         return [a(), b(), c()];",
        "0,1,2",
    )]);
}

#[test]
fn a_for_head_can_test_a_property_inside_brackets() {
    check_bodies(&[
        (
            "const o = {a: 1}, r = []; \
             for (var i = 0, t = ('a' in o), f = function () { return 'b' in o; }; i < 1; i++) \
             { r.push(t, f()); } return r;",
            "true,false",
        ),
        (
            "const o = {a: 1}, r = []; for (const k in ('a' in o) ? {x: 1} : {y: 1}) { r.push(k); } \
             return r;",
            "x",
        ),
        (
            "const o = {a: 1}, r = []; for (const [v = 'a' in o] of [[], [2]]) { r.push(v); } \
             return r;",
            "true,2",
        ),
    ]);
}

#[test]
fn for_left_early_or_entered_again_has_separate_bindings() {
    check_bodies(&[
        // No update expression, `continue`.
        (
            "const r = []; for (let i = 0; i < 3;) { r.push(() => i); i++; continue; } \
             return [r[0](), r[1](), r[2]()];",
            "1,2,3",
        ),
        // Entered again after `break`.
        (
            "const r = []; for (let n = 0; n < 2; n++) { for (let i = n * 10;;) { r.push(() => i); i++; break; } } \
             return [r[0](), r[1]()];",
            "1,11",
        ),
        // Entered again after `throw`.
        (
            "const r = []; for (let n = 0; n < 2; n++) { try { for (let i = n * 10;;) { r.push(() => i); i++; throw 0; } } \
             catch (e) {} } return [r[0](), r[1]()];",
            "1,11",
        ),
        // A `const` head, entered again from outside.
        (
            "const r = []; for (let n = 0; n < 2; n++) { for (const c = n;;) { r.push(() => c); break; } } \
             return [r[0](), r[1]()];",
            "0,1",
        ),
        // `continue` of an outer label.
        (
            "const r = []; outer: for (let i = 0; i < 2; i++) for (;;) { r.push(() => i); continue outer; } \
             return [r[0](), r[1]()];",
            "0,1",
        ),
    ]);
}

#[test]
fn for_closures_of_test_update_and_body_share_the_last_binding() {
    check_bodies(&[(
        "let u, t, b; for (let i = 0; (t = () => i, i < 2); (u = () => i, i++)) { \
           if (i === 1) { b = () => i; i = 7; break; } } return [u(), t(), b()];",
        "7,7,7",
    )]);
}

// ---------------------------------------------------- for-in / for-of

#[test]
fn for_in_of_lexical_head_has_a_binding_per_iteration() {
    check_bodies(&[
        (
            "const r = []; for (const k in { a: 1, b: 2 }) r.push(() => k); return [r[0](), r[1]()];",
            "a,b",
        ),
        (
            "const r = []; for (let k in { a: 1, b: 2 }) r.push(() => k); return [r[0](), r[1]()];",
            "a,b",
        ),
        (
            "const r = []; for (const x of [1, 2]) r.push(() => x); return [r[0](), r[1]()];",
            "1,2",
        ),
        (
            "const r = []; for (let [x] of [[1], [2]]) r.push(() => x); return [r[0](), r[1]()];",
            "1,2",
        ),
        // A closure made while the pattern is still being bound.
        (
            "const r = []; for (const [x, f = () => x] of [[1], [2]]) r.push(f); return [r[0](), r[1]()];",
            "1,2",
        ),
        (
            "const r = []; for (const x of [1, 2]) { r.push(() => x); continue; } return [r[0](), r[1]()];",
            "1,2",
        ),
        // `continue`, then `break`, which closes the iterator once.
        (
            "let n = 0, closed = 0; const it = { [Symbol.iterator]() { return this; }, \
               next() { return { value: ++n, done: false }; }, return() { closed++; return {}; } }; \
             const r = []; for (const x of it) { r.push(() => x); if (x === 1) continue; break; } \
             return [r[0](), r[1](), closed];",
            "1,2,1",
        ),
    ]);
}

#[test]
fn for_of_var_and_assignment_heads_are_one_binding() {
    check_bodies(&[
        (
            "const r = []; for (var x of [1, 2]) r.push(() => x); return [r[0](), r[1]()];",
            "2,2",
        ),
        (
            "const r = []; let x; for (x of [1, 2]) r.push(() => x); return [r[0](), r[1]()];",
            "2,2",
        ),
    ]);
}

/// ECMA-262 §14.7.5.6 step 2: the head names are uninitialized while the
/// right-hand side is evaluated. A direct read, not a captured one.
#[test]
fn for_of_right_hand_side_is_uninitialized_on_every_entry() {
    check_bodies(&[(
        "for (let n = 0; n < 2; n++) { for (const x of (n ? [x] : [1])); }",
        "ReferenceError",
    )]);
}

// ---------------------------------------------------------- for await

#[test]
fn for_await_lexical_head_has_a_binding_per_iteration() {
    check_steps(&[
        (
            "globalThis.out = ''; (async () => { const r = []; \
               for await (const x of [1, 2]) r.push(() => x); out = [r[0](), r[1]()]; })();",
            "",
            "1,2",
        ),
        (
            "globalThis.out = ''; (async () => { const r = []; \
               for await (const x of [1, 2]) { r.push(() => x); continue; } out = [r[0](), r[1]()]; })();",
            "",
            "1,2",
        ),
        (
            "globalThis.out = ''; (async () => { let n = 0, closed = 0; const r = []; \
               const it = { [Symbol.asyncIterator]() { return this; }, \
                 next() { return Promise.resolve({ value: ++n, done: false }); }, \
                 return() { closed++; return Promise.resolve({}); } }; \
               for await (const x of it) { r.push(() => x); if (x === 2) break; } \
               out = [r[0](), r[1](), closed]; })();",
            "",
            "1,2,1",
        ),
        (
            "globalThis.out = ''; (async () => { const r = []; \
               for await (const [x, f = () => x] of [[1], [2]]) r.push(f, () => x); \
               out = [r[0](), r[1](), r[2](), r[3]()]; })();",
            "",
            "1,1,2,2",
        ),
    ]);
}

/// A write made while the loop waits for `next` goes into the binding of the
/// iteration before; one made while the body waits, into the current one.
#[test]
fn for_await_writes_while_suspended_reach_their_own_binding() {
    check_steps(&[
        (
            "globalThis.out = ''; globalThis.r = []; let open; const gate = new Promise(o => open = o); \
             globalThis.open = open; let n = 0; \
             const it = { [Symbol.asyncIterator]() { return this; }, next() { n++; \
               if (n === 2) return gate.then(() => ({ value: 0, done: false })); \
               return Promise.resolve(n > 2 ? { done: true } : { value: 0, done: false }); } }; \
             (async () => { for await (let x of it) r.push([() => ++x, () => x]); \
               out = [r[0][1](), r[1][1]()]; })();",
            "r[0][0](); open();",
            "1,0",
        ),
        (
            "globalThis.out = ''; globalThis.r = []; let open; const gate = new Promise(o => open = o); \
             globalThis.open = open; \
             (async () => { let n = 0; for await (let x of [0, 0]) { r.push([() => ++x, () => x]); \
               if (n++ === 1) { await gate; out = [r[0][1](), r[1][1](), x]; } } })();",
            "r[1][0](); open();",
            "0,1,1",
        ),
    ]);
}

// ----------------------------------------------------- per scope entry

#[test]
fn block_bindings_are_new_on_each_entry() {
    check_bodies(&[
        (
            "const r = []; let n = 0; while (n < 2) { let y = n++; r.push(() => y); } return [r[0](), r[1]()];",
            "0,1",
        ),
        // An outer binding of the same name.
        (
            "const r = []; let y = 100; let n = 0; while (n < 2) { let y = n++; r.push(() => y); } \
             r.push(() => y); return [r[0](), r[1](), r[2]()];",
            "0,1,100",
        ),
        // Two loops: the inner iterations share the outer binding.
        (
            "const r = []; for (let i = 0; i < 2; i++) { let o = i * 10; let j = 0; \
               while (j < 2) { let v = o + j++; r.push(() => o, () => v); } } \
             return r.map(f => f());",
            "0,0,0,1,10,10,10,11",
        ),
        (
            "const r = []; for (let i = 0; i < 2; i++) { let o = 0; let j = 0; \
               while (j < 2) { j++; r.push(() => ++o); } } \
             return [r[0](), r[1](), r[2](), r[3]()];",
            "1,2,1,2",
        ),
    ]);
}

/// `count` declarations, to move later slots past the inline TDZ word.
fn fillers(count: usize) -> String {
    (0..count).fold(String::new(), |mut out, i| {
        write!(out, "let a{i}; ").expect("writing to a String");
        out
    })
}

#[test]
fn block_bindings_in_high_slots_are_new_on_each_entry() {
    check_bodies(&[(
        format!(
            "{} const r = []; let n = 0; while (n < 2) {{ let y = n++; r.push(() => y); }} \
             return [r[0](), r[1]()];",
            fillers(70)
        ),
        "0,1",
    )]);
}

#[test]
fn block_bindings_are_new_around_yield_and_collections() {
    check_bodies(&[
        // Closures made before and after a `yield` of one entry share.
        (
            "const r = []; function* g() { let n = 0; while (n < 2) { let y = n * 10; \
               r.push(() => y); yield; r.push(() => ++y); n++; } } \
             for (const _ of g()); return [r[1](), r[0](), r[3](), r[2]()];",
            "1,1,11,11",
        ),
        // Cells that die are collected and their ids used again; kept ones are not disturbed.
        (
            "const junk = () => { for (let i = 0; i < 5000; i++) ({ i }); }; \
             const r = []; for (let n = 0; n < 8; n++) { let y = n; const f = () => y; \
               if (n % 2 === 0) r.push(f); else f(); junk(); let z = -1; (() => z)(); } \
             junk(); return r.map(f => f());",
            "0,2,4,6",
        ),
    ]);
}

/// A block entered again starts uninitialized, captured or not, in any slot.
#[test]
fn block_bindings_are_uninitialized_on_every_entry() {
    let high = fillers(70);
    check_bodies(&[
        (
            "let n = 0; while (n < 2) { if (n) y; let y = 1; (() => y); n++; }".to_string(),
            "ReferenceError",
        ),
        (
            "let n = 0; while (n < 2) { if (n) y; let y = 1; n++; }".to_string(),
            "ReferenceError",
        ),
        (
            format!("{high} let n = 0; while (n < 2) {{ if (n) y; let y = 1; n++; }}"),
            "ReferenceError",
        ),
        (
            "for (let i = 0; i < 2; i++) { if (i) x = 2; const x = 1; }".to_string(),
            "ReferenceError",
        ),
    ]);
}

/// Control for the `const` case above: the first entry throws the same way.
#[test]
fn const_store_before_initialization_on_the_first_entry() {
    check_bodies(&[("{ x = 2; const x = 1; }", "ReferenceError")]);
}

#[test]
fn try_block_and_catch_parameter_are_new_on_each_entry() {
    check_bodies(&[
        (
            "const fs = []; for (let n = 0; n < 2; n++) { try { let y = n; fs.push(() => y++); } finally {} } \
             return [fs[0](), fs[1]()];",
            "0,1",
        ),
        (
            "const fs = []; for (let n = 0; n < 2; n++) { try { throw n; } catch (y) { fs.push(() => y++); } } \
             return [fs[0](), fs[1]()];",
            "0,1",
        ),
    ]);
}

/// `let c;` in a switch or a `finally`, entered twice: each closure counts
/// from nothing. Guards against the entries sharing a cell.
#[test]
fn uninitialized_let_in_switch_and_finally_stays_apart() {
    check_bodies(&[
        (
            "const fs = []; { let c; for (let n = 0; n < 2; n++) { switch (0) { case 0: let c; \
               fs.push(() => c = (c || 0) + 1); } } } return [fs[0](), fs[1]()];",
            "1,1",
        ),
        (
            "const fs = []; { let c; for (let n = 0; n < 2; n++) { try {} finally { let c; \
               fs.push(() => c = (c || 0) + 1); } } } return [fs[0](), fs[1]()];",
            "1,1",
        ),
    ]);
}

#[test]
fn class_inner_name_is_new_on_each_evaluation() {
    check_bodies(&[(
        "const fs = []; for (let i = 0; i < 2; i++) { fs.push(class A { static me() { return A; } }); } \
         return [fs[0].me() === fs[0], fs[1].me() === fs[1]];",
        "true,true",
    )]);
}

/// ECMA-262 §15.7.14: the class name is uninitialized while the computed keys
/// and the heritage are evaluated.
#[test]
fn class_inner_name_is_uninitialized_on_every_evaluation() {
    check_bodies(&[
        (
            "for (let i = 0; i < 2; i++) { class C { static [(i && C, 'k')] = 1 } }",
            "ReferenceError",
        ),
        (
            "for (let i = 0; i < 2; i++) { (class A extends (i && A, Object) {}); }",
            "ReferenceError",
        ),
    ]);
}

#[test]
fn top_level_loops_of_a_script() {
    check_scripts(&[(
        "const r = []; for (let i = 0; i < 2; i++) { let y = i * 10; r.push(() => i, () => y); } \
         '' + r.map(f => f());",
        "0,0,1,10",
    )]);
}

#[test]
fn top_level_loops_of_a_module() {
    let source =
        "const r = []; for (let i = 0; i < 2; i++) { let y = i * 10; r.push(() => i, () => y); } \
                  globalThis.out = '' + r.map(f => f());";
    let module = crate::compiler::compile_module(source).unwrap();
    // The local of the body that each of the two arrows captures.
    let captured: Vec<u16> = module
        .body
        .constants
        .iter()
        .filter_map(|constant| match constant {
            Constant::Function(f) => f.upvalues.first().map(|upvalue| upvalue.index),
            _ => None,
        })
        .collect();
    let [i, y] = captured[..] else {
        panic!("two arrows capture a local: {captured:?}")
    };
    let code = &module.body.bytecode;
    let count = |wanted: Op, slot: u16| {
        let mut found = 0;
        let mut pc = 0;
        while pc < code.len() {
            let op = Op::from_byte(code[pc]).unwrap();
            if op == wanted && u16::from_le_bytes([code[pc + 1], code[pc + 2]]) == slot {
                found += 1;
            }
            pc += 1 + op.operand_size();
        }
        found
    };
    // §14.7.4.3 ForBodyEvaluation steps 2 and 3.5 renew `i`; each entry of the
    // block renews `y`.
    assert_eq!(count(Op::CloseLocal, i), 2);
    assert_eq!(count(Op::FreshLocal, y), 1);
    // `r` is a slot of the module.
    assert_eq!(module.declarations.slots.len(), 1);
    assert_eq!(count(Op::InitModuleVar, 0), 1);
    assert!(count(Op::GetModuleVar, 0) > 0);
}

/// Captured by a grandchild only, by sibling blocks of one name, or by static
/// blocks: one entry shares, different entries do not.
#[test]
fn every_way_of_capture_shares_within_one_entry_only() {
    let calls = "return [r[0](), r[1](), r[2](), r[3]()];";
    let cases: Vec<(String, &str)> = [
        "for (let i = 0; i < 2; i++) { let y = 0; r.push((() => () => ++y)(), (() => () => ++y)()); }",
        "for (let i = 0; i < 2; i++) { let y = 0; class C { static { r.push(() => ++y); } static { r.push(() => ++y); } } }",
    ]
    .iter()
    .map(|body| (format!("const r = []; {body} {calls}"), "1,2,1,2"))
    .chain(std::iter::once((
        format!(
            "const r = []; for (let i = 0; i < 2; i++) {{ {{ let y = 0; r.push(() => ++y); }} \
             {{ let y = 10; r.push(() => ++y); }} }} {calls}"
        ),
        "1,11,1,11",
    )))
    .collect();
    check_bodies(&cases);
}

/// ECMA-262 §10.2.11 step 22: `arguments` is a binding of the call, not of
/// the iteration.
#[test]
fn arguments_is_one_binding_per_call() {
    check_bodies(&[
        (
            "function f() { let a = []; for (let i = 0; i < 2; i++) a.push(() => arguments); \
             return a[0]() === a[1](); } return f();",
            "true",
        ),
        (
            "function f() { return [() => arguments, () => arguments]; } \
             const r = []; for (let i = 0; i < 2; i++) r.push(f()); \
             return [r[0][0]() === r[0][1](), r[0][0]() === r[1][0]()];",
            "true,false",
        ),
    ]);
}

// ------------------------------------------- functions declared in blocks

/// The places a block scope comes from; `BODY` is run once per iteration.
const PLACES: [&str; 5] = [
    "BODY",
    "switch (0) { case 0: BODY }",
    "try { BODY } finally {}",
    "try { throw 0; } catch (e) { BODY }",
    "try {} finally { BODY }",
];

fn twice_in(place: &str, body: &str) -> String {
    format!(
        "function f() {{ let a = [], n = 0; while (n++ < 2) {{ {} }} return a; }} const a = f();",
        place.replace("BODY", body)
    )
}

/// Each case in every place.
fn check_places(body: &str, tail: &str, expected: &str) {
    let cases: Vec<(String, &str)> = PLACES
        .iter()
        .map(|place| (format!("{} {tail}", twice_in(place, body)), expected))
        .collect();
    check_bodies(&cases);
}

const ASSIGNED: &str = "function g() {} g = 0; a.push([() => ++g, () => g]);";

/// Green with a cell per capture too; guards against the iterations sharing.
#[test]
fn block_function_bindings_of_two_entries_stay_apart() {
    check_places(ASSIGNED, "return [a[0][0](), a[1][0]()];", "1,1");
}

#[test]
fn block_function_binding_is_shared_within_one_entry() {
    check_places(ASSIGNED, "a[0][0](); return [a[0][1](), a[1][1]()];", "1,0");
}

#[test]
fn block_function_is_a_new_function_on_each_entry() {
    check_places(
        "function g() {} a.push([() => g, () => g]);",
        "return [a[0][0]() === a[1][0](), a[0][0]() === a[0][1](), a[1][0]() === a[1][1]()];",
        "false,true,true",
    );
}

/// The second entry of the `finally` body comes by another way than the first.
/// The first case calls the closures while their frame is still live, the
/// others after it has exited.
#[test]
fn block_function_in_a_finally_entered_two_ways_stays_apart() {
    let body = "function g() {} g = 0; a.push(() => ++g);";
    let tail = "return [a[0](), a[1]()];";
    let mut cases = vec![(
        format!(
            "const a = []; for (const w of [0, 1]) {{ try {{ try {{ if (w) throw 0; }} finally {{ {body} }} }} \
             catch (e) {{}} }} {tail}"
        ),
        "1,1",
    )];
    for (exit, after) in [("return a", "return a;"), ("break", ""), ("continue", "")] {
        cases.push((
            format!(
                "const a = []; function f() {{ for (const w of [0, 1]) {{ try {{ if (w) {exit}; }} \
                 finally {{ {body} }} }} {after} }} f(); {tail}"
            ),
            "1,1",
        ));
    }
    // `.return()` of a suspended generator.
    cases.push((
        format!(
            "const a = []; function* h() {{ for (const w of [0, 1]) {{ try {{ yield w; }} finally {{ {body} }} }} }} \
             const it = h(); it.next(); it.next(); it.return(9); {tail}"
        ),
        "1,1",
    ));
    check_bodies(&cases);
}

/// Control: a function of the enclosing function is one binding.
#[test]
fn function_outside_the_loop_is_one_binding() {
    check_bodies(&[(
        "function f() { let a = []; function g() {} g = 0; for (let i = 0; i < 2; i++) a.push(() => ++g); return a; } \
         const a = f(); return [a[0](), a[1]()];",
        "1,2",
    )]);
}

// ------------------------------------------------- writes while suspended

/// External writes to a finished iteration's binding stay there after the
/// frame resumes.
#[test]
fn writes_while_suspended_reach_their_own_binding() {
    let body = "for (let i = 0; i < 2; i++) { let y = 0; r.push([() => ++y, () => y]); \
                if (i === 1) { SUSPEND; out = [r[0][1](), r[1][1](), y]; } }";
    let writes = "r[0][0](); r[0][0](); r[1][0]();";
    let asynchronous = format!(
        "globalThis.out = ''; globalThis.r = []; let open; const gate = new Promise(o => open = o); \
         globalThis.open = open; (async () => {{ {} }})();",
        body.replace("SUSPEND", "await gate")
    );
    let generator = format!(
        "globalThis.out = ''; globalThis.r = []; function* g() {{ {} }} globalThis.it = g(); it.next();",
        body.replace("SUSPEND", "yield")
    );
    check_steps(&[
        (&asynchronous, &format!("{writes} open();"), "2,1,1"),
        (&generator, &format!("{writes} it.next();"), "2,1,1"),
    ]);
}

/// The object of a finished iteration, held by its closure only, survives a
/// collection made while the frame is suspended.
#[test]
fn a_finished_binding_survives_a_collection_while_suspended() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.out = ''; globalThis.r = []; let open; const gate = new Promise(o => open = o); \
         globalThis.open = open; (async () => { for (let i = 0; i < 2; i++) { let y = { n: i }; \
           r.push(() => y.n); if (i === 1) { await gate; out = [r[0](), r[1]()]; } } })();",
    )
    .unwrap();
    vm.inner.collect_garbage();
    vm.eval("open();").unwrap();
    let JsValue::String(id) = vm.eval("'' + out").unwrap() else {
        panic!("`out` is not a string")
    };
    assert_eq!(vm.get_string(id), "0,1");
}

// --------------------------------------------------------- do not break

#[test]
fn continue_overridden_by_a_finally_break() {
    check_bodies(&[
        (
            "let n = 0; for (let i = 0; i < 1; n++, i++) { try { continue; } finally { break; } } return n;",
            "0",
        ),
        (
            "let n = 0; for (let i = 0; i < 1; n++, i++) { try { continue; } finally {} } return n;",
            "1",
        ),
        (
            "let n = 0; for (let i = 0; i < 1; n++, i++) { try { throw 0; } catch (e) { continue; } \
             finally { break; } } return n;",
            "0",
        ),
        (
            "let n = 0; for (let i = 0; i < 1; n++, i++) { try { throw 0; } catch (e) { continue; } \
             finally {} } return n;",
            "1",
        ),
    ]);
}

// ------------------------------------------------------------ cell ids

/// The cell each closure of the global array `list` (a JS expression) holds.
/// Every closure in it captures exactly one binding.
fn cells(vm: &mut Vm, list: &str) -> Vec<UpvalueId> {
    let JsValue::Number(length) = vm.eval(&format!("{list}.length")).unwrap() else {
        panic!("`{list}` has no length")
    };
    (0..u32::MAX)
        .take_while(|&i| f64::from(i) < length)
        .map(|i| {
            let JsValue::Object(id) = vm.eval(&format!("{list}[{i}]")).unwrap() else {
                panic!("`{list}[{i}]` is not an object")
            };
            let ObjectKind::Function(function) = &vm.get_object(id).kind else {
                panic!("`{list}[{i}]` is not a function")
            };
            assert_eq!(function.upvalue_ids.len(), 1, "{list}[{i}]");
            function.upvalue_ids[0]
        })
        .collect()
}

/// Which closures of `list` hold the same cell: each is numbered by the first
/// closure that holds its cell.
fn sharing(vm: &mut Vm, list: &str) -> Vec<usize> {
    let ids = cells(vm, list);
    ids.iter()
        .map(|id| {
            ids.iter()
                .position(|other| other == id)
                .unwrap_or(usize::MAX)
        })
        .collect()
}

#[test]
fn closures_of_one_iteration_hold_one_cell() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = []; (() => { for (let i = 0; i < 2; i++) r.push(() => i, () => { i += 10; }); })();",
    )
    .unwrap();
    assert_eq!(sharing(&mut vm, "r"), [0, 0, 2, 2]);
}

#[test]
fn a_const_head_has_one_cell_until_the_loop_is_entered_again() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = []; (() => { for (let n = 0; n < 2; n++) { let j = 0; \
           for (const c = n; j < 2; j++) r.push(() => c); } })();",
    )
    .unwrap();
    assert_eq!(sharing(&mut vm, "r"), [0, 0, 2, 2]);
}

#[test]
fn block_function_closures_of_one_entry_hold_one_cell() {
    let mut wrong = Vec::new();
    for place in PLACES {
        let mut vm = Vm::new();
        vm.eval(&format!(
            "{} globalThis.r = [a[0][0], a[0][1], a[1][0], a[1][1]];",
            twice_in(place, ASSIGNED)
        ))
        .unwrap();
        let got = sharing(&mut vm, "r");
        if got != [0, 0, 2, 2] {
            wrong.push(format!("got {got:?}: {place}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How many open cells the frame of a generator tracks after `iterations`
/// iterations that each capture a binding.
fn tracked_cells_after(iterations: usize) -> usize {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm
        .eval(&format!(
            "globalThis.r = []; function* g() {{ for (let i = 0; i < {iterations}; i++) {{ \
               let y = i; r.push(() => y + i); }} yield; }} \
             const it = g(); it.next(); it;"
        ))
        .unwrap()
    else {
        panic!("not a generator object")
    };
    let ObjectKind::Generator(state) = &vm.get_object(id).kind else {
        panic!("not a generator")
    };
    let suspended = state.suspended.as_ref().expect("suspended at the yield");
    suspended.frame.open_upvalue_ids().count()
}

#[test]
fn tracked_cells_do_not_grow_with_the_iteration_count() {
    let (few, many) = (tracked_cells_after(10), tracked_cells_after(100));
    assert_eq!(few, many, "tracked cells after 10 and after 100 iterations");
}

/// A shared cell is found through its slot alone, so detaching one needs no
/// search, however the captures are ordered.
#[test]
fn a_shared_cell_is_tracked_by_its_slot_alone() {
    for k in [8, 200] {
        let mut declarations = String::new();
        let mut captures = String::new();
        for i in 0..k {
            write!(declarations, "let b{i} = {i}; ").unwrap();
            write!(captures, "r.push(() => b{}); ", k - 1 - i).unwrap();
        }
        let mut vm = Vm::new();
        let JsValue::Object(id) = vm
            .eval(&format!(
                "globalThis.r = []; function* g() {{ for (let n = 0; n < 3; n++) {{ \
                   {declarations} {captures} yield; }} }} \
                 const it = g(); it.next(); it.next(); it.next(); it;"
            ))
            .unwrap()
        else {
            panic!("not a generator object")
        };
        let ObjectKind::Generator(state) = &vm.get_object(id).kind else {
            panic!("not a generator")
        };
        let frame = &state
            .suspended
            .as_ref()
            .expect("suspended in the loop")
            .frame;
        assert_eq!(frame.local_upvalue_ids, [], "k = {k}");
        assert_eq!(frame.open_upvalue_ids().count(), k, "k = {k}");
    }
}

// ------------------------------------------ shared and unshared cells at once

/// A function body whose frame holds both kinds of cell: `p` is a parameter
/// that the body declares again beside a closure in the parameter list, so
/// each closure over it has a cell of its own, and the closures over `s` share
/// one (`#11-vm-parameter-environment-instantiation`).
const BOTH_KINDS: &str = "var p = { n: 'p' }; const read = () => p; let s = { n: 's0' }; \
     const get = () => s; const set = (x) => { s = x; }; w.read = read; w.get = get; w.set = set;";

#[test]
fn both_kinds_of_cell_follow_a_suspended_frame() {
    let setup = format!(
        "globalThis.out = ''; globalThis.w = {{}}; function* g(p, q = () => p) {{ {BOTH_KINDS} yield; \
           w.during = [read().n, get().n, p.n, s.n]; }} \
         globalThis.it = g({{ n: 'argument' }}); it.next();"
    );
    let mut vm = Vm::new();
    vm.eval(&setup).unwrap();
    vm.eval("w.set({ n: 's1' });").unwrap();
    vm.inner.collect_garbage();
    vm.eval("it.next();").unwrap();
    vm.inner.collect_garbage();
    let JsValue::String(id) = vm.eval("'' + [w.during, w.read().n, w.get().n]").unwrap() else {
        panic!("not a string")
    };
    assert_eq!(vm.get_string(id), "p,s1,p,s1,p,s1");
}

/// Both kinds of cell are closed however their frame ends.
#[test]
fn both_kinds_of_cell_outlive_their_frame() {
    let cases: Vec<(String, &str, &str)> = [
        // A return.
        ("return 0;", "keep({});"),
        // A throw caught by the caller, in the same dispatch.
        ("throw 0;", "try { keep({}); } catch (e) {}"),
        // A throw that leaves through a native function.
        ("throw 0;", "try { [{}].forEach(keep); } catch (e) {}"),
    ]
    .into_iter()
    .map(|(end, call)| {
        (
            format!(
                "globalThis.w = {{}}; function keep(p, q = () => p) {{ {BOTH_KINDS} {end} }} {call}"
            ),
            "function reuse(n) { let a = { n: 'other' }, b = a, c = a, d = a, e = a, f = a, g = a, h = a; \
               if (n) reuse(n - 1); return h; } \
             reuse(4); globalThis.out = [w.read().n, w.get().n];",
            "p,s0",
        )
    })
    .collect();
    let cases: Vec<(&str, &str, &str)> = cases
        .iter()
        .map(|(setup, later, expected)| (setup.as_str(), *later, *expected))
        .collect();
    check_steps(&cases);
}
