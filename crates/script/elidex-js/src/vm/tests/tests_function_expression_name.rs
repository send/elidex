//! The own name of a function expression.
//!
//! ECMA-262 §15.2.5 InstantiateOrdinaryFunctionExpression, `function
//! BindingIdentifier` production: the name is an immutable binding (steps 4 and
//! 5) of a scope around the function, initialized with the closure (steps 8
//! and 11). Generator, async and async generator expressions do the same
//! (§15.5.4, §15.8.3, §15.6.4).

use super::{eval_bool, eval_global_string};
use crate::vm::value::JsValue;
use crate::vm::CompileOptions;
use crate::vm::Vm;

/// Each source ends in an expression that is `true`.
fn check(sources: &[&str]) {
    for source in sources {
        assert!(eval_bool(source), "{source}");
    }
}

/// Each source stores its result in `globalThis.out` from a promise reaction.
/// `out` keeps its initial value or records the reason if the promise rejects.
fn check_async(source: &str) {
    let source = format!(
        "globalThis.out = 'pending'; {source}\
         .then(v => {{ globalThis.out = '' + v; }}, e => {{ globalThis.out = 'rejected: ' + e; }});"
    );
    assert_eq!(eval_global_string(&source, "out"), "true", "{source}");
}

/// §15.2.5 steps 4, 5, 11: the body reads the closure by the name.
#[test]
fn name_is_the_function_itself() {
    check(&[
        "(function f() { return typeof f; })() === 'function';",
        "var fact = function f(n) { return n < 2 ? 1 : n * f(n - 1); }; fact(5) === 120;",
        "var g = function f() { return f; }; g() === g;",
        "var g = function f() { return f === g; }; g.call({});",
        "var o = { m: function f() { return f === o.m; } }; o.m();",
        "var g = function f() { this.self = f; }; new g().self === g;",
    ]);
}

/// §15.2.5 step 5: the closure's environment is the name's scope, so every
/// function inside it resolves the name there.
#[test]
fn name_is_seen_by_inner_functions() {
    check(&[
        "var g = function f() { return (() => f)(); }; g() === g;",
        "var g = function f() { return (function () { return f; })(); }; g() === g;",
        "var g = function f() { function h() { return f; } return h(); }; g() === g;",
        "var g = function f() { return (() => (() => f)())(); }; g() === g;",
        "var g = function f() { return function () { return () => f; }; }; g()()() === g;",
    ]);
}

/// §10.2.11: parameter defaults are evaluated inside the function, so they
/// resolve the name in its scope too.
#[test]
fn name_is_seen_by_a_parameter_default() {
    check(&[
        "var g = function f(a = f) { return a; }; g() === g;",
        "var g = function f(a = () => f) { return a(); }; g() === g;",
    ]);
}

/// §15.2.5 steps 4 and 11: operations on the value through the name.
#[test]
fn typeof_and_member_delete_through_the_name() {
    check(&[
        "var h = function g() { g.p = 1; var had = g.p; var gone = delete g.p; \
           return typeof g === 'function' && had === 1 && gone && g.p === undefined; }; h();",
    ]);
}

/// §15.5.4: generator expressions.
#[test]
fn generator_expression_name() {
    check(&[
        "var g = function* f(n) { if (n) { yield* f(n - 1); } yield f === g; }; \
         var r = []; for (const v of g(2)) r.push(v); '' + r === 'true,true,true';",
    ]);
}

/// §15.8.3: async function expressions.
#[test]
fn async_expression_name() {
    check_async("var g = async function f(n) { return n ? await f(n - 1) : f === g; }; g(2)");
}

/// §15.6.4: async generator expressions.  The name is read by a parameter
/// default, which the call itself evaluates: the VM does not implement the
/// async generator object (`#11-vm-async-generators`).
#[test]
fn async_generator_expression_name() {
    check(&["var seen; var g = async function* f(a = (seen = f)) {}; g(); seen === g;"]);
}

/// §15.2.5 steps 4 and 5: each evaluation makes a new scope and binding.
#[test]
fn each_evaluation_has_its_own_binding() {
    check(&[
        "function mk() { return function f() { return f; }; } \
         var a = mk(), b = mk(); a !== b && a() === a && b() === b;",
        "var r = []; var x; for (let i = 0; i < 3; i++) { x = function g() { return g; }; r.push(x); } \
         r[0] !== r[1] && r[1] !== r[2] && r[0]() === r[0] && r[1]() === r[1] && r[2]() === r[2];",
        "var r = []; for (var i = 0; i < 2; i++) { r.push(function g() { return () => g; }); } \
         r[0] !== r[1] && r[0]()() === r[0] && r[1]()() === r[1];",
    ]);
}

/// §15.2.5 wherever the expression is evaluated.
#[test]
fn name_binds_in_every_position() {
    check(&[
        "class C { x = function f(n) { return n ? f(n - 1) : 3; }; } new C().x(2) === 3;",
        "class C { static x = function f(n) { return n ? f(n - 1) : 3; }; } C.x(2) === 3;",
        "class C { [(function f(n) { return n ? f(n - 1) : 'k'; })(2)]() { return 1; } } \
         new C().k() === 1;",
        "class C { [(function f(n) { return n ? f(n - 1) : 'k'; })(2)] = 4; } new C().k === 4;",
        "var g = function f(n) { return n ? f(n - 1) : 1; }; g(2) === 1;",
        "var g; { let y = 1; g = function f(n) { return n ? f(n - 1) : y; }; } g(2) === 1;",
        "var g; try { throw 1; } catch (e) { g = function f(n) { return n ? f(n - 1) : e; }; } \
         g(2) === 1;",
        "((a = function f(n) { return n ? f(n - 1) : 9; }) => a(2))() === 9;",
        "function h(a = function f(n) { return n ? f(n - 1) : 9; }) { return a(2); } h() === 9;",
        "function* gen() { yield 0; var h = function f(n) { return n ? f(n - 1) : 7; }; yield h(2); } \
         var it = gen(); it.next(); it.next().value === 7;",
    ]);
}

/// §15.2.5 in module code.
#[test]
fn name_binds_in_a_module() {
    let source = "const g = function f(n) { return n ? f(n - 1) : f === g; }; \
                  globalThis.out = g(2) && typeof f === 'undefined';";
    let module = crate::compiler::compile_module(source).unwrap();
    // `g` is the module's only binding; `f` is not one.
    assert_eq!(module.declarations.slots.len(), 1);
    let code = crate::bytecode::disasm::disassemble_module(&module);
    let (_, body) = code.split_once("--- <body>").unwrap();
    let (body, f) = body.split_once("--- f (").unwrap();
    assert!(body.contains("TypeOfGlobal"), "{code}");
    assert!(f.contains("upvalues=1"), "{code}");
    assert!(f.contains("GetUpvalue 0"), "{code}");
    assert!(f.contains("GetModuleVar 0"), "{code}");
    assert!(!f.contains("GetGlobal"), "{code}");
}

/// §15.2.5 step 4: the name's scope is inside the running one, not part of it.
#[test]
fn name_does_not_leak() {
    check(&[
        "var g = function f() {}; typeof f === 'undefined';",
        "var r = []; { (function f() { return f; }); r.push(typeof f); } r.push(typeof f); \
         '' + r === 'undefined,undefined';",
        "function h() { (function f() { return f; }); return typeof f; } h() === 'undefined';",
    ]);
}

/// §10.2.11: a binding of the function itself is inside the name's scope and
/// shadows the name.
#[test]
fn own_bindings_shadow_the_name() {
    check(&[
        "(function f(f) { return f; })(1) === 1;",
        "(function f(f) { f = 1; return f; })(0) === 1;",
        "(function f({ f }) { return f; })({ f: 2 }) === 2;",
        "(function f() { var r = f; var f = 1; return r === undefined && f === 1; })();",
        "(function f() { function f() { return 3; } return f(); })() === 3;",
        "(function f() { let f = 1; return f; })() === 1;",
        "(function f() { const f = 1; return f; })() === 1;",
        "var g = function f() { class f {} return f; }; g() !== g;",
        "(function f() { let f = 1; f = 2; return f; })() === 2;",
    ]);
}

/// A defect against ECMA-262 §10.2.11 step 28: with a parameter default, the
/// body's `var` belongs to a second environment, so the default reads the
/// function's name. Here the `var` shares the parameters' scope and the default
/// reads the `var`. Owner: `#11-vm-parameter-environment-instantiation`.
#[test]
fn known_deviation_parameter_default_sees_body_var() {
    check(&["(function f(a = f) { var f; return a; })() === undefined;"]);
}

/// §15.2.5 step 5 creates an immutable binding with `false` for strictness;
/// §9.1.1.1.5 step 5.b throws a TypeError for a write in strict code.  Core
/// runs all code with the strict store; a write from code that is not strict is
/// `#11-vm-legacy-function-name-binding-write`.
#[test]
fn writes_to_the_name_throw_type_error() {
    for write in [
        "f = 1",
        "f += 1",
        "f -= 1",
        "f++",
        "++f",
        "f--",
        "f &&= 1",
        "[f] = [1]",
        "({ f } = { f: 1 })",
        "for (f of [1]) {}",
        "(() => { f = 1; })()",
        "(() => { f++; })()",
        "(function () { f += 1; })()",
        "(() => (() => { f &&= 1; })())()",
    ] {
        let source = format!(
            "var g = function f() {{ try {{ {write}; }} \
             catch (e) {{ return e instanceof TypeError && f === g; }} return false; }}; g();"
        );
        assert!(eval_bool(&source), "{source}");
    }
    check(&["var g = function f(a = (f = 1)) {}; var ok = false; \
         try { g(); } catch (e) { ok = e instanceof TypeError; } ok;"]);
}

/// §13.15.2: `||=` and `??=` do not write when the name's value is truthy and
/// not nullish.
#[test]
fn short_circuiting_assignment_does_not_write() {
    check(&[
        "var g = function f() { f ||= 1; f ??= 1; return f === g; }; g();",
        "var g = function f() { return (() => { f ||= 1; f ??= 1; return f; })(); }; g() === g;",
    ]);
}

/// §15.2.5 step 9 (SetFunctionName): the `name` property is the function's
/// own name, not the variable's.
#[test]
fn name_property_is_the_own_name() {
    check(&[
        "(function f() {}).name === 'f';",
        "var g = function f() { return f; }; g.name === 'f';",
        "function h() {} h.name === 'h';",
    ]);
}

/// The closure stays on the stack as the expression's value.
#[test]
fn operand_stack_stays_balanced() {
    check(&[
        "1 + (function f(n) { return n ? f(n - 1) : 5; })(2) === 6;",
        "var a = [1, function f() { return f; }, 3]; a.length === 3 && a[1]() === a[1] && a[2] === 3;",
        "var a = [1, function f() {}, 3]; a.length === 3 && a[2] === 3;",
    ]);
}

fn disasm(source: &str) -> String {
    let parsed = crate::parse_script(source);
    assert!(parsed.errors.is_empty(), "{:?}", parsed.errors);
    let analysis = crate::scope::analyze(&parsed.program);
    assert!(analysis.errors.is_empty(), "{:?}", analysis.errors);
    let script = crate::compiler::compile(
        &parsed.program,
        &analysis,
        source,
        CompileOptions::not_installed(),
    )
    .unwrap();
    crate::bytecode::disasm::disassemble_script(&script)
}

#[test]
fn an_unreferenced_name_emits_no_binding_instruction() {
    for source in [
        "(function f() { return 1; });",
        "(function f(f) { return f; });",
        "(function f() { let g = 0; return () => g; });",
    ] {
        let output = disasm(source);
        let own = usize::from(source.contains("let "));
        assert_eq!(output.matches("FreshLocal").count(), 0, "{output}");
        assert_eq!(output.matches("InitLocal").count(), own, "{output}");
    }
}

#[test]
fn a_referenced_name_is_bound_once() {
    for source in [
        "(function f() { return f; });",
        "(function f() { return () => () => f; });",
        "(function f(a = f) {});",
    ] {
        let output = disasm(source);
        assert_eq!(output.matches("FreshLocal").count(), 1, "{output}");
        assert_eq!(output.matches("InitLocal").count(), 1, "{output}");
    }
}
