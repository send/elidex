//! Operator-to-opcode mappings and unary/update expression compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::expr::compile_expr;
use super::expr_assign::{
    emit_const_error, emit_unsupported, rejects_write, unsupported_member_target, Store,
};
use super::expr_member::{compile_member_ref, compile_optional_chain, peel_paren, ChainUse};
use super::function::FunctionCompiler;
use super::resolve::{resolve_identifier, FunctionScope, VarLocation};
use super::CompileError;

/// Map compound AssignOp to the corresponding binary opcode.
pub(super) fn compound_op_to_opcode(op: AssignOp) -> Op {
    match op {
        AssignOp::AddAssign => Op::Add,
        AssignOp::SubAssign => Op::Sub,
        AssignOp::MulAssign => Op::Mul,
        AssignOp::DivAssign => Op::Div,
        AssignOp::ModAssign => Op::Mod,
        AssignOp::ExpAssign => Op::Exp,
        AssignOp::ShlAssign => Op::Shl,
        AssignOp::ShrAssign => Op::Shr,
        AssignOp::UShrAssign => Op::UShr,
        AssignOp::BitAndAssign => Op::BitAnd,
        AssignOp::BitOrAssign => Op::BitOr,
        AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullCoalAssign => {
            unreachable!(
                "logical assignment operators use short-circuit, not compound_op_to_opcode"
            )
        }
        AssignOp::BitXorAssign => Op::BitXor,
        AssignOp::Assign => unreachable!("plain assign should not call compound_op_to_opcode"),
    }
}

/// Map BinaryOp to opcode.
pub(super) fn binary_op_to_opcode(op: BinaryOp) -> Op {
    match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Mod => Op::Mod,
        BinaryOp::Exp => Op::Exp,
        BinaryOp::BitAnd => Op::BitAnd,
        BinaryOp::BitOr => Op::BitOr,
        BinaryOp::BitXor => Op::BitXor,
        BinaryOp::Shl => Op::Shl,
        BinaryOp::Shr => Op::Shr,
        BinaryOp::UShr => Op::UShr,
        BinaryOp::Eq => Op::Eq,
        BinaryOp::NotEq => Op::NotEq,
        BinaryOp::StrictEq => Op::StrictEq,
        BinaryOp::StrictNotEq => Op::StrictNotEq,
        BinaryOp::Lt => Op::Lt,
        BinaryOp::LtEq => Op::LtEq,
        BinaryOp::Gt => Op::Gt,
        BinaryOp::GtEq => Op::GtEq,
        BinaryOp::In => Op::In,
        BinaryOp::Instanceof => Op::Instanceof,
    }
}

/// Map UnaryOp to opcode. `Delete` is intercepted upstream in `compile_unary_expr`.
fn unary_op_to_opcode(op: UnaryOp) -> Op {
    match op {
        UnaryOp::Minus => Op::Neg,
        UnaryOp::Plus => Op::Pos,
        UnaryOp::Not => Op::Not,
        UnaryOp::BitwiseNot => Op::BitNot,
        UnaryOp::Typeof => Op::TypeOf,
        UnaryOp::Void => Op::Void,
        UnaryOp::Delete => unreachable!("Delete handled by compile_unary_expr early-return"),
    }
}

/// Emit a prefix/postfix update sequence (++/--) for non-local targets.
///
/// `emit_load` pushes the current value; `emit_store` pops and stores the new value.
fn emit_update_sequence(
    fc: &mut FunctionCompiler,
    op: UpdateOp,
    prefix: bool,
    emit_load: impl FnOnce(&mut FunctionCompiler),
    emit_store: impl FnOnce(&mut FunctionCompiler),
) {
    emit_load(fc);
    if !prefix {
        fc.emit(Op::Dup); // postfix: keep old value under new
    }
    fc.emit_u8(Op::PushI8, 1);
    fc.emit(match op {
        UpdateOp::Increment => Op::Add,
        UpdateOp::Decrement => Op::Sub,
    });
    if prefix {
        fc.emit(Op::Dup); // prefix: keep new value
    }
    emit_store(fc);
}

/// Compile a unary expression (typeof, delete, and standard unary ops).
pub(super) fn compile_unary_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    op: UnaryOp,
    argument: NodeId<Expr>,
) -> Result<(), CompileError> {
    if matches!(op, UnaryOp::Typeof) {
        // typeof on unresolved global should not throw.
        let arg = prog.exprs.get(argument);
        if let ExprKind::Identifier(atom) = &arg.kind {
            let loc = resolve_identifier(
                *atom,
                fc.func_scope_idx,
                fc.current_scope_idx,
                func_scopes,
                analysis,
            )?;
            if loc == VarLocation::Global {
                let name = prog.interner.get(*atom);
                let idx = fc.add_name_u16(name)?;
                fc.emit_u32(Op::TypeOfGlobal, idx);
                return Ok(());
            }
        }
    }
    if matches!(op, UnaryOp::Delete) {
        return compile_delete(fc, prog, analysis, func_scopes, argument);
    }
    compile_expr(fc, prog, analysis, func_scopes, argument)?;
    fc.emit(unary_op_to_opcode(op));
    Ok(())
}

/// §13.5.1.2 `delete UnaryExpression`. A member Reference reaches it through
/// parentheses and optional chains; an operand that is not a Reference is
/// evaluated and the result is `true`.
///
/// Defect against §13.5.1.1: `delete (x)` and `delete o.#x` are early errors,
/// but the parser accepts them and the result here is `true`.
fn compile_delete(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    argument: NodeId<Expr>,
) -> Result<(), CompileError> {
    match &prog.exprs.get(peel_paren(prog, argument)).kind {
        ExprKind::Member {
            object,
            property,
            computed,
        } => compile_member_ref(
            fc,
            prog,
            analysis,
            func_scopes,
            *object,
            property,
            *computed,
            false,
        )?
        .emit_delete(fc, prog),
        ExprKind::OptionalChain { base, chain }
            if matches!(chain.last(), Some(OptionalChainPart::Member { .. })) =>
        {
            compile_optional_chain(
                fc,
                prog,
                analysis,
                func_scopes,
                *base,
                chain,
                ChainUse::Delete,
            )
        }
        _ => {
            compile_expr(fc, prog, analysis, func_scopes, argument)?;
            fc.emit(Op::Pop);
            fc.emit(Op::PushTrue);
            Ok(())
        }
    }
}

fn emit_const_update(
    fc: &mut FunctionCompiler,
    loc: VarLocation,
    op: UpdateOp,
) -> Result<(), CompileError> {
    // §13.4.2.1–§13.4.5.1: ToNumeric and arithmetic precede PutValue.
    match loc {
        VarLocation::Local(slot) => fc.emit_u16(Op::GetLocal, slot),
        VarLocation::Upvalue(idx) => fc.emit_u16(Op::GetUpvalue, idx),
        _ => unreachable!("immutable lexical binding"),
    }
    fc.emit(match op {
        UpdateOp::Increment => Op::IncrementNumeric,
        UpdateOp::Decrement => Op::DecrementNumeric,
    });
    emit_const_error(fc)?;
    Ok(())
}

/// Compile a prefix/postfix update expression (++/--).
pub(super) fn compile_update_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    op: UpdateOp,
    prefix: bool,
    argument: NodeId<Expr>,
) -> Result<(), CompileError> {
    let arg = prog.exprs.get(argument);
    if let ExprKind::Identifier(atom) = &arg.kind {
        let loc = resolve_identifier(
            *atom,
            fc.func_scope_idx,
            fc.current_scope_idx,
            func_scopes,
            analysis,
        )?;
        let owner = fc.func_scope_idx;
        if rejects_write(fc, analysis, &func_scopes[owner], *atom, loc, Store::Assign) {
            emit_const_update(fc, loc, op)?;
            return Ok(());
        }
        match loc {
            VarLocation::Local(slot) => {
                let inc_op = match op {
                    UpdateOp::Increment => Op::IncLocal,
                    UpdateOp::Decrement => Op::DecLocal,
                };
                fc.emit_u16_u8(inc_op, slot, u8::from(prefix));
                return Ok(());
            }
            VarLocation::Global => {
                let name = prog.interner.get(*atom);
                let load_idx = fc.add_name_u16(name)?;
                let ic = fc.alloc_ic_slot()?;
                let store_idx = fc.add_name_u16(name)?;
                emit_update_sequence(
                    fc,
                    op,
                    prefix,
                    |f| f.emit_u32_u32(Op::GetGlobal, load_idx, ic),
                    |f| {
                        f.emit_u32(Op::SetGlobal, store_idx);
                        f.emit(Op::Pop);
                    },
                );
                return Ok(());
            }
            VarLocation::Upvalue(uv_idx) => {
                emit_update_sequence(
                    fc,
                    op,
                    prefix,
                    |f| f.emit_u16(Op::GetUpvalue, uv_idx),
                    |f| {
                        f.emit_u16(Op::SetUpvalue, uv_idx);
                        f.emit(Op::Pop);
                    },
                );
                return Ok(());
            }
            // Slot: `#11-vm-assignment-target-completeness`.
            VarLocation::Module(_) => {
                emit_unsupported(fc, "assignment to an imported binding is not supported")?;
                return Ok(());
            }
        }
    }
    // Member expression updates (++obj.prop, obj[key]++).
    if let ExprKind::Member {
        object,
        property,
        computed,
    } = &arg.kind
    {
        // The SAME admissibility gate the assignment forms use, for the same
        // reason: `this.#x++` used to emit only the base, so the update was
        // silently lost and the expression evaluated to the *object* — the exact
        // failure mode `unsupported_member_target` exists to ban — and
        // `super.x++` lowered its base to `Op::PushUndefined` and reported a
        // misleading "cannot read property of undefined".  Update expressions
        // are a second *lowering* of the same targets, not a second set of
        // targets, so they must not re-decide admissibility.  ECMA-262 §13.4's
        // update productions evaluate their operand to a Reference Record once
        // and reuse it for `GetValue` / `PutValue` exactly as §13.15.2 does —
        // postfix over a `LeftHandSideExpression` (§13.4.2.1 / §13.4.3.1),
        // prefix over a `UnaryExpression` (§13.4.4.1 / §13.4.5.1).
        if let Some(message) = unsupported_member_target(prog, *object, property, *computed) {
            emit_unsupported(fc, message)?;
            return Ok(());
        }
        compile_expr(fc, prog, analysis, func_scopes, *object)?;
        if *computed {
            let MemberProp::Expression(prop_expr_id) = property else {
                unreachable!("gate admits only Expression for a computed target")
            };
            // Computed property: use IncElem/DecElem.
            compile_expr(fc, prog, analysis, func_scopes, *prop_expr_id)?;
            let inc_op = match op {
                UpdateOp::Increment => Op::IncElem,
                UpdateOp::Decrement => Op::DecElem,
            };
            fc.emit_u8(inc_op, u8::from(prefix));
        } else {
            let MemberProp::Identifier(prop_atom) = property else {
                unreachable!("gate admits only Identifier for a non-computed target")
            };
            // Static property: use IncProp/DecProp.
            let prop_name = prog.interner.get(*prop_atom);
            let name_idx = fc.add_name_u16(prop_name)?;
            let inc_op = match op {
                UpdateOp::Increment => Op::IncProp,
                UpdateOp::Decrement => Op::DecProp,
            };
            fc.emit_u32_u8(inc_op, name_idx, u8::from(prefix));
        }
    } else {
        // A parenthesized or call target (`(x)++`, `f()++`).  Previously this
        // compiled the operand for side effects and emitted no update at all —
        // the same silent-no-op shape the member gate above rejects.
        // Owned by `#11-vm-assignment-target-completeness`; the slot id stays
        // out of the message, which page script reads as `e.message`.
        emit_unsupported(fc, "update of this target is not yet supported")?;
    }
    Ok(())
}
