//! A class static block is a function of its own (ECMA-262 §15.7.12
//! EvaluateClassStaticBlockBody).

use super::{check_bodies, check_declarations, check_scripts, outcome};

#[test]
fn bindings_are_its_own() {
    check_bodies(&[
        (
            "function f() { var localOnly; class C { static { { localOnly; } } } return 1; } \
             return f();",
            "1",
        ),
        (
            "var v = 'outer'; class C { static { var v = 'inner'; } } return v;",
            "outer",
        ),
        (
            "let v = 1; class C { static { let v = 2; globalThis.out = v; } } return out + ':' + v;",
            "2:1",
        ),
        (
            "let v = 1; class C { static { { let v = 2; globalThis.out = v; } } } \
             return out + ':' + v;",
            "2:1",
        ),
        (
            "let r = 0; class C { static { for (let i = 0; i < 3; i++) r += i; } } return r;",
            "3",
        ),
        (
            "let r = 0; class C { static { switch (1) { case 1: const k = 4; r = k; } } } return r;",
            "4",
        ),
    ]);
}

#[test]
fn outer_variables_are_captured() {
    check_scripts(&[
        (
            "var out = ''; class C { static { out = 'ran'; } } out;",
            "ran",
        ),
        ("let n = 0; class C { static { n = 1; } } n;", "1"),
    ]);
    check_bodies(&[
        (
            "let x = 'outer', read; class C { static { let x = 'inner'; read = () => x; } } \
             return x + ':' + read();",
            "outer:inner",
        ),
        (
            "let n = 1; function mid() { class C { static { (() => { n += 2; })(); n *= 2; } } } \
             mid(); return n;",
            "6",
        ),
    ]);
}

#[test]
fn function_declarations_directly_in_a_static_block() {
    check_declarations(&["class C { static { BODY } }"]);
    check_bodies(&[
        (
            "class C { static { globalThis.out = typeof g; function g() {} } } return out;",
            "function",
        ),
        (
            "let g = 1; class C { static { switch (0) { case 0: function g() {} } } } return g;",
            "1",
        ),
    ]);
}

#[test]
fn function_declarations_nested_in_a_static_block() {
    check_declarations(&[
        "class C { static { { BODY } } }",
        "class C { static { switch (0) { case 0: BODY } } }",
        "class C { static { try { BODY } finally {} } }",
        "class C { static { try { throw 0; } catch (e) { BODY } } }",
        "class C { static { try {} finally { BODY } } }",
        "class C { static { (() => { BODY })(); } }",
    ]);
}

#[test]
fn this_is_the_class() {
    check_bodies(&[
        ("let t; class C { static { t = this; } } return t === C;", "true"),
        (
            "let t; class C { static { t = (() => this)(); } } return t === C;",
            "true",
        ),
        (
            "const log = []; class A { static tag = 'a'; static { \
               class B { static tag = 'b'; static { log.push(this.tag); } } log.push(this.tag); } } \
             return log.join();",
            "b,a",
        ),
        ("class C { static { this.x = 1; } } return C.x;", "1"),
    ]);
}

#[test]
fn closures_in_a_static_block() {
    check_bodies(&[
        (
            "const r = []; for (let i = 0; i < 2; i++) { \
               class C { static { let c = 0; r.push(() => ++c); } } } \
             return r[0]() + ',' + r[1]();",
            "1,1",
        ),
        (
            "const r = []; for (let i = 0; i < 1; i++) { \
               class C { static { let c = 0; r.push(() => ++c, () => ++c); } } } \
             return r[0]() + ',' + r[1]();",
            "1,2",
        ),
    ]);
}

/// Known defect (`#11-vm-per-iteration-loop-environment`): a binding in a loop gets a cell per
/// capture, here one per static block.  ECMA-262 has one binding, so "1,2".
#[test]
fn loop_binding_captured_by_two_static_blocks() {
    check_bodies(&[(
        "function make() { const r = []; for (let i = 0; i < 1; i++) { let c = 0; \
           class C { static { r.push(() => ++c); } static { r.push(() => ++c); } } } return r; } \
         const r = make(); return r[0]() + ',' + r[1]();",
        "1,1",
    )]);
}

#[test]
fn arguments_belongs_to_functions_inside() {
    for source in [
        "class C { static { arguments; } }",
        "class C { static { (() => arguments)(); } }",
    ] {
        let got = outcome(source);
        assert!(
            got.contains("'arguments' is not allowed in class static blocks"),
            "{got}: {source}"
        );
    }
    check_bodies(&[(
        "let n; class C { static { n = (function () { return arguments.length; })(1, 2); } } return n;",
        "2",
    )]);
}

/// Known defect (`#11-vm-class-name-binding-initialization-order`): the inner binding of the
/// class name is initialized after the static blocks have run.  ECMA-262 §15.7.14 initializes
/// it first, so "function".
#[test]
fn class_name_is_not_initialized_yet() {
    check_bodies(&[(
        "class C { static { globalThis.out = typeof C; } } return out;",
        "undefined",
    )]);
}

/// Known defect (`#11-vm-upvalue-tdz-check`): a captured binding is read without the check.
/// ECMA-262 throws a ReferenceError.
#[test]
fn read_before_initialization() {
    check_bodies(&[(
        "{ class C { static { globalThis.out = '' + x; } } let x = 1; } return out;",
        "undefined",
    )]);
}
