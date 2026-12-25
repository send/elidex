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

use super::expr::{compile_expr, compile_property_key, constant_key};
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

/// Where the value of a pattern element comes from. The effect on the stack is
/// given with each.
#[derive(Clone, Copy)]
enum ElementValue<'a> {
    /// `[value -- value]`: the caller has it.
    Given,
    /// `[record -- record value]`: one step of an array pattern's iterator.
    Step,
    /// `[record -- record array]`: the rest of an array pattern.
    Rest,
    /// `[source -- source value]`: the property named by this constant.
    Named(u32),
    /// `[source source key -- source value]`
    Computed,
    /// `[source -- source object]`: the rest of an object pattern, `count`
    /// keys being the ones it excludes.
    ObjectRest {
        excluded: &'a [ExcludedKey],
        count: u16,
    },
}

/// A key that the rest of an object pattern does not copy.
#[derive(Clone, Copy)]
enum ExcludedKey {
    Constant(u32),
    /// The local that holds the converted key. Rest never re-evaluates a key.
    Local(u16),
}

/// Resolve the name that `target` binds, if it binds one and the store needs a
/// reference: before the value is read and before the default runs (ECMA-262
/// §14.3.3.3, §8.6.3 SingleNameBinding), and for a rest element before what it
/// collects (§14.3.3.2). The stack is left as it was.
fn hold_reference(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    target: NodeId<Pattern>,
    var_kind: VarKind,
) -> Result<Option<HeldReference>, CompileError> {
    let pattern = prog.patterns.get(target);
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
    compile_pattern_element(
        fc,
        prog,
        analysis,
        func_scopes,
        pattern_id,
        None,
        var_kind,
        ElementValue::Given,
    )
}

/// The one place that orders the steps of a pattern element (ECMA-262 §8.6.3,
/// §14.3.3): resolve the name it binds, get its value, apply its default if the
/// value is undefined, then bind the name or destructure the value. The value
/// is consumed.
///
/// The default is `default`, or the one that `element` carries as a
/// [`PatternKind::Assign`]; the parser never gives an element both.
#[allow(clippy::too_many_arguments)]
fn compile_pattern_element(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    element: NodeId<Pattern>,
    default: Option<NodeId<Expr>>,
    var_kind: VarKind,
    value: ElementValue<'_>,
) -> Result<(), CompileError> {
    let (target, default) = match prog.patterns.get(element).kind {
        PatternKind::Assign { left, right } => {
            debug_assert!(default.is_none(), "a pattern element with two defaults");
            (left, Some(right))
        }
        _ => (element, default),
    };

    let held = match value {
        ElementValue::Given => None,
        _ => hold_reference(fc, prog, analysis, func_scopes, target, var_kind)?,
    };

    match value {
        ElementValue::Given => {}
        ElementValue::Step => {
            fc.emit(Op::IteratorNext); // [record value done]
            fc.emit(Op::Pop); // [record value]
        }
        ElementValue::Rest => fc.emit(Op::IteratorRest),
        ElementValue::Named(name) => {
            let ic = fc.alloc_ic_slot()?;
            fc.emit_u32_u32(Op::GetProp, name, ic);
        }
        ElementValue::Computed => fc.emit(Op::GetElem),
        ElementValue::ObjectRest { excluded, count } => {
            fc.emit(Op::Dup);
            fc.emit(Op::CreateObject);
            fc.emit(Op::Swap); // [source rest_object source]
            for key in excluded {
                match *key {
                    ExcludedKey::Constant(idx) => fc.emit_u32(Op::PushConst, idx),
                    ExcludedKey::Local(slot) => fc.emit_u16(Op::GetLocal, slot),
                }
            }
            fc.emit_u16(Op::SpreadObject, count);
        }
    }

    if let Some(default_expr) = default {
        // Only undefined takes the default, not null.
        fc.emit(Op::Dup); // [value value]
        fc.emit(Op::PushUndefined); // [value value undefined]
        fc.emit(Op::StrictNotEq); // [value bool]
        let skip = fc.emit_jump(Op::JumpIfTrue); // [value]
        fc.emit(Op::Pop); // discard undefined
        compile_expr(fc, prog, analysis, func_scopes, default_expr)?;
        fc.patch_jump(skip); // [value_or_default]
    }

    let pattern = prog.patterns.get(target);
    let PatternKind::Identifier(atom) = pattern.kind else {
        return compile_pattern(fc, prog, analysis, func_scopes, target, var_kind);
    };
    let via = match held {
        Some(HeldReference { slot, name, span }) => {
            fc.emit_u16(Op::GetLocal, slot);
            fc.emit(Op::Swap);
            StoreVia::Reference { name, span }
        }
        None => StoreVia::Name,
    };
    let store = Store::Initialize(var_kind);
    compile_store_via(fc, prog, analysis, func_scopes, atom, via, store)?;
    fc.emit(Op::Pop);
    Ok(())
}

/// Destructure the value on top of the stack by an array or object pattern,
/// consuming it (ECMA-262 §8.6.2 BindingInitialization).
#[allow(clippy::too_many_lines)]
fn compile_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern_id: NodeId<Pattern>,
    var_kind: VarKind,
) -> Result<(), CompileError> {
    match &prog.patterns.get(pattern_id).kind {
        PatternKind::Array { elements, rest } => {
            fc.emit(Op::GetIterator); // [record]

            // The record stays at the handler's saved stack depth. A failed
            // step marks it done before unwinding here, and so does the
            // start of the rest element's reading; the handler closes it
            // otherwise.
            let handler =
                (!elements.is_empty() || rest.is_some()).then(|| fc.emit_exception_handler());
            for elem in elements {
                if let Some(elem) = elem {
                    compile_pattern_element(
                        fc,
                        prog,
                        analysis,
                        func_scopes,
                        elem.pattern,
                        elem.default,
                        var_kind,
                        ElementValue::Step,
                    )?;
                } else {
                    fc.emit(Op::IteratorSkip);
                }
            }
            if let Some(rest) = *rest {
                compile_pattern_element(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    rest,
                    None,
                    var_kind,
                    ElementValue::Rest,
                )?;
            }

            if let Some(patch) = handler {
                fc.emit(Op::PopExceptionHandler);
                super::stmt_loop::emit_iterator_cleanup(fc, patch);
            }
            fc.emit(Op::IteratorClose);
        }
        PatternKind::Object { properties, rest } => {
            // §8.6.2 `BindingPattern : ObjectBindingPattern` step 1. A first
            // property with a constant key is read by `GetProp`, which throws
            // the same TypeError before any script runs.
            if !properties
                .first()
                .is_some_and(|prop| constant_key(&prop.key).is_some())
            {
                fc.emit(Op::RequireObjectCoercible);
            }
            let mut excluded = Vec::new();
            for prop in properties {
                fc.emit(Op::Dup);
                let value = if let Some(idx) =
                    compile_property_key(fc, prog, analysis, func_scopes, &prop.key)?
                {
                    if rest.is_some() {
                        excluded.push(ExcludedKey::Constant(idx));
                    }
                    ElementValue::Named(idx)
                } else {
                    fc.emit(Op::ToPropertyKey);
                    if rest.is_some() {
                        let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
                        fc.emit_u16(Op::SetLocal, slot); // leaves the key for GetElem
                        excluded.push(ExcludedKey::Local(slot));
                    }
                    ElementValue::Computed
                };
                compile_pattern_element(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    prop.value,
                    None,
                    var_kind,
                    value,
                )?;
            }
            if let Some(rest) = *rest {
                let count = u16::try_from(excluded.len()).map_err(|_| CompileError {
                    kind: super::CompileErrorKind::Syntax,
                    message: "too many object binding keys".into(),
                })?;
                compile_pattern_element(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    rest,
                    None,
                    var_kind,
                    ElementValue::ObjectRest {
                        excluded: &excluded,
                        count,
                    },
                )?;
            }

            fc.emit(Op::Pop); // the source
        }
        // The parser's error placeholders.
        PatternKind::Expression(_) | PatternKind::Error => fc.emit(Op::Pop),
        // `compile_pattern_element` binds a name itself and has opened the
        // default, so neither comes here from a well-formed tree.
        PatternKind::Identifier(_) | PatternKind::Assign { .. } => {
            return Err(CompileError {
                kind: super::CompileErrorKind::Syntax,
                message: "malformed binding pattern".into(),
            });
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
