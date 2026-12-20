//! Statement compilation: StmtKind → bytecode.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::{ScopeAnalysis, ScopePart};

use super::exit::Region;
use super::expr::{compile_class, compile_expr};
use super::function::{with_scope, FunctionCompiler};
use super::resolve::FunctionScope;
use super::stmt_destructure::{compile_destructure_pattern, compile_pattern_store};
use super::stmt_loop;
use super::{CompileError, CompileErrorKind};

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
    if fc.pc() > STATEMENT_BYTECODE_LIMIT {
        return Err(CompileError {
            kind: CompileErrorKind::ResourceLimit,
            message: "function bytecode exceeds 16 MiB at statement entry".into(),
        });
    }
    let stmt = prog.stmts.get(stmt_id);
    fc.source_map.add(fc.pc(), stmt.span);

    match &stmt.kind {
        // No-ops: empty, parse error, debugger, stubs, hoisted function declarations.
        StmtKind::Empty
        | StmtKind::Error
        | StmtKind::Debugger
        | StmtKind::ImportDeclaration(_)
        | StmtKind::ExportDeclaration(_)
        | StmtKind::FunctionDeclaration(_) => {
            // A function declaration is initialized on entry to its scope
            // (`instantiate_functions`).
        }

        StmtKind::ClassDeclaration(class) => {
            compile_class(fc, prog, analysis, func_scopes, class)?;
            // Store the class (constructor) in its binding.
            if let Some(name) = &class.name {
                let loc = super::resolve::resolve_identifier(
                    *name,
                    fc.func_scope_idx,
                    fc.current_scope_idx,
                    func_scopes,
                    analysis,
                );
                match loc {
                    super::resolve::VarLocation::Local(slot) => {
                        // Clear TDZ for the outer class declaration binding.
                        fc.emit_u16(Op::InitLocal, slot);
                        fc.emit_u16(Op::SetLocal, slot);
                        fc.emit(Op::Pop);
                    }
                    super::resolve::VarLocation::Global => {
                        let name_u16 = prog.interner.get(*name);
                        let name_idx = fc.add_name_u16(name_u16);
                        fc.emit_u16(Op::SetGlobal, name_idx);
                        fc.emit(Op::Pop);
                    }
                    _ => {
                        fc.emit(Op::Pop);
                    }
                }
            } else {
                fc.emit(Op::Pop);
            }
        }

        StmtKind::ForIn { left, right, body } => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| {},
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
            is_await: _,
        } => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| {},
                &[],
                |fc, func_scopes| {
                    stmt_loop::compile_for_of(fc, prog, analysis, func_scopes, left, *right, *body)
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
            for decl in declarators {
                if let Some(init) = decl.init {
                    compile_expr(fc, prog, analysis, func_scopes, init)?;
                } else if *kind == VarKind::Var {
                    // var without init: already initialized to undefined at function entry.
                    continue;
                } else {
                    // let/const without init: push undefined (will be assigned).
                    fc.emit(Op::PushUndefined);
                }

                let pattern = prog.patterns.get(decl.pattern);
                match &pattern.kind {
                    PatternKind::Identifier(atom) => {
                        compile_pattern_store(fc, prog, analysis, func_scopes, *atom, *kind)?;
                    }
                    _ => {
                        compile_destructure_pattern(
                            fc,
                            prog,
                            analysis,
                            func_scopes,
                            decl.pattern,
                            *kind,
                        )?;
                    }
                }
            }
        }

        StmtKind::Block(body) => {
            with_scope(
                fc,
                prog,
                analysis,
                func_scopes,
                (stmt_id, ScopePart::Body),
                |_, _| {},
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
                |_, _| {},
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
            // NOTE: DO NOT pre-emit pending finally bodies OR iterator
            // closes here.  Unlike `return`/`break`/`continue`, a `throw`
            // routes through the runtime's exception-handler mechanism,
            // which naturally transfers control to the nearest catch
            // (which falls through to finally) or to a for-of body's
            // catch handler (which performs the IteratorClose).
            // Pre-emitting either inline would cause it to run twice
            // when caught locally — for finally bodies (per the bug fix
            // in PR2 commit 9), and for iterators (the for-of catch
            // handler also closes via close_flag).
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
                |_, _| {},
                block,
                |fc, func_scopes| compile_statements(fc, prog, analysis, func_scopes, block),
            )?;
            fc.regions.pop();
            fc.emit(Op::PopExceptionHandler);
            if finalizer.is_some() && handler.is_none() {
                fc.regions.pop();
            }

            // ── try/finally without catch: two-copy layout ──────────
            //
            //   PushExceptionHandler(catch=rethrow_entry,
            //                        finally=normal_finally_pc)
            //   <try body>
            //   PopExceptionHandler
            //   <finally body>          ← normal path (also the finally_ip
            //   Op::EndFinally           target for `Generator.prototype
            //   Jump(end)                .return` injection when we need to
            //   rethrow_entry:           run finally before returning)
            //   PushException
            //   <finally body>          (duplicate for exception path)
            //   Throw                   ← re-throw the saved exception
            //   end:
            //
            // The `finally_ip` in the exception handler points at the
            // *normal-path* finally body — `handle_exception` still routes
            // throws through `catch_ip` (rethrow_entry) because `catch_ip`
            // takes precedence, but `Op::EndFinally` / `.return` routing
            // use `finally_ip` to reach the finally body without the
            // PushException-then-Throw wrapper.
            //
            // When a catch block is present the original layout is kept:
            // exception → catch → finally (shared), with finally_ip
            // pointing at the shared finally body.

            if handler.is_none() && finalizer.is_some() {
                // Normal path: run finally body, then jump over rethrow.
                let normal_finally_pc = fc.pc();
                compile_finalizer(fc, prog, analysis, func_scopes, stmt_id)?;
                fc.emit(Op::EndFinally);
                let end_jump = fc.emit_jump(Op::Jump);

                // Exception path: PushException → finally body → Throw.
                // No EndFinally here: the trailing Throw handles abrupt
                // completion propagation (re-raising the saved exception).
                let rethrow_entry = fc.pc();
                fc.emit(Op::PushException);
                fc.regions.push(Region::Residue(1));
                compile_finalizer(fc, prog, analysis, func_scopes, stmt_id)?;
                fc.regions.pop();
                fc.emit(Op::Throw);

                fc.patch_jump(end_jump);

                // Patch handler: catch_ip = rethrow_entry,
                //                finally_ip = normal_finally_pc.
                fc.patch_exception_handler(
                    handler_patch_pos,
                    Some(rethrow_entry),
                    Some(normal_finally_pc),
                );
            } else {
                // Original layout for try/catch, try/catch/finally.
                let finally_jump = fc.emit_jump(Op::Jump); // jump over catch

                // Catch block.
                let catch_offset = handler.as_ref().map(|_| fc.pc());
                // If there's a finally block, we need a second exception handler
                // around the catch body so that throws/returns inside catch
                // still execute finally.
                let catch_rethrow_patch = if handler.is_some() && finalizer.is_some() {
                    let patch = fc.emit_exception_handler();
                    fc.regions.push(Region::Handler);
                    Some(patch)
                } else {
                    None
                };

                if let Some(catch) = handler {
                    with_scope(
                        fc,
                        prog,
                        analysis,
                        func_scopes,
                        (stmt_id, ScopePart::Catch),
                        |fc, func_scopes| {
                            bind_catch_parameter(fc, prog, analysis, func_scopes, catch);
                        },
                        &catch.body,
                        |fc, func_scopes| {
                            compile_statements(fc, prog, analysis, func_scopes, &catch.body)
                        },
                    )?;
                }

                // Pop the catch-body exception handler (if we pushed one).
                if catch_rethrow_patch.is_some() {
                    fc.regions.pop();
                    fc.emit(Op::PopExceptionHandler);
                }

                fc.patch_jump(finally_jump);

                // Finally block (if present).  Emit `Op::EndFinally` after
                // the body so externally injected abrupt completions that
                // routed here (via `handle_exception` falling through to
                // `finally_ip`, or `Generator.prototype.return`) can resume
                // propagation.  For normal fall-through pending_completion
                // is `None` and EndFinally is a no-op.
                //
                let finally_pc = if finalizer.is_some() {
                    fc.regions.pop();
                    let pc = fc.pc();
                    compile_finalizer(fc, prog, analysis, func_scopes, stmt_id)?;
                    fc.emit(Op::EndFinally);
                    Some(pc)
                } else {
                    None
                };

                fc.patch_exception_handler(handler_patch_pos, catch_offset, finally_pc);

                // Patch the catch-body exception handler (if present).
                // This handler routes exceptions thrown inside `catch` to a
                // rethrow stub that runs `finally` body then re-throws.
                // No EndFinally here: the trailing Throw handles propagation.
                if let Some(patch_pos) = catch_rethrow_patch {
                    let end_jump = fc.emit_jump(Op::Jump); // skip rethrow stub on normal path

                    let rethrow_entry = fc.pc();
                    fc.emit(Op::PushException);
                    fc.regions.push(Region::Residue(1));
                    compile_finalizer(fc, prog, analysis, func_scopes, stmt_id)?;
                    fc.regions.pop();
                    fc.emit(Op::Throw);

                    fc.patch_jump(end_jump);

                    // Patch: catch_ip = rethrow_entry, no finally_ip.
                    fc.patch_exception_handler(patch_pos, Some(rethrow_entry), None);
                }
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
                |_, _| {},
                &functions,
                |fc, func_scopes| compile_case_block(fc, prog, analysis, func_scopes, cases),
            )?;
        }
    }

    Ok(())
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

/// Store the caught exception in the catch parameter, if that is an identifier.
fn bind_catch_parameter(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    catch: &CatchClause,
) {
    fc.emit(Op::PushException);
    if let Some(param_id) = catch.param {
        let pattern = prog.patterns.get(param_id);
        if let PatternKind::Identifier(atom) = &pattern.kind {
            let loc = super::resolve::resolve_identifier(
                *atom,
                fc.func_scope_idx,
                fc.current_scope_idx,
                func_scopes,
                analysis,
            );
            if let super::resolve::VarLocation::Local(slot) = loc {
                fc.emit_u16(Op::SetLocal, slot);
            }
        }
    }
    fc.emit(Op::Pop);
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
        |_, _| {},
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
