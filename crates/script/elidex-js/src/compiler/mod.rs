//! AST-to-bytecode compiler for elidex-js (Stage 2).
//!
//! Compiles a parsed and scope-analyzed ES2020+ program into bytecode
//! that can be executed by the elidex-js interpreter (M4-10).
//!
//! The compiler recurses along the syntax tree.  Every cycle of its functions
//! goes through one of those that `CompileStep` names, and each of these
//! calls `check_step` first.

#[cfg(test)]
mod bytecode_pins;
mod exit;
mod expr;
mod expr_assign;
mod expr_class;
mod expr_class_field;
mod expr_function;
mod expr_member;
mod expr_object;
mod expr_ops;
pub mod function;
mod legacy;
mod module;
#[cfg(test)]
mod module_tests;
mod pattern_node;
pub mod resolve;
mod stmt;
mod stmt_destructure;
mod stmt_loop;

use crate::ast::Program;
#[cfg(feature = "engine")]
use crate::ast::{ExprKind, StmtKind};
use crate::bytecode::compiled::CompiledScript;
use crate::scope::ScopeAnalysis;
use crate::vm::value::STACK_EXHAUSTED_MSG;
use crate::vm::CompileOptions;
use elidex_stack::{ensure_stack, StackExhausted};

pub use module::compile_module;

use crate::error::JsParseError;
use expr_function::{compile_body, initialize_var_slots};
use function::FunctionCompiler;
use legacy::Lowering;
use resolve::build_function_scopes;

/// Compilation error.
#[derive(Debug)]
pub struct CompileError {
    pub kind: CompileErrorKind,
    pub message: String,
}

/// The kind of a [`CompileError`] (P0 umbrella §4 C-1,
/// `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileErrorKind {
    /// A verdict about the source: a parse or scope error, a construct the
    /// compiler rejects, or a cap determined by the input (the parser's
    /// source-size / AST-node limits and `MAX_NESTING_DEPTH` — the same
    /// source fails the same way at any depth; P0a-1 §4.1 item 4).
    Syntax,
    /// Insufficient stack or bytecode capacity during compilation. All VM
    /// entry points retain this distinction from syntax errors (ECMA-262 §17).
    ResourceLimit,
}

impl CompileError {
    fn limit(resource: &str) -> Self {
        Self {
            kind: CompileErrorKind::ResourceLimit,
            message: format!("{resource} exceeds bytecode limit"),
        }
    }

    /// True for [`CompileErrorKind::ResourceLimit`] only.
    pub fn is_resource_limit(&self) -> bool {
        self.kind == CompileErrorKind::ResourceLimit
    }
}

/// The functions of the compiler that ask for stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompileStep {
    /// `compile_expr`.
    Expr,
    /// `compile_stmt`.
    Stmt,
    /// `compile_pattern`.
    Pattern,
    /// `compile_callee`.
    Callee,
    /// `compile_class`.
    Class,
    /// `compile_nested_function`.
    Function,
    /// `open_object_literal`.
    ObjectLiteral,
}

/// Fails when the Rust stack has too little room left for one more step.
#[inline]
#[cfg_attr(not(test), allow(unused_variables))]
fn check_step(step: CompileStep) -> Result<(), CompileError> {
    #[cfg(test)]
    crate::vm::resource_limit::compile_step_hook(step)?;
    ensure_stack()?;
    Ok(())
}

impl From<StackExhausted> for CompileError {
    fn from(_: StackExhausted) -> Self {
        Self {
            kind: CompileErrorKind::ResourceLimit,
            message: STACK_EXHAUSTED_MSG.to_string(),
        }
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CompileError {}

/// Compile a parsed script into bytecode. A module is compiled by
/// [`compile_module`], not by this function.
///
/// # Arguments
/// * `program` — The parsed AST (from [`parse_script_with`](crate::parse_script_with))
/// * `analysis` — Scope analysis result (from [`analyze_scopes`](crate::analyze_scopes))
/// * `source` — Original source text (kept for error messages)
/// * `options` — What the realm that compiles the program has installed
///
/// # Returns
/// A `CompiledScript` containing the top-level bytecode and all nested functions.
pub(crate) fn compile(
    program: &Program,
    analysis: &ScopeAnalysis,
    source: &str,
    options: CompileOptions,
) -> Result<CompiledScript, CompileError> {
    let mut func_scopes = build_function_scopes(analysis)?;

    let is_strict = analysis.scopes.first().is_some_and(|s| s.is_strict);

    let mut fc = FunctionCompiler::new(0, 0, is_strict, Lowering::new(options));

    initialize_var_slots(&mut fc, &func_scopes, 0);
    compile_body(&mut fc, program, analysis, &mut func_scopes, &program.body)?;

    let top_level = fc.finish(&func_scopes[0])?;

    Ok(CompiledScript {
        top_level,
        source: source.into(),
        line_starts: CompiledScript::compute_line_starts(source),
    })
}

/// Convenience: parse + analyze + compile in one step.
pub(crate) fn compile_script(
    source: &str,
    options: CompileOptions,
) -> Result<CompiledScript, CompileError> {
    compile_script_if(source, options, |_| Ok(()))
}

/// [`compile_script`] for a source built by putting a function body between
/// `(function name(…) {` and `})`, the name being that of an event handler: a
/// body that closes the function itself (`}), f(), (function () {`) is not a
/// FunctionBody, so it is a syntax error here although the whole text is a valid
/// script.
///
/// The name is taken off the function before scope analysis. It is in the
/// function's source text, but HTML §8.1.8.1 *get the current value of the event
/// handler* step 3.9 creates the function with OrdinaryFunctionCreate, which
/// binds no name of its own for the body to read.
#[cfg(feature = "engine")]
pub(crate) fn compile_function_expression(
    source: &str,
    options: CompileOptions,
) -> Result<CompiledScript, CompileError> {
    let function_only = |program: &mut Program| {
        let expr = match &*program.body {
            [only] => match program.stmts.get(*only).kind {
                StmtKind::Expression(expr) => Some(expr),
                _ => None,
            },
            _ => None,
        };
        if let Some(id) = expr {
            let function = expr_member::peel_paren(program, id);
            if let ExprKind::Function(f) = &mut program.exprs.get_mut(function).kind {
                f.name = None;
                return Ok(());
            }
        }
        Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: "the source is not a function body".to_string(),
        })
    };
    compile_script_if(source, options, function_only)
}

fn compile_script_if(
    source: &str,
    options: CompileOptions,
    accept: impl FnOnce(&mut Program) -> Result<(), CompileError>,
) -> Result<CompiledScript, CompileError> {
    #[cfg(test)]
    crate::vm::resource_limit::compile_hook()?;
    let mut output = crate::parse_script_with(source, options);
    refuse_errors("parse", &output.errors)?;
    accept(&mut output.program)?;
    let analysis = crate::analyze_scopes(&output.program);
    refuse_errors("scope", &analysis.errors)?;
    compile(&output.program, &analysis, source, options)
}

/// Refuse a source for which `stage`, the parser or the scope analysis,
/// found errors.
fn refuse_errors(stage: &str, errors: &[JsParseError]) -> Result<(), CompileError> {
    if errors.is_empty() {
        return Ok(());
    }
    Err(CompileError {
        kind: CompileErrorKind::Syntax,
        message: format!("{stage} errors: {errors:?}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::disasm::disassemble_script;

    fn compile_and_disasm(source: &str) -> String {
        let script =
            compile_script(source, CompileOptions::not_installed()).expect("compilation failed");
        disassemble_script(&script)
    }

    #[test]
    fn compile_empty() {
        let output = compile_and_disasm("");
        assert!(output.contains("ReturnUndefined"));
    }

    #[test]
    fn compile_number_literal() {
        let output = compile_and_disasm("42;");
        assert!(output.contains("PushI8"));
        assert!(output.contains("Pop")); // expression statement discards
    }

    #[test]
    fn compile_large_number() {
        let output = compile_and_disasm("3.14;");
        assert!(output.contains("PushConst"));
    }

    #[test]
    fn compile_boolean() {
        let output = compile_and_disasm("true; false;");
        assert!(output.contains("PushTrue"));
        assert!(output.contains("PushFalse"));
    }

    #[test]
    fn compile_null_undefined() {
        let output = compile_and_disasm("null; undefined;");
        assert!(output.contains("PushNull"));
        assert!(output.contains("GetGlobal"));
    }

    #[test]
    fn compile_binary() {
        let output = compile_and_disasm("1 + 2;");
        assert!(output.contains("Add"));
    }

    #[test]
    fn compile_unary() {
        let output = compile_and_disasm("-x;");
        assert!(output.contains("Neg"));
    }

    #[test]
    fn compile_var_decl() {
        let output = compile_and_disasm("var x = 10;");
        assert!(output.contains("SetGlobal"));
        assert!(!output.contains("SetLocal"));
        let output = compile_and_disasm("function f() { var x = 10; }");
        assert!(output.contains("SetLocal"));
        assert!(!output.contains("SetGlobal"));
    }

    #[test]
    fn compile_let_decl() {
        let output = compile_and_disasm("function f() { let x = 10; }");
        assert!(output.contains("InitLocal"));
        assert!(output.contains("SetLocal"));
        let output = compile_and_disasm("let x = 10; const c = 1;");
        assert!(output.contains("lexical: [x, const c]"), "{output}");
        assert_eq!(output.matches("InitializeGlobalBinding").count(), 2);
        assert!(!output.contains("Local"), "{output}");
        // The class has a second binding of its name, for its own body.
        let output = compile_and_disasm("class K {}");
        assert!(output.contains("lexical: [K]"), "{output}");
        assert_eq!(output.matches("InitializeGlobalBinding").count(), 1);
    }

    #[test]
    fn compile_if_else() {
        let output = compile_and_disasm("if (x) { y; } else { z; }");
        assert!(output.contains("JumpIfFalse"));
        assert!(output.contains("Jump"));
    }

    #[test]
    fn compile_while_loop() {
        let output = compile_and_disasm("while (true) { x; }");
        assert!(output.contains("JumpIfFalse"));
        // Should have a backward jump.
        assert!(output.contains("Jump"));
    }

    #[test]
    fn compile_for_loop() {
        let output = compile_and_disasm("for (let i = 0; i < 10; i++) { x; }");
        assert!(output.contains("SetLocal"));
        assert!(output.contains("Lt"));
        assert!(output.contains("JumpIfFalse"));
    }

    #[test]
    fn compile_return() {
        // `return` must be inside a function; top-level return is a parse error.
        // For now, test that the compiled bytecode ends with ReturnUndefined.
        let output = compile_and_disasm("42;");
        assert!(output.contains("ReturnUndefined"));
    }

    #[test]
    fn compile_function_call() {
        let output = compile_and_disasm("console.log(42);");
        assert!(output.contains("GetGlobal"));
        assert!(output.contains("GetProp"));
        assert!(output.contains("CallMethod"));
    }

    #[test]
    fn compile_logical_and() {
        let output = compile_and_disasm("a && b;");
        assert!(output.contains("Dup"));
        assert!(output.contains("JumpIfFalse"));
    }

    #[test]
    fn compile_conditional() {
        let output = compile_and_disasm("x ? y : z;");
        assert!(output.contains("JumpIfFalse"));
    }

    #[test]
    fn compile_try_catch() {
        let output = compile_and_disasm("try { x; } catch(e) { y; }");
        assert!(output.contains("PushExceptionHandler"));
        assert!(output.contains("PopExceptionHandler"));
        assert!(output.contains("PushException"));
    }

    #[test]
    fn compile_try_finally() {
        let output = compile_and_disasm("try { x; } finally { y; }");
        assert!(output.contains("PushExceptionHandler"));
        assert!(output.contains("PopExceptionHandler"));
    }

    #[test]
    fn compile_switch() {
        let output = compile_and_disasm("switch(x) { case 1: y; break; case 2: z; default: w; }");
        assert!(output.contains("Dup"));
        assert!(output.contains("StrictEq"));
        assert!(output.contains("JumpIfTrue"));
    }

    #[test]
    fn compile_switch_no_default() {
        let output = compile_and_disasm("switch(x) { case 1: y; break; case 2: z; }");
        assert!(output.contains("StrictEq"));
        // No-match path should pop discriminant.
        assert!(output.contains("Pop"));
    }

    #[test]
    fn compile_throw() {
        let output = compile_and_disasm("throw new Error();");
        assert!(output.contains("Throw"));
    }

    #[test]
    fn compile_array_literal() {
        let output = compile_and_disasm("[1, 2, 3];");
        assert!(output.contains("CreateArray"));
        assert!(output.contains("ArrayPush"));
    }

    #[test]
    fn compile_object_literal() {
        let output = compile_and_disasm("({a: 1, b: 2});");
        assert!(output.contains("CreateObject"));
        assert!(output.contains("DefineProperty"));
    }

    #[test]
    fn compile_assignment() {
        let output = compile_and_disasm("(() => { var x; x = 10; });");
        assert!(output.contains("SetLocal"));
    }

    #[test]
    fn compile_compound_assignment() {
        let output = compile_and_disasm("(() => { var x = 1; x += 2; });");
        assert!(output.contains("GetLocal"));
        assert!(output.contains("Add"));
        assert!(output.contains("SetLocal"));
    }

    #[test]
    fn compile_member_access() {
        let output = compile_and_disasm("obj.prop;");
        assert!(output.contains("GetProp"));
    }

    #[test]
    fn compile_typeof_global() {
        let output = compile_and_disasm("typeof x;");
        assert!(output.contains("TypeOfGlobal"));
    }
}
