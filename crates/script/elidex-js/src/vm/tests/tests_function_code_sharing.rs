//! A function's code is registered once, when the script or function that
//! contains it is, and every closure shares it: evaluating a function
//! expression, method or class adds no code.  The inline caches live in the
//! code, so the last cells run closures of one code against receivers,
//! prototypes and callees that differ per closure.

use super::super::value::JsValue;
use super::super::Vm;

fn number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected a number from {source:?}, got {other:?}"),
    }
}

/// The functions registered while evaluating `source`.
fn registered(vm: &mut Vm, source: &str) -> usize {
    let before = vm.inner.compiled_functions.len();
    vm.eval(source).unwrap();
    vm.inner.compiled_functions.len() - before
}

#[test]
fn evaluating_a_function_again_registers_no_code() {
    for (what, body) in [
        ("arrow", "globalThis.keep = () => i;"),
        ("function", "globalThis.keep = function () { return i; };"),
        (
            "method",
            "globalThis.keep = { m() {}, get g() { return 1; } };",
        ),
        ("generator", "globalThis.keep = function* () { yield i; };"),
        ("async", "globalThis.keep = async () => i;"),
        (
            "class",
            "globalThis.keep = class { constructor() {} m() {} static s() {} };",
        ),
        (
            "derived class",
            "globalThis.keep = class extends Object {};",
        ),
        ("nested", "globalThis.keep = (() => () => () => i)()();"),
    ] {
        let mut vm = Vm::new();
        let once = registered(
            &mut vm,
            &format!("for (let i = 0; i < 1; i++) {{ {body} }}"),
        );
        let often = registered(
            &mut vm,
            &format!("for (let i = 0; i < 50; i++) {{ {body} }}"),
        );
        assert_eq!(once, often, "{what}");
    }
}

#[test]
fn closures_of_one_code_keep_their_own_captures() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const counter = step => { let n = 0; return () => (n += step); }; \
             const fs = [0, 1, 2, 3].map(counter); \
             for (const f of fs) f(); \
             fs.reduce((sum, f, i) => sum * 10 + f(), 0);",
        ),
        246.0
    );
}

#[test]
fn closures_of_one_code_are_distinct_objects() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const make = () => function () {}; const a = make(), b = make(); a.p = 1; \
             (a !== b && a.prototype !== b.prototype && b.p === undefined \
              && new a() instanceof a && !(new a() instanceof b)) ? 1 : 0;",
        ),
        1.0
    );
}

/// One property site, run by closures whose receivers have different shapes,
/// and the same shape with different prototypes.
#[test]
fn shared_property_caches_follow_the_receiver() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const read = o => () => o.x; \
             const own = read({ x: 1 }), later = read({ a: 0, x: 2 }); \
             const p = read(Object.create({ x: 3 })), q = read(Object.create({ x: 4 })); \
             let all = 0; \
             for (let i = 0; i < 3; i++) all = [own, later, p, q].reduce((n, f) => n * 10 + f(), 0); \
             all;",
        ),
        1234.0
    );
    assert_eq!(
        number(
            &mut vm,
            "const write = o => v => { o.x = v; return o; }; \
             const r = write({ x: 0 }), s = write({ a: 0, x: 0 }); \
             r(1); s(2); r(3); s(4); r(5).x * 10 + s(6).x;",
        ),
        56.0
    );
}

/// One call site whose callee is a different closure of the same code in each
/// running closure: the callee's captures and its `this` must be its own.
#[test]
fn shared_call_caches_follow_the_callee() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const make = n => () => n; \
             const call = f => () => f(); \
             const a = call(make(1)), b = call(make(2)), c = call(Math.abs.bind(null, -3)); \
             let all = 0; \
             for (let i = 0; i < 3; i++) all = a() * 100 + b() * 10 + c(); \
             all;",
        ),
        123.0
    );
    assert_eq!(
        number(
            &mut vm,
            "class C { constructor(n) { this.n = n; this.get = () => this.n; } } \
             const g = c => () => c.get(); \
             const x = g(new C(4)), y = g(new C(5)); \
             x(); y(); x() * 10 + y();",
        ),
        45.0
    );
}

/// A collection between the closures' calls drops the cached facts of dead
/// objects from the shared code.
#[test]
fn shared_caches_survive_a_collection() {
    let mut vm = Vm::new();
    vm.eval("globalThis.read = o => () => o.x; globalThis.call = f => () => f();")
        .unwrap();
    vm.eval("read(Object.create({ x: 1 }))(); call(() => 1)();")
        .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        number(
            &mut vm,
            "read(Object.create({ x: 2 }))() * 10 + call(() => 3)();"
        ),
        23.0
    );
}

/// Two suspended activations of one code, started from two closures: each
/// keeps its own position, locals and captures.
#[test]
fn suspended_activations_of_one_code_are_independent() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const gen = base => function* () { let n = base; while (true) yield n++; }; \
             const a = gen(10)(), b = gen(50)(); \
             a.next(); b.next(); a.next(); \
             a.next().value * 100 + b.next().value;",
        ),
        1251.0
    );
    vm.eval(
        "globalThis.log = []; \
         const run = tag => async () => { \
             for (let i = 0; i < 2; i++) { await null; log.push(tag + i); } \
         }; \
         run('a')(); run('b')();",
    )
    .unwrap();
    assert_eq!(
        number(&mut vm, "log.join() === 'a0,b0,a1,b1' ? 1 : 0;"),
        1.0
    );
}

/// Two closures of one code that call each other: every level reads the
/// captures of the closure it belongs to.
#[test]
fn recursion_through_two_closures_of_one_code() {
    let mut vm = Vm::new();
    assert_eq!(
        number(
            &mut vm,
            "const make = (digit, peer) => n => n === 0 ? 0 : peer()(n - 1) * 10 + digit; \
             const a = make(1, () => b), b = make(2, () => a); \
             a(4) * 10000 + b(4);",
        ),
        21_211_212.0
    );
}
