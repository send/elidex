//! Destructuring patterns: binding patterns and assignment patterns, in one
//! lowering (ECMA-262 §13.15.5, §14.3.3, §8.6.2, §8.6.3).

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::opcode::Op;
use crate::scope::ScopeAnalysis;

use super::expr::{compile_expr, compile_property_key, constant_key};
use super::expr_assign::{
    compile_assign_ref, compile_identifier_store, emit_reference_for_store, name_needs_reference,
    AssignRef, Store,
};
use super::function::FunctionCompiler;
use super::pattern_node::{syntax_error, Element, Opened, PatternNode};
use super::resolve::FunctionScope;
use super::{check_step, CompileError, CompileStep};

// ── Held targets ─────────────────────────────────────────────

/// A target that was evaluated before the value of its element is read, until
/// that value is stored. Its operands wait in locals of their own, so the
/// steps in between find the stack as they do for a target that has none.
#[derive(Clone, Copy)]
struct HeldTarget {
    place: AssignRef,
    operands: HeldOperands,
}

/// The locals that hold the operands of an [`AssignRef`].
#[derive(Clone, Copy)]
enum HeldOperands {
    None,
    One(u16),
    Two { base: u16, key: u16 },
}

/// `[value -- ]`: move the value to a new local.
fn spill(
    fc: &mut FunctionCompiler,
    func_scopes: &mut [FunctionScope],
) -> Result<u16, CompileError> {
    let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit_u16(Op::SetLocal, slot);
    fc.emit(Op::Pop);
    Ok(slot)
}

impl HeldTarget {
    /// `[operand... -- ]`
    fn hold(
        fc: &mut FunctionCompiler,
        func_scopes: &mut [FunctionScope],
        place: AssignRef,
    ) -> Result<Self, CompileError> {
        let operands = match place.ref_slots() {
            0 => HeldOperands::None,
            1 => HeldOperands::One(spill(fc, func_scopes)?),
            _ => {
                let key = spill(fc, func_scopes)?;
                let base = spill(fc, func_scopes)?;
                HeldOperands::Two { base, key }
            }
        };
        Ok(Self { place, operands })
    }

    /// `[value -- ]`
    fn store(
        self,
        fc: &mut FunctionCompiler,
        prog: &Program,
        analysis: &ScopeAnalysis,
        func_scopes: &mut [FunctionScope],
    ) -> Result<(), CompileError> {
        match self.operands {
            HeldOperands::None => {}
            HeldOperands::One(operand) => {
                fc.emit_u16(Op::GetLocal, operand);
                fc.emit(Op::Swap);
            }
            HeldOperands::Two { base, key } => {
                let value = spill(fc, func_scopes)?;
                for slot in [base, key, value] {
                    fc.emit_u16(Op::GetLocal, slot);
                }
            }
        }
        self.place.store(fc, prog, analysis, func_scopes)?;
        fc.emit(Op::Pop);
        Ok(())
    }
}

// ── The steps of an element ──────────────────────────────────

/// Where the value of a pattern element comes from. The effect on the stack is
/// given with each.
#[derive(Clone, Copy)]
enum ElementValue<'a> {
    /// `[record -- record value]`: one step of an array pattern's iterator.
    Step,
    /// `[record -- record array]`: the rest of an array pattern.
    Rest,
    /// `[source source -- source value]`: the property named by this constant.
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

impl ElementValue<'_> {
    fn emit(self, fc: &mut FunctionCompiler) -> Result<(), CompileError> {
        match self {
            Self::Step => {
                fc.emit(Op::IteratorNext); // [record value done]
                fc.emit(Op::Pop); // [record value]
            }
            Self::Rest => fc.emit(Op::IteratorRest),
            Self::Named(name) => {
                let ic = fc.alloc_ic_slot()?;
                fc.emit_u32_u32(Op::GetProp, name, ic);
            }
            Self::Computed => fc.emit(Op::GetElem),
            Self::ObjectRest { excluded, count } => {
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
        Ok(())
    }

    /// Drop what [`Self::emit`] would have read, for an element that has thrown.
    fn discard(self, fc: &mut FunctionCompiler) {
        let operands = match self {
            Self::Step | Self::Rest | Self::ObjectRest { .. } => 0,
            Self::Named(_) => 1,
            Self::Computed => 2,
        };
        for _ in 0..operands {
            fc.emit(Op::Pop);
        }
    }
}

/// `[value -- ]`: destructure the value by the array or object pattern of a
/// declaration, a parameter or a `catch`.
pub(super) fn compile_destructure_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern: NodeId<Pattern>,
    var_kind: VarKind,
) -> Result<(), CompileError> {
    let opened = PatternNode::Binding(pattern, var_kind).open(prog)?;
    compile_pattern(fc, prog, analysis, func_scopes, &opened)
}

/// `[value -- ]`: destructure the value by the array or object literal on the
/// left of an `=` or in a `for` head.
pub(super) fn compile_assignment_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern: NodeId<Expr>,
) -> Result<(), CompileError> {
    let opened = PatternNode::Assign(pattern).open(prog)?;
    compile_pattern(fc, prog, analysis, func_scopes, &opened)
}

/// The one place that orders the steps of a pattern element (ECMA-262
/// §13.15.5.4 to §13.15.5.6, §8.6.3, §14.3.3): evaluate its target unless that
/// is a pattern, get its value, apply its default if the value is undefined,
/// then store the value or destructure it. The value is consumed.
fn compile_pattern_element(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    element: Element,
    value: ElementValue<'_>,
) -> Result<(), CompileError> {
    let (node, carried) = element.node.split_default(prog);
    debug_assert!(
        carried.is_none() || element.default.is_none(),
        "a pattern element with two defaults"
    );
    let default = carried.or(element.default);

    let opened = node.open(prog)?;
    let place = match opened {
        Opened::Name { atom, span, store } => {
            let via = emit_reference_for_store(fc, prog, analysis, func_scopes, atom, store, span)?;
            Some(AssignRef::Name { atom, via, store })
        }
        Opened::Member(target) => {
            let place = compile_assign_ref(fc, prog, analysis, func_scopes, target)?;
            if place.is_none() {
                value.discard(fc);
                return Ok(());
            }
            place
        }
        Opened::Array { .. } | Opened::Object { .. } => None,
    };
    let held = place
        .map(|place| HeldTarget::hold(fc, func_scopes, place))
        .transpose()?;

    value.emit(fc)?;

    if let Some(default) = default {
        // Only undefined takes the default, not null.
        fc.emit(Op::Dup); // [value value]
        fc.emit(Op::PushUndefined); // [value value undefined]
        fc.emit(Op::StrictNotEq); // [value bool]
        let skip = fc.emit_jump(Op::JumpIfTrue); // [value]
        fc.emit(Op::Pop); // discard undefined
        compile_expr(fc, prog, analysis, func_scopes, default)?;
        fc.patch_jump(skip); // [value_or_default]
    }

    match held {
        Some(held) => held.store(fc, prog, analysis, func_scopes),
        None => compile_pattern(fc, prog, analysis, func_scopes, &opened),
    }
}

/// Whether the code of an element's target comes before the read of its value.
fn target_is_evaluated_first(
    fc: &FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    node: PatternNode,
) -> Result<bool, CompileError> {
    match node.split_default(prog).0.open(prog)? {
        Opened::Name { atom, store, .. } => {
            name_needs_reference(fc, analysis, func_scopes, atom, store)
        }
        Opened::Member(_) => Ok(true),
        Opened::Array { .. } | Opened::Object { .. } => Ok(false),
    }
}

/// `[value -- ]` for an array or object pattern (ECMA-262 §13.15.5.2, §8.6.2).
fn compile_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    pattern: &Opened<'_>,
) -> Result<(), CompileError> {
    check_step(CompileStep::Pattern)?;
    match pattern {
        Opened::Array { elements, rest } => {
            compile_array_pattern(fc, prog, analysis, func_scopes, elements, *rest)
        }
        Opened::Object { properties, rest } => {
            compile_object_pattern(fc, prog, analysis, func_scopes, properties, *rest)
        }
        // The callers have a pattern.
        Opened::Name { .. } | Opened::Member(_) => Err(syntax_error("malformed pattern")),
    }
}

fn compile_array_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    elements: &[Option<Element>],
    rest: Option<PatternNode>,
) -> Result<(), CompileError> {
    fc.emit(Op::GetIterator); // [record]

    // The record stays at the handler's saved stack depth. A failed step marks
    // it done before unwinding here, and so does the start of the rest
    // element's reading; the handler closes it otherwise.
    let handler = (!elements.is_empty() || rest.is_some()).then(|| fc.emit_exception_handler());
    for element in elements {
        if let Some(element) = *element {
            let value = ElementValue::Step;
            compile_pattern_element(fc, prog, analysis, func_scopes, element, value)?;
        } else {
            fc.emit(Op::IteratorSkip);
        }
    }
    if let Some(node) = rest {
        let (default, value) = (None, ElementValue::Rest);
        let element = Element { node, default };
        compile_pattern_element(fc, prog, analysis, func_scopes, element, value)?;
    }

    if let Some(patch) = handler {
        fc.emit(Op::PopExceptionHandler);
        super::stmt_loop::emit_iterator_cleanup(fc, patch);
    }
    fc.emit(Op::IteratorClose);
    Ok(())
}

fn compile_object_pattern(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    properties: &[(&PropertyKey, PatternNode)],
    rest: Option<PatternNode>,
) -> Result<(), CompileError> {
    // §13.15.5.2 and §8.6.2 step 1. When the first thing that happens is the
    // `GetProp` of a constant key, that throws the same TypeError.
    let starts_with_a_read = match properties.first() {
        Some(&(key, node)) if constant_key(key).is_some() => {
            !target_is_evaluated_first(fc, prog, analysis, func_scopes, node)?
        }
        _ => false,
    };
    if !starts_with_a_read {
        fc.emit(Op::RequireObjectCoercible);
    }
    let mut excluded = Vec::new();
    for &(key, node) in properties {
        fc.emit(Op::Dup);
        let value = if let Some(idx) = compile_property_key(fc, prog, analysis, func_scopes, key)? {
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
        let element = Element {
            node,
            default: None,
        };
        compile_pattern_element(fc, prog, analysis, func_scopes, element, value)?;
    }
    if let Some(node) = rest {
        let count = u16::try_from(excluded.len())
            .map_err(|_| syntax_error("too many object binding keys"))?;
        let element = Element {
            node,
            default: None,
        };
        let value = ElementValue::ObjectRest {
            excluded: &excluded,
            count,
        };
        compile_pattern_element(fc, prog, analysis, func_scopes, element, value)?;
    }

    fc.emit(Op::Pop); // the source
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
