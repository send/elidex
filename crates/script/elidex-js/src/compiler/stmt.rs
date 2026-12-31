//! Statement compilation: StmtKind → bytecode.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::{ScopeAnalysis, ScopePart};

use super::exit::Region;
use super::expr::{compile_class, compile_expr};
use super::expr_assign::{compile_store_via, emit_reference_for_store, Store, StoreVia};
use super::function::{with_scope, FunctionCompiler};
use super::module::{compile_export, initialize_default_named};
use super::resolve::FunctionScope;
use super::stmt_destructure::{compile_destructure_pattern, compile_pattern_store};
use super::stmt_loop;
use super::{check_step, CompileError, CompileErrorKind, CompileStep};

// VM-defined per-function budget, sampled at statement boundaries. Inlined
// finally bodies can otherwise expand exponentially before PC validation.
const STATEMENT_BYTECODE_LIMIT: u32 = 16 * 1024 * 1024;

/// Compile a statement.
#[allow(clippy::too_many_lines)]
pub fn compile_stmt(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    stmt_id: NodeId<Stmt>,
) -> Result<(), CompileError> {
    check_step(CompileStep::Stmt)?;
    if fc.pc() > STATEMENT_BYTECODE_LIMIT {
        return Err(CompileError {
            kind: CompileErrorKind::ResourceLimit,
            message: "function bytecode exceeds 16 MiB at statement entry".into(),
        });
    }
    let stmt = prog.stmts.get(stmt_id);
    fc.source_map.add(fc.pc(), stmt.span);

    match &stmt.kind {
        // No-ops: empty, parse error, debugger, hoisted function declarations,
        // imports.
        StmtKind::Empty
        | StmtKind::Error
        | StmtKind::Debugger
        // Evaluating an import gives nothing (§16.2.1.14): its bindings are
        // made when the module is linked.
        | StmtKind::ImportDeclaration(_)
        | StmtKind::FunctionDeclaration(_) => {
            // A function declaration is initialized on entry to its scope
            // (`instantiate_functions`), and at the top of a module by the
            // instantiation function.
        }

        StmtKind::ExportDeclaration(decl) => {
            compile_export(fc, prog, analysis, func_scopes, decl)?;
        }

        StmtKind::ClassDeclaration(class) => {
            compile_class_declaration(fc, prog, analysis, func_scopes, class)?;
        }

        StmtKind::ForIn { left, right, body } => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| Ok(()),
                &[],
                |fc, func_scopes| {
                    stmt_loop::compile_for_in(fc, prog, analysis, func_scopes, left, *right, *body)
                },
            )?;
        }

        StmtKind::ForOf {
            left,
            right,
            body,
            is_await,
        } => {
            if *is_await && fc.reject_unsupported_await()? {
                return Ok(());
            }
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| Ok(()),
                &[],
                |fc, func_scopes| {
                    let compile = if *is_await {
                        stmt_loop::compile_for_await
                    } else {
                        stmt_loop::compile_for_of
                    };
                    compile(fc, prog, analysis, func_scopes, left, *right, *body)
                },
            )?;
        }

        StmtKind::With { .. } => {
            return Err(CompileError {
                kind: CompileErrorKind::Syntax,
                message: "with statement is not supported (strict mode / ADR #2)".into(),
            });
        }

        StmtKind::Expression(expr_id) => {
            compile_expr(fc, prog, analysis, func_scopes, *expr_id)?;
            // The ONLY completion-recording discard: ECMA-262 §14.5.1 makes an
            // ExpressionStatement's value the statement's completion.  Every
            // other `Op::Pop` the compiler emits is internal housekeeping and
            // must stay a pure discard.
            fc.emit(Op::PopCompletion);
        }

        StmtKind::VariableDeclaration { kind, declarators } => {
            compile_declarators(fc, prog, analysis, func_scopes, *kind, declarators)?;
        }

        StmtKind::Block(body) => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| Ok(()),
                body,
                |fc, func_scopes| compile_statements(fc, prog, analysis, func_scopes, body),
            )?;
        }

        StmtKind::If {
            test,
            consequent,
            alternate,
        } => {
            compile_expr(fc, prog, analysis, func_scopes, *test)?;
            let else_patch = fc.emit_jump(Op::JumpIfFalse);

            compile_stmt(fc, prog, analysis, func_scopes, *consequent)?;

            if let Some(alt) = alternate {
                let end_patch = fc.emit_jump(Op::Jump);
                fc.patch_jump(else_patch);
                compile_stmt(fc, prog, analysis, func_scopes, *alt)?;
                fc.patch_jump(end_patch);
            } else {
                fc.patch_jump(else_patch);
            }
        }

        StmtKind::While { test, body } => {
            stmt_loop::compile_while(fc, prog, analysis, func_scopes, *test, *body)?;
        }

        StmtKind::DoWhile { body, test } => {
            stmt_loop::compile_do_while(fc, prog, analysis, func_scopes, *body, *test)?;
        }

        StmtKind::For {
            init,
            test,
            update,
            body,
        } => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| Ok(()),
                &[],
                |fc, func_scopes| {
                    stmt_loop::compile_for(
                        fc,
                        prog,
                        analysis,
                        func_scopes,
                        init.as_ref(),
                        *test,
                        *update,
                        *body,
                    )
                },
            )?;
        }

        StmtKind::Return(arg) => {
            if let Some(expr_id) = arg {
                compile_expr(fc, prog, analysis, func_scopes, *expr_id)?;
            } else {
                fc.emit(Op::PushUndefined);
            }
            fc.leave_regions(prog, analysis, func_scopes, 0, true)?;
            fc.emit(Op::Return);
        }

        StmtKind::Throw(expr_id) => {
            compile_expr(fc, prog, analysis, func_scopes, *expr_id)?;
            // Throw uses the runtime handler stack. Inlining cleanup here
            // would run a finalizer or close an iterator twice, or even
            // close one before a local catch handles the throw.
            fc.emit(Op::Throw);
        }

        StmtKind::Break(label) | StmtKind::Continue(label) => {
            fc.emit_exit_jump(
                prog,
                analysis,
                func_scopes,
                *label,
                matches!(stmt.kind, StmtKind::Continue(_)),
            )?;
        }

        StmtKind::Labeled { label, body } => {
            fc.regions.push(Region::Label(*label, Vec::new()));
            compile_stmt(fc, prog, analysis, func_scopes, *body)?;
            fc.finish_target();
        }

        StmtKind::Try {
            block,
            handler,
            finalizer,
        } => {
            let handler_patch_pos = fc.emit_exception_handler();

            if finalizer.is_some() {
                fc.regions.push(Region::Finalizer(stmt_id));
            }
            fc.regions.push(Region::Handler);
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::TryBlock),
                |_, _| Ok(()),
                block,
                |fc, func_scopes| compile_statements(fc, prog, analysis, func_scopes, block),
            )?;
            fc.regions.pop();
            fc.emit(Op::PopExceptionHandler);
            // §14.15.3. The catch body cannot catch itself, but has the
            // same finally target as the protected block on return or throw.
            let mut catch_offset = None;
            let mut catch_patch = None;
            if let Some(catch) = handler {
                let skip_catch = fc.emit_jump(Op::Jump);
                catch_offset = Some(fc.pc());
                if finalizer.is_some() {
                    catch_patch = Some(fc.emit_exception_handler());
                    fc.regions.push(Region::Handler);
                }
                with_scope(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    (stmt_id, ScopePart::Catch),
                    |fc, func_scopes| bind_catch_parameter(fc, prog, analysis, func_scopes, catch),
                    &catch.body,
                    |fc, func_scopes| {
                        compile_statements(fc, prog, analysis, func_scopes, &catch.body)
                    },
                )?;
                if catch_patch.is_some() {
                    fc.regions.pop();
                    fc.emit(Op::PopExceptionHandler);
                }
                fc.patch_jump(skip_catch);
            }

            let finally_pc = if finalizer.is_some() {
                fc.regions.pop();
                // Normal fallthrough needs its own completion too. Abrupt
                // entry already installed one and jumps straight to the body.
                fc.emit(Op::BeginFinally);
                let pc = fc.pc();
                // A break/continue/return leaving this body discards only
                // this activation, just like unwinding a protected region.
                fc.regions.push(Region::Handler);
                compile_finalizer(fc, prog, analysis, func_scopes, stmt_id)?;
                fc.regions.pop();
                fc.emit(Op::EndFinally);
                Some(pc)
            } else {
                None
            };
            fc.patch_exception_handler(handler_patch_pos, catch_offset, finally_pc);
            if let Some(patch) = catch_patch {
                fc.patch_exception_handler(patch, None, finally_pc);
            }
        }

        StmtKind::Switch {
            discriminant,
            cases,
        } => {
            compile_expr(fc, prog, analysis, func_scopes, *discriminant)?;

            let functions: Vec<_> = cases
                .iter()
                .flat_map(|case| case.consequent.iter().copied())
                .collect();
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| Ok(()),
                &functions,
                |fc, func_scopes| compile_case_block(fc, prog, analysis, func_scopes, cases),
            )?;
        }
    }

    Ok(())
}

/// The evaluation of a class declaration, the `export default` of a class
/// included (ECMA-262 §15.7.15 BindingClassDeclarationEvaluation, §16.2.3.7).
pub(super) fn compile_class_declaration(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    class: &Class,
) -> Result<(), CompileError> {
    if let Some(name) = class.name {
        compile_class(fc, prog, analysis, func_scopes, class, false)?;
        // InitializeBoundName.
        compile_pattern_store(fc, prog, analysis, func_scopes, name, VarKind::Let)
    } else {
        // Only `export default` has a class declaration without a name.
        initialize_default_named(fc, prog, analysis, |fc| {
            compile_class(fc, prog, analysis, func_scopes, class, true)
        })
    }
}

/// Compile statements in the current scope.
fn compile_statements(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    statements: &[NodeId<Stmt>],
) -> Result<(), CompileError> {
    for &stmt_id in statements {
        compile_stmt(fc, prog, analysis, func_scopes, stmt_id)?;
    }
    Ok(())
}

/// The declarators of a `var`, `let` or `const`, in a statement or in a `for`
/// initializer (ECMA-262 §14.3.1.2, §14.3.2.1).
pub(super) fn compile_declarators(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    kind: VarKind,
    declarators: &[Declarator],
) -> Result<(), CompileError> {
    for decl in declarators {
        if decl.init.is_none() && kind == VarKind::Var {
            // `var` without an initializer does nothing here: the binding was
            // made on entry to the function or script.
            continue;
        }
        let pattern = prog.patterns.get(decl.pattern);
        let name = match pattern.kind {
            PatternKind::Identifier(atom) => Some(atom),
            _ => None,
        };
        // §14.3.2.1 step 2: the name is resolved before the initializer runs.
        // The initializer of a pattern runs before any of its names.
        let via = match name {
            Some(atom) => {
                let store = Store::Initialize(kind);
                emit_reference_for_store(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    atom,
                    store,
                    pattern.span,
                )?
            }
            None => StoreVia::Name,
        };
        if let Some(init) = decl.init {
            compile_expr(fc, prog, analysis, func_scopes, init)?;
        } else {
            // `let` / `const` without an initializer: undefined ends the TDZ.
            fc.emit(Op::PushUndefined);
        }
        match name {
            Some(atom) => {
                let store = Store::Initialize(kind);
                compile_store_via(fc, prog, analysis, func_scopes, atom, via, store)?;
                fc.emit(Op::Pop);
            }
            None => {
                compile_destructure_pattern(fc, prog, analysis, func_scopes, decl.pattern, kind)?;
            }
        }
    }
    Ok(())
}

/// Bind the names of the catch parameter to the caught exception
/// (ECMA-262 §14.15.2 CatchClauseEvaluation).
fn bind_catch_parameter(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    catch: &CatchClause,
) -> Result<(), CompileError> {
    fc.emit(Op::PushException);
    if let Some(param_id) = catch.param {
        let pattern = prog.patterns.get(param_id);
        if let PatternKind::Identifier(atom) = &pattern.kind {
            // Catch initialization can only target this frame.
            if let Some(local) = func_scopes[fc.func_scope_idx].get_local_from_scope(
                *atom,
                fc.current_scope_idx,
                analysis,
            ) {
                fc.emit_u16(Op::SetLocal, local.slot);
            }
        } else {
            // Consumes the value.
            return compile_destructure_pattern(
                fc,
                prog,
                analysis,
                func_scopes,
                param_id,
                VarKind::Let,
            );
        }
    }
    fc.emit(Op::Pop);
    Ok(())
}

/// Compile one copy of the finalizer of `try_stmt`, in the finalizer's own scope
/// wherever the copy goes.  A `try` without a finalizer has no code for it.
pub(super) fn compile_finalizer(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    try_stmt: NodeId<Stmt>,
) -> Result<(), CompileError> {
    let StmtKind::Try {
        finalizer: Some(finalizer),
        ..
    } = &prog.stmts.get(try_stmt).kind
    else {
        return Ok(());
    };
    with_scope(
        fc,
        prog,
        analysis,
        func_scopes,
        (try_stmt, ScopePart::Finalizer),
        |_, _| Ok(()),
        finalizer,
        |fc, func_scopes| compile_statements(fc, prog, analysis, func_scopes, finalizer),
    )
}

/// Compile the clauses of a `switch`, whose discriminant is on the stack, and
/// pop it (ECMA-262 §14.12.2 CaseBlockEvaluation).
fn compile_case_block(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    cases: &[SwitchCase],
) -> Result<(), CompileError> {
    // First pass: emit tests and conditional jumps.
    //
    // For each case with a test:
    //   Dup discriminant    [disc disc]
    //   PushConst(case_val) [disc disc case_val]
    //   StrictEq            [disc bool]
    //   JumpIfTrue → entry  [disc]       (pops bool; if true, jumps to case entry)
    //                                     (if false, falls through to next test)
    //
    // After all tests, jump to default or end (discriminant on stack).
    let mut case_entry_patches: Vec<u32> = Vec::new();
    let mut has_default = false;
    let mut default_idx: usize = 0;

    for (i, case) in cases.iter().enumerate() {
        if let Some(test) = case.test {
            fc.emit(Op::Dup); // keep discriminant
            compile_expr(fc, prog, analysis, func_scopes, test)?;
            fc.emit(Op::StrictEq);
            let patch = fc.emit_jump(Op::JumpIfTrue);
            case_entry_patches.push(patch);
        } else {
            has_default = true;
            default_idx = i;
            case_entry_patches.push(0); // not used for jump
        }
    }

    // No case matched: jump to default or end.
    let no_match_jump = fc.emit_jump(Op::Jump);

    // Second pass: emit case bodies.
    //
    // Each case entry point (jumped to from the test phase) pops
    // the discriminant, then falls through to the body statements.
    // Fall-through from a previous case body goes directly to the
    // body statements (skipping the Pop), which is why we use a
    // jump-over pattern: entry → Pop disc → Jump over skip →
    // [fall-through entry] → body statements.
    //
    // Simplified: each case emits a "Pop + body". The test jump
    // lands at the Pop. Fall-through from prev case jumps over
    // the Pop to the body.
    fc.regions.push(Region::Switch(Vec::new())); // for break support (continue skips switch contexts)
    let mut fallthrough_patches: Vec<u32> = Vec::new();
    let mut entry_pcs: Vec<u32> = Vec::new();

    for (i, case) in cases.iter().enumerate() {
        // Record the entry PC (where test-match jumps land).
        let entry_pc = fc.pc();
        entry_pcs.push(entry_pc);

        // Patch the test jump for this case.
        if case.test.is_some() {
            fc.patch_jump(case_entry_patches[i]);
        }

        // Pop discriminant (only reached from test jump, not fall-through).
        fc.emit(Op::Pop);

        // Patch fall-through from previous case body to skip the Pop.
        for ft_patch in fallthrough_patches.drain(..) {
            fc.patch_jump(ft_patch);
        }

        // Emit body statements.
        compile_statements(fc, prog, analysis, func_scopes, &case.consequent)?;

        // If there's a next case, emit a jump placeholder for
        // fall-through (to skip the next case's Pop).
        if i + 1 < cases.len() {
            let ft = fc.emit_jump(Op::Jump);
            fallthrough_patches.push(ft);
        }
    }

    // If the last case body falls through (no break) and there's no
    // default, it would reach the trailing Pop intended only for the
    // no-match path. Emit a jump to skip it.
    let end_fallthrough = if has_default {
        None
    } else {
        Some(fc.emit_jump(Op::Jump))
    };

    // Patch the no-match jump.
    if has_default {
        let default_pc = entry_pcs[default_idx];
        fc.patch_jump_to(no_match_jump, default_pc);
    } else {
        fc.patch_jump(no_match_jump);
        fc.emit(Op::Pop); // pop discriminant (no case matched)
    }
    // Patch the end-of-switch jump for last-case fall-through.
    if let Some(patch) = end_fallthrough {
        fc.patch_jump(patch);
    }
    fc.finish_target();
    Ok(())
}
