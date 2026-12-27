//! A destructuring `catch` parameter (ECMA-262 §14.15.2 CatchClauseEvaluation)
//! and the early errors of the clause (§14.15.1).

use super::helpers::eval_string;
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

fn check(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(eval_string(source), *expected, "{source}");
    }
}

/// `body` is run in a function; its result is compared as a string.
fn check_bodies(cases: &[(&str, &str)]) {
    for (body, expected) in cases {
        let source = format!("String((function() {{ {body} }})())");
        assert_eq!(eval_string(&source), *expected, "{body}");
    }
}

#[test]
fn patterns_bind_the_thrown_value() {
    check_bodies(&[
        (
            "try { throw {message: 'm'}; } catch ({message}) { return message; }",
            "m",
        ),
        ("try { throw [1, 2]; } catch ([a]) { return a; }", "1"),
        (
            "try { throw {a: {b: [3, {c: 4}]}}; } \
             catch ({a: {b: [x, {c: y}]}}) { return [x, y].join(); }",
            "3,4",
        ),
        (
            "try { throw {b: null}; } catch ({a = 'd', b = 'e'}) { return a + ',' + b; }",
            "d,null",
        ),
        (
            "try { throw [undefined, 2]; } catch ([a = 'd', b = 'e']) { return a + ',' + b; }",
            "d,2",
        ),
        (
            "var k = 'ke'; try { throw {key: 5}; } catch ({[k + 'y']: v}) { return v; }",
            "5",
        ),
        (
            "try { throw {a: 1, b: 2, c: 3}; } \
             catch ({a, ...r}) { return a + ':' + Object.keys(r).join() + r.b + r.c; }",
            "1:b,c23",
        ),
        (
            "try { throw [1, 2, 3]; } catch ([a, ...r]) { return a + ':' + r.join(); }",
            "1:2,3",
        ),
        (
            "try { throw [1]; } catch ([a, b = a]) { return a + ',' + b; }",
            "1,1",
        ),
    ]);
    // The completion value of the block.
    check(&[("try { throw {a: 'v'}; } catch ({a}) { a }", "v")]);
}

#[test]
fn the_names_are_bindings_of_the_clause() {
    check_bodies(&[
        (
            "var message = 'outer'; try { throw {message: 'm'}; } catch ({message}) {} \
             return message;",
            "outer",
        ),
        (
            "var f; try { throw {a: 1}; } catch ({a}) { f = () => a; } return f();",
            "1",
        ),
        (
            "var fs = []; for (var i = 0; i < 3; i++) { \
               try { throw {x: i}; } catch ({x}) { fs.push(() => x); } } \
             return fs.map((f) => f()).join();",
            "0,1,2",
        ),
        (
            "var fs = []; for (var i = 0; i < 3; i++) { \
               try { throw [i]; } catch ([x]) { fs.push(() => x); x += 10; } } \
             return fs.map((f) => f()).join();",
            "10,11,12",
        ),
        (
            "var f; try { throw {a: 1}; } catch ({a}) { f = () => a; a = 2; return a + ',' + f(); }",
            "2,2",
        ),
        // A closure made by a default sees the binding.
        (
            "try { throw [undefined, 7]; } catch ([f = () => b, b]) { return f(); }",
            "7",
        ),
    ]);
}

#[test]
fn a_name_is_uninitialized_until_the_pattern_reaches_it() {
    check_bodies(&[
        (
            "try { try { throw []; } catch ([a = b, b]) { return 'body'; } } \
             catch (e) { return e.name; }",
            "ReferenceError",
        ),
        // Again on a later entry of the same clause.
        (
            "var out = []; var inputs = [[1, 2], []]; \
             for (var i = 0; i < 2; i++) { \
               try { try { throw inputs[i]; } catch ([a = b, b]) { out.push(a + b); } } \
               catch (e) { out.push(e.name); } } \
             return out.join();",
            "3,ReferenceError",
        ),
    ]);
}

/// A defect against ECMA-262 §14.15.2: step 7 evaluates the block in an
/// environment of its own, so a default of the pattern sees the outer `y`. Here
/// the parameter and the block share one scope.
#[test]
fn known_deviation_pattern_default_sees_the_names_of_the_block() {
    check_bodies(&[
        (
            "var y = 'outer'; \
             try { try { throw {}; } catch ({x = y}) { let y = 'inner'; return x; } } \
             catch (e) { return e.name; }",
            "ReferenceError",
        ),
        (
            "var y = 'outer'; \
             try { throw {}; } catch ({x = () => y}) { let y = 'inner'; return x(); }",
            "inner",
        ),
    ]);
}

#[test]
fn an_abrupt_initialization_is_the_completion_of_the_clause() {
    let shapes = [
        ("{get x() { throw new RangeError('boom'); }}", "{x}"),
        ("{}", "{x = thrower()}"),
        (
            "{[Symbol.iterator]() { throw new RangeError('boom'); }}",
            "[x]",
        ),
        (
            "{[Symbol.iterator]() { return {next() { throw new RangeError('boom'); }}; }}",
            "[x]",
        ),
        ("[undefined]", "[x = thrower()]"),
    ];
    for (value, pattern) in shapes {
        let body = format!(
            "function thrower() {{ throw new RangeError('boom'); }} \
             var log = []; \
             for (var i = 0; i < 2; i++) {{ \
               try {{ \
                 try {{ throw {value}; }} \
                 catch ({pattern}) {{ log.push('body'); }} \
                 finally {{ log.push('f'); }} \
               }} catch (e) {{ log.push(e.message); }} \
             }} \
             return log.join();"
        );
        check_bodies(&[(&body, "f,boom,f,boom")]);
    }
    check_bodies(&[
        // No finalizer.
        (
            "try { try { throw null; } catch ({x}) { return 'body'; } } \
             catch (e) { return e.name; }",
            "TypeError",
        ),
        // The finalizer of the same statement can replace the error.
        (
            "try { throw null; } catch ({x}) { return 'body'; } finally { return 'f'; }",
            "f",
        ),
    ]);
}

#[test]
fn the_iterator_of_an_array_pattern_is_closed_once() {
    let source = "var n = 0; var src = {[Symbol.iterator]() { return { \
                    next() { return {value: undefined, done: false}; }, \
                    return() { n++; return {}; } }; }}; \
                  function thrower() { throw 1; }";
    for clause in [
        "try { throw src; } catch ([a]) {}",
        "try { try { throw src; } catch ([a = thrower()]) {} } catch (e) {}",
    ] {
        check_bodies(&[(&format!("{source} {clause} return n;"), "1")]);
    }
}

#[test]
fn abrupt_completions_of_the_block_leave_the_clause() {
    check_bodies(&[
        (
            "function f(i) { for (const v of [i]) { \
               try { throw {a: v}; } catch ({a}) { return a; } } } \
             var sum = 0; for (var i = 0; i < 1000; i++) { sum = sum + f(i); } return sum;",
            "499500",
        ),
        (
            "var sum = 0; for (var i = 0; i < 1000; i++) { \
               for (const v of [i, -1]) { \
                 try { throw [v]; } catch ([a]) { sum += a; break; } } } \
             return sum;",
            "499500",
        ),
        (
            "var sum = 0; for (const v of Array.from({length: 1000}, (_, i) => i)) { \
               switch (v) { default: \
                 try { throw {a: v}; } catch ({a}) { sum += a; continue; } } } \
             return sum;",
            "499500",
        ),
        (
            "var sum = 0; for (var i = 0; i < 1000; i++) { \
               for (const v of [i]) { \
                 try { throw {a: v}; } catch ({a}) { sum += a; continue; } \
                 finally { sum += 1; } } } \
             return sum;",
            "500500",
        ),
    ]);
}

#[test]
fn a_generator_yields_inside_the_clause() {
    check_bodies(&[
        (
            "function* g() { try { throw {b: 2}; } \
               catch ({a = yield 'd', b}) { yield a + b; yield 'e'; } } \
             var it = g(); \
             return [it.next().value, it.next(10).value, it.next().value, it.next().done].join();",
            "d,12,e,true",
        ),
        (
            "function* g() { try { throw [undefined, 3]; } \
               catch ([a = yield 'd', b]) { yield () => a + b; } } \
             var it = g(); it.next(); return it.next(4).value();",
            "7",
        ),
    ]);
}

/// A `var` of the block may repeat a parameter that is one identifier
/// (§14.15.1); its initializer writes to the binding that the name resolves to
/// there (§14.3.2.1), which is the parameter.
#[test]
fn a_var_of_the_block_writes_the_identifier_parameter() {
    let clauses = [
        ("var e; r = e;", "0"),
        ("var e = 1; r = e;", "1"),
        ("{ var e = 1; } r = e;", "1"),
        ("for (var e of [1, 2]) {} r = e;", "2"),
        ("for (var e in {k: 1}) {} r = e;", "k"),
        ("for (var e = 0; e < 3; e++) {} r = e;", "3"),
        ("var {e} = {e: 5}; r = e;", "5"),
        ("var f = () => e; var e = 1; e = 2; r = f();", "2"),
    ];
    for (block, inside) in clauses {
        let statements = format!("var r; try {{ throw 0; }} catch (e) {{ {block} }}");
        let expected = format!("{inside},undefined");
        check_bodies(&[(&format!("{statements} return r + ',' + e;"), &expected)]);
        check(&[(&format!("{statements} r + ',' + e"), &expected)]);
    }
}

#[test]
fn the_identifier_form_and_the_form_without_a_parameter() {
    check_bodies(&[
        ("try { throw 'v'; } catch (e) { return e; }", "v"),
        ("try { throw 'v'; } catch { return 'caught'; }", "caught"),
    ]);
}

#[test]
fn the_identifier_form_stores_the_value_and_nothing_else() {
    let script = compile_script(
        "try { throw 1; } catch (e) { e; }",
        CompileOptions::not_installed(),
    )
    .expect("compile failed");
    // No `CloseLocal`: no closure captures `e`.
    assert_eq!(
        disassemble_script(&script),
        concat!(
            "=== Script ===\n",
            "--- <script> (locals=1, params=0, upvalues=0) ---\n",
            "  0000: PushExceptionHandler catch=Some(18), finally=None\n",
            "  0009: PushI8 1\n",
            "  0011: Throw\n",
            "  0012: PopExceptionHandler\n",
            "  0013: Jump 9 (-> 27)\n",
            "  0018: PushException\n",
            "  0019: SetLocal 0\n",
            "  0022: Pop\n",
            "  0023: GetLocal 0\n",
            "  0026: PopCompletion\n",
            "  0027: ReturnUndefined\n",
        )
    );
}

fn scope_errors(source: &str) -> usize {
    let output = crate::parse_script(source);
    assert!(output.errors.is_empty(), "{source}: {:?}", output.errors);
    crate::analyze_scopes(&output.program).errors.len()
}

#[test]
fn early_errors_of_the_clause() {
    for clause in [
        "catch ([a, a]) {}",
        "catch ({a, b: a}) {}",
        "catch ({x}) { let x; }",
        "catch ({x}) { const x = 1; }",
        "catch ({x}) { class x {} }",
        "catch ({x}) { function x() {} }",
        "catch ({x}) { var x; }",
        "catch ({x}) { { var x; } }",
        "catch ([x]) { for (var x of []) {} }",
        "catch (e) { let e; }",
        "catch (e) { function e() {} }",
        "catch (e) { let x; { var x; } }",
    ] {
        let source = format!("try {{}} {clause}");
        assert!(scope_errors(&source) > 0, "{source}");
    }
    for clause in [
        "catch ({x}) { { let x; } }",
        "catch (e) { { let e; } }",
        "catch ({x}) { var y; }",
        "catch ({x: y}) { var x; }",
        "catch (e) { var e; }",
        "catch (e) { { var e; } }",
        "catch (e) { for (var e of []) {} }",
    ] {
        let source = format!("try {{}} {clause}");
        assert_eq!(scope_errors(&source), 0, "{source}");
    }
}
