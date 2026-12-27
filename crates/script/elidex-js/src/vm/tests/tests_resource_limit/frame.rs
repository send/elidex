//! The limit on the frames of JS calls
//! (`docs/plans/2026-12-vm-frame-depth-limit.md` §6).
//!
//! `CheckKind::Frame` is asked once for each frame that is pushed and stays.
//! Question 1 of an armed or counted script is its own frame; definitions are
//! evaluated before it, in a script of their own.  The numbers below are
//! literals, with the questions before them listed.

use super::*;

/// What `catch` makes of a refused push.
fn refused() -> String {
    format!("RangeError: {STACK_EXHAUSTED_MSG}")
}

fn vm_with(definitions: &str) -> Vm {
    let mut vm = Vm::new();
    vm.eval(definitions).unwrap();
    vm
}

/// Evaluate `script` with question `n` refused, which must be reached.
fn eval_refusing(vm: &mut Vm, n: u32, script: &str) -> String {
    let armed = inject(InjectAt::Frame(n));
    let out = eval_str(vm, script);
    assert!(armed.fired(), "question {n} of {script:?}");
    out
}

/// Evaluate `script` and check the number of questions it asks.
fn eval_counting(vm: &mut Vm, questions: u32, script: &str) -> String {
    let (out, asked) = count(CheckKind::Frame, || eval_str(vm, script));
    assert_eq!(asked, questions, "questions of {script:?}");
    out
}

fn depths(vm: &Vm) -> (usize, usize) {
    (vm.inner.frames.len(), vm.inner.stack.len())
}

#[test]
fn rl_every_push_is_catchable() {
    let iterable = "var it = {
        [Symbol.iterator]() { return it },
        next() { return { done: false } },
        get return() { return function () { return {} } },
    };";
    // (definitions, body, questions)
    let bodies: &[(&str, &str, u32)] = &[
        ("function f() {}", "f()", 2),
        ("var o = { m() {} };", "o.m()", 2),
        ("function f(a) {}", "f(...[1])", 2),
        ("function F() {}", "new F()", 2),
        ("var o = { get x() { return 1 } };", "o.x", 2),
        ("var o = { set x(v) {} };", "o.x = 1", 2),
        ("function f() {}", "[1].forEach(f)", 2),
        // Making the generator asks nothing.
        ("function* g() { yield 1 }", "g().next()", 2),
        // The script, `A`, `B`.
        (
            "class B { constructor() {} } class A extends B {}",
            "new A()",
            3,
        ),
        // The script, `A`, the initializer.
        ("class A { x = 1 }", "new A()", 3),
        // The script, `[Symbol.iterator]`, `next`, the getter of `return`,
        // `return`.
        (iterable, "for (const x of it) break", 5),
    ];
    for &(definitions, body, questions) in bodies {
        let script = format!(
            "var out = 'none', fin = 0;
             try {{ {body} }}
             catch (e) {{ out = e.name + ': ' + e.message }}
             finally {{ fin += 1 }}
             out + '/' + fin"
        );
        let mut vm = vm_with(definitions);
        let depth = depths(&vm);
        assert_eq!(
            eval_counting(&mut vm, questions, &script),
            "none/1",
            "{body}"
        );
        for n in 2..=questions {
            let out = eval_refusing(&mut vm, n, &script);
            assert_eq!(out, format!("{}/1", refused()), "{body}: question {n}");
            assert_eq!(depths(&vm), depth, "{body}: question {n}");
            assert_eq!(
                eval_counting(&mut vm, questions, &script),
                "none/1",
                "{body}: after question {n}"
            );
        }
    }
}

#[test]
fn rl_second_round_at_one_call_site() {
    for (definitions, call) in [
        ("var ran = 0; function f() { ran++ }", "f()"),
        ("var ran = 0; var o = { m() { ran++ } };", "o.m()"),
    ] {
        let script = format!(
            "var out = 'none';
             try {{ for (let i = 0; i < 2; i++) {call} }}
             catch (e) {{ out = e.name + ': ' + e.message }}
             out + '/' + ran"
        );
        let mut vm = vm_with(definitions);
        // Question 3: the script, the first call, then this one.
        let out = eval_refusing(&mut vm, 3, &script);
        assert_eq!(out, format!("{}/1", refused()), "{call}");
    }
}

#[test]
fn rl_field_initializer_both_parities() {
    let script = "var out = 'none';
        try { new A() }
        catch (e) { out = e.name + ': ' + e.message }
        out";
    // 1: the script, 2: `A`, 3: the initializer, 4: `A` again.
    for n in [3, 4] {
        let mut vm = vm_with("class A { x = new A() }");
        let depth = depths(&vm);
        assert_eq!(eval_refusing(&mut vm, n, script), refused(), "question {n}");
        assert_eq!(depths(&vm), depth, "question {n}");
    }
}

#[test]
fn rl_field_initializer_of_a_derived_class() {
    let script = "var out = 'none'; new A(); out";
    let mut vm = vm_with(
        "class B {}
         class A extends B {
             y = 1;
             constructor() {
                 try { super() }
                 catch (e) { out = e.name + ': ' + e.message }
             }
         }",
    );
    // The script, `A`, `B`, the initializer of `A`.
    assert_eq!(eval_counting(&mut vm, 4, script), "none");
    assert_eq!(eval_refusing(&mut vm, 4, script), refused());
}

#[test]
fn rl_field_initializer_in_an_async_function() {
    let definitions = "var out = 'none', after = 'no';
        class A { x = 1 }
        async function h() { new A() }";
    let script = "h().catch(e => { out = e.name + ': ' + e.message });
        after = 'yes';
        ''";
    // The script, the first step of `h`, `A`, the initializer.
    let mut vm = vm_with(definitions);
    eval_counting(&mut vm, 4, script);
    assert_eq!(eval_str(&mut vm, "out"), "none");
    for n in [3, 4] {
        let mut vm = vm_with(definitions);
        let depth = depths(&vm);
        eval_refusing(&mut vm, n, script);
        assert_eq!(eval_str(&mut vm, "out"), refused(), "question {n}");
        assert_eq!(eval_str(&mut vm, "after"), "yes", "question {n}");
        assert_eq!(depths(&vm), depth, "question {n}");
    }
}

#[test]
fn rl_async_call_rejects() {
    for call in ["af()", "af.call()"] {
        let definitions = "var out = 'none', threw = 'no'; async function af() {}";
        let script = format!(
            "try {{ {call}.catch(e => {{ out = e.name + ': ' + e.message }}) }}
             catch (e) {{ threw = 'yes' }}
             ''"
        );
        let mut vm = vm_with(definitions);
        // The script, the first step of `af`.
        eval_counting(&mut vm, 2, &script);
        assert_eq!(eval_str(&mut vm, "out"), "none", "{call}");
        eval_refusing(&mut vm, 2, &script);
        assert_eq!(eval_str(&mut vm, "threw"), "no", "{call}");
        assert_eq!(eval_str(&mut vm, "out"), refused(), "{call}");
    }
}

#[test]
fn rl_making_a_generator_asks_nothing() {
    let mut vm = vm_with("function* g() { yield 1 }");
    eval_counting(&mut vm, 1, "var made = g(); ''");
    let script = "var it = g(), first = 'none';
        try { it.next() } catch (e) { first = e.name }
        first + ':' + it.next().value";
    // The script, the first `next`, the second.
    assert_eq!(eval_counting(&mut vm, 3, script), "none:undefined");
    assert_eq!(eval_refusing(&mut vm, 2, script), "RangeError:1");
}

#[test]
fn rl_refusal_after_a_yield() {
    let mut vm = vm_with("function* g() { yield 1; yield 2 }");
    let script = "var it = g(), seen = [it.next().value];
        try { seen.push(it.next().value) } catch (e) { seen.push(e.name) }
        seen.push(it.next().value);
        seen.join()";
    // The script and three resumes.
    assert_eq!(eval_counting(&mut vm, 4, script), "1,2,");
    assert_eq!(eval_refusing(&mut vm, 3, script), "1,RangeError,2");
}

/// Evaluate `script` with question `n` armed, which it must not reach.
fn eval_not_reaching(vm: &mut Vm, n: u32, script: &str) -> String {
    let armed = inject(InjectAt::Frame(n));
    let out = eval_str(vm, script);
    assert!(!armed.fired(), "question {n} of {script:?}");
    out
}

#[test]
fn rl_what_resumes_nothing_does_not_ask() {
    let mut vm = vm_with("function* g() {} var done = g(); done.next();");
    let script = "var a = done.next(), b = done.return(7), c = 'none';
        try { done.throw(5) } catch (e) { c = e }
        [a.done, b.done, b.value, c].join()";
    assert_eq!(eval_not_reaching(&mut vm, 2, script), "true,true,7,5");

    let mut vm = vm_with(
        "var it, seen = 'none';
         function* g() { try { it.next() } catch (e) { seen = e.name } }",
    );
    let script = "it = g(); it.next(); seen";
    // The script and the outer `next`.
    assert_eq!(eval_not_reaching(&mut vm, 3, script), "TypeError");

    // Not started.
    let mut vm = vm_with("var ran = 0; function* g() { ran++ }");
    let script = "var it = g(), a = it.return(7), b = it.next();
        [a.value, a.done, b.done, ran].join()";
    assert_eq!(eval_not_reaching(&mut vm, 2, script), "7,true,true,0");
    let script = "var it = g(), c = 'none';
        try { it.throw(5) } catch (e) { c = e }
        [c, it.next().done, ran].join()";
    assert_eq!(eval_not_reaching(&mut vm, 2, script), "5,true,0");
}
