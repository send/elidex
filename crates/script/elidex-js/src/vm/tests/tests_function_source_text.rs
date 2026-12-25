//! `Function.prototype.toString` returns a script function's source text
//! (ECMA-262 §20.2.3.5 step 2).
//!
//! Each cell runs `before`, `text` and `after` as one script; `text` is exactly
//! what the function matched, so the result must equal it.

use super::super::value::JsValue;
use super::super::Vm;
use super::eval_string;

/// `String(Function.prototype.toString.call(expr))` in `vm`.
fn source_of(vm: &mut Vm, expr: &str) -> String {
    match vm
        .eval(&format!("Function.prototype.toString.call({expr})"))
        .unwrap()
    {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected a string, got {other:?}"),
    }
}

#[track_caller]
fn assert_text(before: &str, text: &str, after: &str, expr: &str) {
    let script = format!("{before}{text}{after}");
    let mut vm = Vm::new();
    vm.eval(&script).unwrap();
    assert_eq!(source_of(&mut vm, expr), text, "{script}");
}

#[test]
fn function_declarations() {
    for text in [
        "function f /* c */ (a,\n b) { return a }",
        "function* f(a) {\n // c\n yield a }",
        "async function f(a) { /* c */\n await a }",
        "async /* c */ function* f() {\n yield 1 }",
    ] {
        assert_text("", text, "", "f");
        assert_text("", text, ";", "f");
        assert_text("", text, "\nvar after = 1;", "f");
        // A regular expression starts the next statement.
        assert_text("", text, "\n/re/.test('a');", "f");
    }
}

#[test]
fn function_expressions() {
    for text in [
        "function /* c */ (a,\n b) { return a }",
        "function named() {\n // c\n }",
        "function* () {\n yield 1 }",
        "async function () { /* c */\n await 1 }",
        "async function* named() {\n yield 1 }",
    ] {
        assert_text("var f = (", text, ");", "f");
        assert_text("var f = [", text, ", 1][0];", "f");
        assert_text("var f = ", text, ";", "f");
        assert_text("var f = ", text, "", "f");
        assert_text("var f; var s = `${ f = ", text, "}`;", "f");
    }
}

#[test]
fn arrow_functions() {
    for text in [
        "x => x + 1",
        "x => /* c */\n x",
        "(a,\n b) => a",
        "() => ( /* c */ 1 )",
        "() => ({ a: 1 })",
        "(a, b) => {\n return a // c\n }",
        "() => {}",
        "async x => x",
        "async (a) => (a)",
        "async () => {\n await 1 }",
        "x => y => x + y",
        "() => `a${ 1 }b`",
        "() => /re\\/x/g",
        "() => f(1)",
        "() => [1, 2]",
    ] {
        assert_text("var f = (", text, ");", "f");
        assert_text("var f = [", text, ", 1][0];", "f");
        assert_text("var f = ", text, ";", "f");
        assert_text("var f = ", text, "", "f");
        assert_text("var f; var s = `${ f = ", text, "}`;", "f");
    }
}

#[test]
fn object_methods() {
    for (text, expr) in [
        ("m /* c */ (a) {\n return a }", "o.m"),
        ("*m() { yield 1 }", "o.m"),
        ("async m() {\n }", "o.m"),
        ("async *m() {}", "o.m"),
        ("'a b'() {}", "o['a b']"),
        ("1() {}", "o[1]"),
        ("[ 1 + 1 ]() {}", "o[2]"),
        ("if() {}", "o.if"),
        (
            "get x() { return 1 }",
            "Object.getOwnPropertyDescriptor(o, 'x').get",
        ),
        ("set x(v) {}", "Object.getOwnPropertyDescriptor(o, 'x').set"),
        (
            "get [ 'y' ]() {}",
            "Object.getOwnPropertyDescriptor(o, 'y').get",
        ),
        ("m: function () { /* c */ }", "o.m"),
    ] {
        let text_of_function = text.strip_prefix("m: ").unwrap_or(text);
        let before = if text == text_of_function {
            "var o = { "
        } else {
            "var o = { m: "
        };
        assert_text(before, text_of_function, " };", expr);
        assert_text(before, text_of_function, ", z: 1 };", expr);
    }
}

#[test]
fn class_methods_without_static() {
    for (modifier, text, expr) in [
        ("", "m /* c */ (a) {\n return a }", "C.prototype.m"),
        ("", "*m() {}", "C.prototype.m"),
        ("", "async m() {}", "C.prototype.m"),
        ("", "async *m() {}", "C.prototype.m"),
        ("", "'a b'() {}", "C.prototype['a b']"),
        ("", "[ 'a' + 'b' ]() {}", "C.prototype.ab"),
        ("", "static() {}", "C.prototype.static"),
        (
            "",
            "get x() {}",
            "Object.getOwnPropertyDescriptor(C.prototype, 'x').get",
        ),
        (
            "",
            "set x(v) {}",
            "Object.getOwnPropertyDescriptor(C.prototype, 'x').set",
        ),
        ("static ", "s /* c */ () {}", "C.s"),
        ("static /* d */ ", "*s() {}", "C.s"),
        ("static\n", "async s() {}", "C.s"),
        ("static ", "async *s() {}", "C.s"),
        ("static ", "[ 's' ]() {}", "C.s"),
        (
            "static ",
            "get x() {}",
            "Object.getOwnPropertyDescriptor(C, 'x').get",
        ),
        (
            "static ",
            "set x(v) {}",
            "Object.getOwnPropertyDescriptor(C, 'x').set",
        ),
    ] {
        assert_text(&format!("class C {{ {modifier}"), text, " }", expr);
        assert_text(&format!("class C {{ {modifier}"), text, "; y = 1 }", expr);
    }
}

#[test]
fn private_methods() {
    assert_text(
        "class C { ",
        "#p /* c */ () {}",
        " get() { return this.#p } }",
        "new C().get()",
    );
    assert_text(
        "class C { static ",
        "#p() {}",
        " static get() { return C.#p } }",
        "C.get()",
    );
}

#[test]
fn classes() {
    for text in [
        "class C { }",
        "class C {\n // c\n }",
        "class C { constructor(a) { this.a = a } m() {} }",
        "class C { x = 1; static y = 2; #z }",
        "class C extends Object { }",
        "class C extends Object { constructor() { super() } }",
        "class C extends null { m() {} }",
    ] {
        // The class and its constructor are one object, written or made up.
        assert_text("", text, "", "C");
        assert_text("", text, ";", "C.prototype.constructor");
        assert_text("var k = (", text, ");", "k");
        assert_text("var k = [", text, ", 1][0];", "k");
        assert_text("var k; var s = `${ k = ", text, "}`;", "k");
    }
}

#[test]
fn text_with_characters_outside_ascii() {
    let text = "function f() { /* \u{1D518} é あ */ return '\u{1F600}é' }";
    assert_text(
        "/* \u{1D518} é あ */ var s = 'é\u{1F600}'; ",
        text,
        " '\u{1F600}';",
        "f",
    );
    assert_text(
        "var é = '\u{1F600}'; var f = ",
        "() => 'é\u{1F600}'",
        ";",
        "f",
    );
}

#[test]
fn each_script_keeps_its_own_text() {
    let mut vm = Vm::new();
    let first = "function first(a) { /* 1 */ return a }";
    let second = "function second() { /* 2222222222222222222222 */ }";
    let inner = "() => { /* 3 */ }";
    vm.eval(&format!("var x = 1; {first}")).unwrap();
    // A script with no function.
    vm.eval("var y = 2 + x;").unwrap();
    vm.eval(second).unwrap();
    assert_eq!(source_of(&mut vm, "first"), first);
    assert_eq!(source_of(&mut vm, "second"), second);
    vm.eval(&format!("function third() {{ return {inner} }}"))
        .unwrap();
    assert_eq!(source_of(&mut vm, "third()"), inner);
    assert_eq!(source_of(&mut vm, "first"), first);
    assert_eq!(source_of(&mut vm, "second"), second);
}

#[test]
fn string_conversions() {
    assert_eq!(
        eval_string("function f() { return 1 } String(f)"),
        "function f() { return 1 }"
    );
    assert_eq!(eval_string("var f = a => a; f + ''"), "a => a");
}

/// Built-in and bound functions print the NativeFunction syntax.
#[test]
fn native_functions() {
    assert_eq!(
        eval_string("Math.max.toString()"),
        "function max() { [native code] }"
    );
    for source in [
        "function f() {} f.bind(null)",
        "function f() {} f.bind(null).bind(null)",
        "Math.max.bind(null)",
        "class C {} C.bind(null)",
    ] {
        assert_eq!(
            eval_string(&format!("{source}.toString()")),
            "function () { [native code] }",
            "{source}"
        );
    }
}

#[cfg(feature = "engine")]
mod handlers {
    use super::super::super::test_helpers::{run, with_page};
    use super::super::tests_event_handler_attrs::{eval_bool, with_el};
    use super::source_of;

    /// HTML §8.1.8.1 *get the current value of the event handler* step 3.9
    /// gives the function's source text.
    #[test]
    fn element_handler() {
        with_el(|vm| {
            let body = "var s = 'é\u{1F600}'; // c\n return s";
            vm.eval(&format!("el.setAttribute('onclick', {body:?})"))
                .unwrap();
            assert_eq!(
                source_of(vm, "el.onclick"),
                format!("function onclick(event) {{\n{body}\n}}")
            );
        });
    }

    #[test]
    fn window_delegated_handler() {
        with_page(|vm| {
            run(vm, "document.body.setAttribute('onhashchange', 'return 1')");
            assert_eq!(
                source_of(vm, "window.onhashchange"),
                "function onhashchange(event) {\nreturn 1\n}"
            );
        });
    }

    /// A defect against HTML §8.1.8.1 step 3.9, which gives `onerror` on a
    /// Window five parameters (`#11-event-handler-attribute-edge-cases`
    /// facet 2). This is the text of the function that is made.
    #[test]
    fn window_onerror_handler_has_one_parameter() {
        with_page(|vm| {
            run(vm, "document.body.setAttribute('onerror', 'return 1')");
            assert_eq!(
                source_of(vm, "window.onerror"),
                "function onerror(event) {\nreturn 1\n}"
            );
        });
    }

    #[test]
    fn function_written_in_a_handler() {
        with_el(|vm| {
            vm.eval("el.setAttribute('onclick', 'return function inner() { /* é */ }')")
                .unwrap();
            assert_eq!(
                source_of(vm, "el.onclick({})"),
                "function inner() { /* é */ }"
            );
        });
    }

    /// The handler's text names it, but nothing binds that name, and the
    /// function's own `name` stays empty.
    #[test]
    fn handler_name_is_not_bound_in_the_body() {
        with_el(|vm| {
            vm.eval(
                "globalThis.onclick = function marker() {}; \
                 el.setAttribute('onclick', 'return onclick')",
            )
            .unwrap();
            assert!(eval_bool(
                vm,
                "el.onclick({}) === window.onclick && el.onclick !== window.onclick",
            ));
            assert!(eval_bool(
                vm,
                "Object.getOwnPropertyDescriptor(el.onclick, 'name').value === ''",
            ));
        });
    }
}
