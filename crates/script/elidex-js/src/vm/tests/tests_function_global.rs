//! The `Function` global (ECMA-262 §20.2).

use super::{eval_bool, eval_string};

/// ECMA-262 §20.2.1, §20.2.2: `Function` is a function object whose
/// [[Prototype]] is %Function.prototype%.
#[test]
fn function_is_a_function() {
    assert_eq!(eval_string("typeof Function"), "function");
    assert!(eval_bool(
        "Object.getPrototypeOf(Function) === Function.prototype"
    ));
    assert!(eval_bool("Function instanceof Function"));
    assert!(eval_bool("Function instanceof Object"));
    assert!(eval_bool("Object instanceof Function"));
}

/// ECMA-262 §13.10.2, §7.3.21: every function object inherits from
/// %Function.prototype%.
#[test]
fn every_kind_of_function_is_an_instance() {
    for expr in [
        "function f() {}",
        "() => {}",
        "class {}",
        "(function () {}).bind(null)",
        "Math.max",
        "({ m() {} }).m",
        "async function () {}",
        "function* () {}",
        "async function* () {}",
    ] {
        assert!(
            eval_bool(&format!("var f = ({expr}); f instanceof Function")),
            "{expr}"
        );
    }
    assert!(!eval_bool("({}) instanceof Function"));
}

/// ECMA-262 §20.2.2.1, §20.2.3.4: the two links between the constructor and
/// its prototype.
#[test]
fn prototype_and_constructor_descriptors() {
    assert_eq!(
        eval_string(
            "var d = Object.getOwnPropertyDescriptor(Function, 'prototype');
             [d.value === Object.getPrototypeOf(function () {}), d.writable,
              d.enumerable, d.configurable].join()"
        ),
        "true,false,false,false"
    );
    assert_eq!(
        eval_string(
            "var d = Object.getOwnPropertyDescriptor(Function.prototype, 'constructor');
             [d.value === Function, d.writable, d.enumerable, d.configurable].join()"
        ),
        "true,true,false,true"
    );
    assert!(eval_bool("Function.prototype.constructor === Function"));
}

/// ECMA-262 §17: the global binding is an own property of the global object,
/// { writable: true, enumerable: false, configurable: true }.
#[test]
fn global_binding_is_writable_and_not_enumerable() {
    assert_eq!(
        eval_string(
            "var d = Object.getOwnPropertyDescriptor(globalThis, 'Function');
             [d.value === Function, d.writable, d.enumerable, d.configurable].join()"
        ),
        "true,true,false,true"
    );
    assert!(eval_bool(
        "Object.keys(globalThis).indexOf('Function') === -1"
    ));
    assert!(eval_bool("Function = 1; Function === 1"));
}

/// ECMA-262 §20.2.2 (`length` is 1), §17 (`name`, and the attributes of both).
#[test]
fn length_and_name() {
    for (key, value) in [("length", "1"), ("name", "Function")] {
        assert_eq!(
            eval_string(&format!(
                "var d = Object.getOwnPropertyDescriptor(Function, '{key}');
                 [d.value, d.writable, d.enumerable, d.configurable].join()"
            )),
            format!("{value},false,false,true"),
            "{key}"
        );
    }
}

/// ECMA-262 §20.2.2.1: `Function.prototype` is not writable.
#[test]
fn assigning_prototype_throws() {
    assert!(eval_bool(
        "try { Function.prototype = {}; false } catch (e) { e instanceof TypeError }"
    ));
}

/// ECMA-262 §20.2.3.5: the methods are reachable through the global.
#[test]
fn prototype_methods_through_the_global() {
    assert_eq!(
        eval_string("Function.prototype.toString.call(function f() {})"),
        "function f() { [native code] }"
    );
    assert_eq!(
        eval_string("Function.prototype.toString.call(Function)"),
        "function Function() { [native code] }"
    );
    // §20.2.3.3, §20.2.3.2.
    assert!(eval_bool(
        "var has = Function.prototype.call.bind(Object.prototype.hasOwnProperty);
         has({ a: 1 }, 'a') && !has({ a: 1 }, 'b')"
    ));
}

/// ECMA-262 §20.2.3.4: a function with no own `constructor` inherits
/// `Function`; other objects are unaffected.
#[test]
fn inherited_constructor() {
    assert!(eval_bool("(() => {}).constructor === Function"));
    assert!(eval_bool("(class {}).constructor === Function"));
    assert!(eval_bool("({}).constructor === Object"));
    assert!(eval_bool("[].constructor === Array"));
}

/// Creating a function from source text is not supported: ECMA-262 §20.2.1.1
/// would return a function here. The TypeError comes before any argument is
/// converted.
#[test]
fn creating_from_source_text_throws() {
    for expr in [
        "Function(arg)",
        "Function(arg, arg)",
        "new Function()",
        "new Function(arg)",
        "(() => {}).constructor('1')",
        "Function.call(null, arg)",
        "new (Function.bind(null))(arg)",
        "class X extends Function {}; new X(arg)",
    ] {
        assert_eq!(
            eval_string(&format!(
                "var converted = false;
                 var arg = {{ toString() {{ converted = true; throw 1; }} }};
                 var out = 'no error';
                 try {{ {expr}; }} catch (e) {{ out = e.name + ': ' + e.message; }}
                 out + '|' + converted"
            )),
            "TypeError: Function: creating a function from source text is not supported yet|false",
            "{expr}"
        );
    }
}

/// A script that probes for the global object this way goes on after the
/// TypeError.
#[test]
fn script_goes_on_after_the_type_error() {
    assert_eq!(
        eval_string(
            "var root;
             try { root = Function('return this')(); } catch (e) { root = globalThis; }
             root === globalThis ? 'went on' : 'stopped'"
        ),
        "went on"
    );
}

/// ECMA-262 §20.2.3.4: the intrinsic link does not go through the global
/// binding, which is configurable (§17) and can be deleted.
#[test]
fn losing_the_global_keeps_the_constructor() {
    assert_eq!(
        eval_string(
            "var F = Function;
             [delete globalThis.Function, 'Function' in globalThis, typeof Function,
              (function () {}).constructor === F].join()"
        ),
        "true,false,undefined,true"
    );
}

/// The worker realms register the same global (ECMA-262 §20.2).
#[cfg(feature = "engine")]
#[test]
fn worker_realm_has_the_global() {
    use super::tests_worker::{with_worker_vm, WORKER_URL};
    use crate::vm::value::JsValue;

    let value = with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval(
            "(() => {}).constructor === Function && Function.prototype.constructor === Function",
        )
        .unwrap()
    });
    assert_eq!(value, JsValue::Boolean(true));
}
