//! The own `length` and `name` of a function made from script source
//! (ECMA-262 §10.2.9 `SetFunctionName`, §10.2.10 `SetFunctionLength`), and
//! what `Function.prototype.bind` reads from them (§20.2.3.2).

use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
use super::{eval_bool, eval_string};
use crate::vm::value::JsValue;
use crate::vm::Vm;

/// `d(o, k)` describes an own property as `type:value wec`, with one digit
/// each for writable, enumerable and configurable; `names` joins the own
/// property names.
const PRELUDE: &str = "
    function d(o, k) {
        var p = Object.getOwnPropertyDescriptor(o, k);
        if (!p) return 'none';
        return typeof p.value + ':' + p.value + ' '
            + +p.writable + +p.enumerable + +p.configurable;
    }
    function names(o) { return Object.getOwnPropertyNames(o).join(); }
";

/// Each pair is a JS expression and the string it evaluates to after `setup`.
fn check(setup: &str, cases: &[(&str, &str)]) {
    for (expr, expected) in cases {
        let source = format!("{PRELUDE} {setup} String({expr});");
        assert_eq!(eval_string(&source), *expected, "{setup} {expr}");
    }
}

/// The `length` or `name` descriptor of a value set at creation.
fn number(n: u32) -> String {
    format!("number:{n} 001")
}

fn string(s: &str) -> String {
    format!("string:{s} 001")
}

/// §15.1.5 `ExpectedArgumentCount`: the parameters before the first one with a
/// default value or the rest parameter.
#[test]
fn length_is_the_expected_argument_count() {
    for (function, length) in [
        ("function f(a, b = 0, ...c) {}", 1),
        ("function f(a, ...r) {}", 1),
        ("function f(...r) {}", 0),
        ("var f = ({a}, [b]) => 1;", 2),
        ("var f = (a = 1, b) => 1;", 0),
    ] {
        check(function, &[("d(f, 'length')", &number(length))]);
    }
}

/// §15.1.5 on accessors and arrows.
#[test]
fn length_of_accessors_and_arrows() {
    let accessor =
        |part: &str, body: &str| format!("Object.getOwnPropertyDescriptor({body}, 'x').{part}");
    for (expr, length) in [
        (accessor("set", "({ set x(v) {} })"), 1),
        (accessor("set", "({ set x(v = 1) {} })"), 0),
        (accessor("get", "({ get x() { return 1 } })"), 0),
        ("(x => 1)".to_string(), 1),
        ("(async x => 1)".to_string(), 1),
        ("(({a = 1}) => 1)".to_string(), 1),
        ("(({a} = {}) => 1)".to_string(), 0),
    ] {
        check("", &[(&format!("d({expr}, 'length')"), &number(length))]);
    }
}

/// §15.2.5, §15.5.3, §15.6.3, §15.7.14, §15.8.2: a function with a binding
/// identifier has it as its name.
#[test]
fn name_is_the_binding_identifier() {
    for (setup, name) in [
        ("function f() {}", "f"),
        ("var f = (function g() {});", "g"),
        ("class C {} var f = C;", "C"),
        ("class D { constructor(a, b) {} } var f = D;", "D"),
        ("function* f() {}", "f"),
        ("async function f() {}", "f"),
        ("async function* f() {}", "f"),
        ("var f = (function* g() {});", "g"),
        ("var f = (async function g() {});", "g"),
        ("var f = (async function* g() {});", "g"),
    ] {
        check(setup, &[("d(f, 'name')", &string(name))]);
    }
    check(
        "class D { constructor(a, b) {} }",
        &[("d(D, 'length')", &number(2))],
    );
}

/// §15.2.5, §15.3.4, §15.7.16: a function without a name has the empty string.
#[test]
fn anonymous_function_has_the_empty_name() {
    for expr in [
        "(function () {})",
        "(() => 1)",
        "(class {})",
        "(async () => 1)",
    ] {
        check("", &[(&format!("d({expr}, 'name')"), &string(""))]);
    }
}

/// §10.2.3, §15.5.4: `length` and `name` come before `prototype`.
#[test]
fn own_property_order() {
    for (expr, names) in [
        ("(function () {})", "length,name,prototype"),
        ("(function* () {})", "length,name,prototype"),
        ("(class {})", "length,name,prototype"),
        ("(() => 1)", "length,name"),
        ("(async () => 1)", "length,name"),
    ] {
        check("", &[(&format!("names({expr})"), names)]);
    }
}

/// §15.7.14 step 14.b: the default derived constructor has length 0.
#[test]
fn default_derived_constructor_has_length_zero() {
    check(
        "class A { constructor(a, b) {} } class B extends A {}",
        &[("d(B, 'length')", &number(0))],
    );
}

/// §15.7.14: a static element redefines the property in place.
#[test]
fn static_elements_redefine_name_and_length() {
    for (class, value) in [
        ("class C { static name() { return 1 } }", "C.name()"),
        ("class C { static get name() { return 'got' } }", "C.name"),
        ("class C { static name = 1 }", "C.name"),
        ("class C { static length = 3 }", "C.length"),
    ] {
        let expected = match value {
            "C.name" if class.contains("get") => "got",
            "C.name" | "C.name()" => "1",
            _ => "3",
        };
        check(
            class,
            &[(value, expected), ("names(C)", "length,name,prototype")],
        );
    }
}

/// §15.7.14: the name is there before any static element runs.
#[test]
fn static_block_sees_and_deletes_the_name() {
    check("class C { static { this.q = this.name } }", &[("C.q", "C")]);
    check(
        "class C { static { delete this.name } }",
        &[("C.hasOwnProperty('name')", "false")],
    );
}

/// A name given after the closure is created (§10.2.9) keeps the order.
#[test]
fn name_given_at_run_time_keeps_the_order() {
    check(
        "class C { static f = function () {} }",
        &[("names(C.f)", "length,name,prototype")],
    );
    check(
        "var get = Object.getOwnPropertyDescriptor({ get x() {} }, 'x').get;",
        &[
            ("names(get)", "length,name,prototype"),
            ("d(get, 'name')", &string("get x")),
        ],
    );
}

/// Evaluate `source` inside a function, with a collection at the `k`-th object
/// allocation of the call, and check `expr` on the result `made`.
fn made_under_gc(source: &str, k: usize, expr: &str) {
    let mut vm = Vm::new();
    vm.eval(&format!(
        "{PRELUDE} globalThis.mk = function () {{ return {source}; }};"
    ))
    .unwrap();
    let Some(JsValue::Object(mk)) = vm.get_global("mk") else {
        panic!("`mk` must be a function");
    };
    arm_gc_at_alloc(&mut vm, k);
    let made = vm.call(mk, JsValue::Undefined, &[]).unwrap();
    assert!(
        armed_gc_fired(&vm, k),
        "no collection was placed — `{source}` never reached allocation {k}"
    );
    vm.set_global("made", made);
    assert_eq!(
        vm.eval(expr).unwrap(),
        JsValue::Boolean(true),
        "{source}, k = {k}: {expr}"
    );
}

/// The getter and its prototype object survive a collection during their
/// creation.
#[test]
fn getter_survives_a_collection_during_creation() {
    for k in [2, 3] {
        made_under_gc(
            "({ get x() {} })",
            k,
            "var g = Object.getOwnPropertyDescriptor(made, 'x').get;
             names(g) === 'length,name,prototype' && g.name === 'get x'
                 && g.prototype.constructor === g",
        );
    }
}

/// §10.2.9, §10.2.10: not writable, configurable.
#[test]
fn name_and_length_are_read_only_and_configurable() {
    check(
        "function f() {}
         function thrown(body) { try { body(); return 'no error' } catch (e) { return e.name } }",
        &[
            ("thrown(function () { f.name = 'x' })", "TypeError"),
            ("thrown(function () { f.length = 1 })", "TypeError"),
        ],
    );
    check(
        "function f() {}
         Object.defineProperty(f, 'name', { value: 'x' });
         Object.defineProperty(f, 'length', { value: 7 });",
        &[("f.name + f.length", "x7")],
    );
    check(
        "function f() {} delete f.name; delete f.length;",
        &[(
            "f.hasOwnProperty('name') || f.hasOwnProperty('length')",
            "false",
        )],
    );
}

/// §20.2.3.2 steps 4 to 9.
#[test]
fn bind_reads_length_and_name() {
    let f = "function f(a, b = 0, ...c) {}";
    check(f, &[("f.bind(null, 1).length", "0")]);
    check(
        &format!("{f} delete f.name;"),
        &[("f.bind().name", "bound ")],
    );
    check(
        &format!("{f} delete f.length;"),
        &[("f.bind().length", "0")],
    );
    for (key, value, expr, expected) in [
        ("name", "42", "f.bind().name", "bound "),
        ("length", "'5'", "f.bind().length", "0"),
        ("length", "Symbol()", "f.bind().length", "0"),
    ] {
        check(
            &format!("{f} Object.defineProperty(f, '{key}', {{ value: {value} }});"),
            &[(expr, expected)],
        );
    }
}

/// §20.2.3.2 steps 5, 6 and 8: an inherited `length` is not read, an inherited
/// `name` is.
#[test]
fn bind_reads_only_an_own_length() {
    let classes = "class A { constructor(a, b) {} } class B extends A {}";
    check(
        &format!("{classes} delete B.length; delete B.name;"),
        &[("B.bind().length", "0"), ("B.bind().name", "bound A")],
    );
    check(
        "function f() {} Object.defineProperty(f, 'length', { value: -Infinity });",
        &[("f.bind().length", "0")],
    );
}

/// Two closures of the same code have their own values.
#[test]
fn closures_of_one_code_do_not_share_values() {
    check(
        "function mk() { return function (a) {} }
         var a = mk(), b = mk();
         Object.defineProperty(a, 'name', { value: 'z' });",
        &[
            ("d(b, 'name')", &string("")),
            ("d(b, 'length')", &number(1)),
            ("a.name", "z"),
        ],
    );
}

/// The properties are not enumerable.
#[test]
fn name_and_length_are_not_enumerable() {
    for expr in [
        "Object.keys(f).length === 0",
        "Object.keys({ ...f }).length === 0",
    ] {
        assert!(eval_bool(&format!("function f(a) {{}} {expr}")), "{expr}");
    }
}

/// §10.2.5 `MakeConstructor`: the prototype object survives a collection while
/// its function is created.
#[test]
fn prototype_survives_a_collection_during_creation() {
    for k in [1, 2] {
        made_under_gc("function () {}", k, "made.prototype.constructor === made");
    }
}

/// The message of calling a class without `new` names the class.
#[test]
fn class_call_error_names_a_written_constructor() {
    check(
        "class A { constructor() {} }
         var message; try { A() } catch (e) { message = e.message }",
        &[(
            "message",
            "Class constructor A cannot be invoked without 'new'",
        )],
    );
}
