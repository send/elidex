//! Writes to a simple assignment target: a name or a member, in any number of
//! parentheses, on the left of an assignment operator or in a `for` head.
//!
//! ECMA-262 §13.15.2 Runtime Semantics: Evaluation, §13.2.9.2
//! ParenthesizedExpression, §14.7.5.7 ForIn/OfBodyEvaluation step 8.g.ii.

use super::{eval_global_string, eval_number, eval_string};
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::parse_script;
use crate::vm::CompileOptions;

/// `it` logs `iter`, `next` and `ret`, `t(name)` logs `name` and returns an
/// object whose setter `x` logs `name=value`, and `k` logs `K` and keys `x`.
const PRELUDE: &str = r"
    var log = [];
    function it(...v) {
        var i = 0;
        return {
            [Symbol.iterator]() { log.push('iter'); return this },
            next() {
                log.push('next');
                return i < v.length ? {value: v[i++], done: false} : {done: true}
            },
            return() { log.push('ret'); return {} }
        };
    }
    function t(name) { log.push(name); return {set x(v) { log.push(name + '=' + v) }} }
    function boom(e) { throw e }
    var k = {toString() { log.push('K'); return 'x' }};
";

/// The trace of `body` run after [`PRELUDE`], with what it throws at the end.
fn trace(body: &str) -> String {
    eval_string(&format!(
        "{PRELUDE} try {{ {body} }} catch (e) {{ log.push('caught:' + e) }} log.join()"
    ))
}

// ── A1: parentheses ──────────────────────────────────────────

#[test]
fn a_parenthesized_target_is_written() {
    assert_eq!(eval_number("var a = 0; (a) = 5; a"), 5.0);
    assert_eq!(eval_number("var o = {}; ((o.x)) = 5; o.x"), 5.0);
    assert_eq!(eval_number("var a; ((a)) = 5; a"), 5.0);
    assert_eq!(eval_number("var a; (a) ??= 1; a"), 1.0);
    assert_eq!(eval_number("var o = {x: 0}; (o.x) ||= 1; o.x"), 1.0);
    assert_eq!(eval_number("var o = {x: 1}; ((o['x'])) &&= 3; o.x"), 3.0);
    assert_eq!(
        eval_number("var o = {x: 1}; function f() { var k = 'x'; (o[k]) += 1 } f(); o.x"),
        2.0
    );
    // The value of the expression, also where the write does not happen.
    assert_eq!(
        eval_number("var o = {x: 1}; var r = ((o['x']) ||= 9); r"),
        1.0
    );
}

#[test]
fn a_parenthesized_computed_key_is_converted_once_and_after_the_value() {
    assert_eq!(trace("var o = {x: 1}; (o[k]) += 1; log.push(o.x)"), "K,2");
    assert_eq!(
        trace("var o = {}; function f() { log.push('f'); return 1 } (o[k]) = f(); log.push(o.x)"),
        "f,K,1"
    );
}

// ── A2: member and parenthesized heads ───────────────────────

#[test]
fn a_member_head_writes_each_value() {
    assert_eq!(eval_number("var o = {}; for (o.x of [1, 2]) {} o.x"), 2.0);
    assert_eq!(
        eval_string("var o = {}, k = 'p'; for (o[k] in {a: 1}) {} o.p"),
        "a"
    );
    assert_eq!(eval_number("var a; for ((a) of [3, 4]) {} a"), 4.0);
    assert_eq!(eval_string("var a; for (((a)) in {q: 1}) {} a"), "q");
    assert_eq!(
        eval_string("var s = '', o = {}; for ((o.x) of [1, 2]) s += o.x; s"),
        "12"
    );
}

#[test]
fn a_for_await_member_head_writes_the_awaited_value() {
    assert_eq!(
        eval_global_string(
            "var o = {};
             async function f() {
                 for await (o.x of [1, Promise.resolve(2)]) {}
                 globalThis.out = String(o.x);
             }
             f();",
            "out"
        ),
        "2"
    );
}

#[test]
fn a_generator_head_writes_to_the_key_it_resumes_with() {
    assert_eq!(
        eval_string(
            "var o = {};
             function* g() { for (o[yield] of [1, 2]) {} }
             var i = g(); i.next(); i.next('p'); i.next('q');
             o.p + ',' + o.q"
        ),
        "1,2"
    );
}

// ── A3: order ────────────────────────────────────────────────

#[test]
fn a_member_head_is_evaluated_after_each_value() {
    assert_eq!(
        trace("for (t('a')[k] of it(1, 2)) {}"),
        "iter,next,a,K,a=1,next,a,K,a=2,next"
    );
    assert_eq!(trace("for (t('a')[k] of it()) {}"), "iter,next");
}

// ── A4: a throw from the head ────────────────────────────────

#[test]
fn a_throw_from_a_member_head_closes_the_iterator() {
    assert_eq!(
        trace("for (boom('base').x of it(1, 2)) {}"),
        "iter,next,ret,caught:base"
    );
    assert_eq!(
        trace("var o = {set x(v) { throw 'set' }}; for (o.x of it(1, 2)) {}"),
        "iter,next,ret,caught:set"
    );
    assert_eq!(
        trace("var o = {set x(v) { throw 'set' }}; for (o[k] of it(1, 2)) {}"),
        "iter,next,K,ret,caught:set"
    );
}

#[test]
fn a_throw_from_a_for_in_member_head_leaves_the_loop() {
    assert_eq!(
        trace(
            "var o = {set x(v) { throw 'set' }};
             for (var v of it(1)) { for (o.x in {a: 1}) {} }"
        ),
        "iter,next,ret,caught:set"
    );
}

#[test]
fn a_throw_from_a_for_await_member_head_awaits_the_close() {
    for (result, expected) in [
        (
            "Promise.resolve().then(() => { log.push('await'); return {} })",
            "return,await,err:set",
        ),
        ("Promise.reject('R')", "return,err:set"),
    ] {
        for target in ["o.x", "boom('set').x"] {
            let source = format!(
                "var log = [];
                 var it = {{
                     [Symbol.asyncIterator]() {{ return this }},
                     next() {{ return Promise.resolve({{value: 1, done: false}}) }},
                     return() {{ log.push('return'); return {result} }}
                 }};
                 var o = {{set x(v) {{ throw 'set' }}}};
                 function boom(e) {{ throw e }}
                 async function f() {{ for await ({target} of it) {{}} }}
                 f().then(
                     () => {{ globalThis.out = 'ok' }},
                     e => {{ log.push('err:' + e); globalThis.out = log.join() }}
                 );"
            );
            assert_eq!(
                eval_global_string(&source, "out"),
                expected,
                "{target} {result}"
            );
        }
    }
}

// ── A5: what does not change ─────────────────────────────────

/// The instruction names of the innermost listing, `PopUnder` with its count.
fn ops(source: &str) -> Vec<String> {
    let text =
        disassemble_script(&compile_script(source, CompileOptions::not_installed()).unwrap());
    let listing = text.rsplit("---\n").next().unwrap_or_default();
    listing
        .lines()
        .filter_map(|line| {
            let (_, rest) = line.trim().split_once(": ")?;
            let mut words = rest.split(' ');
            let name = words.next()?;
            Some(match name {
                "PopUnder" => format!("{name}{}", words.next()?),
                _ => name.to_string(),
            })
        })
        .collect()
}

/// Script-level statements, one line of instruction names each.
const GLOBAL_FORMS: &[(&str, &str)] = &[
    ("x = 1", "ResolveGlobal PushI8 SetGlobalRef"),
    ("x += 1", "ResolveGlobal GetGlobal PushI8 Add SetGlobalRef"),
    (
        "x ||= 1",
        "ResolveGlobal GetGlobal Dup JumpIfTrue Pop PushI8 SetGlobalRef Jump PopUnder1",
    ),
    (
        "x &&= 1",
        "ResolveGlobal GetGlobal Dup JumpIfFalse Pop PushI8 SetGlobalRef Jump PopUnder1",
    ),
    (
        "x ??= 1",
        "ResolveGlobal GetGlobal JumpIfNotNullish Pop PushI8 SetGlobalRef Jump PopUnder1",
    ),
    ("o.p = 1", "GetGlobal PushI8 SetProp"),
    ("o.p += 1", "GetGlobal Dup GetProp PushI8 Add SetProp"),
    (
        "o.p ||= 1",
        "GetGlobal Dup GetProp Dup JumpIfTrue Pop PushI8 SetProp Jump PopUnder1",
    ),
    (
        "o.p ??= 1",
        "GetGlobal Dup GetProp JumpIfNotNullish Pop PushI8 SetProp Jump PopUnder1",
    ),
    ("o[k] = 1", "GetGlobal GetGlobal PushI8 SetElem"),
    (
        "o[k] += 1",
        "GetGlobal GetGlobal GetElemRef PushI8 Add SetElem",
    ),
    (
        "o[k] &&= 1",
        "GetGlobal GetGlobal GetElemRef Dup JumpIfFalse Pop PushI8 SetElem Jump PopUnder2",
    ),
    (
        "o[k] ??= 1",
        "GetGlobal GetGlobal GetElemRef JumpIfNotNullish Pop PushI8 SetElem Jump PopUnder2",
    ),
];

/// Statements on a local and an upvalue of a function.
const BOUND_FORMS: &[(&str, &str)] = &[
    (
        "(function () { var x; x = 1 })",
        "PushUndefined SetLocal Pop PushI8 SetLocal PopCompletion ReturnUndefined",
    ),
    (
        "(function () { var x; x += 1 })",
        "PushUndefined SetLocal Pop GetLocal PushI8 Add SetLocal PopCompletion ReturnUndefined",
    ),
    (
        "(function () { var x; x &&= 1 })",
        "PushUndefined SetLocal Pop GetLocal Dup JumpIfFalse Pop PushI8 SetLocal PopCompletion ReturnUndefined",
    ),
    (
        "(function () { var x; x ??= 1 })",
        "PushUndefined SetLocal Pop GetLocal JumpIfNotNullish Pop PushI8 SetLocal PopCompletion ReturnUndefined",
    ),
    (
        "(function () { var x; (function () { x += 1 }) })",
        "GetUpvalue PushI8 Add SetUpvalue PopCompletion ReturnUndefined",
    ),
];

#[test]
fn unparenthesized_targets_compile_as_before() {
    let mut wrong = Vec::new();
    for (source, expected) in GLOBAL_FORMS {
        let expected = format!("{expected} PopCompletion ReturnUndefined");
        let actual = ops(source).join(" ");
        if actual != expected {
            wrong.push(format!("{source}\n  {actual}"));
        }
    }
    for (source, expected) in BOUND_FORMS {
        let actual = ops(source).join(" ");
        if actual != *expected {
            wrong.push(format!("{source}\n  {actual}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_head_with_no_store_yet_throws_when_it_is_assigned() {
    let in_class = |body: &str| {
        format!(
            "class B {{}}; class D extends B {{ #p; m() {{ {body} }} }}
             var r = ''; try {{ new D().m() }} catch (e) {{ r = e.message }} r"
        )
    };
    for (head, message) in [
        (
            "this.#p",
            "assignment to a private name is not yet supported",
        ),
        (
            "super.x",
            "assignment to a super property is not yet supported",
        ),
    ] {
        let run = |values: &str| eval_string(&in_class(&format!("for ({head} of {values}) {{}}")));
        assert_eq!(run("[1]"), message, "{head}");
        // An empty iterable assigns nothing, so it does not throw.
        assert_eq!(run("[]"), "", "{head}");
    }
}

// ── A6: early errors ─────────────────────────────────────────

/// §14.7.5.1 and §8.6.4.
#[test]
fn a_for_head_cannot_assign_eval_or_arguments() {
    for source in [
        "for (eval of c) ;",
        "for ((eval) of c) ;",
        "for (arguments in o) ;",
        "for (((arguments)) in o) ;",
        "async function f() { for await (eval of c) ; }",
    ] {
        assert!(!parse_script(source).errors.is_empty(), "{source}");
    }
}
