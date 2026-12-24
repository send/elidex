//! Iteration statements: `for-in` / `for-of` / `while` / `do-while` / `for`.
//!
//! ECMA-262 §14.7 Iteration Statements, split from `stmt.rs` along the call
//! graph rather than the line count: `compile_forin_left_binding` moved because
//! only these arms call it.
//!
//! Each arm is entered from `compile_stmt`, a `for` in its own scope, and
//! re-enters it for the loop body.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::{BindingKind, ScopeAnalysis};

use super::exit::Iteration;
use super::expr::compile_expr;
use super::expr_assign::{
    compile_identifier_store, emit_unsupported, unsupported_member_target, Store,
};
use super::function::{emit_scope_entry, FunctionCompiler};
use super::resolve::FunctionScope;
use super::stmt::compile_stmt;
use super::stmt_destructure::{compile_destructure_pattern, compile_pattern_store};
use super::CompileError;

/// `for (left in right) body` — ECMA-262 §14.7.5.
pub(super) fn compile_for_in(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    left: &ForInOfLeft,
    right: NodeId<Expr>,
    body: NodeId<Stmt>,
) -> Result<(), CompileError> {
    compile_expr(fc, prog, analysis, func_scopes, right)?;
    fc.emit(Op::ForInIterator);
    let loop_start = fc.pc();
    fc.enter_loop(Iteration::Enumerate);
    fc.emit(Op::ForInNext); // [iterator key done]
    let exit_patch = fc.emit_jump(Op::JumpIfTrue); // if done, exit
                                                   // Bind `left` to key (key is on stack).
    compile_forin_left_binding(fc, prog, analysis, func_scopes, left)?;
    compile_stmt(fc, prog, analysis, func_scopes, body)?;
    // Patch continue jumps to loop_start.
    fc.patch_continues(loop_start);
    fc.emit_jump_to(Op::Jump, loop_start);
    fc.patch_jump(exit_patch);
    fc.emit(Op::Pop); // pop leftover key from done path
    fc.emit(Op::Pop); // pop iterator
    fc.finish_target();
    Ok(())
}

/// §7.4.11. An injected return can fail while closing. For an incoming
/// throw the original exception wins, even when the close runs user code.
pub(super) fn emit_iterator_cleanup(fc: &mut FunctionCompiler, patch: u32) {
    let normal = fc.emit_jump(Op::Jump);
    let catch = fc.pc();
    fc.emit(Op::PushException);
    fc.emit(Op::Swap);
    fc.emit(Op::IteratorCloseThrow);
    fc.emit(Op::Throw);
    let returning = fc.pc();
    fc.emit(Op::IteratorClose);
    fc.emit(Op::EndFinally);
    fc.patch_exception_handler(patch, Some(catch), Some(returning));
    fc.patch_jump(normal);
}

/// `for (left of right) body` — ECMA-262 §14.7.5.
pub(super) fn compile_for_of(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    left: &ForInOfLeft,
    right: NodeId<Expr>,
    body: NodeId<Stmt>,
) -> Result<(), CompileError> {
    compile_expr(fc, prog, analysis, func_scopes, right)?;
    fc.emit(Op::GetIterator);
    // Save iterator to a temp local so return/throw can close it.
    let iter_slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit(Op::Dup);
    fc.emit_u16(Op::SetLocal, iter_slot);
    fc.emit(Op::Pop);

    // The handler depth includes the iterator record. IteratorNext
    // marks it done on exhaustion or a failed step (§7.4.10).
    let handler_patch_pos = fc.emit_exception_handler();
    let loop_start = fc.pc();
    fc.enter_loop(Iteration::Iterate(iter_slot));
    fc.emit(Op::IteratorNext);
    let exit_patch = fc.emit_jump(Op::JumpIfTrue);
    // Bind `left` to value (value is on stack).
    compile_forin_left_binding(fc, prog, analysis, func_scopes, left)?;
    compile_stmt(fc, prog, analysis, func_scopes, body)?;
    // Patch continue jumps to loop_start.
    fc.patch_continues(loop_start);
    fc.emit_jump_to(Op::Jump, loop_start);
    fc.patch_jump(exit_patch);
    fc.emit(Op::PopExceptionHandler);
    fc.emit(Op::Pop); // pop leftover value from done path
    fc.emit(Op::Pop); // normal exhaustion: discard iterator without calling .return()
    emit_iterator_cleanup(fc, handler_patch_pos);
    fc.finish_target();
    Ok(())
}

/// §7.4.15 steps 3–7. Only an absent method skips Await.
pub(super) fn emit_async_close(fc: &mut FunctionCompiler, slot: u16) {
    fc.emit_u16(Op::GetLocal, slot);
    fc.emit(Op::AsyncIteratorReturn);
    let absent = fc.emit_jump(Op::JumpIfFalse);
    fc.emit(Op::Await);
    fc.emit(Op::CheckIteratorReturn);
    fc.patch_jump(absent);
}

/// §14.7.5.7 step 8. Only binding and body failures require close.
pub(super) fn compile_for_await(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    left: &ForInOfLeft,
    right: NodeId<Expr>,
    body: NodeId<Stmt>,
) -> Result<(), CompileError> {
    compile_expr(fc, prog, analysis, func_scopes, right)?;
    let iter = func_scopes[fc.func_scope_idx].reserve_slot()?;
    let value = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit(Op::GetAsyncIterator);
    fc.emit_u16(Op::SetLocal, iter);
    fc.emit(Op::Pop);
    let start = fc.pc();
    fc.emit_u16(Op::GetLocal, iter);
    fc.emit(Op::AsyncIteratorNext);
    fc.emit(Op::Await);
    fc.emit(Op::UnpackAsyncStep);
    let done = fc.emit_jump(Op::JumpIfTrue);
    fc.emit_u16(Op::SetLocal, value);
    fc.emit(Op::Pop);
    let protected = fc.emit_exception_handler();
    fc.enter_loop(Iteration::AsyncIterate(iter));
    fc.emit_u16(Op::GetLocal, value);
    compile_forin_left_binding(fc, prog, analysis, func_scopes, left)?;
    compile_stmt(fc, prog, analysis, func_scopes, body)?;
    fc.patch_continues(fc.pc());
    fc.emit(Op::PopExceptionHandler);
    fc.emit_jump_to(Op::Jump, start);

    // §7.4.15 step 5. Keep the original throw below the awaited close,
    // including while a rejection overwrites current_exception.
    let failed = fc.pc();
    fc.patch_exception_handler(protected, Some(failed), None);
    fc.emit(Op::PushException);
    let closing = fc.emit_exception_handler();
    emit_async_close(fc, iter);
    fc.emit(Op::PopExceptionHandler);
    fc.patch_exception_handler(closing, Some(fc.pc()), None);
    fc.emit(Op::Throw);
    fc.patch_jump(done);
    fc.finish_target();
    Ok(())
}

/// `while (test) body` — ECMA-262 §14.7.3.
pub(super) fn compile_while(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    test: NodeId<Expr>,
    body: NodeId<Stmt>,
) -> Result<(), CompileError> {
    let loop_start = fc.pc();
    fc.enter_loop(Iteration::Plain);

    compile_expr(fc, prog, analysis, func_scopes, test)?;
    let exit_patch = fc.emit_jump(Op::JumpIfFalse);

    compile_stmt(fc, prog, analysis, func_scopes, body)?;

    // Patch continue jumps to loop_start (test re-evaluation).
    fc.patch_continues(loop_start);

    fc.emit_jump_to(Op::Jump, loop_start);
    fc.patch_jump(exit_patch);
    fc.finish_target();
    Ok(())
}

/// `do body while (test)` — ECMA-262 §14.7.2.
pub(super) fn compile_do_while(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    body: NodeId<Stmt>,
    test: NodeId<Expr>,
) -> Result<(), CompileError> {
    let loop_start = fc.pc();
    // Continue at the test after the body.
    fc.enter_loop(Iteration::Plain);

    compile_stmt(fc, prog, analysis, func_scopes, body)?;

    // Patch continue jumps to here (the test evaluation).
    fc.patch_continues(fc.pc());

    compile_expr(fc, prog, analysis, func_scopes, test)?;
    fc.emit_jump_to(Op::JumpIfTrue, loop_start);
    fc.finish_target();
    Ok(())
}

/// `for (init; test; update) body` — ECMA-262 §14.7.4.
#[allow(clippy::too_many_arguments)]
pub(super) fn compile_for(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    init: Option<&ForInit>,
    test: Option<NodeId<Expr>>,
    update: Option<NodeId<Expr>>,
    body: NodeId<Stmt>,
) -> Result<(), CompileError> {
    // Init.
    if let Some(for_init) = init {
        match for_init {
            ForInit::Declaration { kind, declarators } => {
                for decl in declarators {
                    if let Some(init_expr) = decl.init {
                        compile_expr(fc, prog, analysis, func_scopes, init_expr)?;
                    } else if *kind == VarKind::Var {
                        // var without init: already undefined at function entry.
                        continue;
                    } else {
                        // let/const without init: push undefined to exit TDZ.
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
            ForInit::Expression(e) => {
                compile_expr(fc, prog, analysis, func_scopes, *e)?;
                fc.emit(Op::Pop);
            }
        }
    }

    // ECMA-262 §14.7.4.3 ForBodyEvaluation step 2: the first test and body
    // get a binding apart from the one the init code saw.
    emit_per_iteration_bindings(fc, analysis, func_scopes);

    let loop_start = fc.pc();
    // Continue at the update after the body.
    fc.enter_loop(Iteration::Plain);

    // Test.
    let exit_patch = if let Some(test_expr) = test {
        compile_expr(fc, prog, analysis, func_scopes, test_expr)?;
        Some(fc.emit_jump(Op::JumpIfFalse))
    } else {
        None
    };

    // Body.
    compile_stmt(fc, prog, analysis, func_scopes, body)?;

    // Patch continue jumps to here (before update expression).
    fc.patch_continues(fc.pc());
    // §14.7.4.3 step 3.5: the update, the next test and body share the next
    // binding.
    emit_per_iteration_bindings(fc, analysis, func_scopes);

    // Update.
    if let Some(update_expr) = update {
        compile_expr(fc, prog, analysis, func_scopes, update_expr)?;
        fc.emit(Op::Pop);
    }

    fc.emit_jump_to(Op::Jump, loop_start);
    if let Some(patch) = exit_patch {
        fc.patch_jump(patch);
    }
    fc.finish_target();
    Ok(())
}

/// CreatePerIterationEnvironment (ECMA-262 §14.7.4.4) for the `for` whose
/// scope `fc` is in: each `let` of the head goes on under a new binding with
/// the same value.  A `const` or `var` head has none to copy, and for a `let`
/// that no closure captures the two bindings cannot be told apart.
fn emit_per_iteration_bindings(
    fc: &mut FunctionCompiler,
    analysis: &ScopeAnalysis,
    func_scopes: &[FunctionScope],
) {
    let scope_idx = fc.current_scope_idx;
    let locals = &func_scopes[fc.func_scope_idx].locals;
    let scope = &analysis.scopes[scope_idx];
    for binding in &scope.bindings {
        if binding.kind != BindingKind::Let || !scope.is_captured(binding.name) {
            continue;
        }
        if let Some(info) = locals.get(&(scope_idx, binding.name)) {
            fc.emit_u16(Op::CloseLocal, info.slot);
        }
    }
}

/// Compile the left-hand-side binding for `for-in` / `for-of`.
///
/// Expects the iteration value (key or element) on top of stack.
/// After this function, the value is consumed (popped).
fn compile_forin_left_binding(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    left: &ForInOfLeft,
) -> Result<(), CompileError> {
    // Each value gets new head bindings (§14.7.5.7), apart from the ones the
    // right-hand side and the previous iteration saw.
    emit_scope_entry(fc, analysis, func_scopes);
    match left {
        ForInOfLeft::Declaration { kind, pattern } => {
            let pat = prog.patterns.get(*pattern);
            if let PatternKind::Identifier(atom) = &pat.kind {
                compile_pattern_store(fc, prog, analysis, func_scopes, *atom, *kind)?;
            } else {
                compile_destructure_pattern(fc, prog, analysis, func_scopes, *pattern, *kind)?;
            }
        }
        ForInOfLeft::Pattern(expr_id) => {
            // Assignment target (e.g. `for (x in obj)`).
            let expr = prog.exprs.get(*expr_id);
            if let ExprKind::Identifier(atom) = &expr.kind {
                compile_identifier_store(fc, prog, analysis, func_scopes, *atom, Store::Assign)?;
                fc.emit(Op::Pop);
            } else {
                // A for-in/of head is a third *lowering* of an assignment
                // target, not a third set of targets. ECMA-262 §14.7.5.7
                // ForIn/OfBodyEvaluation routes a **non-destructuring** head
                // through step 8.g.ii.4.a
                // `Completion(PutValue(lhsRef.[[Value]], nextValue))` and a
                // **destructuring** one through step 8.g.i.1.a
                // `DestructuringAssignmentEvaluation` — the analogues of
                // §13.15.2's `LeftHandSideExpression = AssignmentExpression`
                // step 1.e and its destructuring branch at step 5. There
                // is no store lowering here for either, so every non-identifier
                // head — `for (o.p in obj)`, `for (this.#x of a)`,
                // `for (super.x of a)`, `for ([a,b] of a)` — is rejected the way
                // the assignment forms reject theirs, rather than discarding the
                // value through `Op::Pop`: that silent no-op is the shape
                // umbrella I-1 bans wherever it appears, and it survived here
                // because admissibility was decided inside each lowering.
                //
                // Slots: member heads → `#11-vm-assignment-target-completeness`
                // (with `#11-vm-class-private-fields` / `#11-step9-class-extras`
                // for the private and `super` cases, whose messages come from
                // the shared gate so `for (this.#x of a)` reports the same cause
                // as `this.#x = v`); destructuring heads →
                // `#11-vm-assignment-target-completeness`, the same slot its
                // `[a,b] = [b,a]` sibling carries.
                //
                // ⚠ The gate returning `None` does NOT mean this head is
                // lowerable — only that the *assignment* lowering accepts the
                // shape. See `unsupported_member_target`'s docstring.
                //
                // Emitted at the assignment site, not at loop entry: step 8.g
                // runs per iteration, so an empty iterable performs no
                // assignment and must not throw.  The value is consumed first,
                // keeping this function's documented stack effect.
                let message = match &expr.kind {
                    ExprKind::Member {
                        object,
                        property,
                        computed,
                    } => unsupported_member_target(prog, *object, property, *computed).unwrap_or(
                        "assignment to a member target in a for-in/of head is not yet supported",
                    ),
                    _ => "this for-in/of assignment target is not yet supported",
                };
                fc.emit(Op::Pop);
                emit_unsupported(fc, message)?;
            }
        }
    }
    Ok(())
}
