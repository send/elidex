//! Member access, call, and optional chain compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::expr::compile_expr;
use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::CompileError;

/// Compile a member property access (after object is on stack).
pub(super) fn compile_member_property(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    property: &MemberProp,
    computed: bool,
) -> Result<(), CompileError> {
    match property {
        MemberProp::Identifier(name) if !computed => {
            let name_u16 = prog.interner.get(*name);
            let idx = fc.add_name_u16(name_u16)?;
            let ic = fc.alloc_ic_slot()?;
            fc.emit_u32_u32(Op::GetProp, idx, ic);
        }
        MemberProp::Expression(e) => {
            compile_expr(fc, prog, analysis, func_scopes, *e)?;
            fc.emit(Op::GetElem);
        }
        MemberProp::Identifier(name) => {
            // computed identifier — compile as string key
            let name_u16 = prog.interner.get(*name);
            let idx = fc.add_name_u16(name_u16)?;
            fc.emit_u32(Op::PushConst, idx);
            fc.emit(Op::GetElem);
        }
        MemberProp::PrivateIdentifier(name) => {
            let name_u16 = prog.interner.get(*name);
            let idx = fc.add_name_u16(name_u16)?;
            fc.emit_u32(Op::GetPrivate, idx);
        }
    }
    Ok(())
}

pub(super) enum CallSite {
    Plain,
    Method,
    New,
    Super,
}

/// ECMA-262 §13.3.8.1 ArgumentListEvaluation. The callee and any receiver
/// are on the stack except for super, which resolves the parent from the
/// current frame (§13.3.7.1). Evaluate each argument exactly once, draining
/// each spread before evaluating the next argument.
pub(super) fn compile_arguments(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    arguments: &[Argument],
    site: CallSite,
) -> Result<(), CompileError> {
    let flat = u8::try_from(arguments.len()).ok().filter(|_| {
        !arguments
            .iter()
            .any(|arg| matches!(arg, Argument::Spread(_)))
    });
    if flat.is_none() {
        fc.emit(Op::CreateArray);
    }
    for arg in arguments {
        let (expr, append) = match arg {
            Argument::Expression(e) => (e, Op::ArrayPush),
            Argument::Spread(e) => (e, Op::ArraySpread),
        };
        compile_expr(fc, prog, analysis, func_scopes, *expr)?;
        if flat.is_none() {
            fc.emit(append);
        }
    }
    match (site, flat) {
        (CallSite::Plain, None) => fc.emit(Op::CallSpread),
        (CallSite::Method, None) => fc.emit(Op::CallMethodSpread),
        (CallSite::New, None) => fc.emit(Op::NewSpread),
        (CallSite::Super, flat) => {
            match flat {
                Some(n) => fc.emit_u8(Op::SuperCall, n),
                None => fc.emit(Op::SuperCallSpread),
            }
            // §13.3.7.1 step 12, after step 9 binds `this`.  Whether the class
            // has fields is seen at run time: an arrow with `super()` is
            // compiled without knowing its class.
            fc.emit(Op::InitializeFields);
            fc.emit(Op::Pop);
        }
        (CallSite::New, Some(n)) => fc.emit_u8(Op::New, n),
        (kind, Some(n)) => {
            let op = if matches!(kind, CallSite::Method) {
                Op::CallMethod
            } else {
                Op::Call
            };
            let ic = fc.alloc_call_ic_slot()?;
            fc.emit_u8_u32(op, n, ic);
        }
    }
    Ok(())
}

/// Compile a call expression (`callee(args)`, method calls, and `super(...args)`).
pub(super) fn compile_call_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    callee: NodeId<Expr>,
    arguments: &[Argument],
) -> Result<(), CompileError> {
    // Check if it's a method call (obj.method()).
    let callee_expr = prog.exprs.get(callee);
    let site = if let ExprKind::Member {
        object,
        property,
        computed,
    } = &callee_expr.kind
    {
        // Method call: push receiver, then callee.
        compile_expr(fc, prog, analysis, func_scopes, *object)?;
        fc.emit(Op::Dup); // keep receiver for CallMethod
        compile_member_property(fc, prog, analysis, func_scopes, property, *computed)?;
        CallSite::Method
    } else if matches!(callee_expr.kind, ExprKind::Super) {
        CallSite::Super
    } else {
        compile_expr(fc, prog, analysis, func_scopes, callee)?;
        CallSite::Plain
    };
    compile_arguments(fc, prog, analysis, func_scopes, arguments, site)
}

/// Compile an optional chain expression (`base?.chain`).
pub(super) fn compile_optional_chain_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    base: NodeId<Expr>,
    chain: &[OptionalChainPart],
) -> Result<(), CompileError> {
    // Compile base. Result on stack: [base_value]
    compile_expr(fc, prog, analysis, func_scopes, base)?;
    // Dup for nullish check: [base_value base_value]
    fc.emit(Op::Dup);
    // JumpIfNullish peeks (does not pop). If nullish → jump to null_path.
    let null_path_patch = fc.emit_jump(Op::JumpIfNullish);
    // Not nullish — pop the dup, leaving original value: [base_value]
    fc.emit(Op::Pop);
    // Compile chain parts on the base value.
    for (i, part) in chain.iter().enumerate() {
        match part {
            OptionalChainPart::Member { property, computed } => {
                // If the next part is a Call, keep the receiver for
                // CallMethod so that `obj?.method()` binds `this`
                // correctly to `obj`.
                let next_is_call = matches!(chain.get(i + 1), Some(OptionalChainPart::Call(_)));
                if next_is_call {
                    fc.emit(Op::Dup); // keep receiver
                }
                compile_member_property(fc, prog, analysis, func_scopes, property, *computed)?;
            }
            OptionalChainPart::Call(arguments) => {
                let site = if i > 0 && matches!(chain[i - 1], OptionalChainPart::Member { .. }) {
                    CallSite::Method
                } else {
                    CallSite::Plain
                };
                compile_arguments(fc, prog, analysis, func_scopes, arguments, site)?;
            }
        }
    }
    // Result is on stack: [chain_result]. Jump to end.
    let end_patch = fc.emit_jump(Op::Jump);
    // Null path: stack is [base_value base_value] (dup still there).
    fc.patch_jump(null_path_patch);
    // Pop both copies, push undefined.
    fc.emit(Op::Pop);
    fc.emit(Op::Pop);
    fc.emit(Op::PushUndefined);
    // End: stack has exactly 1 value.
    fc.patch_jump(end_patch);
    Ok(())
}
