//! Tests of the code of a module.
//!
//! These check the declarations and the instructions.  What the code does when it
//! runs is tested in `vm/module/`.

use std::fmt::Write as _;

use super::{compile_module, CompileErrorKind, CompileStep};
use crate::bytecode::compiled::{CompiledFunction, CompiledScript, Constant, FunctionName};
use crate::bytecode::module::{
    CompiledModule, ImportEntry, ImportName, IndirectExport, LocalExport, ModuleDeclarations,
    NameId, SlotKind,
};
use crate::bytecode::opcode::Op;
use crate::error::MAX_NESTING_DEPTH;
use crate::vm::value::VmErrorKind;
use crate::vm::Vm;

/// The compiler recurses once for each level of a pattern.
fn on_a_large_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}

fn module(source: &str) -> CompiledModule {
    compile_module(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn declarations(source: &str) -> ModuleDeclarations {
    module(source).declarations
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn name(d: &ModuleDeclarations, id: NameId) -> String {
    text(&d.names[id as usize])
}

fn slots(d: &ModuleDeclarations) -> Vec<(String, SlotKind)> {
    d.slots
        .iter()
        .map(|slot| (name(d, slot.name), slot.kind))
        .collect()
}

fn slot_list(entries: &[(&str, SlotKind)]) -> Vec<(String, SlotKind)> {
    entries
        .iter()
        .map(|&(name, kind)| (name.to_string(), kind))
        .collect()
}

/// The export name and the slot of each local export.
fn locals(d: &ModuleDeclarations) -> Vec<(String, u16)> {
    d.local_exports
        .iter()
        .map(|&LocalExport { slot, export_name }| (name(d, export_name), slot))
        .collect()
}

fn requests(d: &ModuleDeclarations) -> Vec<String> {
    d.requests.iter().map(|r| text(&r.specifier)).collect()
}

fn named(d: &ModuleDeclarations, import_name: ImportName) -> String {
    match import_name {
        ImportName::Name(id) => name(d, id),
        ImportName::Namespace => "*namespace*".to_string(),
    }
}

/// The request, the import name and the export name of each indirect export.
fn indirects(d: &ModuleDeclarations) -> Vec<(u32, String, String)> {
    d.indirect_exports
        .iter()
        .map(
            |&IndirectExport {
                 request,
                 import_name,
                 export_name,
             }| { (request, named(d, import_name), name(d, export_name)) },
        )
        .collect()
}

/// An instruction: its offset, its op and its operand, of which the first four
/// bytes are kept.
type Instruction = (usize, Op, u32);

fn decode(function: &CompiledFunction) -> Vec<Instruction> {
    let code = &function.bytecode;
    let mut found = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        let op = Op::from_byte(code[pc]).unwrap();
        let mut operand = [0; 4];
        let size = op.operand_size().min(4);
        operand[..size].copy_from_slice(&code[pc + 1..pc + 1 + size]);
        found.push((pc, op, u32::from_le_bytes(operand)));
        pc += 1 + op.operand_size();
    }
    found
}

fn ops(function: &CompiledFunction) -> Vec<Op> {
    decode(function).into_iter().map(|(_, op, _)| op).collect()
}

/// The ops and operands of `function` for which `wanted` holds.
fn only(function: &CompiledFunction, wanted: impl Fn(Op) -> bool) -> Vec<(Op, u32)> {
    decode(function)
        .into_iter()
        .filter(|&(_, op, _)| wanted(op))
        .map(|(_, op, operand)| (op, operand))
        .collect()
}

fn count(function: &CompiledFunction, wanted: Op) -> usize {
    ops(function).into_iter().filter(|&op| op == wanted).count()
}

fn reads_slot_0(function: &CompiledFunction) -> bool {
    !only(function, |op| op == Op::GetModuleVar).is_empty()
        && only(function, |op| op == Op::GetModuleVar)
            .iter()
            .all(|&(_, slot)| slot == 0)
}

fn children(function: &CompiledFunction) -> Vec<&CompiledFunction> {
    function
        .constants
        .iter()
        .filter_map(|constant| match constant {
            Constant::Function(child) => Some(&**child),
            _ => None,
        })
        .collect()
}

/// `function` and every function inside it.
fn functions(function: &CompiledFunction) -> Vec<&CompiledFunction> {
    let mut all = vec![function];
    for child in children(function) {
        all.extend(functions(child));
    }
    all
}

// ── The declarations ───────────────────────────────────────────────

#[test]
fn a_specifier_is_asked_for_once() {
    let d = declarations(r#"import {a} from "x"; import {b} from "y"; export {c} from "x""#);
    assert_eq!(requests(&d), ["x", "y"]);
    assert_eq!(d.imports.len(), 2);
    assert_eq!(d.imports[0].request, 0);
    assert_eq!(d.indirect_exports.len(), 1);
    assert_eq!(d.indirect_exports[0].request, 0);
}

#[test]
fn an_exported_const_is_a_slot_and_a_local_export() {
    let compiled = module("export const x = 1");
    let d = &compiled.declarations;
    assert_eq!(slots(d), slot_list(&[("x", SlotKind::Const)]));
    assert_eq!(locals(d), [("x".to_string(), 0)]);
    assert_eq!(
        only(&compiled.body, |op| op == Op::InitModuleVar),
        [(Op::InitModuleVar, 0)]
    );
}

#[test]
fn star_exports_and_namespace_exports() {
    let d = declarations(r#"export * from "b"; import "a"; export * as n from "b"; import "b""#);
    assert_eq!(requests(&d), ["b", "a"]);
    assert_eq!(d.star_exports, [0]);
    assert_eq!(
        indirects(&d),
        [(0, "*namespace*".to_string(), "n".to_string())]
    );
}

#[test]
fn an_exported_import_is_indirect() {
    let d = declarations(r#"export {l as m}; import {i as l} from "x""#);
    assert!(d.local_exports.is_empty());
    assert_eq!(indirects(&d), [(0, "i".to_string(), "m".to_string())]);

    let d = declarations(r#"import * as n from "x"; export {n}"#);
    assert!(d.local_exports.is_empty());
    assert_eq!(
        indirects(&d),
        [(0, "*namespace*".to_string(), "n".to_string())]
    );
}

#[test]
fn each_form_of_import_takes_a_name_into_a_slot() {
    let d = declarations(r#"import d, {e as f, "g h" as i} from "x""#);
    let imports: Vec<_> = d
        .imports
        .iter()
        .map(
            |&ImportEntry {
                 import_name, slot, ..
             }| (named(&d, import_name), slot),
        )
        .collect();
    assert_eq!(
        imports,
        [
            ("default".to_string(), 0),
            ("e".to_string(), 1),
            ("g h".to_string(), 2)
        ]
    );
    assert_eq!(
        slots(&d),
        slot_list(&[
            ("d", SlotKind::Import),
            ("f", SlotKind::Import),
            ("i", SlotKind::Import)
        ])
    );
}

#[test]
fn a_named_default_has_its_name_as_the_only_binding() {
    for (source, binding, kind) in [
        ("export default function f(){}", "f", SlotKind::Function),
        ("export default class C {}", "C", SlotKind::Class),
    ] {
        let d = declarations(source);
        assert_eq!(slots(&d), slot_list(&[(binding, kind)]), "{source}");
        assert_eq!(locals(&d), [("default".to_string(), 0)], "{source}");
        assert!(d.names.iter().all(|n| text(n) != "*default*"), "{source}");
    }
}

#[test]
fn an_unnamed_default_is_bound_to_default() {
    for (source, kind) in [
        ("export default 1", SlotKind::Let),
        ("export default function(){}", SlotKind::Function),
        ("export default class {}", SlotKind::Class),
    ] {
        let d = declarations(source);
        assert_eq!(slots(&d), slot_list(&[("*default*", kind)]), "{source}");
        assert_eq!(locals(&d), [("default".to_string(), 0)], "{source}");
    }
}

#[test]
fn several_vars_of_a_name_are_one_slot() {
    let d = declarations("var a; var a, b; { var a }");
    assert_eq!(
        slots(&d),
        slot_list(&[("a", SlotKind::Var), ("b", SlotKind::Var)])
    );
}

#[test]
fn the_names_of_a_pattern_are_exported_in_source_order() {
    let d = declarations("export let [a, {b, ...c}] = o");
    let names: Vec<_> = locals(&d).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["a", "b", "c"]);
}

#[test]
fn a_name_in_a_nested_pattern_is_a_slot_and_an_export() {
    let depth = MAX_NESTING_DEPTH as usize;
    let nested = |levels: usize, end: &str| {
        let pattern = format!("{}x{}", "{a:".repeat(levels), end.repeat(levels));
        format!("export let {pattern} = o")
    };
    on_a_large_stack(move || {
        for source in [nested(depth / 2, "= 0}"), nested(depth - 2, "}")] {
            let d = declarations(&source);
            assert_eq!(slots(&d), slot_list(&[("x", SlotKind::Let)]));
            assert_eq!(locals(&d), [("x".to_string(), 0)]);
        }
    });
}

#[test]
fn requests_are_one_for_each_specifier() {
    let same = "import \"a\";".repeat(1000);
    assert_eq!(declarations(&same).requests.len(), 1);
    let mut different = String::new();
    for i in 0..1000 {
        write!(different, "import \"m{i}\";").unwrap();
    }
    assert_eq!(declarations(&different).requests.len(), 1000);
}

#[test]
fn a_name_is_in_the_table_once() {
    // `z` is the name of a slot and of an export, "long name" of an import and
    // of an export.
    let d = declarations(
        r#"import {"long name" as x} from "y"; export {x as a, x as b, x as c}; export let z;
           export {z as "long name"}"#,
    );
    let mut names: Vec<_> = d.names.iter().map(|n| text(n)).collect();
    names.sort();
    assert_eq!(names, ["a", "b", "c", "long name", "x", "z"]);
    let long = d
        .names
        .iter()
        .position(|n| text(n) == "long name")
        .expect("the import name");
    let long = ImportName::Name(NameId::try_from(long).unwrap());
    assert_eq!(d.indirect_exports.len(), 3);
    assert!(d.indirect_exports.iter().all(|e| e.import_name == long));
}

#[test]
fn a_top_level_await_is_in_the_table() {
    for source in [
        "await a",
        "for await (x of y) ;",
        "class C extends (await a) {}",
        "class C { [await a](){} }",
        "f`${await a}`",
    ] {
        assert!(declarations(source).has_top_level_await, "{source}");
    }
    for source in [
        "async function f(){ await a }",
        "x = async () => await a",
        "class C { x = await a }",
    ] {
        assert!(!declarations(source).has_top_level_await, "{source}");
    }
}

// ── The instructions on the slots ──────────────────────────────────

#[test]
fn a_function_reads_a_top_level_name_from_its_slot() {
    let compiled = module("let a; function f(){ return a }");
    let found = children(&compiled.instantiation);
    let [f] = found[..] else {
        panic!("one function")
    };
    assert!(f.upvalues.is_empty());
    assert!(reads_slot_0(f));
}

#[test]
fn no_closure_of_a_module_captures_a_top_level_name() {
    let compiled = module("let a; class C { m(){ return a } x = a; static { a } }");
    let all = functions(&compiled.body);
    assert!(all.iter().all(|f| f.upvalues.is_empty()));
    // The method, the field initializer and the static block.
    assert_eq!(all.iter().filter(|f| reads_slot_0(f)).count(), 3);

    let compiled = module("let a; x = () => () => a");
    let all = functions(&compiled.body);
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|f| f.upvalues.is_empty()));
    assert!(reads_slot_0(all[2]));
}

#[test]
fn a_block_binding_is_a_local_and_the_root_name_is_a_slot_outside_it() {
    let compiled = module("let a; { let a; f(a) } f(a)");
    assert_eq!(
        only(&compiled.body, |op| matches!(
            op,
            Op::GetLocal | Op::GetModuleVar
        ))
        .iter()
        .map(|&(op, _)| op)
        .collect::<Vec<_>>(),
        [Op::GetLocal, Op::GetModuleVar]
    );
}

#[test]
fn a_loop_binding_is_a_local_and_a_var_of_the_head_is_a_slot() {
    let compiled = module("for (let i = 0; i < 2; i++) f(() => i)");
    assert!(compiled.declarations.slots.is_empty());
    let found = children(&compiled.body);
    let [arrow] = found[..] else {
        panic!("one arrow")
    };
    let [upvalue] = arrow.upvalues[..] else {
        panic!("`i` is captured")
    };
    assert!(upvalue.is_local);
    assert!(only(&compiled.body, |op| op == Op::CloseLocal)
        .contains(&(Op::CloseLocal, u32::from(upvalue.index))));

    let compiled = module("for (var i of a) ;");
    assert_eq!(
        slots(&compiled.declarations),
        slot_list(&[("i", SlotKind::Var)])
    );
    assert_eq!(
        only(&compiled.body, |op| op == Op::SetModuleVar),
        [(Op::SetModuleVar, 0)]
    );
}

#[test]
fn a_class_name_is_captured_inside_the_class_and_a_slot_outside() {
    let compiled = module("class C { static m(){ return C } } C");
    let method = functions(&compiled.body)
        .into_iter()
        .find(|f| count(f, Op::GetUpvalue) > 0)
        .expect("the method");
    assert_eq!(method.upvalues.len(), 1);
    assert_eq!(count(method, Op::GetModuleVar), 0);
    assert_eq!(
        only(&compiled.body, |op| op == Op::GetModuleVar),
        [(Op::GetModuleVar, 0)]
    );
}

#[test]
fn a_write_to_an_import_or_a_const_is_the_code_of_a_write_to_a_let() {
    let writes = "x = f(); x += f(); ++x; x++; x &&= f(); [x] = a;";
    let import = module(&format!(r#"{writes} import x from "y""#));
    let code = &import.body.bytecode;
    // All but the final `ReturnUndefined` is in the other two as well.
    let shared = &code[..code.len() - 1];
    for declaration in ["let x", "const x = 0"] {
        let other = module(&format!("{writes} {declaration}"));
        assert!(other.body.bytecode.starts_with(shared), "{declaration}");
    }

    let body = &import.body;
    assert_eq!(count(body, Op::ThrowTypeError), 0);
    assert_eq!(count(body, Op::InitModuleVar), 0);
    let order: Vec<Op> = ops(body)
        .into_iter()
        .filter(|&op| matches!(op, Op::Call | Op::SetModuleVar | Op::IncModuleVar))
        .collect();
    // Each write comes after the call on its right side (§13.15.2); `++x`,
    // `x++` and `[x] = a` have no call.
    let (call, set, inc) = (Op::Call, Op::SetModuleVar, Op::IncModuleVar);
    assert_eq!(order, [call, set, call, set, inc, inc, call, set, set]);

    let instructions = decode(body);
    let (at, _, offset) = *instructions
        .iter()
        .find(|&&(_, op, _)| op == Op::JumpIfFalse)
        .expect("the jump of `&&=`");
    let target = (at + 5).wrapping_add_signed(offset.cast_signed() as isize);
    let write = instructions
        .iter()
        .find(|&&(pc, op, _)| pc > at && op == Op::SetModuleVar)
        .expect("its write");
    assert!(target > write.0, "{target} {}", write.0);
}

#[test]
fn a_declaration_writes_its_slot_only_where_it_initializes_it() {
    let compiled = module("var x; var y = 1; let z");
    assert_eq!(
        only(&compiled.body, |op| matches!(
            op,
            Op::SetModuleVar | Op::InitModuleVar
        )),
        [(Op::SetModuleVar, 1), (Op::InitModuleVar, 2)]
    );
    let all = ops(&compiled.body);
    let init = all.iter().position(|&op| op == Op::InitModuleVar).unwrap();
    assert_eq!(all[init - 1], Op::PushUndefined);
}

#[test]
fn typeof_reads_a_slot_and_looks_up_any_other_name() {
    let compiled = module("typeof a; typeof b; let a");
    assert_eq!(
        only(&compiled.body, |op| op == Op::GetModuleVar),
        [(Op::GetModuleVar, 0)]
    );
    assert_eq!(count(&compiled.body, Op::TypeOfGlobal), 1);
}

// ── The two functions ──────────────────────────────────────────────

#[test]
fn the_instantiation_function_makes_the_top_level_functions() {
    let compiled = module("f(); function f(){} export function g(){} export default function(){}");
    let instantiation = &compiled.instantiation;
    assert_eq!(
        only(instantiation, |op| matches!(
            op,
            Op::Closure | Op::InitModuleVar
        ))
        .iter()
        .map(|&(op, operand)| (op, (op == Op::InitModuleVar).then_some(operand)))
        .collect::<Vec<_>>(),
        [
            (Op::Closure, None),
            (Op::InitModuleVar, Some(0)),
            (Op::Closure, None),
            (Op::InitModuleVar, Some(1)),
            (Op::Closure, None),
            (Op::InitModuleVar, Some(2)),
        ]
    );
    assert_eq!(instantiation.local_count, 0);
    assert!(instantiation.upvalues.is_empty());
    assert_eq!(count(&compiled.body, Op::Closure), 0);
    assert_eq!(
        children(instantiation)[2].name,
        FunctionName::Source("default".encode_utf16().collect())
    );
}

#[test]
fn a_function_in_a_block_is_made_by_the_block() {
    let compiled = module("{ function f(){} }");
    assert_eq!(count(&compiled.instantiation, Op::Closure), 0);
    assert_eq!(count(&compiled.body, Op::Closure), 1);
}

#[test]
fn an_anonymous_default_expression_is_named_default() {
    for (source, is_class) in [
        ("export default () => 1", false),
        ("export default (function(){})", false),
        ("export default class { static n = this.name }", true),
        ("export default (class {})", true),
    ] {
        let compiled = module(source);
        let body = &compiled.body;
        let key = body
            .constants
            .iter()
            .position(|c| matches!(c, Constant::Wtf16(units) if text(units) == "default"))
            .expect("the key");
        let instructions = decode(body);
        let pushed = instructions
            .iter()
            .position(|&(_, op, index)| op == Op::PushConst && index as usize == key)
            .expect("the key is pushed");
        let naming = instructions
            .iter()
            .position(|&(_, op, _)| op == Op::SetFunctionName)
            .expect("the name is set");
        assert!(pushed < naming, "{source}");
        let tail: Vec<_> = instructions[instructions.len() - 4..]
            .iter()
            .map(|&(_, op, operand)| (op, operand))
            .collect();
        assert_eq!(
            tail,
            [
                (Op::PopUnder, 1),
                (Op::InitModuleVar, 0),
                (Op::Pop, 0),
                (Op::ReturnUndefined, 0)
            ],
            "{source}"
        );
        if !is_class {
            assert_eq!(naming, instructions.len() - 5, "{source}");
        }
        if source.contains("static") {
            // The static field's initializer runs after the class is named.
            assert!(
                instructions[naming..]
                    .iter()
                    .any(|&(_, op, _)| op == Op::Closure),
                "{source}"
            );
        }
    }
}

#[test]
fn a_default_expression_that_is_no_anonymous_definition_is_not_named() {
    for source in [
        "export default a",
        "export default (function(){}).name",
        "export default (0, () => 1)",
    ] {
        assert_eq!(
            count(&module(source).body, Op::SetFunctionName),
            0,
            "{source}"
        );
    }
}

#[test]
fn an_exported_declaration_is_compiled_as_the_declaration() {
    let exported = module("export var a = 1, b; export class C {}");
    let plain = module("var a = 1, b; class C {}");
    assert_eq!(exported.body.bytecode, plain.body.bytecode);
    assert_eq!(exported.declarations.slots, plain.declarations.slots);
}

#[test]
fn module_code_is_strict() {
    let compiled = module("export function f(){ return () => 1 } class C { m(){} }");
    let instantiation = functions(&compiled.instantiation);
    // The instantiation function, `f` and its arrow.
    assert_eq!(instantiation.len(), 3);
    let body = functions(&compiled.body);
    assert!(body.len() >= 3, "the body, the constructor and `m`");
    assert!(instantiation.iter().chain(&body).all(|f| f.is_strict));
}

// ── Limits ─────────────────────────────────────────────────────────

/// `count` names, declared by several statements.
fn vars(count: usize) -> String {
    let mut source = String::new();
    for i in 0..count {
        let separator = if i % 4096 == 0 { ";var " } else { "," };
        write!(source, "{separator}v{i}").unwrap();
    }
    source
}

#[test]
fn a_module_has_no_more_slots_than_an_instruction_can_address() {
    assert_eq!(declarations(&vars(65_536)).slots.len(), 65_536);
    let error = compile_module(&vars(65_537)).unwrap_err();
    assert!(error.is_resource_limit(), "{error}");
}

#[test]
fn a_module_that_cannot_be_compiled_is_an_error() {
    use crate::vm::resource_limit::{inject, InjectAt};
    let nested = format!("export default {}X", "new ".repeat(2000));
    let error = compile_module(&nested).unwrap_err();
    assert_eq!(error.kind, CompileErrorKind::Syntax, "{error}");

    for (step, source) in [
        (CompileStep::Class, "export default class {}"),
        (CompileStep::Function, "export function f(){}"),
    ] {
        let armed = inject(InjectAt::CompileStep(step, 1));
        let error = compile_module(source).unwrap_err();
        assert!(armed.fired(), "{step:?}");
        assert!(error.is_resource_limit(), "{step:?}: {error}");
    }
}

// ── The instructions without a module ──────────────────────────────

#[test]
fn an_instruction_on_a_module_slot_is_an_internal_error_without_a_module() {
    for op in [
        Op::GetModuleVar,
        Op::SetModuleVar,
        Op::InitModuleVar,
        Op::IncModuleVar,
        Op::DecModuleVar,
    ] {
        let mut top_level = CompiledFunction::new();
        top_level.bytecode = vec![op.to_byte(), 0, 0, 0];
        let script = CompiledScript {
            top_level,
            source: "".into(),
            line_starts: vec![0],
        };
        let error = Vm::new().run_script(script).unwrap_err();
        assert!(
            matches!(error.kind, VmErrorKind::InternalError),
            "{op:?}: {error:?}"
        );
    }
}
