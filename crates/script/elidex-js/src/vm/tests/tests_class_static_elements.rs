//! When a class's own name is initialized, and how its static elements run
//! (ECMA-262 §15.7.14 ClassDefinitionEvaluation steps 26-32): every element is
//! defined first, computed keys included, then the name is initialized, then
//! the static fields and blocks run in one walk in source order, each with the
//! class as `this`.

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_eval_result_root_gc::install_arm_gc;
use super::tests_scope_entry::{check_bodies, check_scripts};
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

const DESCRIPTOR: &str =
    "const desc = (o, k) => JSON.stringify(Object.getOwnPropertyDescriptor(o, k)); ";

fn assert_rejected(sources: &[&str]) {
    for source in sources {
        assert!(
            compile_script(source, CompileOptions::not_installed()).is_err(),
            "accepted: {source}"
        );
    }
}

fn assert_accepted(sources: &[&str]) {
    for source in sources {
        if let Err(e) = compile_script(source, CompileOptions::not_installed()) {
            panic!("{e}: {source}");
        }
    }
}

// ── The class's own name ───────────────────────────────────────────────

#[test]
fn static_elements_see_the_class_name() {
    let cases = [
        ("class C { static { C.x = 1; } } return C.x;", "1"),
        (
            "let t; class C { static { t = typeof C; } } return t;",
            "function",
        ),
        ("class C { static self = C; } return C.self === C;", "true"),
        (
            "class K { constructor(v) { this.v = v; } static RED = new K('red'); } return K.RED.v;",
            "red",
        ),
        (
            "const D = class C { static self = C; static make = () => new C(); }; \
             return D.self === D && D.make() instanceof D;",
            "true",
        ),
    ];
    check_bodies(&cases);
    let scripts: Vec<_> = cases
        .iter()
        .map(|(body, value)| (format!("'' + (() => {{ {body} }})()"), *value))
        .collect();
    check_scripts(&scripts);
    check_scripts(&[
        ("class C { static { C.x = 1; } } C.x;", "1"),
        (
            "class K { constructor(v) { this.v = v; } static RED = new K('red'); } K.RED.v;",
            "red",
        ),
    ]);
}

/// The class's own name inside the class is an immutable binding (ECMA-262
/// §15.7.14 step 3.a, CreateImmutableBinding with strict true), so a write
/// throws a TypeError; the binding a class declaration makes outside stays
/// mutable.
#[test]
fn the_inner_class_name_cannot_be_written() {
    check_bodies(&[
        (
            "const D = class C { static x = (C = 1); static y = C; }; return D.y;",
            "TypeError",
        ),
        (
            "let r; const D = class C { static { try { C = 1; } catch (e) { r = e instanceof TypeError; } } }; \
             return r + ':' + typeof D;",
            "true:function",
        ),
        ("class C {} C = 1; return C;", "1"),
    ]);
}

#[test]
fn heritage_and_keys_run_before_the_name_is_initialized() {
    check_bodies(
        &[
            "class C { static [C] = 1; }",
            "class C { [C]() {} }",
            "class C extends C {}",
        ]
        .map(|source| (source, "ReferenceError")),
    );
    // An outer binding of the same name is not what the class's own code sees.
    check_bodies(&[
        (
            "let C = 'outer'; return (class C { static [C] = 1; });",
            "ReferenceError",
        ),
        (
            "let C = Object; return (class C extends C {});",
            "ReferenceError",
        ),
        (
            "let f; const D = class C extends (f = () => C, Object) {}; return f() === D;",
            "true",
        ),
        (
            "let f; const D = class C { [(f = () => C, 'k')]() {} }; return f() === D;",
            "true",
        ),
    ]);
}

// ── `this`, order and abrupt completion ────────────────────────────────

#[test]
fn this_is_the_class() {
    check_bodies(&[
        ("class A { static y = this; } return A.y === A;", "true"),
        (
            "const k = 'key'; class A { static [k] = this; } return A.key === A;",
            "true",
        ),
        (
            "class A { static y = 1; static z = this.y; } return A.z;",
            "1",
        ),
        (
            "let seen; class C { static #x = (seen = this, 1); } return seen === C;",
            "true",
        ),
        (
            "class C { static f = () => this; } return C.f() === C;",
            "true",
        ),
        (
            "const D = class { static s = new this(); }; return D.s instanceof D;",
            "true",
        ),
        (
            "class C { static x = new.target; } return C.x;",
            "undefined",
        ),
    ]);
    check_scripts(&[("class C { static x = new.target; } '' + C.x;", "undefined")]);
}

#[test]
fn elements_are_defined_then_run_in_source_order() {
    check_bodies(&[
        (
            "const r = []; const log = v => r.push(v); \
             class C { static a = log(1); static { log(2); } static b = log(3); } return r.join();",
            "1,2,3",
        ),
        (
            "const r = []; const log = v => r.push(v); const k = v => (log(v), v); \
             class C { static [k('a')] = log(1); [k('b')] = 0; static [k('c')]() {} \
               static { log(2); } } return r.join();",
            "a,b,c,1,2",
        ),
        (
            "class C { static a = C.m(); static m() { return 7; } } return C.a;",
            "7",
        ),
        (
            "const r = []; try { class C { static a = r.push(1); static b = missing; \
               static c = r.push(3); } } catch (e) { r.push(e.name); } return r.join();",
            "1,ReferenceError",
        ),
    ]);
}

#[test]
fn a_key_is_converted_once_when_its_element_is_defined() {
    check_bodies(&[
        (
            "let n = 0; const key = { toString() { n++; return 'k'; } }; \
             class C { static [key] = 5; } return n + ':' + C.k;",
            "1:5",
        ),
        (
            "let n = 0; const key = { toString() { n++; return 'k'; } }; \
             class C { [key] = 5; } return n;",
            "1",
        ),
        (
            "const s = Symbol(); class C { static [s] = 5; } return C[s];",
            "5",
        ),
        (
            "class C { static [{ toString() { throw new RangeError(); } }] = 1; }",
            "RangeError",
        ),
    ]);
    // The key waits in a local while the rest of the class is evaluated.
    check_bodies(&[
        (
            "function* g() { class C { static [yield 1] = 2; static [yield 2] = 3; } \
               return C.p + ',' + C.q; } \
             const it = g(); it.next(); it.next('p'); return it.next('q').value;",
            "2,3",
        ),
        (
            "const r = []; for (const k of ['a', 'b']) { \
               const D = class { static [k] = k + k; }; r.push(D[k]); } return r.join();",
            "aa,bb",
        ),
    ]);
}

// ── Defining a field ───────────────────────────────────────────────────

#[test]
fn a_static_field_is_defined_not_assigned() {
    check_bodies(&[
        (
            "let hit = 0; class P { static set x(v) { hit = 1; } } class C extends P { static x = 1; } \
             return hit + ':' + C.x + ':' + Object.keys(C).join();",
            "0:1:x",
        ),
        (
            "class C { static a = Object.freeze(this); static b = 1; }",
            "TypeError",
        ),
        (
            "class C { static { Object.preventExtensions(this); } static b; }",
            "TypeError",
        ),
        (
            "class C { static x; static 'two words' = 1; static 3 = 2; } \
             return ('x' in C) + ':' + C.x + ':' + C['two words'] + ':' + C[3];",
            "true:undefined:1:2",
        ),
    ]);
}

/// A static private field is added with PrivateFieldAdd (ECMA-262 §7.3.27),
/// which does not depend on the class being extensible.
#[test]
fn a_static_private_field_does_not_depend_on_extensibility() {
    check_bodies(&[(
        "let n = 0; class C { static { Object.freeze(this); } static #x = 1; static { n = 1; } } return n;",
        "1",
    ),
    // Without an initializer: the class value under the definition stays.
    (
        "class C { static #x; static #y = 2; static z = 3; } return typeof C + ':' + C.z;",
        "function:3",
    ),
    (
        "let n = 0; class C { static { Object.freeze(this); } static #x; static { n = 1; } } return n;",
        "1",
    )]);
}

/// A private name is not a property key, so a private element is not checked
/// against the class's own properties (`prototype` is not configurable).
#[test]
fn a_static_private_element_is_not_checked_against_public_properties() {
    check_bodies(&[
        (
            "class C { static get #prototype() { return 1; } static x = 2; } return C.x;",
            "2",
        ),
        (
            "class C { static set #prototype(v) {} static x = 2; } return C.x;",
            "2",
        ),
        (
            "class C { static #prototype() {} static x = 2; } return C.x;",
            "2",
        ),
        (
            "class C { static #prototype = 1; static x = 2; } return C.x;",
            "2",
        ),
        // A public accessor of that name is.
        (
            "try { class C { static get ['prototype']() {} } } catch (e) { return e.name; }",
            "TypeError",
        ),
    ]);
}

/// ECMA-262 §15.7.1: a field whose PropName is "constructor" is a Syntax
/// Error, static or not.  A computed key has no PropName.
#[test]
fn a_field_named_constructor_is_an_early_error() {
    assert_rejected(&[
        "class C { static constructor = 1; }",
        "class C { constructor = 1; }",
        "class C { 'constructor'; }",
        "class C { static 'constructor'; }",
    ]);
    assert_accepted(&[
        "class C { static ['constructor'] = 1; }",
        "class C { ['constructor'] = 1; constructor() {} }",
    ]);
}

#[test]
fn an_anonymous_function_is_named_after_its_field() {
    let named = |name: &str| {
        format!("{{\"value\":\"{name}\",\"writable\":false,\"enumerable\":false,\"configurable\":true}}")
    };
    check_bodies(
        &[
            (
                "class C { static f = () => {}; } return desc(C.f, 'name');",
                "f",
            ),
            (
                "class C { static f = (function () {}); } return desc(C.f, 'name');",
                "f",
            ),
            (
                "class C { static c = class {}; } return desc(C.c, 'name');",
                "c",
            ),
            (
                "const s = Symbol('desc'); class C { static [s] = function () {}; } \
                 return desc(C[s], 'name');",
                "[desc]",
            ),
            (
                "const s = Symbol(); class C { static [s] = function () {}; } \
                 return desc(C[s], 'name');",
                "",
            ),
        ]
        .map(|(body, name)| (format!("{DESCRIPTOR}{body}"), named(name))),
    );
    check_bodies(&[
        (
            "let seen; class C { static f = class { static { seen = this.name; } }; } return seen;",
            "f",
        ),
        (
            "let seen; class C { static #x = class { static { seen = this.name; } }; } return seen;",
            "#x",
        ),
        (
            "class C { static f = class { static { delete this.name; } }; } \
             return Object.getOwnPropertyDescriptor(C.f, 'name');",
            "undefined",
        ),
        (
            "class C { static f = class { static name() { return 'method'; } }; } return C.f.name();",
            "method",
        ),
        (
            "class C { static f = class { static name = 'field'; }; } return C.f.name;",
            "field",
        ),
        // Not an anonymous function definition, so the field does not name it
        // and it keeps the empty name from creation (ECMA-262 §15.3.4 steps 1
        // and 6).
        (
            "class C { static f = (0, () => {}); } return String(C.f.name === '');",
            "true",
        ),
    ]);
}

// ── Early errors and the initializer's context ─────────────────────────

#[test]
fn arguments_in_an_initializer_is_an_early_error() {
    assert_rejected(&[
        "class C { static x = arguments; }",
        "class C { x = arguments; }",
        "class C { static #x = arguments; }",
        "class C { #x = arguments; }",
        "class C { static x = () => arguments; }",
        "function f() { class C { x = () => [arguments]; } }",
        "class C { x = class { [arguments]() {} }; }",
    ]);
    assert_accepted(&[
        "class C { x = function () { return arguments; }; }",
        "class C { static x = { m() { return arguments; } }; }",
        "function f() { class C { static [arguments[0]] = 1; } }",
        "function f() { class C { [arguments[0]] = 1; } }",
    ]);
    check_bodies(&[(
        "class C { static x = function () { return arguments.length; }; } return C.x(1, 2);",
        "2",
    )]);
}

#[test]
fn super_call_in_an_initializer_is_an_early_error() {
    assert_rejected(&[
        "class P {} class D extends P { constructor() { super(); class C { static x = super(); } } }",
        "class P {} class D extends P { x = super(); }",
        "class P {} class D extends P { constructor() { super(); class C { x = () => super(); } } }",
    ]);
    assert_accepted(&[
        "class C { static x = super.y; y = () => super.z; }",
        "class C { x = new.target; static y = () => new.target; }",
    ]);
}

/// VM-defined: the initializer is not a generator or an async function, so
/// evaluating `yield` or `await` directly in it throws a TypeError, although
/// the grammar passes both parameters on (`FieldDefinition[?Yield, ?Await]`).
#[test]
fn yield_and_await_directly_in_an_initializer_throw() {
    check_bodies(&[
        (
            "function* g() { try { class C { static x = yield; } } catch (e) { return e.name; } } \
             const step = g().next(); return step.done + ':' + step.value;",
            "true:TypeError",
        ),
        (
            "function* g() { try { class C { static x = yield* [1]; } } catch (e) { return e.name; } } \
             const step = g().next(); return step.done + ':' + step.value;",
            "true:TypeError",
        ),
    ]);
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.out = ''; (async () => { \
           try { class C { static x = await 1; } } catch (e) { out = e.name; } })();",
    )
    .unwrap();
    let out = vm.eval("out;").unwrap();
    let JsValue::String(id) = out else {
        panic!("{out:?}");
    };
    assert_eq!(vm.get_string(id), "TypeError");
    check_bodies(&[(
        "class C { static x = async () => await 1; static y = function* () { yield 2; }; } \
         return typeof C.x().then + ':' + C.y().next().value;",
        "function:2",
    )]);
}

// ── The prototype object ───────────────────────────────────────────────

#[test]
fn a_class_has_one_prototype_with_the_specified_attributes() {
    for class in [
        "class C {}",
        "class C { constructor() {} }",
        "class C extends Object {}",
    ] {
        check_bodies(
            &[
                (
                    "const d = Object.getOwnPropertyDescriptor(C, 'prototype'); \
                     return [d.writable, d.enumerable, d.configurable].join();",
                    "false,false,false",
                ),
                (
                    "const d = Object.getOwnPropertyDescriptor(C.prototype, 'constructor'); \
                     return [d.value === C, d.writable, d.enumerable, d.configurable].join();",
                    "true,true,false,true",
                ),
                (
                    "const r = []; for (const k in new C()) r.push(k); return r.length;",
                    "0",
                ),
                ("C.prototype = {}; return 'assigned';", "TypeError"),
            ]
            .map(|(body, value)| (format!("{class} {body}"), value)),
        );
    }
    check_bodies(&[(
        "function F() {} const p = {}; F.prototype = p; return F.prototype === p;",
        "true",
    )]);
}

#[test]
fn heritage_sets_both_prototype_links() {
    check_bodies(&[
        (
            "class P {} class C extends P {} const of = Object.getPrototypeOf; \
             return (of(C) === P) + ':' + (of(C.prototype) === P.prototype);",
            "true:true",
        ),
        (
            "class C extends null {} const of = Object.getPrototypeOf; \
             return (of(C) === of(function () {})) + ':' + of(C.prototype);",
            "true:null",
        ),
        (
            "const none = null; class C extends none {} const of = Object.getPrototypeOf; \
             return (of(C) === of(function () {})) + ':' + of(C.prototype);",
            "true:null",
        ),
    ]);
}

#[test]
fn a_computed_static_element_cannot_replace_the_prototype() {
    check_bodies(
        &[
            "static [k]() {}",
            "static get [k]() { return 1; }",
            "static set [k](v) {}",
            "static [k] = 1;",
            "static [k];",
        ]
        .map(|member| {
            (
                format!("const k = 'prototype'; class C {{ {member} }} return 'defined';"),
                "TypeError",
            )
        }),
    );
    check_bodies(&[(
        "const k = 'a'; class C { static get [k]() { return this.v; } static set [k](v) { this.v = v; } } \
         C.a = 3; const d = Object.getOwnPropertyDescriptor(C, 'a'); \
         return C.a + ':' + d.enumerable + ':' + d.configurable;",
        "3:false:true",
    )]);
}

// ── Shared machinery ───────────────────────────────────────────────────

/// A definition on the global object that is refused leaves the name alone.
#[test]
fn a_refused_global_definition_is_not_visible() {
    check_scripts(&[(
        "Object.preventExtensions(globalThis); let r; \
         try { Object.defineProperty(globalThis, 'q', { value: 1 }); r = 'defined'; } \
         catch (e) { r = e.name; } r + ':' + typeof q;",
        "TypeError:undefined",
    )]);
}

#[test]
fn the_key_and_the_class_survive_a_collection_in_an_initializer() {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let out = vm
        .eval(
            "const junk = () => { __armGc(); const a = []; \
               for (let i = 0; i < 64; i++) a.push({ i }); return a.length; }; \
             const D = class { static [Symbol('k' + 1)] = junk(); static ['p' + 1] = junk(); \
               static [(junk(), 'q' + 1)] = () => {}; static last = junk(); }; \
             [D.p1, D.last, D.q1.name, Object.getOwnPropertySymbols(D).length].join();",
        )
        .unwrap();
    let JsValue::String(id) = out else {
        panic!("{out:?}");
    };
    assert_eq!(vm.get_string(id), "64,64,q1,1");
}

/// A function has room for 65,535 locals; one more is an error, whether a
/// declaration or a temporary of the compiler takes it.
#[test]
fn a_function_with_too_many_locals_is_rejected() {
    let names = |range: std::ops::Range<u32>| {
        let names: Vec<String> = range.map(|i| format!("a{i}")).collect();
        format!("let {};", names.join(","))
    };
    let full = format!("{}{}", names(0..40_000), names(40_000..65_535));
    assert_accepted(&[&format!("{{ {full} }}")]);
    for one_more in [
        "let b;",
        "for (a0 of []) {}",
        "(class { static [0]; });",
        "(class extends Object {});",
    ] {
        let source = format!("{{ {full}{one_more} }}");
        let error = compile_script(&source, CompileOptions::not_installed())
            .map(|_| ())
            .expect_err(one_more);
        assert!(error.message.contains("local"), "{error}: {one_more}");
    }
}
