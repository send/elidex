//! Function declarations at the top of a function body and of a block, and the
//! scopes inside a computed class key.

use super::{check_bodies, check_declarations, check_settled};
use crate::bytecode::compiled::{CompiledFunction, Constant};
use crate::bytecode::opcode::Op;
use crate::compiler::compile_script;

#[test]
fn function_declarations_in_a_block() {
    check_declarations(&[
        "{ BODY }",
        "{ { BODY } }",
        "if (true) { BODY }",
        "for (let i = 0; i < 1; i++) { BODY }",
        "while (true) { BODY break; }",
    ]);
    check_bodies(&[
        (
            "if (true) { function foo() { return 1; } return foo(); }",
            "1",
        ),
        // Two functions of one block call each other.
        (
            "{ return even(4); function even(n) { return n === 0 || odd(n - 1); } \
               function odd(n) { return n !== 0 && even(n - 1); } }",
            "true",
        ),
    ]);
}

#[test]
fn function_declarations_in_an_arrow_body() {
    check_declarations(&["(() => { BODY })();", "(() => { { BODY } })();"]);
    check_bodies(&[
        (
            "return (() => { function foo() { return 1; } return foo(); })();",
            "1",
        ),
        (
            "return (() => { return typeof foo; function foo() {} })();",
            "function",
        ),
        (
            "return (() => { async function foo() {} return typeof foo; })();",
            "function",
        ),
        (
            "return (() => { { function foo() { return 1; } return foo(); } })();",
            "1",
        ),
        (
            "return ((p) => { return g(); function g() { return p; } })('p');",
            "p",
        ),
        (
            "return ((g) => { return typeof g; function g() {} })(1);",
            "function",
        ),
        (
            "return [1, 2].map((v) => { return g(v); function g(n) { return n * 2; } }).join();",
            "2,4",
        ),
    ]);
    check_settled(&[(
        "(async () => { return g(); function g() { return 'g'; } })() \
           .then((v) => { globalThis.out = v; });",
        "g",
    )]);
}

/// These were right before arrows and blocks initialized their functions.
#[test]
fn function_declarations_in_an_ordinary_function() {
    check_bodies(&[
        (
            "function f() { function foo() { return 1; } return foo(); } return f();",
            "1",
        ),
        (
            "return { m() { function foo() { return 1; } return foo(); } }.m();",
            "1",
        ),
        (
            "class C { constructor() { function foo() { return 1; } this.x = foo(); } } \
             return new C().x;",
            "1",
        ),
    ]);
}

/// Known defect (`#11-vm-per-iteration-loop-environment`): both closures read the function of
/// the last iteration.  ECMA-262 makes one per iteration, so "false".
#[test]
fn function_declared_in_a_loop() {
    check_bodies(&[(
        "const r = []; for (let i = 0; i < 2; i++) { function g() { return i; } r.push(() => g); } \
         return r[0]() === r[1]();",
        "true",
    )]);
}

fn first_function(code: &CompiledFunction) -> &CompiledFunction {
    code.constants
        .iter()
        .find_map(|constant| match constant {
            Constant::Function(function) => Some(&**function),
            _ => None,
        })
        .expect("a nested function")
}

/// `op slot` followed by `Pop`.
fn set_and_pop(slot: u8) -> [u8; 4] {
    [Op::SetLocal as u8, slot, 0, Op::Pop as u8]
}

#[test]
fn entry_bytecode_of_scripts_and_functions() {
    let undefined = [Op::PushUndefined as u8];
    let closure = [Op::Closure as u8, 0, 0];

    let script = compile_script("function g() {}").unwrap();
    let expected = [
        &undefined[..],
        &set_and_pop(0),
        &closure,
        &set_and_pop(0),
        &[Op::ReturnUndefined as u8],
    ]
    .concat();
    assert_eq!(script.top_level.bytecode, expected);

    // Slots: the parameter, `arguments`, `v`, `g`.
    let script = compile_script("function f(a) { var v; return g(); function g() {} }").unwrap();
    let expected = [
        &undefined[..],
        &set_and_pop(2),
        &undefined,
        &set_and_pop(3),
        &closure,
        &set_and_pop(3),
        &[Op::GetLocal as u8, 3, 0],
    ]
    .concat();
    let function = first_function(&script.top_level);
    assert!(
        function.bytecode.starts_with(&expected),
        "{:?} does not start with {expected:?}",
        function.bytecode
    );
}

#[test]
fn bytecode_of_an_expression_bodied_arrow() {
    let script = compile_script("(a) => a;").unwrap();
    assert_eq!(
        first_function(&script.top_level).bytecode,
        [Op::GetLocal as u8, 0, 0, Op::Return as u8]
    );
}

/// The scopes inside a computed key (ECMA-262 §15.7.14 evaluates it in the class scope).
#[test]
fn functions_in_a_computed_class_key() {
    check_bodies(&[
        (
            "class C { [(() => 'k')()]() { return 'm'; } } return new C().k();",
            "m",
        ),
        (
            "class C { get [(function () { return 'k'; })()]() { return 'm'; } } return new C().k;",
            "m",
        ),
        ("class C { static [(() => 'k')()] = 'v'; } return C.k;", "v"),
        (
            "class C { static [(() => 'k')()]; } return 'k' in C;",
            "true",
        ),
        (
            "function f() { class C { [arguments[0]]() { return 'm'; } } return new C().k(); } \
             return f('k');",
            "m",
        ),
    ]);
}

#[test]
fn static_block_in_a_computed_class_key() {
    let mut cases = Vec::new();
    for statement in [
        "try {} finally {}",
        "{ let x = 1; }",
        "for (let i = 0; i < 1; i++) {}",
        "switch (0) { case 0: let x = 1; }",
    ] {
        let key = format!("(class {{ static {{ {statement} }} }}, 'k')");
        cases.push((
            format!("class C {{ [{key}]() {{ return 'v'; }} }} return new C().k();"),
            "v",
        ));
        cases.push((
            format!("class C {{ static [{key}] = 'v'; }} return C.k;"),
            "v",
        ));
    }
    check_bodies(&cases);
}

#[test]
fn arguments_in_a_computed_key_inside_a_static_block() {
    let got = super::outcome("class C { static { class D { [arguments[0]]() {} } } }");
    assert!(
        got.contains("'arguments' is not allowed in class static blocks"),
        "{got}"
    );
}
