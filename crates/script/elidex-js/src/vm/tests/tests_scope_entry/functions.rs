//! Function declarations at the top of a function body and of a block, and the
//! scopes inside a computed class key.

use super::{check_bodies, check_declarations, check_scripts, check_settled};
use crate::bytecode::compiled::{CompiledFunction, Constant};
use crate::bytecode::opcode::Op;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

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

/// Directly in a function, a script or a static block, the last declaration of a name wins
/// (ECMA-262 §10.2.11 step 14, §16.1.7 step 8).
#[test]
fn functions_of_one_name() {
    let twice = "function f() { return 1; } function f() { return 2; }";
    check_bodies(&[
        (format!("return f(); {twice}"), "2"),
        (format!("return (() => {{ return f(); {twice} }})();"), "2"),
        (
            format!("return (function (f) {{ return f(); {twice} }})(0);"),
            "2",
        ),
        (
            format!("return (function f() {{ return f(); {twice} }})();"),
            "2",
        ),
        (format!("var f; return f(); {twice}"), "2"),
        (
            format!("class C {{ static {{ globalThis.out = f(); {twice} }} }} return out;"),
            "2",
        ),
        (
            "return f().next().value; function f() {} function* f() { yield 'y'; }".to_owned(),
            "y",
        ),
    ]);
    check_scripts(&[(format!("{twice} f();"), "2")]);
    for rejected in [
        format!("{{ {twice} }}"),
        format!("function g() {{ if (g) {{ {twice} }} }}"),
        format!("switch (0) {{ case 0: {twice} }}"),
    ] {
        let got = super::outcome(&rejected);
        assert!(got.contains("Duplicate binding 'f'"), "{rejected}: {got}");
    }
}

/// Only the declaration that wins makes a closure, whatever bound the name first.
#[test]
fn functions_of_one_name_make_one_closure() {
    for params in ["", "f"] {
        let source = format!("function g({params}) {{ function f() {{}} function f() {{}} }}");
        let script = compile_script(&source, CompileOptions::not_installed()).unwrap();
        let functions = first_function(&script.top_level).constants.iter();
        let functions = functions.filter(|constant| matches!(constant, Constant::Function(_)));
        assert_eq!(functions.count(), 1, "{source}");
    }
}

/// The operands of a long chain have their scopes, however deep they are in the tree.
#[test]
fn functions_in_a_chain_deeper_than_the_limit() {
    let body = || {
        check_scripts(&[
            (
                format!("(class {{ static {{}} }}, 0){};", "+1".repeat(1100)),
                "1100",
            ),
            (format!("(() => 2)(){};", "+1".repeat(1100)), "1102"),
            (format!("(() => 0)(){};", "||(() => 0)()".repeat(1100)), "0"),
        ]);
    };
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}

/// Each iteration enters the block again and makes a new function for `g`.
#[test]
fn function_declared_in_a_loop() {
    check_bodies(&[(
        "const r = []; for (let i = 0; i < 2; i++) { function g() { return i; } r.push(() => g); } \
         return r[0]() === r[1]();",
        "false",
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
    let closure = [Op::Closure as u8, 0, 0, 0, 0];

    let script = compile_script("function g() {}", CompileOptions::not_installed()).unwrap();
    let expected = [
        &closure[..],
        &[Op::GlobalDeclarationInstantiation as u8, 1, 0, 0, 0],
        &[Op::ReturnUndefined as u8],
    ]
    .concat();
    assert_eq!(script.top_level.bytecode, expected);

    // Slots: the parameter, `arguments`, `v`, `g`.
    let script = compile_script(
        "function f(a) { var v; return g(); function g() {} }",
        CompileOptions::not_installed(),
    )
    .unwrap();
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
fn source_map_of_the_declaration_ops() {
    let script = compile_script(
        "0;\nfunction undefined(){}",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let top = &script.top_level;
    assert_eq!(top.bytecode[0], Op::Closure as u8);
    assert_eq!(top.bytecode[5], Op::GlobalDeclarationInstantiation as u8);
    let line = |function: &CompiledFunction, pc| {
        let span = function.source_map.lookup(pc).expect("a span");
        script.location(span.start).line
    };
    assert_eq!(line(top, 0), 2);
    assert_eq!(line(top, 5), 1);

    // With lexical declarations only, the op is the first one.
    let lexical = compile_script("0;\nlet a = 1;", CompileOptions::not_installed()).unwrap();
    assert!(lexical.top_level.source_map.lookup(0).is_some());

    let script = compile_script(
        "function f() {\n0;\nfunction g() {} }",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let function = first_function(&script.top_level);
    // The slot of `g` is filled with undefined before the closure is made.
    let closure = function
        .bytecode
        .iter()
        .position(|&byte| byte == Op::Closure as u8)
        .expect("a closure");
    let span = function
        .source_map
        .lookup(u32::try_from(closure).unwrap())
        .expect("a span");
    assert_eq!(script.location(span.start).line, 3);
}

#[test]
fn bytecode_of_an_expression_bodied_arrow() {
    let script = compile_script("(a) => a;", CompileOptions::not_installed()).unwrap();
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

#[test]
fn scope_lookup_across_siblings_and_capture_chains() {
    check_scripts(&[
        ("function f(x){var x; {var x; {let x=42;}} return x;} f(7);","7"),
        ("let a,b; {let x=1; a=()=>()=>()=>x;} {let x=2; b=()=>()=>()=>x;} a()()()*10+b()()();","12"),
        ("function f(x){class C { static { let y=2; globalThis.read=()=>x+y; } m(){return C;} } return new C().m()===C ? read() : 0;} f(40);","42"),
    ]);
}
