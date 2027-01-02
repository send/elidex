//! Which bindings closures capture decides where `CloseLocal` goes: the scope
//! analysis marks those bindings, and the compiler closes the slots of the
//! marked ones only.

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_scope_entry::check_bodies;
use crate::atom::Atom;
use crate::bytecode::compiled::{CompiledFunction, Constant};
use crate::bytecode::opcode::Op;
use crate::compiler::resolve::build_function_scopes;
use crate::scope::ScopeKind;
use crate::vm::CompileOptions;

/// The slots that the `wanted` instructions of `source` name, in every function,
/// outer ones first.
fn slots_of(source: &str, wanted: Op) -> Vec<u16> {
    let script =
        crate::compiler::compile_script(source, CompileOptions::not_installed()).expect("compiles");
    let mut slots = Vec::new();
    collect_slots(&script.top_level, wanted, &mut slots);
    slots
}

fn collect_slots(function: &CompiledFunction, wanted: Op, slots: &mut Vec<u16>) {
    let code = &function.bytecode;
    let mut pc = 0;
    while pc < code.len() {
        let op = Op::from_byte(code[pc]).expect("an opcode");
        if op == wanted {
            slots.push(u16::from_le_bytes([code[pc + 1], code[pc + 2]]));
        }
        pc += 1 + op.operand_size();
    }
    for constant in &function.constants {
        if let Constant::Function(inner) = constant {
            collect_slots(inner, wanted, slots);
        }
    }
}

/// The slots of the script's own bindings named `name`, in source order.
fn script_slots(source: &str, name: &str) -> Vec<u16> {
    let parsed = crate::parse_script(source);
    let analysis = crate::analyze_scopes(&parsed.program);
    let func_scopes = build_function_scopes(&analysis).unwrap();
    let atom: Atom = parsed.program.interner.lookup(name);
    let mut slots: Vec<u16> = func_scopes[0]
        .locals
        .iter()
        .filter(|((_, n), _)| *n == atom)
        .map(|(_, info)| info.slot)
        .collect();
    slots.sort_unstable();
    slots
}

#[test]
fn uncaptured_bindings_are_not_closed() {
    let source = "for (let i = 0; i < 2; i++) { let x = i; }";
    let (i, x) = (script_slots(source, "i"), script_slots(source, "x"));
    assert_eq!(
        slots_of(source, Op::CloseLocal),
        Vec::<u16>::new(),
        "{source}"
    );
    assert_eq!(slots_of(source, Op::FreshLocal), [i[0], x[0]], "{source}");
    for source in ["{ function g() {} }", "try {} catch (e) {}"] {
        assert_eq!(
            slots_of(source, Op::CloseLocal),
            Vec::<u16>::new(),
            "{source}"
        );
        assert_eq!(
            slots_of(source, Op::FreshLocal),
            Vec::<u16>::new(),
            "{source}"
        );
    }
}

#[test]
fn only_captured_loop_head_bindings_are_copied() {
    let source = "for (let i = 0, j = 0; i < 2; i++) { (() => i); }";
    let i = script_slots(source, "i")[0];
    assert_eq!(slots_of(source, Op::CloseLocal), [i, i]);
}

#[test]
fn only_the_captured_one_of_two_sibling_bindings_is_closed() {
    let functions = "{ function g() {} (() => g); } { function g() {} }";
    let g = script_slots(functions, "g");
    assert_eq!(slots_of(functions, Op::CloseLocal), [g[0]]);
    let parameters = "try {} catch (e) {} try {} catch (e) { (() => e); }";
    let e = script_slots(parameters, "e");
    assert_eq!(slots_of(parameters, Op::CloseLocal), [e[1]]);
}

#[test]
fn a_binding_hidden_by_an_inner_one_is_not_captured() {
    let source = "for (let i = 0; i < 2; i++) { ((i) => i)(0); }";
    assert_eq!(slots_of(source, Op::CloseLocal), Vec::<u16>::new());
}

#[test]
fn walks_over_unseen_scopes_stop_at_a_scope_already_done() {
    let (blocks, arrows) = (20, 50);
    let source = format!(
        "{}{}{}",
        "{ let a; ".repeat(blocks),
        "() => 0; ".repeat(arrows),
        "}".repeat(blocks)
    );
    let parsed = crate::parse_script(&source);
    let mut analysis = crate::analyze_scopes(&parsed.program);
    let unseen: Vec<usize> = (0..analysis.scopes.len())
        .filter(|&i| analysis.scopes[i].kind == ScopeKind::Function)
        .collect();
    assert_eq!(unseen.len(), arrows);
    // The first walk goes through the blocks and the script; each of the
    // others stops at the first scope it looks at.
    assert_eq!(analysis.mark_unseen(unseen), blocks + 1 + arrows - 1);
    let a = parsed.program.interner.lookup("a");
    let marked = analysis.scopes.iter().filter(|s| s.is_captured(a)).count();
    assert_eq!(marked, blocks);
}

/// Nothing captures a binding of an environment that is not part of a frame.
#[test]
fn a_binding_of_a_root_is_not_marked_for_an_unseen_scope() {
    let source = "let a; { let b; () => 0; }";
    for parsed in [crate::parse_script(source), crate::parse_module(source)] {
        let mut analysis = crate::analyze_scopes(&parsed.program);
        let arrow = (0..analysis.scopes.len())
            .find(|&i| analysis.scopes[i].kind == ScopeKind::Function)
            .expect("the arrow");
        analysis.mark_unseen([arrow]);
        let captured = |name| {
            let name = parsed.program.interner.lookup(name);
            analysis.scopes.iter().any(|s| s.is_captured(name))
        };
        assert!(captured("b"));
        assert!(!captured("a"), "{:?}", parsed.program.kind);
    }
}

// ------------------------------------------- one case per way of reference

/// Each body runs twice as the body of a loop over `n` and adds to `r`.
fn twice(body: &str, tail: &str) -> String {
    format!("const r = []; for (let n = 0; n < 2; n++) {{ {body} }} {tail}")
}

/// Closures of the two iterations, each called twice.
fn check_closures(cases: &[(&str, &str)]) {
    let tail = "return [r[0](), r[1](), r[0](), r[1]()];";
    let cases: Vec<(String, &str)> = cases
        .iter()
        .map(|&(body, expected)| (twice(body, tail), expected))
        .collect();
    check_bodies(&cases);
}

/// Values that the iterations add.
fn check_values(cases: &[(&str, &str)]) {
    let cases: Vec<(String, &str)> = cases
        .iter()
        .map(|&(body, expected)| (twice(body, "return r;"), expected))
        .collect();
    check_bodies(&cases);
}

#[test]
fn a_binding_referred_to_by_an_expression_is_captured() {
    check_closures(&[
        ("let y = n; r.push(() => y);", "0,1,0,1"),
        ("let y = n; r.push(() => y += 1);", "1,2,2,3"),
        ("let y = n ? null : 'a'; r.push(() => y ??= n);", "a,1,a,1"),
        ("let y = n * 10; r.push(() => y++);", "0,10,1,11"),
        (
            "let y = n ? 'a' : 1; r.push(() => typeof y);",
            "number,string,number,string",
        ),
        ("let y = n; r.push(() => ({ y }).y);", "0,1,0,1"),
        ("let y = { p: n }; r.push(() => ({ ...y }).p);", "0,1,0,1"),
        (
            "let y = 'k' + n; r.push(() => Object.keys({ [y]: 1 })[0]);",
            "k0,k1,k0,k1",
        ),
        ("let y = n; r.push(() => `t${y}`);", "t0,t1,t0,t1"),
        ("let y = { p: n }; r.push(() => y?.p);", "0,1,0,1"),
        ("let y = [n]; r.push(() => Math.max(...y));", "0,1,0,1"),
    ]);
    check_values(&[
        (
            "let y = n; ((v) => { y = v; })(n + 10); r.push(y);",
            "10,11",
        ),
        (
            "let y = { p: n, q: n }; (() => delete y.p)(); r.push('p' in y, y.q);",
            "false,0,false,1",
        ),
    ]);
}

#[test]
fn a_binding_referred_to_by_a_pattern_a_parameter_or_a_loop_is_captured() {
    check_closures(&[
        (
            "let y = n; r.push(() => { const [a = y] = []; return a; });",
            "0,1,0,1",
        ),
        (
            "let y = n; r.push(() => { const { [y]: a } = ['x', 'z']; return a; });",
            "x,z,x,z",
        ),
        ("let y = n; r.push((a = y) => a);", "0,1,0,1"),
        (
            "let y = n; r.push(() => { for (let k = y;;) return k; });",
            "0,1,0,1",
        ),
        (
            "let y = n; r.push(() => { let c = 0; for (; c < y;) c++; return c; });",
            "0,1,0,1",
        ),
        (
            "let y = n + 1; r.push(() => { let c = 0; for (let k = 0; k < 1; k++, c = y) {} return c; });",
            "1,2,1,2",
        ),
        (
            "let y = n; for (const k in { [(() => 'k' + y)()]: 0 }) r.push(() => k);",
            "k0,k1,k0,k1",
        ),
        ("let y = n; for (const f of [() => y]) r.push(f);", "0,1,0,1"),
    ]);
}

#[test]
fn a_binding_referred_to_by_the_right_side_of_for_await_is_captured() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.out = ''; (async () => { const r = []; for (let n = 0; n < 2; n++) { let y = n; \
           for await (const f of [() => y]) r.push(f); } out = [r[0](), r[1]()]; })();",
    )
    .unwrap();
    let JsValue::String(id) = vm.eval("'' + out").unwrap() else {
        panic!("`out` is not a string")
    };
    assert_eq!(vm.get_string(id), "0,1");
}

#[test]
fn a_binding_referred_to_by_a_class_is_captured() {
    check_values(&[
        (
            "let y = n ? String : Number; class C extends (() => y)() {} \
             r.push(Object.getPrototypeOf(C).name);",
            "Number,String",
        ),
        (
            "let y = 'k' + n; class C { [(() => y)()]() {} } \
             r.push(Object.getOwnPropertyNames(C.prototype).filter(k => k !== 'constructor'));",
            "k0,k1",
        ),
    ]);
    check_closures(&[
        (
            "let y = n; const c = new (class { m() { return y; } })(); r.push(() => c.m());",
            "0,1,0,1",
        ),
        (
            "const A = class C { static me() { return C.v; } }; A.v = n; r.push(() => A.me());",
            "0,1,0,1",
        ),
        (
            "let y = n; const c = class { f = y; }; r.push(() => new c().f);",
            "0,1,0,1",
        ),
        (
            "let y = n; const c = class { static f = y; }; r.push(() => c.f);",
            "0,1,0,1",
        ),
        (
            "let y = n; const c = class { static { this.f = y; } }; r.push(() => c.f);",
            "0,1,0,1",
        ),
    ]);
}

#[test]
fn a_binding_captured_from_other_places_is_captured() {
    check_closures(&[
        // Referred to before the declaration.
        ("r.push(() => y); let y = n;", "0,1,0,1"),
        // By a grandchild only.
        ("let y = n; r.push((() => () => y)());", "0,1,0,1"),
        // From a `finally` that is compiled more than once.
        (
            "let y = n; for (;;) { try { break; } finally { r.push(() => y); } }",
            "0,1,0,1",
        ),
        // A function declared in a block, and a catch parameter.
        ("function g() { return n; } r.push(() => g());", "0,1,0,1"),
        ("try { throw n; } catch (e) { r.push(() => e); }", "0,1,0,1"),
        (
            "try { throw {n}; } catch ({n: e}) { r.push(() => e); }",
            "0,1,0,1",
        ),
        // `arguments`, read by an arrow.
        (
            "function f() { return () => arguments[0]; } r.push(f(n));",
            "0,1,0,1",
        ),
    ]);
}

/// The scope analysis does not reach the left end of this chain, so it takes
/// the arrow to refer to every binding it can see.
#[test]
fn a_binding_at_the_left_of_a_chain_deeper_than_the_limit_is_captured() {
    let body = || {
        let chain = ".a".repeat(1100);
        check_bodies(&[(
            format!(
                "const r = []; for (let i = 0; i < 2; i++) {{ const y = {{ n: i }}; y.a = y; \
                 r.push(() => y{chain}.n); }} return [r[0](), r[1]()];"
            ),
            "0,1",
        )]);
    };
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}
