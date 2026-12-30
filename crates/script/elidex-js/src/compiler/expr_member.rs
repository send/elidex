//! Member access, call, and optional chain compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::{private_key, BindingKind, PrivateKind, ScopeAnalysis};

use super::expr::compile_expr;
use super::expr_assign::emit_type_error;
use super::function::FunctionCompiler;
use super::resolve::{resolve_identifier, FunctionScope, VarLocation};
use super::{check_step, CompileError, CompileErrorKind, CompileStep};

/// The expression inside any number of parentheses.
pub(super) fn peel_paren(prog: &Program, mut expr: NodeId<Expr>) -> NodeId<Expr> {
    while let ExprKind::Paren(inner) = prog.exprs.get(expr).kind {
        expr = inner;
    }
    expr
}

/// The operands of a member Reference on the stack: `[object]` for a named
/// member, `[object key]` for a computed one, `[object key]` for a private one,
/// whose key is the cell that [`compile_private_name`] loads.
#[derive(Clone, Copy)]
pub(super) enum MemberRef {
    Prop { name: Atom },
    Elem,
    Private(PrivateRef),
}

/// What a private name is declared as, with the places of its functions.
#[derive(Clone, Copy)]
pub(super) enum PrivateRef {
    Field,
    Method {
        name: Atom,
        closure: VarLocation,
    },
    /// At least one of the halves is there.
    Accessor {
        name: Atom,
        getter: Option<VarLocation>,
        setter: Option<VarLocation>,
    },
}

/// What a class body declares a private name as.
struct Declared {
    /// The class body scope.
    scope: usize,
    kind: PrivateKind,
    is_static: bool,
}

/// ResolvePrivateIdentifier (ECMA-262 §9.2.1.2): the declaration of `name`
/// seen from the current scope.
fn resolve_private(
    fc: &FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    name: Atom,
) -> Result<Declared, CompileError> {
    analysis
        .binding_scope(name, fc.current_scope_idx)
        .and_then(|scope| {
            let declaring = &analysis.scopes[scope];
            let index = declaring.binding_index.get(&name)?;
            let BindingKind::PrivateName { kind, is_static } = declaring.bindings[*index].kind
            else {
                return None;
            };
            Some(Declared {
                scope,
                kind,
                is_static,
            })
        })
        // The parser refuses an undeclared name; one that the analysis did not
        // see must not reach a global lookup.
        .ok_or_else(|| no_binding(prog, name))
}

fn no_binding(prog: &Program, name: Atom) -> CompileError {
    CompileError {
        kind: CompileErrorKind::Syntax,
        message: format!(
            "private name {} has no binding",
            prog.interner.get_utf8(name)
        ),
    }
}

/// Where the current function finds the binding `atom` of the class body scope
/// `scope`.  The search starts at that scope: from the current one it could
/// find the brand of an inner class.
fn locate(
    fc: &FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    scope: usize,
    atom: Atom,
) -> Result<VarLocation, CompileError> {
    let location = resolve_identifier(atom, fc.func_scope_idx, scope, func_scopes, analysis)?;
    match location {
        VarLocation::Local(_) | VarLocation::Upvalue(_) => Ok(location),
        VarLocation::Global | VarLocation::Module(_) => Err(no_binding(prog, atom)),
    }
}

/// `[ -- value]`: load what [`locate`] found.
fn emit_load_at(fc: &mut FunctionCompiler, location: VarLocation) {
    match location {
        VarLocation::Local(slot) => fc.emit_u16(Op::GetLocal, slot),
        VarLocation::Upvalue(index) => fc.emit_u16(Op::GetUpvalue, index),
        VarLocation::Global | VarLocation::Module(_) => {
            unreachable!("`locate` gives a local or an upvalue")
        }
    }
}

/// `[ -- key]`: load the key of the element of the private name `name`, the
/// name's cell for a field and else the brand of the class that declares it.
pub(super) fn compile_private_name(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    name: Atom,
) -> Result<(), CompileError> {
    let declared = resolve_private(fc, prog, analysis, name)?;
    emit_private_key(fc, prog, analysis, func_scopes, name, &declared)
}

/// `[ -- key]`: [`compile_private_name`] for a name that is resolved.
fn emit_private_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    name: Atom,
    declared: &Declared,
) -> Result<(), CompileError> {
    let key = private_key(&prog.atoms, name, declared.kind, declared.is_static);
    let location = locate(fc, prog, analysis, func_scopes, declared.scope, key)?;
    emit_load_at(fc, location);
    Ok(())
}

/// `[ -- key]` as [`compile_private_name`], with the places of the functions of
/// the name, which a read or a write of the Reference calls.
fn compile_private_ref(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    name: Atom,
) -> Result<PrivateRef, CompileError> {
    let declared = resolve_private(fc, prog, analysis, name)?;
    emit_private_key(fc, prog, analysis, func_scopes, name, &declared)?;
    let [read, write] = declared.kind.closures(name).map(|closure| {
        closure
            .map(|atom| locate(fc, prog, analysis, func_scopes, declared.scope, atom))
            .transpose()
    });
    Ok(match (declared.kind, read?, write?) {
        (PrivateKind::Field, ..) => PrivateRef::Field,
        (PrivateKind::Method, Some(closure), _) => PrivateRef::Method { name, closure },
        (_, getter, setter) => PrivateRef::Accessor {
            name,
            getter,
            setter,
        },
    })
}

/// `[object brand -- object]` with `Op::CheckPrivateBrand`, and `[object brand
/// -- object brand object]` with `Op::CheckPrivateBrandRef`.
fn emit_brand_check(
    fc: &mut FunctionCompiler,
    prog: &Program,
    op: Op,
    name: Atom,
) -> Result<(), CompileError> {
    let idx = fc.add_name_u16(prog.interner.get(name))?;
    fc.emit_u32(op, idx);
    Ok(())
}

/// `[object getter -- value]`
fn emit_getter_call(fc: &mut FunctionCompiler) -> Result<(), CompileError> {
    let ic = fc.alloc_call_ic_slot()?;
    fc.emit_u8_u32(Op::CallMethod, 0, ic);
    Ok(())
}

impl PrivateRef {
    /// `[object key -- value]`, and with `keep` `[object key -- object key
    /// value]`, a read before a write.  A use that must fail for every object throws
    /// without a brand check: each failure is a TypeError (ECMA-262 §7.3.30
    /// steps 2 and 5).  What follows such a throw is never executed and keeps
    /// the stack effect.
    fn emit_get(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
        keep: bool,
    ) -> Result<(), CompileError> {
        let check = if keep {
            Op::CheckPrivateBrandRef
        } else {
            Op::CheckPrivateBrand
        };
        match self {
            Self::Field if keep => fc.emit(Op::GetPrivateRef),
            Self::Field => fc.emit(Op::GetPrivate),
            Self::Method { name, closure } => {
                emit_brand_check(fc, prog, check, name)?;
                fc.emit(Op::Pop);
                emit_load_at(fc, closure);
            }
            Self::Accessor {
                name,
                getter: Some(getter),
                ..
            } => {
                emit_brand_check(fc, prog, check, name)?;
                emit_load_at(fc, getter);
                emit_getter_call(fc)?;
            }
            Self::Accessor {
                name, getter: None, ..
            } => {
                emit_missing_half(fc, prog, name, "getter")?;
                fc.emit(if keep { Op::PushUndefined } else { Op::Pop });
            }
        }
        Ok(())
    }

    /// `[object key value -- value]` (PrivateSet, ECMA-262 §7.3.31; steps 2, 3
    /// and 5.b are the throws).
    fn emit_set(self, fc: &mut FunctionCompiler, prog: &Program) -> Result<(), CompileError> {
        match self {
            Self::Field => fc.emit(Op::SetPrivate),
            Self::Method { name, .. } => {
                let message = format!(
                    "Cannot write to private method '{}'",
                    prog.interner.get_utf8(name)
                );
                emit_type_error(fc, &message)?;
                fc.emit_u8(Op::PopUnder, 2);
            }
            Self::Accessor {
                name,
                setter: Some(setter),
                ..
            } => {
                emit_load_at(fc, setter);
                let idx = fc.add_name_u16(prog.interner.get(name))?;
                fc.emit_u32(Op::SetPrivateAccessor, idx);
            }
            Self::Accessor {
                name, setter: None, ..
            } => {
                emit_missing_half(fc, prog, name, "setter")?;
                fc.emit_u8(Op::PopUnder, 2);
            }
        }
        Ok(())
    }
}

/// Throw for the use of an accessor that has no `half`.
fn emit_missing_half(
    fc: &mut FunctionCompiler,
    prog: &Program,
    name: Atom,
    half: &str,
) -> Result<(), CompileError> {
    let message = format!(
        "Private accessor '{}' has no {half}",
        prog.interner.get_utf8(name)
    );
    emit_type_error(fc, &message)
}

impl MemberRef {
    /// The number of operands the Reference holds on the stack.
    pub(super) fn ref_slots(self) -> u8 {
        match self {
            Self::Prop { .. } => 1,
            Self::Elem | Self::Private(_) => 2,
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
            Self::Private(private) => private.emit_get(fc, prog, true)?,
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
            Self::Private(private) => private.emit_set(fc, prog)?,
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
            Self::Private(private) => private.emit_get(fc, prog, false)?,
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
            Self::Private(_) => {
                fc.emit(Op::Pop);
                fc.emit(Op::Pop);
                fc.emit(Op::PushTrue);
            }
        }
        Ok(())
    }
}

/// `[object -- object key?]`; a private member's key is the cell of a field's
/// name or a brand.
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
            MemberRef::Private(compile_private_ref(fc, prog, analysis, func_scopes, *name)?)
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
