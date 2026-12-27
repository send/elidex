//! `arguments` in formal parameters.
//!
//! ECMA-262 §10.2.11 FunctionDeclarationInstantiation makes the arguments
//! object at step 22 and binds the formal parameters at steps 24-28, so a
//! default, a computed key and a closure made there can all read it.
//! Each cell leaves a string in `out`; all cells of a test are compared
//! before it fails.

use super::super::value::{JsValue, NativeContext, VmError};
use super::super::Vm;
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

fn collect(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm.collect_garbage();
    Ok(JsValue::Undefined)
}

/// Collect again at the next allocation, wherever the VM makes it.
fn arm(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm.force_gc_before_next_alloc = true;
    Ok(JsValue::Undefined)
}

/// The number of frames that own a list of arguments.
fn owners(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    let owning = ctx
        .vm
        .frames
        .iter()
        .filter(|f| f.actual_args.is_some())
        .count();
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(owning as f64))
}

/// Evaluate `source` with the natives `gc`, `arm` and `owners`, drain microtasks, and
/// read the global `out`.
fn run(source: &str) -> String {
    let mut vm = Vm::new();
    for (name, native) in [
        ("gc", collect as _),
        ("arm", arm as _),
        ("owners", owners as _),
    ] {
        let function = vm.inner.create_native_function(name, native);
        vm.set_global(name, JsValue::Object(function));
    }
    if let Err(error) = vm.eval(source) {
        return format!("{error:?}");
    }
    match vm.get_global("out") {
        Some(JsValue::String(id)) => vm.get_string(id),
        other => format!("{other:?}"),
    }
}

/// `(source, expected out)`.
fn check(cells: &[(&str, &str)]) {
    let mut wrong = Vec::new();
    for &(source, expected) in cells {
        let actual = run(source);
        if actual != expected {
            wrong.push(format!(
                "{source}\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} cells:\n{}",
        wrong.len(),
        cells.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_default_reads_an_element() {
    check(&[
        (
            "function f(a, b = arguments[0]) { return b } var out = String(f(1));",
            "1",
        ),
        (
            "function f(a, b = arguments[0]) { return b } var out = String(f(1, undefined));",
            "1",
        ),
        (
            "var runs = 0; function f(a, b = (runs++, arguments[0])) { return b }
             var out = [f(1, 2), runs].join();",
            "2,0",
        ),
    ]);
}

#[test]
fn a_default_reads_the_length() {
    check(&[(
        "function f(x, y, z, b = arguments.length) { return b }
         var out = [f(), f(7), f(7, 8, 9)].join();",
        "0,1,3",
    )]);
}

#[test]
fn an_arrow_in_a_default_reads_the_same_object() {
    check(&[
        (
            "function f(a, b = (() => arguments)()) { return b === arguments }
             var out = String(f(1));",
            "true",
        ),
        (
            "function f(a, b = () => arguments) { return b() === arguments }
             var out = String(f(1));",
            "true",
        ),
    ]);
}

#[test]
fn a_destructured_parameter_reads_arguments() {
    check(&[
        (
            "function f({ x = arguments.length }) { return x } var out = String(f({}, 1));",
            "2",
        ),
        (
            "function f([x = arguments[0]]) { return x }
             var given = []; var out = String(f(given) === given);",
            "true",
        ),
        (
            "function f({ [arguments[1]]: x }) { return x }
             var out = String(f({k: 'v'}, 'k'));",
            "v",
        ),
    ]);
}

#[test]
fn a_rest_parameter_takes_nothing_from_arguments() {
    check(&[(
        "function f(a = arguments.length, ...r) { return [a, arguments.length, r.join('/')] }
         var out = [f(), f(undefined, 2, 3)].join(';');",
        "0,0,;3,3,2/3",
    )]);
}

#[test]
fn every_kind_of_function_has_arguments_in_its_defaults() {
    check(&[
        (
            "var f = function (a, b = arguments[0]) { return b }; var out = String(f(1));",
            "1",
        ),
        (
            "var o = { m(a, b = arguments[0]) { return b } }; var out = String(o.m(2));",
            "2",
        ),
        (
            "class C { static m(a, b = arguments[0]) { return b } } var out = String(C.m(3));",
            "3",
        ),
        (
            "var o = { set p(v = arguments.length) { this.r = v } };
             o.p = undefined; var out = String(o.r);",
            "1",
        ),
        (
            "function* g(a, b = arguments[0]) { yield b } var out = String(g(4).next().value);",
            "4",
        ),
        (
            "var out = 'unset';
             async function f(a, b = arguments[0]) { return b }
             f(5).then(v => out = String(v), e => out = 'rejected ' + e.message);",
            "5",
        ),
        // The default itself leaves the value: `async function*` has no
        // generator object yet (`#11-vm-async-generators`).
        (
            "var out = 'unset'; async function* g(a, b = (out = String(arguments[0]))) {} g(6);",
            "6",
        ),
        (
            "class C { constructor(a, b = arguments[0]) { this.r = b } }
             var out = String(new C(7).r);",
            "7",
        ),
        (
            "class B { constructor(x) { this.x = x } }
             class D extends B { constructor(a, b = arguments[0]) { super(b) } }
             var out = String(new D(8).x);",
            "8",
        ),
        (
            "class C { y = 1; constructor(a, b = arguments[0]) { this.r = b + this.y } }
             var out = String(new C(9).r);",
            "10",
        ),
    ]);
}

#[test]
fn the_arguments_object_is_unmapped() {
    check(&[
        (
            "function f(a, b = (a = 9)) { return [a, arguments[0]] } var out = f(1).join();",
            "9,1",
        ),
        (
            "function f(a, b = (arguments[0] = 9)) { return [a, b] } var out = f(1).join();",
            "1,9",
        ),
        (
            "function f(a, b = (arguments[0] = 7)) { return arguments[0] }
             var out = String(f(1));",
            "7",
        ),
    ]);
}

#[test]
fn a_default_that_throws() {
    check(&[
        (
            "function boom() { throw 'boom' }
             function f(a, b = boom()) { return arguments.length }
             var out; try { f(1) } catch (e) { out = e } out += ',' + f(1, 2);",
            "boom,2",
        ),
        (
            "function boom(v) { throw 'boom ' + v }
             function f(a, b = boom(arguments[0])) { return arguments.length }
             var out; try { f(1) } catch (e) { out = e } out += ',' + f(1, 2);",
            "boom 1,2",
        ),
    ]);
}

#[test]
fn an_arrow_default_reads_the_enclosing_arguments() {
    check(&[
        (
            "function o() { return ((x = arguments[0]) => x)() } var out = String(o(1));",
            "1",
        ),
        (
            "function o(a, b = ((x = arguments[0]) => x)()) { return b }
             var out = String(o(2));",
            "2",
        ),
    ]);
}

/// `arguments` as a binding name is refused in all code, until
/// `#11-vm-legacy-identifier-forms` (§13.1.1 refuses it in strict code), so no
/// accepted program reaches steps 17 and 18.
#[test]
fn a_binding_named_arguments_is_refused() {
    let reason = |context| format!("Cannot use 'eval' or 'arguments' as {context} in strict mode");
    for (source, context) in [
        ("function f(arguments) {}", "a binding name"),
        ("function f() { var arguments }", "a binding name"),
        (
            "function f() { function arguments() {} }",
            "a function name",
        ),
    ] {
        let messages: Vec<String> = crate::parse_script(source)
            .errors
            .into_iter()
            .map(|error| error.message)
            .collect();
        assert_eq!(messages, [reason(context)], "{source}");
    }
}

#[test]
fn the_arguments_object_survives_collections() {
    check(&[
        (
            "function f(a, b = (arguments[0] = {tag: 'd'}, gc(), arguments[0].tag)) { return b }
             var out = f(0);",
            "d",
        ),
        (
            "function f(a, b = (arm(), {}, arguments[0].tag)) { return b }
             var out = f({tag: 'a'});",
            "a",
        ),
        (
            "var kept; function f(a, b = (kept = () => arguments)) {}
             f({tag: 'k'}); gc(); var out = kept()[0].tag;",
            "k",
        ),
        (
            "function* g(a, b = arguments[0]) { yield 1; yield arguments[0].tag + b.tag }
             var it = g({tag: 'x'}); gc(); it.next(); gc(); var out = it.next().value;",
            "xx",
        ),
    ]);
}

#[test]
fn create_arguments_precedes_the_parameter_prologue() {
    let script = compile_script(
        "(function (a, b = arguments[0]) {})",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let text = disassemble_script(&script);
    let listing = text.rsplit("---\n").next().unwrap_or_default();
    let ops: Vec<&str> = listing
        .lines()
        .filter_map(|line| line.trim().split_once(": ")?.1.split(' ').next())
        .collect();
    let at = |name| ops.iter().position(|op| *op == name);
    let (create, prologue) = (at("CreateArguments"), at("GetLocal"));
    assert!(create.is_some() && create < prologue, "{ops:?}");
}

/// §10.2.2 [[Construct]] step 6.b defines the fields before step 8 makes the
/// `arguments` object.  Script cannot see the exchange, so the object is made
/// first and no frame owns the list while script runs.
#[test]
fn a_base_constructor_makes_arguments_before_its_fields() {
    let script = compile_script(
        "class C { x = 1; constructor(a = 2) { var v; arguments } }",
        CompileOptions::not_installed(),
    )
    .unwrap();
    let text = disassemble_script(&script);
    let listing = text
        .split("---\n")
        .find(|section| section.contains("CreateArguments"))
        .unwrap_or_default();
    let ops: Vec<&str> = listing
        .lines()
        .filter_map(|line| line.trim().split_once(": ")?.1.split(' ').next())
        .collect();
    let at = |name| ops.iter().position(|op| *op == name);
    let (create, fields, read) = (
        at("CreateArguments"),
        at("InitializeFields"),
        at("GetLocal"),
    );
    assert!(
        create.is_some() && create < fields && fields < read,
        "{ops:?}"
    );
}

#[test]
fn no_frame_owns_a_list_of_arguments() {
    check(&[
        (
            "class C { x = owners(); constructor() { arguments } }
             var out = String(new C(1).x);",
            "0",
        ),
        (
            "class B { y = owners(); constructor() { arguments } }
             class A { x = new B(1); constructor() { arguments } }
             var out = String(new A(1).x.y);",
            "0",
        ),
        (
            "class C { x = owners(); constructor() { arguments } }
             class D extends C { y = owners(); constructor() { super(1); arguments } }
             var d = new D(1); var out = [d.x, d.y].join();",
            "0,0",
        ),
        (
            "function f(a = owners()) { arguments; return a } var out = String(f());",
            "0",
        ),
        (
            "function* g() { arguments; yield owners() } var out = String(g(1).next().value);",
            "0",
        ),
        (
            "var out; async function h() { arguments; out = String(owners()) } h(1);",
            "0",
        ),
    ]);
}

#[test]
fn the_values_of_a_base_constructor_with_fields() {
    check(&[(
        "class C { a = 1; b = this.a + 1;
             constructor(p, q = arguments.length, ...r) {
                 var v;
                 this.out = [arguments.length, arguments[0], q, r.length, v, this.b].join()
             } }
         var out = new C(7, undefined, 8, 9).out;",
        "4,7,4,2,,2",
    )]);
}

#[test]
fn a_field_initializer_runs_before_a_default() {
    check(&[(
        "var log = [];
         function fail() { throw 5 }
         class C { x = (log.push('field'), fail()); constructor(a = log.push('default')) { arguments } }
         var out;
         try { new C() } catch (e) { out = [e, log].join() }",
        "5,field",
    )]);
}
