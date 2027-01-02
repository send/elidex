//! Operator-to-opcode mappings and unary/update expression compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::expr::compile_expr;
use super::expr_assign::{
    emit_const_error, emit_unsupported, rejects_write, unsupported_member_target, Store,
};
use super::expr_member::{
    compile_member_key, compile_member_ref, compile_optional_chain, peel_paren, ChainUse,
    MemberRef, PrivateRef,
};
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
/// Defect against §13.5.1.1: `delete (x)` is an early error, but the parser
/// accepts it and the result here is `true`.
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

/// The update of an identifier (ECMA-262 §13.4.2.1–§13.4.5.1).
fn compile_identifier_update(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    op: UpdateOp,
    prefix: bool,
) -> Result<(), CompileError> {
    let loc = resolve_identifier(
        atom,
        fc.func_scope_idx,
        fc.current_scope_idx,
        func_scopes,
        analysis,
    )?;
    let owner = fc.func_scope_idx;
    if rejects_write(fc, analysis, &func_scopes[owner], atom, loc, Store::Assign) {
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
        }
        VarLocation::Global => {
            let name = prog.interner.get(atom);
            let name_idx = fc.add_name_u16(name)?;
            let update_op = match op {
                UpdateOp::Increment => Op::IncGlobal,
                UpdateOp::Decrement => Op::DecGlobal,
            };
            let ic = fc.alloc_ic_slot()?;
            fc.emit_u32_u32_u8(update_op, name_idx, ic, u8::from(prefix));
        }
        VarLocation::Upvalue(idx) => {
            emit_upvalue_update(fc, idx, op, prefix);
        }
        VarLocation::Module(idx) => {
            let update_op = match op {
                UpdateOp::Increment => Op::IncModuleVar,
                UpdateOp::Decrement => Op::DecModuleVar,
            };
            fc.emit_u16_u8(update_op, idx, u8::from(prefix));
        }
    }
    Ok(())
}

/// The update of an upvalue, which has no instruction of its own.
fn emit_upvalue_update(fc: &mut FunctionCompiler, idx: u16, op: UpdateOp, prefix: bool) {
    let step = match op {
        UpdateOp::Increment => Op::IncrementNumeric,
        UpdateOp::Decrement => Op::DecrementNumeric,
    };
    fc.emit_u16(Op::GetUpvalue, idx);
    if prefix {
        fc.emit(step);
        fc.emit_u16(Op::SetUpvalue, idx);
    } else {
        // The converted old value stays under the new one.
        fc.emit(Op::ToNumeric);
        fc.emit(Op::Dup);
        fc.emit(step);
        fc.emit_u16(Op::SetUpvalue, idx);
        fc.emit(Op::Pop);
    }
}

/// `++` or `--` of a private member: `[object key -- value]` (ECMA-262
/// §13.4.2.1–§13.4.5.1).  A field has its own instructions.  Else the old value
/// of a postfix form waits in a hidden local: it cannot lie between the
/// Reference and the new value.
fn compile_private_update(
    fc: &mut FunctionCompiler,
    prog: &Program,
    func_scopes: &mut [FunctionScope],
    member: MemberRef,
    op: UpdateOp,
    prefix: bool,
) -> Result<(), CompileError> {
    if matches!(member, MemberRef::Private(PrivateRef::Field)) {
        let update = match op {
            UpdateOp::Increment => Op::IncPrivate,
            UpdateOp::Decrement => Op::DecPrivate,
        };
        fc.emit_u8(update, u8::from(prefix));
        return Ok(());
    }
    let step = match op {
        UpdateOp::Increment => Op::IncrementNumeric,
        UpdateOp::Decrement => Op::DecrementNumeric,
    };
    member.emit_get_keep(fc, prog)?; //                       [ref value]
    if prefix {
        fc.emit(step);
        return member.emit_set(fc, prog);
    }
    let old = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit(Op::ToNumeric);
    fc.emit_u16(Op::SetLocal, old);
    fc.emit(step); //                                          [ref new]
    member.emit_set(fc, prog)?; //                             [new]
    fc.emit(Op::Pop);
    fc.emit_u16(Op::GetLocal, old); //                         [old]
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
    // Parentheses keep a Reference (ECMA-262 §13.2.9.2).
    let arg = prog.exprs.get(peel_paren(prog, argument));
    if let ExprKind::Identifier(atom) = &arg.kind {
        return compile_identifier_update(fc, prog, analysis, func_scopes, *atom, op, prefix);
    }
    // Member expression updates (++obj.prop, obj[key]++).
    if let ExprKind::Member {
        object,
        property,
        computed,
    } = &arg.kind
    {
        // The SAME admissibility gate the assignment forms use, for the same
        // reason: `super.x++` lowered its base to `Op::PushUndefined` and reported a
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
        if matches!(property, MemberProp::PrivateIdentifier(_)) {
            let member = compile_member_key(fc, prog, analysis, func_scopes, property, *computed)?;
            compile_private_update(fc, prog, func_scopes, member, op, prefix)?;
        } else if *computed {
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
        // A call target (`f()++`).  Previously this
        // compiled the operand for side effects and emitted no update at all —
        // the same silent-no-op shape the member gate above rejects.
        // Owned by `#11-vm-assignment-target-completeness`; the slot id stays
        // out of the message, which page script reads as `e.message`.
        emit_unsupported(fc, "update of this target is not yet supported")?;
    }
    Ok(())
}
