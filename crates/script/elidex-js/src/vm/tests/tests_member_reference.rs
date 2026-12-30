//! A member Reference that reaches a call or `delete` through parentheses
//! and optional chains.
//!
//! Spec: ECMA-262 §13.3.6.2 (the `this` of a call comes from a property
//! Reference), §13.3.9 (optional chains keep the Reference of their last
//! access), §13.5.1.2 (`delete` removes what a Reference names).

use super::{eval_bool, eval_string};
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

/// `f` reports the `tag` of its `this` (`u` when undefined) and its
/// arguments. `n` counts the evaluations made through `c`.
const PRELUDE: &str = "
var f = function (...r) { return (this === undefined ? 'u' : this.tag) + ':' + r.join(','); };
var n = 0;
function c(v) { n++; return v; }
var k = 'm';
var o = { tag: 'o', m: f, a: { tag: 'a', b: function (...r) { return f.call(this, ...r); } } };
o.a.b.tag = 'b';
o.a.b.m = f;
var p = { tag: 'p', m: function () { return this.r; }, r: { tag: 'r', n: f } };
var q = { tag: 'q', m: function () { return this; }, n: f };
function g() { return f; }
";

fn run(source: &str) -> String {
    eval_string(&format!("{PRELUDE}\n{source}"))
}

fn assert_values(cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (expr, expected) in cases {
        let actual = run(&format!(
            "var out; try {{ out = String({expr}); }} catch (e) {{ out = 'threw ' + e.name; }} out"
        ));
        if actual != *expected {
            wrong.push(format!("{expr}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn parenthesized_member_callee_keeps_this() {
    assert_values(&[
        ("(o.m)()", "o:"),
        ("((o.m))(1)", "o:1"),
        ("(o[k])(1, 2)", "o:1,2"),
        ("(o.m)(...[1, 2])", "o:1,2"),
        ("(((o.a.b)))(3)", "a:3"),
        ("(0, o.m)()", "u:"),
    ]);
}

#[test]
fn optional_chain_call_keeps_this() {
    assert_values(&[
        ("o.m?.(1)", "o:1"),
        ("o.m?.(...[1, 2])", "o:1,2"),
        ("o[k]?.(1)", "o:1"),
        ("o?.m(1)", "o:1"),
        ("o?.m?.(1)", "o:1"),
        ("(o?.m)(1)", "o:1"),
        ("o?.[k]?.(...[1, 2])", "o:1,2"),
        ("o.a?.b.m(1)", "b:1"),
        ("o?.a.b?.(1)", "a:1"),
        ("(o.a?.b)(1)", "a:1"),
        ("(o?.m)?.(1)", "o:1"),
        ("((o?.m))?.(...[1])", "o:1"),
        ("(o.m)?.(1)", "o:1"),
        ("(p.m?.().n)(1)", "r:1"),
        ("q?.m().n(1)", "q:1"),
        ("f?.(1)", "u:1"),
        ("g()?.(1)", "u:1"),
        ("(0, o.m)?.(1)", "u:1"),
        ("o.m?.()?.toString()", "o:"),
    ]);
}

/// `expr` gives `undefined` and evaluates nothing through `c`.
fn assert_short(setup: &str, expr: &str) {
    for nullish in ["null", "undefined"] {
        let setup = setup.replace('V', nullish);
        let actual = run(&format!(
            "{setup} var out; try {{ out = String({expr}); }} \
             catch (e) {{ out = 'threw ' + e.name; }} out + ' ' + n"
        ));
        assert_eq!(actual, "undefined 0", "{setup} {expr}");
    }
}

#[test]
fn optional_chain_call_short_circuits() {
    assert_short("o = { m: V };", "o.m?.(c(1))");
    assert_short("o = {};", "o.m?.(c(1))");
    assert_short("o = V;", "o?.m(c(1))");
    assert_short("o = V;", "o?.m?.(c(1))");
    assert_short("o = { m: V };", "o?.m?.(c(1))");
    assert_short("o = V;", "o?.[c(k)]?.(...c([1]))");
    assert_short("o = { m: V };", "o?.[k]?.(...c([1]))");
    assert_short("o = { a: V };", "o.a?.b.m(c(1))");
    assert_short("o = V;", "o?.a.b?.(c(1))");
    assert_short("o = { a: { b: V } };", "o?.a.b?.(c(1))");
    assert_short("o = V;", "(o?.m)?.(c(1))");
    assert_short("o = { m: V };", "(o?.m)?.(c(1))");
    assert_short("o = { m: V };", "o.m?.(c(1)).n(c(2))");
    assert_short("f = V;", "f?.(c(1))");
    assert_short("g = function () { return V; };", "g()?.(c(1))");
    assert_short("o = { m: V };", "(0, o.m)?.(c(1))");
}

#[test]
fn parentheses_close_a_chain_before_the_call() {
    for (setup, expr) in [
        ("o = null;", "(o?.m)(c(1))"),
        ("o = undefined;", "(o?.m)(c(1))"),
        ("o = { a: null };", "(o.a?.b)(c(1))"),
        ("o = {};", "(o.m?.().n)(c(1))"),
    ] {
        let actual = run(&format!(
            "{setup} var out; try {{ {expr}; out = 'returned'; }} \
             catch (e) {{ out = e.name; }} out + ' ' + n"
        ));
        assert_eq!(actual, "TypeError 1", "{setup} {expr}");
    }
    assert_values(&[(
        "(function () { o = null; return o.m?.(); })()",
        "threw TypeError",
    )]);
}

/// Every accessor named `x`, `b` or `m` counts its reads in `n`.
const DELETE_TARGET: &str = "
var t = { get x() { n++; return 1; } };
var k = 'x';
";

#[test]
fn delete_through_wrappers_removes_the_property() {
    for (setup, expr, holder) in [
        ("", "delete (t.x)", "t"),
        ("", "delete ((t[k]))", "t"),
        ("", "delete t?.x", "t"),
        ("", "delete t?.[k]", "t"),
        ("var w = { a: t };", "delete w?.a.x", "t"),
        ("var w = { a: t };", "delete w.a?.x", "t"),
        ("", "delete (t?.x)", "t"),
        ("var w = { a: t };", "delete (w?.a.x)", "t"),
        (
            "var w = { m: function () { return t; } };",
            "delete w.m?.().x",
            "t",
        ),
        (
            "var w = { m: function () { return t; } };",
            "delete w?.m?.()[k]",
            "t",
        ),
    ] {
        let actual = run(&format!(
            "{DELETE_TARGET} {setup} var r = {expr}; r + ' ' + ('x' in {holder}) + ' ' + n"
        ));
        assert_eq!(actual, "true false 0", "{expr}");
    }
}

#[test]
fn delete_of_a_short_circuited_chain_is_true() {
    for (setup, expr) in [
        ("var w = null;", "delete w?.x"),
        ("var w = undefined;", "delete w?.[c(k)]"),
        ("var w = null;", "delete w?.a.b"),
        ("var w = { a: null };", "delete w.a?.b"),
        ("var w = null;", "delete (w?.x)"),
        ("var w = {};", "delete w.m?.().x"),
        ("var w = {};", "delete w.m?.()[c(k)]"),
    ] {
        let actual = run(&format!("{setup} var r = {expr}; r + ' ' + n"));
        assert_eq!(actual, "true 0", "{setup} {expr}");
    }
}

#[test]
fn delete_of_a_chain_reports_failure_and_evaluates_calls() {
    for expr in ["delete w?.x", "delete (w.x)"] {
        let actual = run(&format!(
            "var w = Object.defineProperty({{}}, 'x', {{ value: 1, configurable: false }}); \
             var out; try {{ {expr}; out = 'deleted'; }} catch (e) {{ out = e.name; }} out"
        ));
        assert_eq!(actual, "TypeError", "{expr}");
    }
    assert!(eval_bool(
        "var n = 0; var o = { m: function () { n++; return {}; } }; delete o?.m() && n === 1"
    ));
}

#[test]
fn parenthesized_patterns_are_syntax_errors() {
    for source in ["var a, x = {}; ({a}) = x;", "var a, x = []; ([a]) = x;"] {
        let error = compile_script(source, CompileOptions::not_installed()).expect_err(source);
        assert!(error.message.contains("parse errors"), "{error:?}");
    }
}

/// `code` evaluated in the body of a class that declares `#m` and `#x`.
fn in_class(code: &str) -> String {
    format!("(class {{ #m; #x; static t() {{ return {code}; }} }}).t()")
}

#[test]
fn private_member_forms() {
    for (expr, expected) in [
        ("o?.#m()", "threw TypeError"),
        ("(o.#m)()", "threw TypeError"),
        ("o.#m?.()", "threw TypeError"),
        ("o?.#m?.()", "threw TypeError"),
        // A defect: §13.5.1.1 makes these early errors, the parser accepts them.
        ("delete o.#x", "true"),
        ("delete o?.#x", "true"),
        ("delete (o?.#x)", "true"),
    ] {
        assert_values(&[(&in_class(expr), expected)]);
    }
    assert_short("o = V;", &in_class("o?.#m(c(1))"));
    assert_short("o = V;", &in_class("o?.#m?.(c(1))"));
}

/// §13.3.6.1, §13.3.9.1: the base, the key, the read of the callee and the
/// arguments happen once each, in this order. `delete` does not read.
#[test]
fn operands_are_evaluated_once_in_order() {
    const LOG: &str = "
var log = '';
function b() { log += 'b'; return { tag: 'b', get m() { log += 'g'; return f; } }; }
function key() { log += 'k'; return 'm'; }
function a() { log += 'a'; return 1; }
";
    let mut wrong = Vec::new();
    for (expr, expected) in [
        ("b()[key()](a())", "b:1 bkga"),
        ("(b()[key()])(a())", "b:1 bkga"),
        ("b()[key()]?.(a())", "b:1 bkga"),
        ("b()?.[key()](a())", "b:1 bkga"),
        ("(b()?.[key()])(a())", "b:1 bkga"),
        ("(b()?.[key()])?.(a())", "b:1 bkga"),
        ("(b()?.m)(a())", "b:1 bga"),
        ("delete (b()[key()])", "true bk"),
        ("delete b()?.[key()]", "true bk"),
        ("delete (b()?.m)", "true b"),
    ] {
        let actual = run(&format!("{LOG} var out = String({expr}); out + ' ' + log"));
        if actual != expected {
            wrong.push(format!("{expr}: {actual:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The expression, between two neighbours, as array elements and as call
/// arguments. A value left behind or taken away changes a neighbour, the
/// count or the callee.
fn assert_balanced(wrong: &mut Vec<String>, setup: &str, expr: &str, value: &str) {
    assert_balanced_in(wrong, setup, expr, value, in_class);
}

/// [`assert_balanced`] with the class that declares the private names of `expr`.
pub(super) fn assert_balanced_in(
    wrong: &mut Vec<String>,
    setup: &str,
    expr: &str,
    value: &str,
    class: fn(&str) -> String,
) {
    let source = format!(
        "{setup} function h(...r) {{ return 'h ' + r.map(function (v) {{ return String(v); }}).join(' '); }}"
    );
    for (shape, expected) in [
        (
            format!("[7, {expr}, 8].map(function (v) {{ return String(v); }}).join(' ')"),
            format!("7 {value} 8"),
        ),
        (format!("h(1, {expr}, 2)"), format!("h 1 {value} 2")),
    ] {
        // A private name is declared only inside a class.
        let shape = if expr.contains('#') {
            class(&shape)
        } else {
            shape
        };
        // A fresh VM per shape: `delete` changes its target.
        let actual = run(&format!(
            "{source} var out; try {{ out = {shape}; }} catch (e) {{ out = 'threw ' + e.name; }} out"
        ));
        if actual != expected {
            wrong.push(format!(
                "{setup} {shape}: {actual:?}, expected {expected:?}"
            ));
        }
    }
}

#[test]
fn every_form_leaves_one_value() {
    const NONE: &str = "";
    const NO_O: &str = "o = null;";
    const NO_M: &str = "o = { m: undefined };";
    const NO_A: &str = "o = { a: null };";
    const T: &str = "var t = { x: 1, a: { b: 1 } }; var j = 'x';";
    const NO_T: &str = "var t = null; var j = 'x';";
    let mut wrong = Vec::new();
    for (setup, expr, value) in [
        (NONE, "(o.m)()", "o:"),
        (NONE, "((o.m))()", "o:"),
        (NONE, "(o[k])()", "o:"),
        (NONE, "(o.m)(...[1])", "o:1"),
        (NONE, "(0, o.m)()", "u:"),
        (NONE, "o.m?.()", "o:"),
        (NO_M, "o.m?.()", "undefined"),
        (NONE, "o.m?.(...[1])", "o:1"),
        (NO_M, "o.m?.(...[1])", "undefined"),
        (NONE, "(o.m)?.()", "o:"),
        (NO_M, "(o.m)?.()", "undefined"),
        (NONE, "o?.m?.()", "o:"),
        (NO_O, "o?.m?.()", "undefined"),
        (NO_M, "o?.m?.()", "undefined"),
        (NONE, "o?.a.b?.()", "a:"),
        (NO_O, "o?.a.b?.()", "undefined"),
        ("o = { a: {} };", "o?.a.b?.()", "undefined"),
        (NONE, "o?.[k]?.(...[1])", "o:1"),
        (NO_O, "o?.[k]?.(...[1])", "undefined"),
        (NO_M, "o?.[k]?.(...[1])", "undefined"),
        (NONE, "(o?.m)()", "o:"),
        (NONE, "(o.a?.b)()", "a:"),
        (NONE, "(o?.m)?.()", "o:"),
        (NO_O, "(o?.m)?.()", "undefined"),
        (NO_M, "(o?.m)?.()", "undefined"),
        (NONE, "o?.m()", "o:"),
        (NO_O, "o?.m()", "undefined"),
        (NONE, "o.a?.b.m()", "b:"),
        (NO_A, "o.a?.b.m()", "undefined"),
        (NONE, "q?.m().n()", "q:"),
        ("q = null;", "q?.m().n()", "undefined"),
        (NONE, "(p.m?.().n)()", "r:"),
        (NONE, "p.m?.().n()", "r:"),
        ("p = {};", "p.m?.().n()", "undefined"),
        (NONE, "f?.()", "u:"),
        ("f = null;", "f?.()", "undefined"),
        (NONE, "g()?.()", "u:"),
        ("g = function () {};", "g()?.()", "undefined"),
        (NONE, "(0, o.m)?.()", "u:"),
        (NO_M, "(0, o.m)?.()", "undefined"),
        (T, "delete (t.x)", "true"),
        (T, "delete ((t[j]))", "true"),
        (T, "delete t?.x", "true"),
        (NO_T, "delete t?.x", "true"),
        (T, "delete t?.[j]", "true"),
        (NO_T, "delete t?.[j]", "true"),
        (T, "delete t?.a.b", "true"),
        (NO_T, "delete t?.a.b", "true"),
        (T, "delete t.a?.b", "true"),
        ("var t = { a: null };", "delete t.a?.b", "true"),
        (T, "delete (t?.x)", "true"),
        (NO_T, "delete (t?.x)", "true"),
        (NONE, "delete p.m?.().n", "true"),
        ("p = {};", "delete p.m?.().n", "true"),
        (NONE, "delete o?.m()", "true"),
        (NO_O, "delete o?.m()", "true"),
        (NO_O, "o?.#m()", "undefined"),
        (NONE, "new this().#m?.()", "undefined"),
        (NONE, "new this()?.#m?.()", "undefined"),
        (NO_O, "o?.#m?.()", "undefined"),
        // Early errors by §13.5.1.1 that the parser accepts.
        (NONE, "delete o.#x", "true"),
        (NONE, "delete o?.#x", "true"),
        (NO_O, "delete o?.#x", "true"),
    ] {
        assert_balanced(&mut wrong, setup, expr, value);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Member forms with neither parentheses nor `?.`.
#[test]
fn bytecode_of_unwrapped_member_forms() {
    let mut wrong = Vec::new();
    for (source, expected) in BYTECODE {
        let actual =
            disassemble_script(&compile_script(source, CompileOptions::not_installed()).unwrap());
        if actual != *expected {
            wrong.push(format!("{source}\n<<<\n{actual}>>>"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const BYTECODE: &[(&str, &str)] = &[
    (
        "o.x;",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: GetProp 1, ic=1 ; "x"
  0018: PopCompletion
  0019: ReturnUndefined
"#,
    ),
    (
        "o[k];",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: GetGlobal 1, ic=1 ; "k"
  0018: GetElem
  0019: PopCompletion
  0020: ReturnUndefined
"#,
    ),
    (
        "o.m();",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: Dup
  0010: GetProp 1, ic=1 ; "m"
  0019: CallMethod argc=0, ic=0
  0025: PopCompletion
  0026: ReturnUndefined
"#,
    ),
    (
        "o[k](a);",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: Dup
  0010: GetGlobal 1, ic=1 ; "k"
  0019: GetElem
  0020: GetGlobal 2, ic=2 ; "a"
  0029: CallMethod argc=1, ic=0
  0035: PopCompletion
  0036: ReturnUndefined
"#,
    ),
    (
        "o.m(...a);",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: Dup
  0010: GetProp 1, ic=1 ; "m"
  0019: CreateArray
  0020: GetGlobal 2, ic=2 ; "a"
  0029: ArraySpread
  0030: CallMethodSpread
  0031: PopCompletion
  0032: ReturnUndefined
"#,
    ),
    (
        "delete o.x;",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: DeleteProp 1 ; "x"
  0014: PopCompletion
  0015: ReturnUndefined
"#,
    ),
    (
        "delete o[k];",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: GetGlobal 1, ic=1 ; "k"
  0018: DeleteElem
  0019: PopCompletion
  0020: ReturnUndefined
"#,
    ),
    (
        "o.p += v;",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: Dup
  0010: GetProp 1, ic=1 ; "p"
  0019: GetGlobal 2, ic=2 ; "v"
  0028: Add
  0029: SetProp 1, ic=3 ; "p"
  0038: PopCompletion
  0039: ReturnUndefined
"#,
    ),
    (
        "o.p ??= v;",
        r#"=== Script ===
--- <script> (locals=0, params=0, upvalues=0) ---
  0000: GetGlobal 0, ic=0 ; "o"
  0009: Dup
  0010: GetProp 1, ic=1 ; "p"
  0019: JumpIfNotNullish 24 (-> 48)
  0024: Pop
  0025: GetGlobal 2, ic=2 ; "v"
  0034: SetProp 1, ic=3 ; "p"
  0043: Jump 2 (-> 50)
  0048: PopUnder 1
  0050: PopCompletion
  0051: ReturnUndefined
"#,
    ),
];

/// An early error by §13.5.1.1 that the parser accepts: `delete` of a private
/// member drops the object and the name and gives `true`.
#[test]
fn delete_of_a_private_member_keeps_its_lowering() {
    let source = "class C { #x; m() { delete this.#x; } }";
    let actual =
        disassemble_script(&compile_script(source, CompileOptions::not_installed()).unwrap());
    let body = "0000: PushThis\n    0001: GetUpvalue 0\n    0004: Pop\n    0005: Pop\n    \
                0006: PushTrue\n    0007: PopCompletion\n";
    assert!(actual.contains(body), "{actual}");
}
