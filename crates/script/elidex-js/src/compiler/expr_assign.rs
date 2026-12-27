//! Assignment and identifier variable access compilation.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::compiled::Constant;
use crate::bytecode::opcode::Op;
use crate::scope::{BindingKind, ScopeAnalysis};
use crate::span::Span;

use super::expr::compile_expr;
use super::expr_member::{compile_member_ref, peel_paren, MemberRef};
use super::expr_ops::compound_op_to_opcode;
use super::function::FunctionCompiler;
use super::legacy::Lowered;
use super::resolve::{resolve_identifier, FunctionScope, VarLocation};
use super::stmt_destructure::compile_assignment_pattern;
use super::{CompileError, CompileErrorKind};

/// Compile an identifier load (read).
pub(super) fn compile_identifier_load(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
) -> Result<(), CompileError> {
    let loc = resolve_identifier(
        atom,
        fc.func_scope_idx,
        fc.current_scope_idx,
        func_scopes,
        analysis,
    )?;
    match loc {
        VarLocation::Local(slot) => {
            // Check TDZ if needed — use scope-aware lookup to respect shadowing.
            if let Some(info) = func_scopes[fc.func_scope_idx].get_local_from_scope(
                atom,
                fc.current_scope_idx,
                analysis,
            ) {
                if info.needs_tdz {
                    fc.emit_u16(Op::CheckTdz, slot);
                }
            }
            fc.emit_u16(Op::GetLocal, slot);
        }
        VarLocation::Upvalue(idx) => fc.emit_u16(Op::GetUpvalue, idx),
        VarLocation::Global => {
            let name = prog.interner.get(atom);
            let idx = fc.add_name_u16(name)?;
            let ic = fc.alloc_ic_slot()?;
            fc.emit_u32_u32(Op::GetGlobal, idx, ic);
        }
        VarLocation::Module(idx) => fc.emit_u16(Op::GetModuleVar, idx),
    }
    Ok(())
}

/// Declaration initialization and PutValue differ for the same lexical slot.
#[derive(Clone, Copy)]
pub(super) enum Store {
    Initialize(VarKind),
    Assign,
}

/// ECMA-262 §9.1.1.1.5 steps 3–5. Use the same lexical position as the load.
/// An update checks the TDZ before conversion, an assignment after the RHS.
pub(super) fn rejects_write(
    fc: &mut FunctionCompiler,
    analysis: &ScopeAnalysis,
    scope: &FunctionScope,
    atom: Atom,
    loc: VarLocation,
    store: Store,
) -> bool {
    if let Store::Initialize(kind) = store {
        if let VarLocation::Local(slot) = loc {
            if matches!(kind, VarKind::Let | VarKind::Const) {
                fc.emit_u16(Op::InitLocal, slot);
            }
        }
        return false;
    }
    match loc {
        VarLocation::Local(slot) => {
            let Some(info) = scope.get_local_from_scope(atom, fc.current_scope_idx, analysis)
            else {
                return false;
            };
            debug_assert_eq!(slot, info.slot);
            if info.needs_tdz {
                fc.emit_u16(Op::CheckTdz, slot);
            }
            info.kind == BindingKind::Const
        }
        // Captured TDZ state belongs to #11-vm-upvalue-tdz-check.
        VarLocation::Upvalue(idx) => scope.upvalues[usize::from(idx)].kind == BindingKind::Const,
        VarLocation::Global | VarLocation::Module(_) => false,
    }
}

pub(super) fn emit_const_error(fc: &mut FunctionCompiler) -> Result<(), CompileError> {
    emit_type_error(fc, "Assignment to constant variable")
}

pub(super) fn compile_identifier_store(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    store: Store,
) -> Result<(), CompileError> {
    let owner = fc.func_scope_idx;
    let loc = resolve_identifier(atom, owner, fc.current_scope_idx, func_scopes, analysis)?;
    if rejects_write(fc, analysis, &func_scopes[owner], atom, loc, store) {
        emit_const_error(fc)?;
        return Ok(());
    }
    match loc {
        VarLocation::Local(slot) => fc.emit_u16(Op::SetLocal, slot),
        VarLocation::Upvalue(idx) => fc.emit_u16(Op::SetUpvalue, idx),
        VarLocation::Global => {
            let idx = fc.add_name_u16(prog.interner.get(atom))?;
            if let Store::Initialize(VarKind::Let | VarKind::Const) = store {
                fc.emit_u32(Op::InitializeGlobalBinding, idx);
            } else {
                // A `for` head, which resolves the name and writes at once. An
                // assignment holds a reference ([`compile_assign_ref`]).
                let ic = fc.alloc_ic_slot()?;
                fc.emit_u32_u32(Op::SetGlobal, idx, ic);
            }
        }
        // Slot: `#11-vm-assignment-target-completeness`.
        VarLocation::Module(_) => emit_unsupported(
            fc,
            match store {
                Store::Initialize(_) => "binding to an imported name is not supported",
                Store::Assign => "assignment to an imported binding is not supported",
            },
        )?,
    }
    Ok(())
}

/// What the store of a name uses, decided before its value is compiled.
#[derive(Clone, Copy)]
pub(super) enum StoreVia {
    /// [`compile_identifier_store`].
    Name,
    /// The reference that `Op::ResolveGlobal` pushed.
    Reference {
        name: u32,
        span: Span,
        form: WriteForm,
    },
}

/// Which form writes through a held reference: LegacySemantics gives only the
/// plain `=` an instruction of its own.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WriteForm {
    PlainAssignment,
    Other,
}

/// Whether [`emit_reference_for_store`] pushes a reference for `atom`.
pub(super) fn name_needs_reference(
    fc: &FunctionCompiler,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    store: Store,
) -> Result<bool, CompileError> {
    if matches!(store, Store::Initialize(VarKind::Let | VarKind::Const)) {
        return Ok(false);
    }
    let owner = fc.func_scope_idx;
    let loc = resolve_identifier(atom, owner, fc.current_scope_idx, func_scopes, analysis)?;
    Ok(matches!(loc, VarLocation::Global))
}

/// Evaluate the left side of a store to `atom`, at `span`, before the code of
/// its value. Only a global name can come to mean something else in between: an
/// assignment or a `var` initialization of one pushes its reference here.
pub(super) fn emit_reference_for_store(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    store: Store,
    span: Span,
) -> Result<StoreVia, CompileError> {
    if !name_needs_reference(fc, analysis, func_scopes, atom, store)? {
        return Ok(StoreVia::Name);
    }
    let name = fc.add_name_u16(prog.interner.get(atom))?;
    let ic = fc.alloc_ic_slot()?;
    fc.source_map.add(fc.pc(), span);
    fc.emit_u32_u32(Op::ResolveGlobal, name, ic);
    Ok(StoreVia::Reference {
        name,
        span,
        form: WriteForm::Other,
    })
}

/// The store of `atom` by what [`emit_reference_for_store`] returned for it:
/// `[value -- value]`, or `[reference value -- value]` on the line of the left
/// side. The write through a reference is asked of the lowering of
/// LegacySemantics first, and is `Op::SetGlobalRef` where that declines.
pub(super) fn compile_store_via(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    via: StoreVia,
    store: Store,
) -> Result<(), CompileError> {
    match via {
        StoreVia::Name => {
            compile_identifier_store(fc, prog, analysis, func_scopes, atom, store)?;
        }
        StoreVia::Reference { name, span, form } => {
            let ic = fc.alloc_ic_slot()?;
            fc.source_map.add(fc.pc(), span);
            if fc.lowering.store_global_name(fc, analysis, name, ic, form) == Lowered::Declined {
                fc.emit_u32_u32(Op::SetGlobalRef, name, ic);
            }
        }
    }
    Ok(())
}

/// The short-circuit jump for a logical assignment operator (`&&=`, `||=`,
/// `??=`), or `None` for plain/arithmetic compound assignment.
///
/// ECMA-262 §13.15.2 gives the logical forms their own evaluation: the RHS is
/// evaluated **only** when the short-circuit test fails, so they cannot route
/// through [`compound_op_to_opcode`].
fn logical_assign_jump(op: AssignOp) -> Option<Op> {
    match op {
        AssignOp::AndAssign => Some(Op::JumpIfFalse),
        AssignOp::OrAssign => Some(Op::JumpIfTrue),
        AssignOp::NullCoalAssign => Some(Op::JumpIfNotNullish),
        _ => None,
    }
}

/// The evaluated left side of a store: a name or a member.
#[derive(Clone, Copy)]
pub(super) enum AssignRef {
    /// `[ -- ]`, or `[ -- reference]` for a global name.
    Name {
        atom: Atom,
        via: StoreVia,
        store: Store,
    },
    /// The operands of the member Reference.
    Member(MemberRef),
}

impl AssignRef {
    /// The number of stack slots the reference holds.
    pub(super) fn ref_slots(self) -> u8 {
        match self {
            Self::Name {
                via: StoreVia::Name,
                ..
            } => 0,
            Self::Name {
                via: StoreVia::Reference { .. },
                ..
            } => 1,
            Self::Member(member) => member.ref_slots(),
        }
    }

    /// The same place, for the write of a plain `=`.
    fn plain_assignment(mut self) -> Self {
        if let Self::Name {
            via: StoreVia::Reference { form, .. },
            ..
        } = &mut self
        {
            *form = WriteForm::PlainAssignment;
        }
        self
    }

    /// `[ref... -- ref... value]`: the old value, with the reference kept.
    fn load_keep(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
        analysis: &ScopeAnalysis,
        func_scopes: &mut [FunctionScope],
    ) -> Result<(), CompileError> {
        match self {
            Self::Name { atom, .. } => {
                compile_identifier_load(fc, prog, analysis, func_scopes, atom)
            }
            Self::Member(member) => member.emit_get_keep(fc, prog),
        }
    }

    /// `[ref... value -- value]`
    pub(super) fn store(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
        analysis: &ScopeAnalysis,
        func_scopes: &mut [FunctionScope],
    ) -> Result<(), CompileError> {
        match self {
            Self::Name { atom, via, store } => {
                compile_store_via(fc, prog, analysis, func_scopes, atom, via, store)
            }
            Self::Member(member) => member.emit_set(fc, prog),
        }
    }
}

/// `[ -- ref...]`: evaluate the simple target `target`, in any number of
/// parentheses (ECMA-262 §13.2.9.2). A computed key is not converted here
/// (§13.3.3). `None` when there is no store for the target: the instruction
/// that throws so has been emitted.
pub(super) fn compile_assign_ref(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    target: NodeId<Expr>,
) -> Result<Option<AssignRef>, CompileError> {
    let target = prog.exprs.get(peel_paren(prog, target));
    Ok(match &target.kind {
        ExprKind::Identifier(atom) => {
            let (atom, store) = (*atom, Store::Assign);
            let span = target.span;
            let via = emit_reference_for_store(fc, prog, analysis, func_scopes, atom, store, span)?;
            Some(AssignRef::Name { atom, via, store })
        }
        ExprKind::Member {
            object,
            property,
            computed,
        } => {
            if let Some(message) = unsupported_member_target(prog, *object, property, *computed) {
                emit_unsupported(fc, message)?;
                return Ok(None);
            }
            let member = compile_member_ref(
                fc,
                prog,
                analysis,
                func_scopes,
                *object,
                property,
                *computed,
                false,
            )?;
            Some(AssignRef::Member(member))
        }
        // The callers take the patterns, and the parser refuses the rest
        // (ECMA-262 §8.6.4).
        _ => {
            return Err(CompileError {
                kind: CompileErrorKind::Syntax,
                message: "malformed assignment target".into(),
            })
        }
    })
}

/// Emit the short-circuit tail of a logical assignment (`&&=`, `||=`, `??=`).
///
/// The one place that knows the pop-versus-peek rule below, for every target.
///
/// On entry the stack is `[<ref slots> old]`; on exit exactly one value remains
/// on **both** paths — the value of the `AssignmentExpression` per ECMA-262
/// §13.15.2.  The RHS is compiled only into the assign path, so it is not
/// evaluated when the assignment short-circuits.
fn emit_logical_assign_tail(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    right: NodeId<Expr>,
    jump_op: Op,
    place: AssignRef,
) -> Result<(), CompileError> {
    // `JumpIfFalse`/`JumpIfTrue` pop their condition; `JumpIfNotNullish` peeks.
    // Dup only for the popping variants so both paths leave `[<refs> old]`; an
    // unconditional `Dup` leaks a slot per evaluation under `??=`.
    if jump_op != Op::JumpIfNotNullish {
        fc.emit(Op::Dup);
    }
    let short_circuit = fc.emit_jump(jump_op);
    // Assign path: discard the old value, evaluate the RHS, store.
    fc.emit(Op::Pop);
    compile_expr(fc, prog, analysis, func_scopes, right)?;
    place.store(fc, prog, analysis, func_scopes)?;
    // Short-circuit path: drop the reference slots under the retained value in
    // one instruction rather than an `n`-fold `Swap; Pop` dance.  A name that
    // holds no reference needs neither the cleanup nor a jump over it.
    let refs = place.ref_slots();
    let end = (refs > 0).then(|| fc.emit_jump(Op::Jump));
    fc.patch_jump(short_circuit);
    if refs > 0 {
        fc.emit_u8(Op::PopUnder, refs);
    }
    if let Some(end) = end {
        fc.patch_jump(end);
    }
    Ok(())
}

/// Compile an assignment expression (ECMA-262 §13.15.2). The left side is
/// evaluated once: the compound and logical forms read and write through the
/// same reference, so no getter or key conversion runs twice. A pattern takes
/// the right side first (`=` steps 2 to 6), and a copy of it.
pub(super) fn compile_assignment(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    left: NodeId<Expr>,
    op: AssignOp,
    right: NodeId<Expr>,
) -> Result<(), CompileError> {
    if matches!(
        prog.exprs.get(left).kind,
        ExprKind::Array(_) | ExprKind::Object(_)
    ) {
        debug_assert_eq!(
            op,
            AssignOp::Assign,
            "the parser takes a pattern for `=` only"
        );
        compile_expr(fc, prog, analysis, func_scopes, right)?;
        fc.emit(Op::Dup);
        return compile_assignment_pattern(fc, prog, analysis, func_scopes, left);
    }
    let Some(place) = compile_assign_ref(fc, prog, analysis, func_scopes, left)? else {
        return Ok(());
    };
    if let Some(jump_op) = logical_assign_jump(op) {
        place.load_keep(fc, prog, analysis, func_scopes)?;
        return emit_logical_assign_tail(fc, prog, analysis, func_scopes, right, jump_op, place);
    }
    if op != AssignOp::Assign {
        place.load_keep(fc, prog, analysis, func_scopes)?;
    }
    compile_expr(fc, prog, analysis, func_scopes, right)?;
    let place = if op == AssignOp::Assign {
        place.plain_assignment()
    } else {
        fc.emit(compound_op_to_opcode(op));
        place
    };
    place.store(fc, prog, analysis, func_scopes)
}

/// The message for [`Op::ThrowTypeError`] when there is no store for this
/// member target, or `None` when there is one. Assignments, patterns, `for`
/// heads ([`compile_assign_ref`]) and updates ask here, before the split between
/// named and computed members and before any operand is compiled.
///
/// Missing stores: a private name (`#11-vm-class-private-fields`) and a `super`
/// property (`#11-step9-class-extras`).
///
/// The rejection is a throw where the construct runs, not a [`CompileError`]:
/// that would take down the whole script with it.
pub(super) fn unsupported_member_target(
    prog: &Program,
    object: NodeId<Expr>,
    property: &MemberProp,
    computed: bool,
) -> Option<&'static str> {
    // The slot is not in the message: a script reads it as `e.message`.
    if matches!(property, MemberProp::PrivateIdentifier(_)) {
        return Some("assignment to a private name is not yet supported");
    }
    // `compile_expr` turns the base `super` into `undefined`.
    if matches!(prog.exprs.get(object).kind, ExprKind::Super) {
        return Some("assignment to a super property is not yet supported");
    }
    match (computed, property) {
        (true, MemberProp::Expression(_)) | (false, MemberProp::Identifier(_)) => None,
        // The parser produces no other (computed, MemberProp) pairing.
        _ => Some("this member target shape is not supported"),
    }
}

/// Emit a scoped runtime rejection for a construct the compiler cannot lower.
///
/// One helper so every rejection site produces the same shape — a `TypeError`
/// raised where the construct executes rather than failing the whole compile.
///
/// The message is deliberately **slot-free**: it reaches page script as
/// `e.message`, and a ledger rename would drift a web-observable string with no
/// compiler signal. The owning `#11-*` slot is named in a comment near the
/// rejection instead — either at the call site or on the gate arm that supplied
/// the message.
pub(super) fn emit_unsupported(
    fc: &mut FunctionCompiler,
    message: &str,
) -> Result<(), CompileError> {
    emit_type_error(fc, message)
}

pub(super) fn emit_type_error(
    fc: &mut FunctionCompiler,
    message: &str,
) -> Result<(), CompileError> {
    let idx = fc.add_constant(Constant::Wtf16(message.encode_utf16().collect()))?;
    fc.emit_u32(Op::ThrowTypeError, idx);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::resolve::build_function_scopes;
    use crate::vm::CompileOptions;
    use crate::{analyze_scopes, parse_script};

    #[test]
    fn const_store_update_converts_before_rejecting_local_and_captured_writes() {
        use crate::bytecode::compiled::{CompiledFunction, Constant};
        use crate::compiler::compile_script;

        fn nested(function: &CompiledFunction) -> Option<&CompiledFunction> {
            function.constants.iter().find_map(|c| match c {
                Constant::Function(f) => Some(f.as_ref()),
                _ => None,
            })
        }

        for (token, numeric) in [("++", Op::IncrementNumeric), ("--", Op::DecrementNumeric)] {
            for update in [format!("x{token}"), format!("{token}x")] {
                let source = format!(
                    "function g() {{ const x = 1; {update}; function f() {{ {update}; }} }}"
                );
                let script = compile_script(&source, CompileOptions::not_installed()).unwrap();
                let outer = nested(&script.top_level).unwrap();
                let inner = nested(outer).unwrap();
                for (function, load) in [(outer, Op::GetLocal), (inner, Op::GetUpvalue)] {
                    // Decode instruction boundaries so an operand cannot match an opcode.
                    let mut code = function.bytecode.as_slice();
                    let mut ops = Vec::new();
                    while let Some((&byte, rest)) = code.split_first() {
                        let op = Op::from_byte(byte).unwrap();
                        ops.push(op);
                        code = &rest[op.operand_size()..];
                    }
                    assert!(
                        ops.windows(3)
                            .any(|w| w == [load, numeric, Op::ThrowTypeError]),
                        "{source} {load:?}: {ops:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn const_store_distinguishes_initialization_for_both_locations() {
        let program = parse_script("function f(){const x=1; return function(){return x}}").program;
        let analysis = analyze_scopes(&program);
        let mut scopes = build_function_scopes(&analysis).unwrap();
        let name = program.interner.lookup("x");
        for owner in [1, 2] {
            let index = analysis.function_roots[owner];
            let mut fc = FunctionCompiler::new(
                owner,
                index,
                true,
                crate::compiler::legacy::Lowering::declines(),
            );
            let loc = resolve_identifier(name, owner, index, &mut scopes, &analysis).unwrap();
            assert_eq!(matches!(loc, VarLocation::Upvalue(_)), owner == 2);
            assert!(!rejects_write(
                &mut fc,
                &analysis,
                &scopes[owner],
                name,
                loc,
                Store::Initialize(VarKind::Const)
            ));
            assert!(rejects_write(
                &mut fc,
                &analysis,
                &scopes[owner],
                name,
                loc,
                Store::Assign
            ));
        }
    }
}
