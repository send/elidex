//! Assignment patterns: `[a, b] = c`, `({x: o.p} = c)` and `for ([a] of c)`.
//! What they write and what the expression is worth.
//!
//! ECMA-262 §13.15.2 Runtime Semantics: Evaluation, §13.15.5 Destructuring
//! Assignment. The order of the steps is in `tests_destructuring_order`, and what
//! is refused in `tests_destructuring_refusal`.

use std::fmt::Write as _;

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_destructuring_declaration::check_bodies;
use super::{eval_global_string, eval_string};

/// `(script, expected completion value as a string)`. Every script is run
/// before failing.
fn check_values(cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (source, expected) in cases {
        let mut vm = Vm::new();
        let actual = match vm.eval(source) {
            Ok(JsValue::String(id)) => vm.get_string(id),
            other => format!("{other:?}"),
        };
        if actual != *expected {
            wrong.push(format!(
                "{source}\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ── V1: values ───────────────────────────────────────────────

#[test]
fn v1_each_kind_of_target_is_written() {
    check_values(&[
        ("let a = 1, b = 2; [a, b] = [b, a]; a + ',' + b", "2,1"),
        ("var a = 1, b = 2; [a, b] = [b, a]; a + ',' + b", "2,1"),
        (
            "globalThis.a = 1; globalThis.b = 2; [a, b] = [b, a]; a + ',' + b",
            "2,1",
        ),
        (
            "(() => { let a = 1, b = 2; [a, b] = [b, a]; return a + ',' + b })()",
            "2,1",
        ),
        (
            "(() => { let a = 1, b = 2; (() => { [a, b] = [b, a] })(); return a + ',' + b })()",
            "2,1",
        ),
        (
            "((a, b) => { [a, b] = [b, a]; return a + ',' + b })(1, 2)",
            "2,1",
        ),
        (
            "var o = {x: 1, y: 2}, k = 'y'; [o.x, o[k]] = [o.y, o.x]; o.x + ',' + o.y",
            "2,1",
        ),
        (
            "var a, o = {}; [(a), ((o.x)), (o['y'])] = [1, 2, 3]; [a, o.x, o.y].join()",
            "1,2,3",
        ),
        (
            "var a, o = {}; ({a: (a), b: (o.x)} = {a: 1, b: 2}); a + ',' + o.x",
            "1,2",
        ),
        (
            "var a, b, c; [a, [b, , [c]]] = [1, [2, 9, [3]]]; [a, b, c].join()",
            "1,2,3",
        ),
        ("var a, b; [, a, , b] = [1, 2, 3, 4]; a + ',' + b", "2,4"),
        ("var c; ({a: {b: [c]}} = {a: {b: [7]}}); String(c)", "7"),
    ]);
}

#[test]
fn v1_rest_elements() {
    check_values(&[
        ("var o = {}; [...o.x] = [1, 2]; o.x.join('+')", "1+2"),
        ("var o = {}; [...o['x']] = [1, 2]; o.x.join('+')", "1+2"),
        ("var a; [...(a)] = [1, 2]; a.join('+')", "1+2"),
        ("var a, b; [...[a, b]] = [1, 2]; a + ',' + b", "1,2"),
        ("var l; [...{length: l}] = [1, 2]; String(l)", "2"),
        (
            "var o = {}; ({...(o.x)} = {p: 1, q: 2}); JSON.stringify(o.x)",
            r#"{"p":1,"q":2}"#,
        ),
        (
            "var a, r; ({a, ...r} = {a: 1, q: 2}); a + JSON.stringify(r)",
            r#"1{"q":2}"#,
        ),
    ]);
}

#[test]
fn v1_property_names() {
    check_values(&[
        (
            r#"var a, b, p; ({0: a, 'b c': b, __proto__: p} =
                   JSON.parse('{"0": 1, "b c": 2, "__proto__": 3}'));
               [a, b, p].join()"#,
            "1,2,3",
        ),
        (
            r#"var a, b; ({__proto__: a, '__proto__': b} = JSON.parse('{"__proto__": 3}'));
               a + ',' + b"#,
            "3,3",
        ),
        (
            "var a, get; ({a, get} = {a: 1, get: 2}); a + ',' + get",
            "1,2",
        ),
        ("var a; ({[`${'x'}y`]: a} = {xy: 1}); String(a)", "1"),
    ]);
}

#[test]
fn v1_a_default_is_used_and_evaluated_only_for_undefined() {
    check_values(&[
        (
            "var n = 0, d = () => ++n, a, b, c, o = {};
             [a = d(), b = d(), c = d(), o.x = d()] = [undefined, null, 0]; [a, b, c, o.x].join()",
            "1,,0,2",
        ),
        (
            "var n = 0, d = () => ++n, a, b, c, o = {};
             ({a = d(), b = d(), c: c = d(), e: o.x = d()} = {b: null, c: 0});
             [a, b, c, o.x].join()",
            "1,,0,2",
        ),
        (
            "var a, b; [[a] = [1], {b} = {b: 2}] = []; a + ',' + b",
            "1,2",
        ),
        ("var a, b; [a = b = 3] = []; a + ',' + b", "3,3"),
    ]);
}

// ── V2: the value of the expression ──────────────────────────

#[test]
fn v2_the_expression_is_worth_its_right_side() {
    check_values(&[
        ("var a, c = [1]; String(([a] = c) === c)", "true"),
        ("var a, b, c = [1]; [a] = [b] = c; a + ',' + b", "1,1"),
        (
            "var a, x, o = {a: 1}; x = ({a} = o); String(x === o && a === 1)",
            "true",
        ),
        ("var a, b = [1]; String((() => [a] = b)() === b)", "true"),
        ("var a; String(({} = 5) + ([] = 'ab').length)", "7"),
        ("var a, b; [\na\n,\nb\n] =\n[1, 2]; a + ',' + b", "1,2"),
        ("var a; ({\na\n} =\n{a: 1}); String(a)", "1"),
    ]);
}

// ── V4: held values do not mix ───────────────────────────────

#[test]
fn v4_nested_patterns_and_keys_do_not_disturb_each_other() {
    check_values(&[
        (
            "var o = {}, r, j = 'p', k = 'q', src = {p: 1, q: 2, a: 3, z: 4};
             ({[j]: o.x, [k]: o.y, a: o.z, ...r} = src); JSON.stringify([o, r])",
            r#"[{"x":1,"y":2,"z":3},{"z":4}]"#,
        ),
        (
            "var o = {}, r, s, j = 'p', k = 'q', src = {p: 1, b: {p: 5, q: 6}, q: 2};
             ({[j]: o.x, b: {[k]: o.y, ...r}, ...s} = src); JSON.stringify([o, r, s])",
            r#"[{"x":1,"y":6},{"p":5},{"q":2}]"#,
        ),
        (
            "var o = {}; [[o.x], o.y] = [[1], 2]; JSON.stringify(o)",
            r#"{"x":1,"y":2}"#,
        ),
        (
            "var o = {}; ({a: {b: o.x}, c: o.y} = {a: {b: 1}, c: 2}); JSON.stringify(o)",
            r#"{"x":1,"y":2}"#,
        ),
        // A pattern inside the key of a target, and inside a default.
        (
            "var o = {}, q = {}; [o[([q.x] = [5], 'k')], o.z] = [1, 2]; JSON.stringify([o, q])",
            r#"[{"k":1,"z":2},{"x":5}]"#,
        ),
        (
            "var o = {}, q = {}, k = 'k', m = 'm';
             [o[k] = ([q[m]] = [5], 6), o.z] = [undefined, 2]; JSON.stringify([o, q])",
            r#"[{"k":6,"z":2},{"m":5}]"#,
        ),
    ]);
}

/// More held values than a `u8` counts, some of them in nested patterns, and
/// all of them again in a frame that is suspended before the last write.
#[test]
fn v4_more_than_256_targets() {
    const LAST: usize = 399;
    let mut pattern = String::from("[");
    let mut values = String::from("[");
    for i in 0..LAST {
        match i % 4 {
            0 => {
                let _ = write!(pattern, "[o['p{i}']],");
                let _ = write!(values, "[{i}],");
            }
            1 => {
                let _ = write!(pattern, "{{v: o.p{i}}},");
                let _ = write!(values, "{{v: {i}}},");
            }
            _ => {
                let _ = write!(pattern, "o.p{i},");
                let _ = write!(values, "{i},");
            }
        }
    }
    let check = "var wrong = 0;
        for (var i = 0; i <= 399; i++) if (o['p' + i] !== i) wrong++;
        [o.p0, o.p399, wrong, Object.keys(o).length].join()";
    let plain = format!("var o = {{}}; {pattern} [o.p{LAST}]] = {values} [{LAST}]]; {check}");
    let suspended = format!(
        "var o = {{}}; function* g() {{ {pattern} [o['p{LAST}'] = yield]] = {values} []] }}
         var h = g(); h.next(); h.next({LAST}); {check}"
    );
    for source in [plain, suspended] {
        assert_eq!(eval_string(&source), "0,399,0,400");
    }
}

// ── H: loop heads ────────────────────────────────────────────

#[test]
fn h1_a_pattern_head_writes_each_value() {
    check_values(&[
        (
            "var a, b, s = ''; for ([a, b] of new Map([[1, 2], [3, 4]])) s += a + b + ','; s",
            "3,7,",
        ),
        (
            "var x, s = ''; for ({x} of [{x: 1}, {x: 2}]) s += x; s",
            "12",
        ),
        (
            "var x, s = ''; for ({x = 1} of [{}, {x: 2}]) s += x; s",
            "12",
        ),
        ("var c; for ([c] in {xy: 1}) ; c", "x"),
        (
            "var o = {}, s = ''; for ([o.x, ...o['r']] of [[1, 2], [3]]) s += o.x + o.r; s",
            "123",
        ),
        ("var a = 0; for ([a] of []) ; String(a)", "0"),
    ]);
    assert_eq!(
        eval_global_string(
            "var a, s = '';
             (async () => {
                 for await ([a] of [[1], Promise.resolve([2])]) s += a;
                 globalThis.out = s;
             })();",
            "out"
        ),
        "12"
    );
}

#[test]
fn h1_a_throw_from_a_pattern_head_closes_the_pattern_then_the_loop() {
    check_bodies(&[(
        "for ([boom().x] of named('loop.', named('pat.', 1))) ;".to_string(),
        "loop.iter,loop.next,pat.iter,pat.ret,loop.ret,caught:boom".to_string(),
    )]);
}

/// §14.7.4.4: the update writes to the copy that the next iteration uses.
#[test]
fn h2_a_pattern_in_the_update_of_a_for() {
    check_values(&[(
        "var fs = []; for (let i = 0; i < 3; [i] = [i + 1]) fs.push(() => i);
         fs.map((f) => f()).join()",
        "0,1,2",
    )]);
}
