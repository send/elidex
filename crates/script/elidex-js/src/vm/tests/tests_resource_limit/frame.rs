//! The limit on the frames of JS calls
//! (`docs/plans/2026-12-vm-frame-depth-limit.md` §6).
//!
//! `CheckKind::Frame` is asked once for each frame that is pushed and stays.
//! Question 1 of an armed or counted script is its own frame; definitions are
//! evaluated before it, in a script of their own.  The numbers below are
//! literals, with the questions before them listed.

use super::super::super::coroutine_types::FrameCompletion;
use super::super::super::frame::FrameKind;
use super::super::super::value::CallMode;
use super::super::super::VmInner;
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

#[test]
fn rl_refused_return_or_throw_after_a_yield() {
    for (call, clean) in [("it.return(7)", "none,1,,1"), ("it.throw(5)", "5,1,,1")] {
        let mut vm = vm_with("function* g() { try { yield 1; yield 2 } finally { n++ } }");
        // The last `return` runs `finally` only if the generator is still
        // suspended.
        let script = format!(
            "var n = 0, out = 'none', it = g(); it.next();
             try {{ {call} }} catch (e) {{ out = e === 5 ? '5' : e.name }}
             var seen = [out, n, it.next().value];
             it.return(8);
             seen.push(n);
             seen.join()"
        );
        // The script, the first `next`, `call`.
        assert_eq!(eval_counting(&mut vm, 3, &script), clean, "{call}");
        assert_eq!(
            eval_refusing(&mut vm, 3, &script),
            "RangeError,0,2,1",
            "{call}"
        );
    }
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

// ── The consumers of the error (§4 D-9) ─────────────────────────────────────

/// A VM with the native `limit`, which fails as a resource limit does.
fn vm_with_limit(definitions: &str) -> Vm {
    let mut vm = Vm::new();
    let limit = vm
        .inner
        .create_native_function("limit", |_, _, _| Err(VmError::resource_limit()));
    vm.set_global("limit", JsValue::Object(limit));
    vm.eval(definitions).unwrap();
    vm
}

#[test]
fn rl_refused_return_getter_under_a_close() {
    let definitions = "var it = {
        [Symbol.iterator]() { return it },
        next() { return { done: false } },
        get return() { return function () { return {} } },
    };";
    for (body, expected) in [
        ("for (const x of it) throw 5", "5".to_string()),
        ("for (const x of it) break", refused()),
    ] {
        let script = format!(
            "var out = 'none';
             try {{ {body} }}
             catch (e) {{ out = e === 5 ? '5' : e.name + ': ' + e.message }}
             out"
        );
        let mut vm = vm_with(definitions);
        // 4: the script, `[Symbol.iterator]`, `next`, the getter.
        assert_eq!(eval_refusing(&mut vm, 4, &script), expected, "{body}");
    }
}

#[test]
fn rl_for_await_break_is_caught_where_the_loop_stands() {
    let mut vm = vm_with_limit(
        "var out = 'none', fin = 0;
         const it = {
             next() { return { value: 1 } },
             return: limit,
             [Symbol.asyncIterator]() { return this },
         };
         async function f() {
             try { for await (const x of it) break }
             catch (e) { out = e.name }
             finally { fin++ }
         }",
    );
    vm.eval("f();").unwrap();
    assert_eq!(eval_str(&mut vm, "out + '/' + fin"), "RangeError/1");
}

#[test]
fn rl_sync_close_keeps_the_throw() {
    let definitions = "var it = {
        [Symbol.iterator]() { return this },
        next() { return { done: false, value: 1 } },
        return: limit,
    };
    var target = { set p(v) { throw 5 } };";
    for (body, expected) in [
        ("for (const x of it) throw 5", "5"),
        ("[target.p] = it", "5"),
        ("Array.from(it, () => { throw 5 })", "5"),
        ("for (const x of it) break", "RangeError"),
    ] {
        let mut vm = vm_with_limit(definitions);
        let out = eval_str(
            &mut vm,
            &format!(
                "var out = 'none';
                 try {{ {body} }}
                 catch (e) {{ out = e === 5 ? '5' : e.name }}
                 out"
            ),
        );
        assert_eq!(out, expected, "{body}");
    }
}

/// The object `%AsyncFromSyncIteratorPrototype%` works on, for the sync
/// iterable `source` evaluates to.
fn async_from_sync(vm: &mut Vm, source: &str) -> ObjectId {
    let iterable = vm.eval(source).unwrap();
    vm.inner.stack.push(iterable);
    vm.inner.async_iterator_op(Op::GetAsyncIterator).unwrap();
    let record = vm.inner.stack.pop().unwrap();
    let (adapter, _, _) = vm.inner.record_parts(record).unwrap();
    let JsValue::Object(adapter) = adapter else {
        panic!("the adapter of {source} is no object");
    };
    vm.set_global("adapter", JsValue::Object(adapter));
    adapter
}

#[test]
fn rl_adapter_rejects_its_promise() {
    let methods = "({ next: limit, return: limit, throw: limit,
                       [Symbol.iterator]() { return this } })";
    let done = "({ next() { return Object.defineProperty({}, 'done', { get: limit }) },
                    [Symbol.iterator]() { return this } })";
    let value =
        "({ next() { return Object.defineProperty({ done: false }, 'value', { get: limit }) },
                     [Symbol.iterator]() { return this } })";
    for (source, method) in [
        (methods, "next"),
        (methods, "return"),
        (methods, "throw"),
        (done, "next"),
        (value, "next"),
    ] {
        let mut vm = vm_with_limit("");
        let adapter = async_from_sync(&mut vm, source);
        let function = eval_object(&mut vm, &format!("adapter.{method}"));
        let promise = vm
            .inner
            .call(function, JsValue::Object(adapter), &[])
            .unwrap_or_else(|e| panic!("{method} of {source}: thrown {e:?}"));
        vm.set_global("p", promise);
        vm.eval("var seen = 'pending'; p.catch(e => { seen = e.name });")
            .unwrap();
        assert_eq!(
            eval_str(&mut vm, "seen"),
            "RangeError",
            "{method} of {source}"
        );
    }
}

/// `Promise[Symbol.species]` is `Child`, whose reject function notes what it
/// gets.
const CHILD: &str = "var got = [];
    function Child(executor) {
        executor(function (v) {}, function (e) { got.push(e.name); if (boom) { throw 1 } });
    }
    var boom = false;
    var p1 = Promise.resolve(1), p2 = Promise.resolve(2), bad = Promise.reject(7);
    bad.catch(() => {});
    var two = Promise.resolve(2);
    Object.defineProperty(Promise, Symbol.species, { value: Child, configurable: true });
    var res;";

/// Run `script`, which puts a combinator's promise in `res`, with the call of
/// the first input's element function refused.  `calls` counts the checks of
/// the whole script when nothing is refused and `before_end` how far that call
/// is from the last: it is check `calls - before_end`.
fn run_with_element_refused(script: &str, calls: u32, before_end: u32, boom: bool) -> (Vm, u32) {
    let mut vm = vm_with(CHILD);
    let ((), seen) = count(CheckKind::Entry(EntryKind::Call), || {
        vm.eval(script).unwrap();
    });
    assert_eq!(seen, calls, "calls of {script:?}");
    let mut vm = vm_with(CHILD);
    if boom {
        vm.eval("boom = true;").unwrap();
    }
    let ((), reports) = count_reports(|| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, calls - before_end));
        vm.eval(script).unwrap();
        assert!(armed.fired(), "{script:?}");
    });
    (vm, reports)
}

fn status(vm: &mut Vm) -> (PromiseStatus, JsValue) {
    let Some(JsValue::Object(id)) = vm.get_global("res") else {
        panic!("res is not an object");
    };
    let ObjectKind::Promise(state) = &vm.inner.get_object(id).kind else {
        panic!("res is not a Promise");
    };
    (state.status, state.result)
}

// A combinator's element function is native and pushes no frame, so its call
// is refused at `Entry(Call)`.  The calls of a script here are: the script,
// the combinator, the array's `[Symbol.iterator]`; for each input one `next`,
// the construction of its child and the call of the executor; the last `next`;
// then the microtasks, two calls for each input, and for `all` over one input
// the call of the result's resolve function between them.  So 10 and 9 calls
// for one input, 14 for two.  The microtasks are last, and the offset is
// counted from the end:
//
// - `all` over one input: the element function (it completes the combinator),
//   the resolve function of the result, the child's resolve: offset 2.
// - `race` over one input: the element function is the result's resolve
//   function itself, then the child's resolve: offset 1.
// - `race` over two: `p1`'s function, `p1`'s child's reject, `p2`'s function,
//   `p2`'s child's resolve: offset 3.
// - `all` over two, the second rejected: `p1`'s function, `p1`'s child's
//   reject, the result's reject for the second, the second child's resolve:
//   offset 3.

#[test]
fn rl_species_child_is_rejected_not_the_combinator() {
    for (script, calls, offset) in [
        ("res = Promise.all([p1]);", 10, 2),
        ("res = Promise.race([p1]);", 9, 1),
    ] {
        let (mut vm, reports) = run_with_element_refused(script, calls, offset, false);
        assert_eq!(reports, 0, "{script}");
        assert_eq!(eval_str(&mut vm, "got.join()"), "RangeError", "{script}");
        assert!(
            matches!(status(&mut vm).0, PromiseStatus::Pending),
            "{script}"
        );
    }
}

#[test]
fn rl_species_child_with_a_second_input() {
    let (mut vm, _) = run_with_element_refused("res = Promise.race([p1, two]);", 14, 3, false);
    assert_eq!(eval_str(&mut vm, "got.join()"), "RangeError");
    let (state, value) = status(&mut vm);
    assert!(matches!(state, PromiseStatus::Fulfilled), "{state:?}");
    assert_eq!(value.as_number(), Some(2.0));

    let (mut vm, _) = run_with_element_refused("res = Promise.all([p1, bad]);", 14, 3, false);
    assert_eq!(eval_str(&mut vm, "got.join()"), "RangeError");
    let (state, value) = status(&mut vm);
    assert!(matches!(state, PromiseStatus::Rejected), "{state:?}");
    assert_eq!(value.as_number(), Some(7.0));
}

#[test]
fn rl_species_child_reject_that_throws_is_reported() {
    let (mut vm, reports) = run_with_element_refused("res = Promise.all([p1]);", 10, 2, true);
    assert_eq!(reports, 1);
    assert_eq!(eval_str(&mut vm, "got.join()"), "RangeError");
    assert!(matches!(status(&mut vm).0, PromiseStatus::Pending));
}

// ── The limits (§4 D-1, D-2) ────────────────────────────────────────────────

#[test]
fn rl_the_comparison() {
    assert!(check_frame(MAX_JS_FRAMES - 1, 0).is_ok());
    assert!(check_frame(MAX_JS_FRAMES, 0).is_err());
    assert!(check_frame(0, MAX_STACK_SLOTS - 1).is_ok());
    assert!(check_frame(0, MAX_STACK_SLOTS).is_err());
}

/// The slot limit the comparison cells run under.
const SLOTS: usize = 100;

/// Fill the value stack up to `len` slots, under [`SLOTS`], run `push`, and
/// drop what it left.
fn with_stack_of<R>(vm: &mut Vm, len: usize, push: impl FnOnce(&mut Vm) -> R) -> R {
    assert!(vm.inner.stack.is_empty() && vm.inner.frames.is_empty());
    vm.inner.stack.resize(len, JsValue::Undefined);
    let out = with_slot_limit(SLOTS, || push(vm));
    vm.inner.unwind_to(0, 0);
    out
}

#[test]
fn rl_each_push_passes_below_the_slot_limit_and_refuses_at_it() {
    let mut vm = vm_with("function f() {} function* g() { yield 1 }");
    let callee = |vm: &mut Vm| {
        let id = eval_object(vm, "f");
        vm.inner.extract_js_callee(id).expect("a JS function")
    };
    for (len, passes) in [(SLOTS - 1, true), (SLOTS, false)] {
        let info = callee(&mut vm);
        let pushed = with_stack_of(&mut vm, len, |vm| {
            let this =
                VmInner::this_env_for_call(info.this_mode, JsValue::Undefined, info.this_env);
            vm.inner
                .push_js_call_frame(info, this, 0, 0, None, CallMode::Call)
        });
        assert_eq!(pushed.is_ok(), passes, "push_js_call_frame at {len}");

        let info = callee(&mut vm);
        let entered = with_stack_of(&mut vm, len, |vm| {
            let this =
                VmInner::this_env_for_call(info.this_mode, JsValue::Undefined, info.this_env);
            vm.inner.call_internal(
                info.func_id,
                this,
                &[],
                info.upvalue_ids,
                FrameKind::Function,
                Some(info.callee_obj_id),
            )
        });
        assert_eq!(entered.is_ok(), passes, "call_internal at {len}");

        let generator = eval_object(&mut vm, "var it = g(); it");
        let resumed = with_stack_of(&mut vm, len, |vm| {
            vm.inner
                .resume_generator(generator, FrameCompletion::Normal(JsValue::Undefined))
        });
        assert_eq!(resumed.is_ok(), passes, "resume_generator at {len}");
        if !passes {
            // Still suspended: it gives its first value.
            assert_eq!(eval_str(&mut vm, "String(it.next().value)"), "1");
        }
    }
}

#[test]
fn rl_slot_limit_ends_recursion_with_many_locals() {
    let locals: Vec<String> = (0..100).map(|i| format!("a{i}")).collect();
    let mut vm = vm_with(&format!(
        // Bounded, so that the cell ends without the limit too.
        "var depth = 0; function f() {{ var {}; if (++depth < 1000) {{ f() }} }}",
        locals.join(", ")
    ));
    with_slot_limit(10_000, || {
        assert_eq!(
            eval_str(
                &mut vm,
                "var out; try { f() } catch (e) { out = e.name } out"
            ),
            "RangeError"
        );
    });
    assert!(eval_bool(&mut vm, "depth > 50 && depth <= 100"));
}

#[test]
fn rl_slot_limit_counts_what_a_native_keeps() {
    let mut vm = vm_with("var a = []; for (let i = 0; i < 2000; i++) a.push(2000 - i);");
    with_slot_limit(1_000, || {
        let sort = |call: &str| {
            format!(
                "var out = 'sorted'; try {{ a.slice().{call} }} catch (e) {{ out = e.name }} out"
            )
        };
        assert_eq!(
            eval_str(&mut vm, &sort("sort((x, y) => x - y)")),
            "RangeError"
        );
        assert_eq!(eval_str(&mut vm, &sort("sort()")), "sorted");
    });
}

/// A script whose `last` runs in the deepest frame there can be: the script's
/// own frame, `down`'s `MAX_JS_FRAMES - 1`.
fn at_the_last_frame(last: &str) -> String {
    format!(
        "function down(n) {{ if (n) {{ return down(n - 1) }} {last} }}
         down({})",
        MAX_JS_FRAMES - 2
    )
}

#[test]
fn rl_what_resumes_nothing_at_the_real_limit() {
    let mut vm = vm_with(
        "var seen = [], ran = 0;
         function plain() {}
         function* finished() {} var done = finished(); done.next();
         function* g() { ran++ }
         var unstarted = g(), unthrown = g();",
    );
    vm.eval(&at_the_last_frame(
        "var c = 'none';
         try { done.throw(5) } catch (e) { c = e }
         seen.push(done.next().done, done.return(7).value, c);
         c = 'none';
         try { unthrown.throw(6) } catch (e) { c = e }
         seen.push(unstarted.return(8).value, c);
         try { plain() } catch (e) { seen.push(e.name) }",
    ))
    .unwrap();
    assert_eq!(eval_str(&mut vm, "seen.join()"), "true,7,5,8,6,RangeError");
    assert_eq!(eval_str(&mut vm, "String(ran)"), "0");

    // A running generator, resumed by the last frame but one.
    let script = format!(
        "var it, at = [];
         function* r() {{
             try {{ it.next() }} catch (e) {{ at.push(e.name) }}
             try {{ plain() }} catch (e) {{ at.push(e.name) }}
         }}
         function down2(n) {{ if (n) {{ return down2(n - 1) }} it = r(); it.next() }}
         down2({})",
        MAX_JS_FRAMES - 3
    );
    vm.eval(&script).unwrap();
    assert_eq!(eval_str(&mut vm, "at.join()"), "TypeError,RangeError");
}

#[test]
fn rl_async_call_at_the_real_limit_rejects() {
    let mut vm = vm_with("var out = 'none', threw = 'no'; async function af() {}");
    vm.eval(&at_the_last_frame(
        "try { af().catch(e => { out = e.name }) } catch (e) { threw = 'yes' }",
    ))
    .unwrap();
    assert_eq!(eval_str(&mut vm, "out + '/' + threw"), "RangeError/no");
}

#[test]
fn rl_a_handler_at_the_limit_has_no_room_of_its_own() {
    let script = format!(
        "var seen = [];
         function g() {{}}
         function down(n) {{
             if (n === 0) {{
                 try {{ g() }} catch (e) {{ seen.push(e.name); g() }}
                 return
             }}
             if (n === 1) {{
                 try {{ down(0) }} catch (e) {{ seen.push(e.name); g(); seen.push('ran') }}
                 return
             }}
             down(n - 1)
         }}
         down({});
         seen.join()",
        MAX_JS_FRAMES - 2
    );
    let mut vm = Vm::new();
    assert_eq!(eval_str(&mut vm, &script), "RangeError,RangeError,ran");
}
