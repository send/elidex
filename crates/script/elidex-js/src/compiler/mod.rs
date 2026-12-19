//! AST-to-bytecode compiler for elidex-js (Stage 2).
//!
//! Compiles a parsed and scope-analyzed ES2020+ program into bytecode
//! that can be executed by the elidex-js interpreter (M4-10).

mod expr;
mod expr_assign;
mod expr_class;
mod expr_function;
mod expr_member;
mod expr_object;
mod expr_ops;
mod expr_yield_star;
pub mod function;
pub mod resolve;
mod stmt;
mod stmt_destructure;
mod stmt_loop;

#[cfg(feature = "engine")]
use crate::ast::ExprKind;
use crate::ast::{Program, StmtKind};
use crate::bytecode::compiled::{CompiledScript, Constant};
use crate::bytecode::opcode::Op;
use crate::scope::{BindingKind, ScopeAnalysis};

use function::FunctionCompiler;
use resolve::build_function_scopes;
use stmt::compile_stmt;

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
    /// A probe found too little stack while compiling: not a verdict about
    /// the source (ECMA-262 §17 paragraph 3: not an early error).  Every
    /// caller inside the VM maps it to `VmErrorKind::ResourceLimit`.
    ResourceLimit,
}

impl CompileError {
    /// True for [`CompileErrorKind::ResourceLimit`] only.
    pub fn is_resource_limit(&self) -> bool {
        self.kind == CompileErrorKind::ResourceLimit
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CompileError {}

/// Compile a parsed program into bytecode.
///
/// # Arguments
/// * `program` — The parsed AST (from [`parse_script`](crate::parse_script) or [`parse_module`](crate::parse_module))
/// * `analysis` — Scope analysis result (from [`analyze_scopes`](crate::analyze_scopes))
/// * `source` — Original source text (kept for error messages)
///
/// # Returns
/// A `CompiledScript` containing the top-level bytecode and all nested functions.
pub fn compile(
    program: &Program,
    analysis: &ScopeAnalysis,
    source: &str,
) -> Result<CompiledScript, CompileError> {
    let (mut func_scopes, _scope_to_func) = build_function_scopes(analysis);

    let is_strict = analysis.scopes.first().is_some_and(|s| s.is_strict);

    let mut fc = FunctionCompiler::new(0, 0, is_strict);
    fc.name = Some("<script>".to_string());

    // Initialize var-declared locals to undefined (ECMA-262 §10.2.11 FunctionDeclarationInstantiation).
    // Sort by slot index for deterministic bytecode output.
    let mut var_slots: Vec<u16> = func_scopes[0]
        .locals
        .values()
        .filter(|info| matches!(info.kind, BindingKind::Var | BindingKind::Function))
        .map(|info| info.slot)
        .collect();
    var_slots.sort_unstable();
    for slot in var_slots {
        fc.emit(Op::PushUndefined);
        fc.emit_u16(Op::SetLocal, slot);
        fc.emit(Op::Pop);
    }

    // Hoist function declarations: compile and store before executing any statements.
    for &stmt_id in &program.body {
        let stmt = program.stmts.get(stmt_id);
        if let StmtKind::FunctionDeclaration(func) = &stmt.kind {
            if let Some(name) = &func.name {
                let child_func = expr::compile_nested_function(
                    &mut fc,
                    program,
                    analysis,
                    &mut func_scopes,
                    func,
                    expr::FunctionCreation::Ordinary,
                )?;
                let idx = fc.add_constant(Constant::Function(Box::new(child_func)));
                fc.emit_u16(Op::Closure, idx);
                let loc = resolve::resolve_identifier(
                    *name,
                    fc.func_scope_idx,
                    fc.current_scope_idx,
                    &mut func_scopes,
                    analysis,
                );
                match loc {
                    resolve::VarLocation::Local(slot) => {
                        fc.emit_u16(Op::SetLocal, slot);
                        fc.emit(Op::Pop);
                    }
                    resolve::VarLocation::Global => {
                        let name_u16 = program.interner.get(*name);
                        let name_idx = fc.add_name_u16(name_u16);
                        fc.emit_u16(Op::SetGlobal, name_idx);
                        fc.emit(Op::Pop);
                    }
                    _ => {
                        fc.emit(Op::Pop);
                    }
                }
            }
        }
    }

    // Compile top-level statements.
    for &stmt_id in &program.body {
        compile_stmt(&mut fc, program, analysis, &mut func_scopes, stmt_id)?;
    }

    // Ensure the function ends with a return.
    if !fc.ends_with_return() {
        fc.emit(Op::ReturnUndefined);
    }

    let top_level = fc.finish(&func_scopes[0]);

    Ok(CompiledScript {
        top_level,
        source: source.to_string(),
        line_starts: CompiledScript::compute_line_starts(source),
    })
}

/// Convenience: parse + analyze + compile in one step.
pub fn compile_script(source: &str) -> Result<CompiledScript, CompileError> {
    compile_script_if(source, |_| Ok(()))
}

/// [`compile_script`] for a source built by putting a function body between
/// `(function (…) {` and `})`: a body that closes the function itself
/// (`}), f(), (function () {`) is not a FunctionBody, so it is a syntax error
/// here although the whole text is a valid script.
#[cfg(feature = "engine")]
pub(crate) fn compile_function_expression(source: &str) -> Result<CompiledScript, CompileError> {
    compile_script_if(source, |program| {
        let mut expr = match program.body.as_slice() {
            [only] => match program.stmts.get(*only).kind {
                StmtKind::Expression(expr) => Some(expr),
                _ => None,
            },
            _ => None,
        };
        while let Some(id) = expr {
            expr = match program.exprs.get(id).kind {
                ExprKind::Paren(inner) => Some(inner),
                ExprKind::Function(_) => return Ok(()),
                _ => None,
            };
        }
        Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: "the source is not a function body".to_string(),
        })
    })
}

fn compile_script_if(
    source: &str,
    accept: impl FnOnce(&Program) -> Result<(), CompileError>,
) -> Result<CompiledScript, CompileError> {
    #[cfg(test)]
    crate::vm::resource_limit::compile_hook()?;
    let output = crate::parse_script(source);
    if !output.errors.is_empty() {
        return Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("parse errors: {:?}", output.errors),
        });
    }
    accept(&output.program)?;
    let analysis = crate::analyze_scopes(&output.program);
    if !analysis.errors.is_empty() {
        return Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("scope errors: {:?}", analysis.errors),
        });
    }
    compile(&output.program, &analysis, source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytecode::disasm::disassemble_script;

    fn compile_and_disasm(source: &str) -> String {
        let script = compile_script(source).expect("compilation failed");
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
        assert!(output.contains("SetLocal"));
    }

    #[test]
    fn compile_let_decl() {
        let output = compile_and_disasm("let x = 10;");
        assert!(output.contains("InitLocal"));
        assert!(output.contains("SetLocal"));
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
        let output = compile_and_disasm("for (var i = 0; i < 10; i++) { x; }");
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
        let output = compile_and_disasm("var x; x = 10;");
        assert!(output.contains("SetLocal"));
    }

    #[test]
    fn compile_compound_assignment() {
        let output = compile_and_disasm("var x = 1; x += 2;");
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
