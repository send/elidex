//! `VmInner::exception_text` — the text of a reported exception
//! (`VmInner::report_exception`): a thrown object reads as its `name` /
//! `message`, whether or not it is an error, and a thrown primitive as itself;
//! building the text runs no user script.  The text is VM-defined ([spec] HTML
//! §8.1.4.6 *extract error information* step 3).

use super::super::value::{JsValue, VmError};
use super::super::Vm;

/// The report text of the error `source` throws, with the VM left live for
/// follow-up reads.
fn thrown_text(vm: &mut Vm, source: &str) -> String {
    let err = vm.eval(source).unwrap_err();
    vm.inner.exception_text(&err)
}

fn hits(vm: &mut Vm) -> f64 {
    match vm.eval("hit").unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

#[test]
fn error_instance_reads_name_and_message() {
    let mut vm = Vm::new();
    assert_eq!(
        thrown_text(&mut vm, "throw new Error('boom')"),
        "Uncaught Error: boom"
    );
    assert_eq!(
        thrown_text(&mut vm, "throw new TypeError('bad')"),
        "Uncaught TypeError: bad"
    );
    // `Error.prototype.toString` steps 7-8: an empty part is dropped.
    assert_eq!(
        thrown_text(&mut vm, "throw new Error('')"),
        "Uncaught Error"
    );
    assert_eq!(
        thrown_text(&mut vm, "var e = new Error('m'); e.name = ''; throw e"),
        "Uncaught m"
    );
    // An own `name` shadows the prototype's (the `Error` constructors set
    // one); an inherited data `name` is read when there is no own one.
    assert_eq!(
        thrown_text(
            &mut vm,
            "var e = new Error('m'); e.name = 'Custom'; throw e"
        ),
        "Uncaught Custom: m"
    );
    assert_eq!(
        thrown_text(
            &mut vm,
            "var p = Object.create(Error.prototype); p.name = 'Inherited'; \
             var e = Object.create(p); e.message = 'm'; throw e"
        ),
        "Uncaught Inherited: m"
    );
}

#[test]
fn thrown_primitive_is_formatted_directly() {
    let mut vm = Vm::new();
    assert_eq!(thrown_text(&mut vm, "throw 'plain'"), "Uncaught plain");
    assert_eq!(thrown_text(&mut vm, "throw 42"), "Uncaught 42");
    assert_eq!(thrown_text(&mut vm, "throw null"), "Uncaught null");
    assert_eq!(
        thrown_text(&mut vm, "throw undefined"),
        "Uncaught undefined"
    );
    assert_eq!(thrown_text(&mut vm, "throw 10n"), "Uncaught 10");
    assert_eq!(
        thrown_text(&mut vm, "throw Symbol('s')"),
        "Uncaught Symbol(s)"
    );
}

#[test]
fn non_throw_value_keeps_display_text() {
    let mut vm = Vm::new();
    let err = VmError::type_error("x");
    assert_eq!(vm.inner.exception_text(&err), "TypeError: x");
}

/// A DOMException's `name` / `message` are prototype accessors; the text is
/// read from its engine-side state instead (no getter runs).
#[cfg(feature = "engine")]
#[test]
fn dom_exception_reads_engine_state() {
    let mut vm = Vm::new();
    assert_eq!(
        thrown_text(&mut vm, "throw new DOMException('gone', 'NotFoundError')"),
        "Uncaught NotFoundError: gone"
    );
    assert_eq!(
        thrown_text(&mut vm, "throw new DOMException('', 'AbortError')"),
        "Uncaught AbortError"
    );
}

#[test]
fn accessors_and_to_string_are_never_called() {
    let mut vm = Vm::new();
    vm.eval("globalThis.hit = 0;").unwrap();
    // An Error whose own `message` is a getter: the getter reads as absent.
    assert_eq!(
        thrown_text(
            &mut vm,
            "var e = new Error('m'); \
             Object.defineProperty(e, 'message', { get() { hit++; return 'g'; } }); \
             throw e"
        ),
        "Uncaught Error"
    );
    // A getter `name` falls back to "Error".
    assert_eq!(
        thrown_text(
            &mut vm,
            "var e = new Error('m'); \
             Object.defineProperty(e, 'name', { get() { hit++; return 'g'; } }); \
             throw e"
        ),
        "Uncaught Error: m"
    );
    // An object-valued `message` would need a ToString, so it reads as absent.
    assert_eq!(
        thrown_text(
            &mut vm,
            "var e = new Error('m'); \
             e.message = { toString() { hit++; return 's'; } }; \
             throw e"
        ),
        "Uncaught Error"
    );
    // An Error-like object whose `name` and `message` are both accessors has
    // nothing readable (a DOMException's shape): the Debug form, not "Error".
    let text = thrown_text(
        &mut vm,
        "var e = new Error('m'); \
         Object.defineProperty(e, 'name', { get() { hit++; return 'g'; } }); \
         Object.defineProperty(e, 'message', { get() { hit++; return 'g'; } }); \
         throw e",
    );
    assert!(text.starts_with("VmError { kind: ThrowValue("), "{text}");
    // A non-Error object reads like any other: its `message`, and no
    // `toString`.
    assert_eq!(
        thrown_text(
            &mut vm,
            "throw { message: 'plain', toString() { hit++; return 's'; } }",
        ),
        "Uncaught Error: plain"
    );
    assert_eq!(hits(&mut vm), 0.0, "no user script ran");
}

/// A constructor function whose prototype inherits `Error.prototype` or is an
/// error: how an exception was defined before class syntax.  The thrown object
/// has no `[[ErrorData]]`.
#[test]
fn text_of_a_pre_class_exception() {
    let mut vm = Vm::new();
    assert_eq!(
        thrown_text(
            &mut vm,
            "function MyErr(m) { this.message = m; } \
             MyErr.prototype = Object.create(Error.prototype); \
             MyErr.prototype.name = 'MyErr'; \
             throw new MyErr('x')"
        ),
        "Uncaught MyErr: x"
    );
    assert_eq!(
        thrown_text(
            &mut vm,
            "function OwnErr(m) { this.name = 'OwnErr'; this.message = m; } \
             OwnErr.prototype = new Error(); \
             throw new OwnErr('y')"
        ),
        "Uncaught OwnErr: y"
    );
}

#[test]
fn text_of_an_object_created_on_an_error_prototype() {
    let mut vm = Vm::new();
    assert_eq!(
        thrown_text(&mut vm, "throw Object.create(TypeError.prototype)"),
        "Uncaught Error"
    );
}

#[test]
fn text_of_any_object_with_a_readable_name_or_message() {
    let mut vm = Vm::new();
    assert_eq!(
        thrown_text(&mut vm, "throw { name: 'n', message: 'm' }"),
        "Uncaught n: m"
    );
    assert_eq!(thrown_text(&mut vm, "throw Math.max"), "Uncaught max");
    assert_eq!(
        thrown_text(&mut vm, "throw class { static name = 'N' }"),
        "Uncaught N"
    );
}

/// Nothing readable, or nothing left after the empty parts are dropped: the
/// `Debug` form, which says more than an empty line.
#[test]
fn text_of_an_object_with_nothing_to_print_is_the_debug_form() {
    let mut vm = Vm::new();
    for source in [
        "throw {}",
        "throw [1]",
        "throw { name: '' }",
        "var e = new Error(''); e.name = ''; throw e",
    ] {
        let text = thrown_text(&mut vm, source);
        assert!(
            text.starts_with("VmError { kind: ThrowValue("),
            "{source}: {text}"
        );
    }
}
