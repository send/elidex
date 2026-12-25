//! Destructuring pattern compilation: PatternKind → bytecode.
//!
//! Extracted from `stmt.rs` for file-size management.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;
use crate::span::Span;

use super::expr::{compile_expr, compile_property_key};
use super::expr_assign::{
    compile_identifier_store, compile_store_via, emit_reference_for_store, Store, StoreVia,
};
use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::CompileError;

/// The reference of a name that a pattern element binds, kept in a local of
/// its own from before the element's value is read until it is stored.
#[derive(Clone, Copy)]
struct HeldReference {
    slot: u16,
    name: u32,
    span: Span,
}

/// Resolve the name that `element` binds, if it binds one and the store needs a
/// reference: before the value is read and before the default runs (ECMA-262
/// §14.3.3.3, §8.6.3 SingleNameBinding), and for a rest element before what it
/// collects (§14.3.3.2). The stack is left as it was.
fn hold_reference(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    element: NodeId<Pattern>,
    var_kind: VarKind,
) -> Result<Option<HeldReference>, CompileError> {
    let mut pattern = prog.patterns.get(element);
    if let PatternKind::Assign { left, .. } = pattern.kind {
        pattern = prog.patterns.get(left);
    }
    let PatternKind::Identifier(atom) = pattern.kind else {
        return Ok(None);
    };
    let store = Store::Initialize(var_kind);
    let via = emit_reference_for_store(fc, prog, analysis, func_scopes, atom, store, pattern.span)?;
    let StoreVia::Reference { name, span } = via else {
        return Ok(None);
    };
    let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit_u16(Op::SetLocal, slot);
    fc.emit(Op::Pop);
    Ok(Some(HeldReference { slot, name, span }))
}

/// Compile a destructuring pattern.
///
/// Assumes the value to destructure is on top of the stack.
/// After compilation, the value is consumed (popped).
pub(super) fn compile_destructure_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern_id: NodeId<Pattern>,
    var_kind: VarKind,
) -> Result<(), CompileError> {
    compile_element(fc, prog, analysis, func_scopes, pattern_id, var_kind, None)
}

/// [`compile_destructure_pattern`], for an element whose name may already be
/// resolved.
#[allow(clippy::too_many_lines)]
fn compile_element(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern_id: NodeId<Pattern>,
    var_kind: VarKind,
    held: Option<HeldReference>,
) -> Result<(), CompileError> {
    let pattern = prog.patterns.get(pattern_id);
    match &pattern.kind {
        PatternKind::Identifier(atom) => {
            let via = match held {
                Some(HeldReference { slot, name, span }) => {
                    fc.emit_u16(Op::GetLocal, slot);
                    fc.emit(Op::Swap);
                    StoreVia::Reference { name, span }
                }
                None => StoreVia::Name,
            };
            let store = Store::Initialize(var_kind);
            compile_store_via(fc, prog, analysis, func_scopes, *atom, via, store)?;
            fc.emit(Op::Pop);
        }
        PatternKind::Array { elements, rest } => {
            // Stack: [value]
            fc.emit(Op::GetIterator); // [iterator]

            // ECMA-262 BindingInitialization (ArrayBindingPattern). Keep
            // the record at the handler's saved stack depth. A failed
            // IteratorStepValue marks it done before unwinding here.
            let handler = (!elements.is_empty()).then(|| fc.emit_exception_handler());
            for elem in elements {
                if let Some(ArrayPatternElement {
                    pattern: p,
                    default: def,
                }) = elem
                {
                    let held = hold_reference(fc, prog, analysis, func_scopes, *p, var_kind)?;
                    fc.emit(Op::IteratorNext); // [iterator value done]
                    fc.emit(Op::Pop); // [iterator value]

                    if let Some(default_expr) = def {
                        // ES2020: default triggers only on undefined, not null.
                        fc.emit(Op::Dup); // [iterator value value]
                        fc.emit(Op::PushUndefined); // [iterator value value undefined]
                        fc.emit(Op::StrictNotEq); // [iterator value bool]
                        let skip = fc.emit_jump(Op::JumpIfTrue); // [iterator value]
                        fc.emit(Op::Pop); // [iterator]
                        compile_expr(fc, prog, analysis, func_scopes, *default_expr)?;
                        fc.patch_jump(skip); // [iterator value_or_default]
                    }

                    compile_element(fc, prog, analysis, func_scopes, *p, var_kind, held)?;
                } else {
                    // Elision / hole: skip one iterator value.
                    fc.emit(Op::IteratorNext); // [iterator value done]
                    fc.emit(Op::Pop); // [iterator value]
                    fc.emit(Op::Pop); // [iterator]
                }
            }

            if let Some(patch) = handler {
                fc.emit(Op::PopExceptionHandler);
                super::stmt_loop::emit_iterator_cleanup(fc, patch);
            }

            // Rest consumes the record. Neither rest nor normal close may
            // re-enter the handler for this pattern.
            if let Some(rest) = *rest {
                let held = hold_reference(fc, prog, analysis, func_scopes, rest, var_kind)?;
                fc.emit(Op::IteratorRest); // [rest_array]
                compile_element(fc, prog, analysis, func_scopes, rest, var_kind, held)?;
            } else {
                fc.emit(Op::IteratorClose);
            }
        }
        PatternKind::Object { properties, rest } => {
            // §14.3.3.1. Reuse constant names and save the converted key
            // for dynamic names. Rest must never re-evaluate a key.
            enum Excluded {
                Constant(u32),
                Local(u16),
            }
            let mut excluded = Vec::new();
            let limit = || CompileError {
                kind: super::CompileErrorKind::Syntax,
                message: "too many object binding keys".into(),
            };
            for prop in properties {
                fc.emit(Op::Dup);
                let key = compile_property_key(fc, prog, analysis, func_scopes, &prop.key)?;
                let value = prop.value;
                let held;
                if let Some(idx) = key {
                    if rest.is_some() {
                        excluded.push(Excluded::Constant(idx));
                    }
                    held = hold_reference(fc, prog, analysis, func_scopes, value, var_kind)?;
                    let ic = fc.alloc_ic_slot()?;
                    fc.emit_u32_u32(Op::GetProp, idx, ic);
                } else {
                    fc.emit(Op::ToPropertyKey);
                    if rest.is_some() {
                        let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
                        fc.emit_u16(Op::SetLocal, slot); // leaves the key for GetElem
                        excluded.push(Excluded::Local(slot));
                    }
                    held = hold_reference(fc, prog, analysis, func_scopes, value, var_kind)?;
                    fc.emit(Op::GetElem);
                }
                compile_element(fc, prog, analysis, func_scopes, value, var_kind, held)?;
            }
            if let Some(rest_pat) = *rest {
                let held = hold_reference(fc, prog, analysis, func_scopes, rest_pat, var_kind)?;
                let count = u16::try_from(excluded.len()).map_err(|_| limit())?;
                fc.emit(Op::Dup);
                fc.emit(Op::CreateObject);
                fc.emit(Op::Swap); // [value rest_obj value]
                for key in excluded {
                    match key {
                        Excluded::Constant(idx) => fc.emit_u32(Op::PushConst, idx),
                        Excluded::Local(slot) => fc.emit_u16(Op::GetLocal, slot),
                    }
                }
                fc.emit_u16(Op::SpreadObject, count);
                compile_element(fc, prog, analysis, func_scopes, rest_pat, var_kind, held)?;
            }

            fc.emit(Op::Pop); // pop original object
        }
        PatternKind::Assign { left, right } => {
            // Stack: [value]
            // ES2020: default triggers only on undefined, not null.
            fc.emit(Op::Dup); // [value value]
            fc.emit(Op::PushUndefined); // [value value undefined]
            fc.emit(Op::StrictNotEq); // [value bool]
            let skip = fc.emit_jump(Op::JumpIfTrue); // [value]
            fc.emit(Op::Pop); // discard undefined
            compile_expr(fc, prog, analysis, func_scopes, *right)?;
            fc.patch_jump(skip);
            // Stack: [actual_value_or_default]
            compile_element(fc, prog, analysis, func_scopes, *left, var_kind, held)?;
        }
        PatternKind::Expression(_) | PatternKind::Error => {
            fc.emit(Op::Pop);
        }
    }
    Ok(())
}

/// Store a value (on top of stack) to a variable binding.
pub(super) fn compile_pattern_store(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    atom: Atom,
    kind: VarKind,
) -> Result<(), CompileError> {
    compile_identifier_store(
        fc,
        prog,
        analysis,
        func_scopes,
        atom,
        Store::Initialize(kind),
    )?;
    fc.emit(Op::Pop);
    Ok(())
}
