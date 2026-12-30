//! Member access, call, and optional chain compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::{BindingKind, PrivateKind, ScopeAnalysis};

use super::expr::compile_expr;
use super::expr_assign::{compile_identifier_load, emit_type_error};
use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::{check_step, CompileError, CompileErrorKind, CompileStep};

/// The expression inside any number of parentheses.
pub(super) fn peel_paren(prog: &Program, mut expr: NodeId<Expr>) -> NodeId<Expr> {
    while let ExprKind::Paren(inner) = prog.exprs.get(expr).kind {
        expr = inner;
    }
    expr
}

/// The operands of a member Reference on the stack: `[object]` for a named
/// member, `[object key]` for a computed one, `[object name]` for a private one,
/// whose name is the cell that [`compile_private_name`] loads.
#[derive(Clone, Copy)]
pub(super) enum MemberRef {
    Prop { name: Atom },
    Elem,
    Private,
}

/// `[ -- name]`: load the private name `name`, the key of a private Reference
/// or of a field's definition (ResolvePrivateIdentifier, ECMA-262 §9.2.1.2).
///
/// A name of a method or accessor is refused where it runs; the push that
/// follows the throw is never executed and keeps the stack effect.
pub(super) fn compile_private_name(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    name: Atom,
) -> Result<(), CompileError> {
    let kind = analysis
        .binding_scope(name, fc.current_scope_idx)
        .and_then(|scope| {
            let scope = &analysis.scopes[scope];
            let index = scope.binding_index.get(&name)?;
            Some(scope.bindings[*index].kind)
        });
    match kind {
        Some(BindingKind::PrivateName(PrivateKind::Field)) => {
            compile_identifier_load(fc, prog, analysis, func_scopes, name)
        }
        Some(BindingKind::PrivateName(_)) => {
            emit_type_error(fc, "private methods are not supported yet")?;
            fc.emit(Op::PushUndefined);
            Ok(())
        }
        // The parser refuses an undeclared name; one that the analysis did not
        // see must not reach a global lookup.
        _ => Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!(
                "private name {} has no binding",
                String::from_utf16_lossy(prog.interner.get(name))
            ),
        }),
    }
}

impl MemberRef {
    /// The number of operands the Reference holds on the stack.
    pub(super) fn ref_slots(self) -> u8 {
        match self {
            Self::Prop { .. } => 1,
            Self::Elem | Self::Private => 2,
        }
    }

    /// `[operand -- operand value]`, for a write to the same Reference.
    pub(super) fn emit_get_keep(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
    ) -> Result<(), CompileError> {
        match self {
            Self::Prop { .. } => {
                fc.emit(Op::Dup);
                self.emit_get(fc, prog)?;
            }
            // Converts the key once, for this read and the write (ECMA-262
            // §6.2.5.5 step 3.c.i).
            Self::Elem => fc.emit(Op::GetElemRef),
            Self::Private => fc.emit(Op::GetPrivateRef),
        }
        Ok(())
    }

    /// `[operand value -- value]`
    pub(super) fn emit_set(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
    ) -> Result<(), CompileError> {
        match self {
            Self::Prop { name } => {
                let idx = fc.add_name_u16(prog.interner.get(name))?;
                let ic = fc.alloc_ic_slot()?;
                fc.emit_u32_u32(Op::SetProp, idx, ic);
            }
            Self::Elem => fc.emit(Op::SetElem),
            Self::Private => fc.emit(Op::SetPrivate),
        }
        Ok(())
    }

    /// `[operand -- value]`
    pub(super) fn emit_get(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
    ) -> Result<(), CompileError> {
        match self {
            Self::Prop { name } => {
                let idx = fc.add_name_u16(prog.interner.get(name))?;
                let ic = fc.alloc_ic_slot()?;
                fc.emit_u32_u32(Op::GetProp, idx, ic);
            }
            Self::Elem => fc.emit(Op::GetElem),
            Self::Private => fc.emit(Op::GetPrivate),
        }
        Ok(())
    }

    /// `[operand -- value]`
    pub(super) fn emit_delete(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
    ) -> Result<(), CompileError> {
        match self {
            Self::Prop { name } => {
                let idx = fc.add_name_u16(prog.interner.get(name))?;
                fc.emit_u32(Op::DeleteProp, idx);
            }
            Self::Elem => fc.emit(Op::DeleteElem),
            // Defect against ECMA-262 §13.5.1.1: `delete o.#x` is an early error,
            // which the parser does not report yet.
            Self::Private => {
                fc.emit(Op::Pop);
                fc.emit(Op::Pop);
                fc.emit(Op::PushTrue);
            }
        }
        Ok(())
    }
}

/// `[object -- object key?]`; a private member's key is its name.
pub(super) fn compile_member_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    property: &MemberProp,
    computed: bool,
) -> Result<MemberRef, CompileError> {
    Ok(match property {
        MemberProp::Identifier(name) if !computed => MemberRef::Prop { name: *name },
        MemberProp::Identifier(name) => {
            // computed identifier — compile as string key
            let idx = fc.add_name_u16(prog.interner.get(*name))?;
            fc.emit_u32(Op::PushConst, idx);
            MemberRef::Elem
        }
        MemberProp::Expression(e) => {
            compile_expr(fc, prog, analysis, func_scopes, *e)?;
            MemberRef::Elem
        }
        MemberProp::PrivateIdentifier(name) => {
            compile_private_name(fc, prog, analysis, func_scopes, *name)?;
            MemberRef::Private
        }
    })
}

/// `[ -- object? object key?]`: with `keep_receiver`, a copy of the object
/// stays below the Reference's operands.
#[allow(clippy::too_many_arguments)]
pub(super) fn compile_member_ref(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    object: NodeId<Expr>,
    property: &MemberProp,
    computed: bool,
    keep_receiver: bool,
) -> Result<MemberRef, CompileError> {
    compile_expr(fc, prog, analysis, func_scopes, object)?;
    if keep_receiver {
        fc.emit(Op::Dup);
    }
    compile_member_key(fc, prog, analysis, func_scopes, property, computed)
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

/// `[ -- this callee]` for [`CallSite::Method`], `[ -- callee]` for
/// [`CallSite::Plain`], nothing for [`CallSite::Super`].
///
/// ECMA-262 §13.3.6.2: a property Reference supplies `this`. Parentheses and
/// optional chains hand that Reference on (§13.2.9.2, §13.3.9.1).
pub(super) fn compile_callee(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    callee: NodeId<Expr>,
) -> Result<CallSite, CompileError> {
    check_step(CompileStep::Callee)?;
    Ok(match &prog.exprs.get(peel_paren(prog, callee)).kind {
        ExprKind::Member {
            object,
            property,
            computed,
        } => {
            compile_member_ref(
                fc,
                prog,
                analysis,
                func_scopes,
                *object,
                property,
                *computed,
                true,
            )?
            .emit_get(fc, prog)?;
            CallSite::Method
        }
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
                ChainUse::Callee,
            )?;
            CallSite::Method
        }
        ExprKind::Super => CallSite::Super,
        _ => {
            compile_expr(fc, prog, analysis, func_scopes, callee)?;
            CallSite::Plain
        }
    })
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
    let site = compile_callee(fc, prog, analysis, func_scopes, callee)?;
    compile_arguments(fc, prog, analysis, func_scopes, arguments, site)
}

/// What consumes the result of an optional chain.
#[derive(Clone, Copy)]
pub(super) enum ChainUse {
    /// `[ -- value]`
    Value,
    /// `[ -- this callee]`; the last part is a member access.
    Callee,
    /// `[ -- deleted]`; the last part is a member access.
    Delete,
}

/// Compile an optional chain expression (`base?.chain`), §13.3.9.
///
/// The value `?.` tests is on top of the stack, above the receiver when the
/// chain starts with a call of a property Reference.
pub(super) fn compile_optional_chain(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    base: NodeId<Expr>,
    chain: &[OptionalChainPart],
    chain_use: ChainUse,
) -> Result<(), CompileError> {
    let mut has_receiver = if matches!(chain.first(), Some(OptionalChainPart::Call(_))) {
        let site = compile_callee(fc, prog, analysis, func_scopes, base)?;
        matches!(site, CallSite::Method)
    } else {
        compile_expr(fc, prog, analysis, func_scopes, base)?;
        false
    };
    let receiver_under_test = has_receiver;
    // JumpIfNullish peeks, so the tested value stays for the chain.
    let short_patch = fc.emit_jump(Op::JumpIfNullish);
    for (i, part) in chain.iter().enumerate() {
        match part {
            OptionalChainPart::Member { property, computed } => {
                let last = i + 1 == chain.len();
                has_receiver = matches!(chain.get(i + 1), Some(OptionalChainPart::Call(_)))
                    || (last && matches!(chain_use, ChainUse::Callee));
                if has_receiver {
                    fc.emit(Op::Dup);
                }
                let member =
                    compile_member_key(fc, prog, analysis, func_scopes, property, *computed)?;
                if last && matches!(chain_use, ChainUse::Delete) {
                    member.emit_delete(fc, prog)?;
                } else {
                    member.emit_get(fc, prog)?;
                }
            }
            OptionalChainPart::Call(arguments) => {
                let site = if has_receiver {
                    CallSite::Method
                } else {
                    CallSite::Plain
                };
                compile_arguments(fc, prog, analysis, func_scopes, arguments, site)?;
                has_receiver = false;
            }
        }
    }
    let end_patch = fc.emit_jump(Op::Jump);
    fc.patch_jump(short_patch);
    fc.emit(Op::Pop);
    if receiver_under_test {
        fc.emit(Op::Pop);
    }
    match chain_use {
        // §13.3.9.1 step 3.a.
        ChainUse::Value => fc.emit(Op::PushUndefined),
        // Not a Reference, so `this` is undefined (§13.3.6.2 step 2.a); the
        // arguments are evaluated before the call throws.
        ChainUse::Callee => {
            fc.emit(Op::PushUndefined);
            fc.emit(Op::PushUndefined);
        }
        // `delete` of a value that is not a Reference (§13.5.1.2 step 2).
        ChainUse::Delete => fc.emit(Op::PushTrue),
    }
    fc.patch_jump(end_patch);
    Ok(())
}
