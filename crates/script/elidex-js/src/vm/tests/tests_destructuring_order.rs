//! The order of the steps of an assignment pattern, and which iterators it
//! closes.
//!
//! ECMA-262 §13.15.5.2 to §13.15.5.6, §7.4.11 IteratorClose. Every case
//! compares the whole log.

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_destructuring_declaration::{check_bodies, install_gc, run_in};

/// Added to the helpers of the declaration cases. `t(p)` logs `p` and returns
/// an object whose setter `x` logs `p=value`. `k` logs `K` and keys `x`. `at`
/// logs `p` and returns `v`.
const HELPERS: &str = r"
    var a, b, r, o = {};
    function t(p) { log.push(p); return {set x(v) { log.push(p + '=' + v) }} }
    function at(p, v) { log.push(p); return v }
    var k = {toString() { log.push('K'); return 'x' }};
    var refuse = {set x(v) { throw 'set' }};
";

/// `(body, expected log)`
fn check(cases: &[(&str, &str)]) {
    let cells: Vec<_> = cases
        .iter()
        .map(|(body, expected)| (format!("{HELPERS} {body}"), (*expected).to_string()))
        .collect();
    check_bodies(&cells);
}

// ── O: order ─────────────────────────────────────────────────

#[test]
fn o1_a_target_is_evaluated_before_its_step_and_after_the_right_side() {
    check(&[(
        "[t('a').x, t('b')[k]] = at('right', it(1, 2))",
        "right,iter,a,next,a=1,b,next,K,b=2,ret",
    )]);
}

#[test]
fn o2_a_target_is_evaluated_between_the_key_and_the_read() {
    const SOURCE: &str = "var p = {toString() { log.push('P'); return 'x' }};
        var src = {get x() { log.push('get') }};";
    let case = |form: &str| format!("{SOURCE} {form}");
    check(&[
        (
            &case("({[p]: t('a').x = at('d', 7)} = src)"),
            "P,a,get,d,a=7",
        ),
        (
            &case("({[p]: t('a')[k] = at('d', 7)} = src)"),
            "P,a,get,d,K,a=7",
        ),
        (&case("({x: t('a').x = at('d', 7)} = src)"), "a,get,d,a=7"),
    ]);
}

#[test]
fn o3_the_target_of_a_rest_is_evaluated_before_what_it_collects() {
    check(&[
        ("[...t('a').x] = it(1)", "iter,a,next,next,a=1"),
        ("[...t('a')[k]] = it(1)", "iter,a,next,next,K,a=1"),
        (
            "var src = {get m() { log.push('m') }, get n() { log.push('n') }};
             ({m: a, ...t('r').x} = src)",
            "m,r,n,r=[object Object]",
        ),
    ]);
}

#[test]
fn o4_holes_and_null_bases() {
    check(&[
        ("[,] = g(1, 2)", "iter,next,done,ret"),
        (
            "[a, , b] = g(1, 2, 3); log.push(a + '+' + b)",
            "iter,next,done,value,next,done,next,done,value,ret,1+3",
        ),
        (
            "[, ...r] = g(1, 2); log.push(r.join('+'))",
            "iter,next,done,next,done,value,next,done,2",
        ),
        ("[,,a] = it()", "iter,next"),
        ("[a, , b] = it()", "iter,next"),
        (
            "[, a] = odd(() => { throw 'boom' })",
            "iter,next,caught:boom",
        ),
        ("[, a] = odd(() => 1)", "iter,next,caught:TypeError"),
        // The base is null, and only the write looks at it.
        ("[null.x] = it(1)", "iter,next,ret,caught:TypeError"),
        ("[null[k]] = it(1)", "iter,next,ret,caught:TypeError"),
    ]);
}

// ── C: closing ───────────────────────────────────────────────

#[test]
fn c1_a_pattern_that_completes_closes_an_iterator_that_is_not_done() {
    check(&[
        ("[a] = it(1, 2)", "iter,next,ret"),
        ("[] = it(1)", "iter,ret"),
        ("[a, b] = it(1)", "iter,next,next"),
        ("[...r] = it(1)", "iter,next,next"),
        (
            "[a] = closing({value: null}, 1, 2); log.push('ok')",
            "iter,next,ok",
        ),
        (
            "[a] = closing({value() { log.push('ret'); return 1 }}, 1, 2)",
            "iter,next,ret,caught:TypeError",
        ),
        (
            "[a] = closing({get() { log.push('get'); throw 'lookup' }}, 1, 2)",
            "iter,next,get,caught:lookup",
        ),
    ]);
}

#[test]
fn c2_a_throw_inside_an_element_closes_once_and_is_kept() {
    check(&[
        ("[boom().x] = it(1)", "iter,ret,caught:boom"),
        ("[t('a')[boom()]] = it(1)", "iter,a,ret,caught:boom"),
        (
            "var bad = {toString() { log.push('K'); throw 'key' }}; [t('a')[bad]] = it(1)",
            "iter,a,next,K,ret,caught:key",
        ),
        (
            "[t('a').x = boom()] = it(undefined)",
            "iter,a,next,ret,caught:boom",
        ),
        ("[refuse.x] = it(1)", "iter,next,ret,caught:set"),
        (
            "[{x: t('a').x}] = it({get x() { throw 'get' }})",
            "iter,next,a,ret,caught:get",
        ),
        (
            "[boom().x] = closing({value() { log.push('ret'); throw 'close' }}, 1)",
            "iter,ret,caught:boom",
        ),
        (
            "[boom().x] = closing({get() { log.push('get'); throw 'lookup' }}, 1)",
            "iter,get,caught:boom",
        ),
    ]);
}

#[test]
fn c3_a_throw_of_the_iterator_does_not_close_it() {
    check(&[
        (
            "[t('a').x] = odd(() => { throw 'n' })",
            "iter,a,next,caught:n",
        ),
        (
            "[t('a').x] = odd(() => ({get done() { throw 'd' }}))",
            "iter,a,next,caught:d",
        ),
        (
            "[t('a').x] = odd(() => ({get value() { throw 'v' }}))",
            "iter,a,next,caught:v",
        ),
        ("[t('a').x] = odd(() => 1)", "iter,a,next,caught:TypeError"),
        (
            "var n = 0; [...t('a').x] = odd(() => { if (n++) throw 'n'; return {value: 1} })",
            "iter,a,next,next,caught:n",
        ),
        ("[...refuse.x] = it(1)", "iter,next,next,caught:set"),
        ("[...boom().x] = it(1)", "iter,ret,caught:boom"),
        ("[a, ...boom().x] = it()", "iter,next,caught:boom"),
    ]);
}

#[test]
fn c4_a_nested_pattern_closes_before_the_outer_one() {
    check(&[
        (
            "[[a]] = named('out.', named('in.', 1, 2), 3)",
            "out.iter,out.next,in.iter,in.next,in.ret,out.ret",
        ),
        (
            "[[a]] = named('out.', Object.defineProperty(named('in.', 1, 2), 'return',
                {value() { log.push('in.ret'); throw 'close' }}), 3)",
            "out.iter,out.next,in.iter,in.next,in.ret,out.ret,caught:close",
        ),
    ]);
}

#[test]
fn c5_a_generator_suspended_inside_a_pattern() {
    let run = |source: &str, resume: &str| {
        format!(
            "function* gen() {{ [o[yield 1], b = yield 2] = {source}; log.push('end') }}
             function step(s) {{ log.push(s.value + ':' + s.done) }}
             var h = gen(); step(h.next()); {resume}"
        )
    };
    let source = "it(1, undefined)";
    let refusing = "closing({value() { log.push('ret'); throw 'close' }}, 1, undefined)";
    check(&[
        (
            &run(
                source,
                "step(h.next('p')); step(h.next(5)); log.push(o.p, b)",
            ),
            "iter,1:false,next,next,2:false,ret,end,undefined:true,1,5",
        ),
        (&run(source, "step(h.return(9))"), "iter,1:false,ret,9:true"),
        (&run(source, "h.throw('E')"), "iter,1:false,ret,caught:E"),
        (
            &run(source, "h.next('p'); step(h.return(9))"),
            "iter,1:false,next,next,ret,9:true",
        ),
        (
            &run(source, "h.next('p'); h.throw('E')"),
            "iter,1:false,next,next,ret,caught:E",
        ),
        (
            &run(refusing, "h.return(9)"),
            "iter,1:false,ret,caught:close",
        ),
        (&run(refusing, "h.throw('E')"), "iter,1:false,ret,caught:E"),
    ]);
}

#[test]
fn c5_an_async_function_that_awaits_inside_a_pattern() {
    let mut vm = Vm::new();
    let body = "async function h() {
            [o[await 'p'], b = await 5] = it(1, undefined);
            log.push(o.p, b);
            [t('a').x = await Promise.reject('no')] = it(undefined);
        }
        h().catch((e) => log.push('rejected:' + e));";
    run_in(&mut vm, &format!("{HELPERS} {body}"));
    let JsValue::String(id) = vm.eval("log.join()").unwrap() else {
        panic!("not a string");
    };
    assert_eq!(
        vm.get_string(id),
        "iter,next,next,ret,1,5,iter,a,next,ret,rejected:no"
    );
}

#[test]
fn c6_the_iterator_closes_before_an_outer_finally() {
    check(&[
        (
            "try { [a] = it(1, 2) } finally { log.push('fin') }",
            "iter,next,ret,fin",
        ),
        (
            "try { [boom().x] = it(1) } finally { log.push('fin') }",
            "iter,ret,fin,caught:boom",
        ),
        (
            "function q() { try { return 'r' } finally { [a] = it(1, 2) } } log.push(q())",
            "iter,next,ret,r",
        ),
        (
            "function q() { try { return 'r' } finally { [boom().x] = it(1) } } q()",
            "iter,ret,caught:boom",
        ),
        (
            "function q() {
                 var n = 0;
                 for (let i = 0; i < 1000; i++) {
                     let l = [7, i, 8];
                     try { [l.y, boom().x] = [1] } catch (e) { if (e === 'boom') n += l[0] + l[1] - i + l[2] }
                 }
                 return n;
             }
             log.push([1, q(), 2].join('+'))",
            "1+15000+2",
        ),
    ]);
}

// ── G1: collections ──────────────────────────────────────────

/// `mk(tag)` returns a new object that logs `tag=value` when `x` is written,
/// `key()` a new object that converts to `x`, `made(...v)` an iterator that
/// yields what each function in `v` returns. All collect, and arm another
/// collection for the next allocation.
const COLLECTING: &str = r"
    function after(v) { gc(); arm(); return v }
    function mk(tag) {
        return after({tag, set x(v) { after(); log.push(this.tag + '=' + (v.tag || v)) }})
    }
    function key() { return after({name: 'x', toString() { after(); return this.name }}) }
    function made(...v) {
        var i = 0;
        return {
            [Symbol.iterator]() { return this },
            next() { gc(); var s = {value: v[i++](), done: false}; arm(); return s },
            return() { gc(); log.push('ret'); return {} }
        };
    }
    function churn() { gc(); for (var i = 0, l = []; i < 200; i++) l.push({i}); return l.length }
";

fn check_collecting(cases: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for (body, expected) in cases {
        let mut vm = Vm::new();
        install_gc(&mut vm);
        let actual = run_in(&mut vm, &format!("{HELPERS} {COLLECTING} {body}"));
        if actual != *expected {
            wrong.push(format!(
                "{body}\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn g1_what_only_the_pattern_holds_survives_collections() {
    check_collecting(&[
        ("[mk('a').x] = made(() => ({tag: 'v'}))", "a=v,ret"),
        ("[mk('a')[key()]] = made(() => ({tag: 'v'}))", "a=v,ret"),
        (
            "[mk('a')[key()] = after({tag: 'd'})] = made(() => undefined)",
            "a=d,ret",
        ),
        (
            "[{y: mk('a').x}, [mk('b')[key()]]] = made(() => ({y: {tag: 'v'}}), () => [{tag: 'w'}])",
            "a=v,b=w,ret",
        ),
        ("[...mk('a')[key()]] = after([5, 6])", "a=5,6"),
        (
            "({[key()]: mk('a').x, ...mk('b')[key()]} = {get x() { return after({tag: 'v'}) }, tag: 'r'})",
            "a=v,b=r",
        ),
        (
            "for ([mk('a')[key()]] of [[1], [2]]) churn()",
            "a=1,a=2",
        ),
    ]);
}

/// What a target evaluated to is held while a later part of its element, or a
/// later element, is suspended.
#[test]
fn g1_a_held_target_survives_a_suspension() {
    let run = |pattern: &str, source: &str| {
        format!(
            "function* gen() {{ {pattern} = {source} }}
             var h = gen(); h.next(); churn(); h.next(5); churn(); h.next(6)"
        )
    };
    check_collecting(&[
        (
            &run("[mk('a').x = yield 1]", "made(() => undefined)"),
            "a=5,ret",
        ),
        (
            &run("[mk('a')[key()] = yield 1]", "made(() => undefined)"),
            "a=5,ret",
        ),
        (&run("({y: mk('a')[key()] = yield 1})", "{}"), "a=5"),
        (
            &run(
                "[mk('a')[(yield 1, key())] = yield 2]",
                "made(() => undefined)",
            ),
            "a=6,ret",
        ),
    ]);
}
