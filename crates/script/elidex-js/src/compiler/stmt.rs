//! Statement compilation: StmtKind → bytecode.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::{ScopeAnalysis, ScopeKind, ScopePart};
use crate::span::Span;

use super::expr::{compile_class, compile_expr};
use super::expr_function::instantiate_functions;
use super::function::{with_scope, FunctionCompiler};
use super::resolve::FunctionScope;
use super::stmt_destructure::{compile_destructure_pattern, compile_pattern_store};
use super::stmt_loop;
use super::{CompileError, CompileErrorKind};

/// Compile a statement.
#[allow(clippy::too_many_lines)]
pub fn compile_stmt(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    stmt_id: NodeId<Stmt>,
) -> Result<(), CompileError> {
    let stmt = prog.stmts.get(stmt_id);
    let span = stmt.span;
    fc.source_map.add(fc.pc(), span);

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
            stmt_loop::compile_for_in(fc, prog, analysis, func_scopes, left, *right, *body, span)?;
        }

        StmtKind::ForOf {
            left,
            right,
            body,
            is_await: _,
        } => {
            stmt_loop::compile_for_of(fc, prog, analysis, func_scopes, left, *right, *body, span)?;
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
            let saved_scope = fc.current_scope_idx;
            // Without a scope the names resolve outside the block, so its functions must
            // not be stored.  The same holds for a `try` body and a catch clause.
            if let Some(child_scope) = find_child_block_scope(analysis, fc.current_scope_idx, span)
            {
                fc.current_scope_idx = child_scope;
                instantiate_functions(fc, prog, analysis, func_scopes, body)?;
            }
            for &s in body {
                compile_stmt(fc, prog, analysis, func_scopes, s)?;
            }
            fc.current_scope_idx = saved_scope;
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
            stmt_loop::compile_for(
                fc,
                prog,
                analysis,
                func_scopes,
                init.as_ref(),
                *test,
                *update,
                *body,
                span,
            )?;
        }

        StmtKind::Return(arg) => {
            if let Some(expr_id) = arg {
                compile_expr(fc, prog, analysis, func_scopes, *expr_id)?;
            } else {
                fc.emit(Op::PushUndefined);
            }
            // If inside try/finally, emit finally bodies before returning.
            // The return value is on the stack; finally bodies must not consume it.
            // Finally bodies run before IteratorClose per spec (finally is
            // "closer" to the abrupt completion site).
            emit_pending_finally_bodies(fc, prog, analysis, func_scopes)?;
            // If inside for-of loop(s), close iterators before returning.
            emit_iter_close_range(fc, 0, fc.loop_stack.len());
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

        StmtKind::Break(label) => {
            // Finally bodies run before IteratorClose per spec (finally is
            // "closer" to the abrupt completion site).
            emit_pending_finally_bodies(fc, prog, analysis, func_scopes)?;
            // For for-of loops, emit IteratorClose for each for-of context
            // being exited so every iterator's .return() is called on
            // abrupt completion.
            let target_idx = if let Some(label_atom) = label {
                fc.label_map.get(label_atom).copied()
            } else {
                // Unlabeled break exits only the innermost loop.
                fc.loop_stack.len().checked_sub(1)
            };
            if let Some(target) = target_idx {
                emit_iter_close_range(fc, target, fc.loop_stack.len());
            }
            let patch = fc.emit_jump(Op::Jump);
            if let Some(label_atom) = label {
                let label_name = prog.interner.get_utf8(*label_atom);
                if let Some(&loop_idx) = fc.label_map.get(label_atom) {
                    if loop_idx >= fc.loop_stack.len() {
                        return Err(CompileError {
                            kind: CompileErrorKind::Syntax,
                            message: format!(
                                "label '{label_name}' is not associated with a loop or switch"
                            ),
                        });
                    }
                    fc.loop_stack[loop_idx].break_patches.push(patch);
                } else {
                    return Err(CompileError {
                        kind: CompileErrorKind::Syntax,
                        message: format!("undefined label '{label_name}'"),
                    });
                }
            } else {
                fc.add_break_patch(patch);
            }
        }

        StmtKind::Continue(label) => {
            emit_pending_finally_bodies(fc, prog, analysis, func_scopes)?;
            let patch = fc.emit_jump(Op::Jump);
            if let Some(label_atom) = label {
                let label_name = prog.interner.get_utf8(*label_atom);
                if let Some(&loop_idx) = fc.label_map.get(label_atom) {
                    if loop_idx >= fc.loop_stack.len() {
                        return Err(CompileError {
                            kind: CompileErrorKind::Syntax,
                            message: format!("label '{label_name}' is not associated with a loop"),
                        });
                    }
                    fc.loop_stack[loop_idx].continue_patches.push(patch);
                } else {
                    return Err(CompileError {
                        kind: CompileErrorKind::Syntax,
                        message: format!("undefined label '{label_name}'"),
                    });
                }
            } else {
                fc.add_continue_patch(patch);
            }
        }

        StmtKind::Labeled { label, body } => {
            // Map label to the current loop stack depth so that labeled
            // break/continue can target the loop that follows.
            let loop_depth = fc.loop_stack.len();
            fc.label_map.insert(*label, loop_depth);
            compile_stmt(fc, prog, analysis, func_scopes, *body)?;
            fc.label_map.remove(label);
        }

        StmtKind::Try {
            block,
            handler,
            finalizer,
        } => {
            let catch_placeholder = fc.pc();
            // PushExceptionHandler with placeholder offsets.
            fc.emit_u16_u16(Op::PushExceptionHandler, 0, 0);
            let handler_patch_pos = catch_placeholder + 1; // offset of catch u16

            // Push finally body onto the stack so that return/break/continue
            // inside the try block will emit it before jumping.  The stack
            // entry is popped before compiling the finally body itself: from
            // the finally body's own perspective there is no pending finally
            // to inline (that would recurse on `return` inside finally).
            if let Some(fin_block) = finalizer {
                fc.finally_stack.push(fin_block.clone());
            }

            // Try block (has its own Block scope in the scope tree).
            let saved_try_scope = fc.current_scope_idx;
            if let Some(try_block_scope) =
                find_child_block_scope(analysis, fc.current_scope_idx, span)
            {
                fc.current_scope_idx = try_block_scope;
                instantiate_functions(fc, prog, analysis, func_scopes, block)?;
            }
            for &s in block {
                compile_stmt(fc, prog, analysis, func_scopes, s)?;
            }
            fc.current_scope_idx = saved_try_scope;
            fc.emit(Op::PopExceptionHandler);

            // The finalizer stays on `finally_stack` while we compile
            // the catch body below — a `return`/`break`/`continue` inside
            // catch must still inline this finally before the abrupt
            // completion.  We only pop early when there is no catch,
            // because the no-catch path compiles the finally body
            // immediately next (and the finally body itself must be
            // compiled *outside* its own `finally_stack` entry to keep
            // `emit_pending_finally_bodies` clean).  For the catch path,
            // the pop happens right before compiling the shared finally
            // body, further down.
            if finalizer.is_some() && handler.is_none() {
                fc.finally_stack.pop();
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
                let fin_block = finalizer.as_ref().unwrap();
                // Normal path: run finally body, then jump over rethrow.
                let normal_finally_pc = fc.pc();
                for &s in fin_block {
                    compile_stmt(fc, prog, analysis, func_scopes, s)?;
                }
                fc.emit(Op::EndFinally);
                let end_jump = fc.emit_jump(Op::Jump);

                // Exception path: PushException → finally body → Throw.
                // No EndFinally here: the trailing Throw handles abrupt
                // completion propagation (re-raising the saved exception).
                let rethrow_entry = fc.pc();
                fc.emit(Op::PushException);
                for &s in fin_block {
                    compile_stmt(fc, prog, analysis, func_scopes, s)?;
                }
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
                let catch_offset = if handler.is_some() {
                    fc.pc()
                } else {
                    u32::MAX // no catch, no finally — shouldn't normally happen
                };
                // If there's a finally block, we need a second exception handler
                // around the catch body so that throws/returns inside catch
                // still execute finally.
                let catch_rethrow_patch = if handler.is_some() && finalizer.is_some() {
                    let placeholder = fc.pc();
                    fc.emit_u16_u16(Op::PushExceptionHandler, 0, 0);
                    Some(placeholder + 1) // offset of catch u16 in this handler
                } else {
                    None
                };

                if let Some(catch) = handler {
                    let saved_scope = fc.current_scope_idx;
                    let catch_scope =
                        find_child_catch_scope(analysis, fc.current_scope_idx, catch.span);
                    if let Some(catch_scope) = catch_scope {
                        fc.current_scope_idx = catch_scope;
                    }
                    // Bind catch parameter.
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
                    fc.emit(Op::Pop); // pop exception from stack
                    if catch_scope.is_some() {
                        instantiate_functions(fc, prog, analysis, func_scopes, &catch.body)?;
                    }

                    for &s in &catch.body {
                        compile_stmt(fc, prog, analysis, func_scopes, s)?;
                    }
                    fc.current_scope_idx = saved_scope;
                }

                // Pop the catch-body exception handler (if we pushed one).
                if catch_rethrow_patch.is_some() {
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
                // Pop `finally_stack` right before compiling the finally
                // body so that `return`/`break`/`continue` *inside* the
                // finally body does not re-emit itself via
                // `emit_pending_finally_bodies`.  We kept it on the stack
                // up through the catch body so abrupt completions *from
                // catch* correctly include this finalizer.
                if finalizer.is_some() {
                    fc.finally_stack.pop();
                }
                let finally_pc = if finalizer.is_some() {
                    Some(fc.pc())
                } else {
                    None
                };
                if let Some(fin_block) = finalizer {
                    for &s in fin_block {
                        compile_stmt(fc, prog, analysis, func_scopes, s)?;
                    }
                    fc.emit(Op::EndFinally);
                }

                // Patch the exception handler offsets.  `u32::MAX` on
                // `catch_offset` is the "no catch" sentinel; map to None
                // for the helper's absent-slot encoding.
                fc.patch_exception_handler(
                    handler_patch_pos,
                    (catch_offset != u32::MAX).then_some(catch_offset),
                    finally_pc,
                );

                // Patch the catch-body exception handler (if present).
                // This handler routes exceptions thrown inside `catch` to a
                // rethrow stub that runs `finally` body then re-throws.
                // No EndFinally here: the trailing Throw handles propagation.
                if let Some(patch_pos) = catch_rethrow_patch {
                    let end_jump = fc.emit_jump(Op::Jump); // skip rethrow stub on normal path

                    let rethrow_entry = fc.pc();
                    fc.emit(Op::PushException);
                    if let Some(fin_block) = finalizer {
                        for &s in fin_block {
                            compile_stmt(fc, prog, analysis, func_scopes, s)?;
                        }
                    }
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
    fc.push_switch(); // for break support (continue skips switch contexts)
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
        for &s in &case.consequent {
            compile_stmt(fc, prog, analysis, func_scopes, s)?;
        }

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
    fc.pop_loop();
    Ok(())
}

/// Find a child scope of `parent_idx` that is a `Block` scope matching `span`.
///
/// Shared: `Block`, `Try` and the three scoped iteration forms in `stmt_loop`.
pub(super) fn find_child_block_scope(
    analysis: &ScopeAnalysis,
    parent_idx: usize,
    span: Span,
) -> Option<usize> {
    let parent = &analysis.scopes[parent_idx];
    for &child_idx in &parent.children {
        let child = &analysis.scopes[child_idx];
        if child.kind == ScopeKind::Block && child.span == span {
            return Some(child_idx);
        }
    }
    None
}

/// Emit `IteratorClose` for all for-of loops in the given range of the loop stack.
///
/// Walks from innermost (top) to outermost so iterators are closed in LIFO order.
fn emit_iter_close_range(fc: &mut FunctionCompiler, from: usize, to: usize) {
    for i in (from..to).rev() {
        if let Some(slot) = fc.loop_stack[i].iter_local {
            fc.emit_u16(Op::GetLocal, slot);
            fc.emit(Op::IteratorClose);
        }
    }
}

/// Emit all pending finally bodies (innermost first) before a return/break/continue.
///
/// This ensures `try { return x; } finally { cleanup(); }` runs the cleanup
/// before the return takes effect.
///
/// Each finally body is compiled with *itself* temporarily removed from
/// `fc.finally_stack` (outer finallies remain).  Without this, a
/// `return` *inside* the finally body would trigger another
/// `emit_pending_finally_bodies` that sees the same finally on the stack
/// and recurses infinitely.  The outer finallies must stay visible, so a
/// nested `return` inside one finally still forwards through its enclosing
/// finallies correctly.
fn emit_pending_finally_bodies(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
) -> Result<(), CompileError> {
    let saved = std::mem::take(&mut fc.finally_stack);
    // Iterate innermost-to-outermost: indices (n-1)..=0 in reverse.
    for i in (0..saved.len()).rev() {
        // Outer finallies remain on the stack; this finally is excluded
        // from its own compile (prevents self-recursion on `return`).
        fc.finally_stack = saved[..i].to_vec();
        for &s in &saved[i] {
            compile_stmt(fc, prog, analysis, func_scopes, s)?;
        }
    }
    fc.finally_stack = saved;
    Ok(())
}

/// Find a child scope of `parent_idx` that is a `Catch` scope matching `catch_span`.
fn find_child_catch_scope(
    analysis: &ScopeAnalysis,
    parent_idx: usize,
    catch_span: Span,
) -> Option<usize> {
    let parent = &analysis.scopes[parent_idx];
    for &child_idx in &parent.children {
        let child = &analysis.scopes[child_idx];
        if child.kind == ScopeKind::Catch && child.span == catch_span {
            return Some(child_idx);
        }
    }
    None
}
