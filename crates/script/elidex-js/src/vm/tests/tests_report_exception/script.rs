//! The script of an exception (HTML *report an exception* 3), read from the
//! error that leaves the VM: "muted" and "plain" are scripts run with their
//! muted errors true and false (HTML §8.1.4.1).

use std::cell::RefCell;

use crate::vm::resource_limit::{inject, InjectAt};
use crate::vm::value::{JsValue, NativeContext, ObjectId, ThrowScript, VmError};
use crate::vm::Vm;

pub(super) fn run(vm: &mut Vm, muted: bool, source: &str) -> Result<JsValue, VmError> {
    vm.inner.run_classic_script(source, muted)
}

/// Whether the script of `error` is a muted one; the error carries it.
fn is_muted(vm: &Vm, error: &VmError) -> bool {
    let script = error.script.get();
    assert!(script.is_some(), "{error}");
    vm.inner.has_muted_errors(script)
}

const BOOM: &str = "function boom() { throw 'x' }";
const ITERATOR: &str = "var calls = []; \
     var iterator = (name, end) => ({ [Symbol.iterator]() { return this }, \
         next() { return { value: 1, done: false } }, \
         return() { calls.push(name); return end() } });";

/// Run `counts` in one script and `other` in the other one, in both orders of
/// the two flags; the failure of `other` belongs to the script of `counts`.
fn thrown_by_the_first(counts: &str, other: &str, value: &str, after: &str) {
    for muted in [true, false] {
        let mut vm = Vm::new();
        run(&mut vm, muted, counts).unwrap();
        let error = run(&mut vm, !muted, other).unwrap_err();
        assert_eq!(is_muted(&vm, &error), muted, "{other}");
        vm.set_global("caught", error.thrown_value());
        let holds = vm.eval(&format!("({value}) && ({after})")).unwrap();
        assert_eq!(holds, JsValue::Boolean(true), "{other}");
    }
}

#[test]
fn an_exception_keeps_the_script_of_its_thrower() {
    let calls = "calls.join() === 'a'";
    for (other, after) in [
        ("boom()", "true"),
        ("(function () { try { boom() } finally { globalThis.n = 1 } })()", "n === 1"),
        ("for (const v of iterator('a', () => { throw 'other' })) boom()", calls),
        // No local is below the iterator record.
        (
            "(function () { for (globalThis.v of iterator('a', () => { throw 'other' })) boom() })()",
            calls,
        ),
        ("var [v = boom()] = [];", "true"),
        ("var it = iterator('a', () => ({})); it.next = boom; var [v] = it;", "true"),
        ("var it = iterator('a', () => ({})); it.next = boom; Array.from(it)", "true"),
        ("Array.from(iterator('a', () => { throw 'other' }), boom)", calls),
        // The held exception keeps its script while another one is caught.
        (
            "function other() { throw 'other' } \
             try { boom() } finally { try { other() } catch (e) { calls.push('a') } }",
            calls,
        ),
        (
            "(function () { try { return 1 } finally { \
                 for (globalThis.v of iterator('outer', () => ({}))) \
                     for (globalThis.w of iterator('inner', () => ({}))) boom() } })()",
            "calls.join() === 'inner,outer'",
        ),
    ] {
        thrown_by_the_first(BOOM, &format!("{ITERATOR} {other}"), "caught === 'x'", after);
    }
}

/// Control: `throw e` in a `catch` clause is a new exception.
#[test]
fn an_exception_thrown_again_has_the_script_that_threw_it_again() {
    for muted in [true, false] {
        let mut vm = Vm::new();
        run(&mut vm, !muted, BOOM).unwrap();
        let source = "try { boom() } catch (e) { throw e }";
        let error = run(&mut vm, muted, source).unwrap_err();
        assert_eq!(is_muted(&vm, &error), muted);
    }
}

/// ECMA-262 §10.2.2 step 14: the derived constructor returned a number.
#[test]
fn a_refused_constructor_result_has_the_script_of_the_constructor() {
    thrown_by_the_first(
        "globalThis.C = class extends Object { constructor() { super(); return 1 } }",
        "new C()",
        "caught === undefined",
        "true",
    );
}

#[test]
fn an_exception_that_enters_a_generator_has_the_script_of_the_generator() {
    thrown_by_the_first(
        "function* g() { yield 1 }",
        "var i = g(); i.next(); i.throw('x')",
        "caught === 'x'",
        "true",
    );
    // It has not started, so its code is not entered: the script of the caller.
    for muted in [true, false] {
        let mut vm = Vm::new();
        run(&mut vm, !muted, "function* g() { yield 1 }").unwrap();
        let error = run(&mut vm, muted, "g().throw('x')").unwrap_err();
        assert_eq!(is_muted(&vm, &error), muted);
    }
}

/// A script that does not parse, that a limit refuses, and one whose
/// declarations are refused.
#[test]
fn a_script_that_does_not_run_is_the_script_of_its_exception() {
    for muted in [true, false] {
        for source in ["let let", "function undefined() {}"] {
            let mut vm = Vm::new();
            run(&mut vm, !muted, BOOM).unwrap();
            let error = run(&mut vm, muted, source).unwrap_err();
            assert_eq!(is_muted(&vm, &error), muted, "{source}");
        }
        for at in [InjectAt::Compile(1), InjectAt::Frame(1)] {
            let mut vm = Vm::new();
            let armed = inject(at);
            let error = run(&mut vm, muted, "0").unwrap_err();
            assert!(armed.fired());
            assert_eq!(is_muted(&vm, &error), muted, "{at:?}");
        }
    }
}

/// A page function that a limit refuses, a class, and a built-in function, which
/// never has a frame.
#[test]
fn a_call_that_gets_no_frame_fails_with_the_script_of_the_caller() {
    for (function, limited) in [("f", true), ("K", false), ("native", false)] {
        const FUNCTIONS: &str = "function f() {} var K = class {}; \
             var native = Function.prototype.toString;";
        for muted in [true, false] {
            let mut vm = Vm::new();
            run(&mut vm, !muted, FUNCTIONS).unwrap();
            // The frame of the script is the first one.
            let armed = limited.then(|| inject(InjectAt::Frame(2)));
            let error = run(&mut vm, muted, &format!("{function}()")).unwrap_err();
            assert!(armed.is_none_or(|armed| armed.fired()));
            assert_eq!(is_muted(&vm, &error), muted, "{function}");
        }
        // Nothing runs below: the exception leaves without a script, and it is
        // not one that says "no script".
        let mut vm = Vm::new();
        let source = format!("{FUNCTIONS} {function}");
        let JsValue::Object(id) = run(&mut vm, true, &source).unwrap() else {
            panic!("{function}")
        };
        let armed = limited.then(|| inject(InjectAt::Frame(1)));
        let error = vm.call(id, JsValue::Undefined, &[]).unwrap_err();
        assert!(armed.is_none_or(|armed| armed.fired()));
        assert_eq!(error.script, ThrowScript::UNSET, "{function}");
        assert_eq!(vm.inner.script_of(&error), None, "{function}");
    }
}

#[test]
fn nothing_is_kept_for_a_page_function_or_a_handler_left_out() {
    let mut vm = Vm::new();
    let Ok(JsValue::Object(page)) = run(&mut vm, true, "(function () {})") else {
        panic!("a function")
    };
    let Ok(JsValue::Object(native)) = run(&mut vm, true, "Map") else {
        panic!("a function")
    };
    let [page, left_out, native] = vm.inner.job_script_for([Some(page), None, Some(native)]);
    assert_eq!((page, left_out), (ThrowScript::UNSET, ThrowScript::UNSET));
    assert_eq!(
        native,
        ThrowScript::from(None),
        "control: no script is active"
    );
}

thread_local! {
    static NOTED: RefCell<Vec<ObjectId>> = const { RefCell::new(Vec::new()) };
}

/// A new object, remembered by its id only.
#[allow(clippy::unnecessary_wraps)] // `NativeFn`
fn noted(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let id = ctx.vm.create_object_with_methods(&[]);
    NOTED.with(|noted| noted.borrow_mut().push(id));
    Ok(JsValue::Object(id))
}

/// Nothing refers to the value of an exception after it was caught or dropped.
#[test]
fn a_caught_value_is_collected() {
    let iterator = "var it = { [Symbol.iterator]() { return this }, \
         [Symbol.asyncIterator]() { return this }, \
         next() { return { value: 1, done: false } }, return() { throw noted() } };";
    for (source, values) in [
        ("(function () { try { throw noted() } catch (e) {} })()", 1),
        (
            "(function () { try { for (const v of it) throw noted() } catch {} })()",
            2,
        ),
        (
            "(async function () { try { for await (const v of it) throw noted() } catch {} })()",
            2,
        ),
    ] {
        let mut vm = Vm::new();
        let native = vm.inner.create_native_function("noted", noted);
        vm.set_global("noted", JsValue::Object(native));
        NOTED.with(|noted| noted.borrow_mut().clear());
        vm.eval(&format!("{iterator} {source}; 0")).unwrap();
        let ids = NOTED.with(|noted| noted.borrow().clone());
        assert_eq!(ids.len(), values, "{source}");
        for id in &ids {
            assert!(vm.inner.objects[id.0 as usize].is_some(), "{source}");
        }
        vm.inner.collect_garbage();
        for id in ids {
            assert!(vm.inner.objects[id.0 as usize].is_none(), "{source}");
        }
    }
}
