//! Class fields: their keys and their definitions (ECMA-262 §15.7.10
//! ClassFieldDefinitionEvaluation, §7.3.32 DefineField).
//!
//! A computed key is evaluated once, where its element is defined in the
//! first walk of the class body, and waits in a hidden local of the enclosing
//! function.  The instance fields are defined by one function, which
//! the constructor records with their computed keys.  A static field is
//! defined in the second walk: one with an initializer by calling the
//! initializer's own function with the class as the receiver, one without in
//! place.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::compiled::{CompiledFunction, Constant};
use crate::bytecode::opcode::Op;
use crate::scope::{ScopeAnalysis, ScopeKind};

use super::expr::{compile_expr, compile_property_key};
use super::expr_assign::emit_type_error;
use super::expr_class::compile_class;
use super::expr_function::{find_func_scope_for_span, initialize_var_slots, parameter_count};
use super::expr_member::{compile_private_name, peel_paren};
use super::function::FunctionCompiler;
use super::legacy::Lowering;
use super::resolve::FunctionScope;
use super::{CompileError, CompileErrorKind};

/// First walk: evaluate a field's computed key (ECMA-262 §15.7.10 step 1;
/// ComputedPropertyName evaluation, §13.2.5.5 step 3, ends in
/// `? ToPropertyKey`), so its conversion runs
/// once, when the element is defined.  The key is kept in a hidden local of
/// the enclosing function, returned, until the fields are recorded or defined.
/// Leaves the stack as it was; does nothing for a key that is not computed.
pub(super) fn evaluate_field_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    key: &PropertyKey,
) -> Result<Option<u16>, CompileError> {
    let PropertyKey::Computed(expr) = key else {
        return Ok(None);
    };
    compile_expr(fc, prog, analysis, func_scopes, *expr)?;
    fc.emit(Op::ToPropertyKey);
    let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit_u16(Op::SetLocal, slot);
    fc.emit(Op::Pop);
    Ok(Some(slot))
}

/// A field to define: a public one's key and, if it is computed, the local of
/// the defining function that holds the converted key, or a private one's
/// name.
pub(super) enum Field<'a> {
    Public {
        key: &'a PropertyKey,
        key_slot: Option<u16>,
    },
    /// The name's cell is the key, loaded where the field is defined.
    Private(crate::atom::Atom),
}

/// Record the instance fields on the class at TOS (ECMA-262 §15.7.14
/// step 30): one function that defines them all, and their computed keys, its
/// arguments.  `key_slots` holds each member's hidden local.  Emits nothing for
/// a class without one.  Stack: `[ctor]` → `[ctor]`.
///
/// The keys are arguments because an upvalue reads a hidden local as long as
/// the enclosing frame lives, and a loop reuses the local for its next class.
pub(super) fn set_instance_elements(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    class: &Class,
    key_slots: &[Option<u16>],
) -> Result<(), CompileError> {
    let mut fields = Vec::new();
    let mut waiting_keys = Vec::new();
    for (member, waiting) in class.body.iter().zip(key_slots) {
        match &member.kind {
            ClassMemberKind::Property {
                key,
                value,
                is_static: false,
                ..
            } => {
                let key_slot = match waiting {
                    Some(slot) => {
                        waiting_keys.push(*slot);
                        Some(parameter_count(waiting_keys.len() - 1)?)
                    }
                    None => None,
                };
                fields.push((Field::Public { key, key_slot }, *value));
            }
            ClassMemberKind::PrivateField {
                name,
                value,
                is_static: false,
            } => fields.push((Field::Private(*name), *value)),
            _ => {}
        }
    }
    if fields.is_empty() {
        return Ok(());
    }
    let key_count = parameter_count(waiting_keys.len())?;
    let child = compile_field_initializer(
        prog,
        analysis,
        func_scopes,
        &fields,
        key_count,
        class.span,
        fc.lowering,
    )?;
    let const_idx = fc.add_constant(Constant::Function(Box::new(child)))?;
    for slot in waiting_keys {
        fc.emit_u16(Op::GetLocal, slot);
    } //                                                   [ctor key1..keyN]
    fc.emit_u32(Op::Closure, const_idx); //                [ctor key1..keyN init]
    fc.emit_u16(Op::SetInstanceElements, key_count); //    [ctor]
    Ok(())
}

/// Second walk: define a static field on the class at TOS (ECMA-262 §15.7.14
/// step 32.a.i DefineField with the class as receiver).  Stack: `[ctor]` →
/// `[ctor]`.
pub(super) fn define_static_field(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: Field<'_>,
    value: Option<NodeId<Expr>>,
    span: crate::span::Span,
) -> Result<(), CompileError> {
    fc.emit(Op::Dup); //                                   [ctor ctor]
    if value.is_none() {
        define_field(fc, prog, analysis, func_scopes, &field, None)?;
        fc.emit(Op::Pop); //                               [ctor]
        return Ok(());
    }
    // The computed key is the function's argument (VM-defined: the spec keeps
    // it in the field record), in the slot of the analysis's placeholder.
    let (field, waiting) = match field {
        Field::Public {
            key,
            key_slot: Some(slot),
        } => {
            let key_slot = Some(0);
            (Field::Public { key, key_slot }, Some(slot))
        }
        field => (field, None),
    };
    let argc = u8::from(waiting.is_some());
    let child = compile_field_initializer(
        prog,
        analysis,
        func_scopes,
        &[(field, value)],
        argc.into(),
        span,
        fc.lowering,
    )?;
    let const_idx = fc.add_constant(Constant::Function(Box::new(child)))?;
    fc.emit_u32(Op::Closure, const_idx); //                [ctor ctor init]
    if let Some(slot) = waiting {
        fc.emit_u16(Op::GetLocal, slot); //                [ctor ctor init key]
    }
    // §7.3.32 step 3.a: Call(initializer, receiver).
    let call_ic = fc.alloc_call_ic_slot()?;
    fc.emit_u8_u32(Op::CallMethod, argc, call_ic); //      [ctor undefined]
    fc.emit(Op::Pop); //                                   [ctor]
    Ok(())
}

/// Define a field on the object at TOS (ECMA-262 §7.3.32 DefineField), with
/// its initializer, if any, compiled in place.  Stack: `[obj]` → `[obj]`.
fn define_field(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: &Field<'_>,
    value: Option<NodeId<Expr>>,
) -> Result<(), CompileError> {
    push_key(fc, prog, analysis, func_scopes, field)?; //  [obj key]
    if let Some(value) = value {
        compile_value_named_by_key(fc, prog, analysis, func_scopes, value)?;
    } else {
        // Step 4.a: no initializer, the value is undefined.
        fc.emit(Op::PushUndefined);
    } //                                                   [obj key value]
    emit_definition(fc, field); //                         [obj]
    Ok(())
}

/// Push a field's key: from its local if computed, the literal (a numeric
/// literal is converted where it is used), or the cell of a private name.
fn push_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: &Field<'_>,
) -> Result<(), CompileError> {
    match field {
        Field::Public {
            key_slot: Some(slot),
            ..
        } => fc.emit_u16(Op::GetLocal, *slot),
        Field::Public { key, .. } => {
            if let Some(idx) = compile_property_key(fc, prog, analysis, func_scopes, key)? {
                fc.emit_u32(Op::PushConst, idx);
            }
        }
        Field::Private(name) => compile_private_name(fc, prog, analysis, func_scopes, *name)?,
    }
    Ok(())
}

/// Define the field on the object under its key and value: `[obj key value
/// -- obj]`.
///
/// PrivateFieldAdd (ECMA-262 §7.3.27) does not depend on the object being
/// extensible, so a private field does not go through the public
/// definition's checks.
fn emit_definition(fc: &mut FunctionCompiler, field: &Field<'_>) {
    fc.emit(match field {
        Field::Private(_) => Op::DefinePrivateField,
        Field::Public { .. } => Op::DefineField,
    });
}

/// Compile a value that names an anonymous function after the key below it:
/// a field's initializer or the expression of an `export default`.  Stack:
/// `[key]` → `[key value]`.  The key of a private field is the name's cell,
/// where `Op::SetFunctionName` finds the description that names an anonymous
/// function (ECMA-262 §10.2.9 step 3).
pub(super) fn compile_value_named_by_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    value: NodeId<Expr>,
) -> Result<(), CompileError> {
    // NamedEvaluation (§8.4.5) of an anonymous function definition:
    // §10.2.1.3 EvaluateBody of an Initializer, step 3.a, and the
    // AssignmentExpression form of `export default` (§16.2.3.7).
    match anonymous_definition(prog, value) {
        Some(AnonymousDefinition::Class(class)) => {
            compile_class(fc, prog, analysis, func_scopes, class, true)?;
        }
        Some(AnonymousDefinition::Function) => {
            compile_expr(fc, prog, analysis, func_scopes, value)?;
            fc.emit(Op::SetFunctionName);
        }
        None => compile_expr(fc, prog, analysis, func_scopes, value)?,
    } //                                                   [key value]
    Ok(())
}

/// Compile the function that defines `fields` in order on its `this`: for each
/// `PushThis; key; value; DefineField; Pop`, then `ReturnUndefined`.  Its
/// parameters are the computed keys, so each stays a local of the function
/// while the initializers run.  `span` is the key of the `FieldInitializer`
/// scope: the member's span for a static field, the class's for the instance
/// fields.
///
/// VM-defined: the spec makes a function of each initializer (ECMA-262
/// §15.7.10 steps 2.a-2.f) and defines the field outside it (§7.3.32 steps 3
/// and 6).  Script cannot tell: it never gets the function, and an initializer
/// has no bindings of its own.
fn compile_field_initializer(
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    fields: &[(Field<'_>, Option<NodeId<Expr>>)],
    param_count: u16,
    span: crate::span::Span,
    lowering: Lowering,
) -> Result<CompiledFunction, CompileError> {
    let child_func_idx = find_func_scope_for_span(analysis, ScopeKind::FieldInitializer, span)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("no function scope found for field initializer span {span:?}"),
        })?;
    let root_scope_idx = analysis.function_roots[child_func_idx];
    let mut fc = FunctionCompiler::new(child_func_idx, root_scope_idx, true, lowering);
    initialize_var_slots(&mut fc, func_scopes, usize::from(param_count));
    for (field, value) in fields {
        fc.emit(Op::PushThis);
        define_field(&mut fc, prog, analysis, func_scopes, field, *value)?;
        fc.emit(Op::Pop);
    }
    fc.emit(Op::ReturnUndefined);

    let mut compiled = fc.finish(&func_scopes[child_func_idx])?;
    compiled.param_count = param_count;
    Ok(compiled)
}

/// What NamedEvaluation names (ECMA-262 §8.4.3 IsAnonymousFunctionDefinition).
#[derive(Clone, Copy)]
enum AnonymousDefinition<'a> {
    /// A class without a name: named inside its evaluation, before its
    /// elements are (§8.4.5 passes the name to §15.7.14
    /// ClassDefinitionEvaluation, which names the constructor at step 14.b
    /// or 15.d).
    Class(&'a Class),
    /// A function expression without a name, or an arrow: named once created.
    Function,
}

/// §8.4.3 IsAnonymousFunctionDefinition, looking through parentheses as
/// NamedEvaluation does (§8.4.5, ParenthesizedExpression).
fn anonymous_definition(prog: &Program, expr: NodeId<Expr>) -> Option<AnonymousDefinition<'_>> {
    match &prog.exprs.get(peel_paren(prog, expr)).kind {
        ExprKind::Class(class) if class.name.is_none() => Some(AnonymousDefinition::Class(class)),
        ExprKind::Function(function) if function.name.is_none() => {
            Some(AnonymousDefinition::Function)
        }
        ExprKind::Arrow(_) => Some(AnonymousDefinition::Function),
        _ => None,
    }
}

/// Whether `expr` is an anonymous function or class definition (ECMA-262
/// §8.4), which NamedEvaluation names.
pub(super) fn is_anonymous_definition(prog: &Program, expr: NodeId<Expr>) -> bool {
    anonymous_definition(prog, expr).is_some()
}

/// Whether `fc` compiles a field initializer's own function.
fn in_field_initializer(fc: &FunctionCompiler, analysis: &ScopeAnalysis) -> bool {
    analysis
        .function_roots
        .get(fc.func_scope_idx)
        .and_then(|&root| analysis.scopes.get(root))
        .is_some_and(|scope| scope.kind == ScopeKind::FieldInitializer)
}

/// After the operand of a `yield` or `await` directly in a field initializer
/// has been evaluated, throw instead of suspending, and return `true`.
/// Returns `false`, emitting nothing, anywhere else.
///
/// VM-defined: the grammar passes `[?Yield, ?Await]` on to the initializer
/// (ECMA-262 §15.7.1 `FieldDefinition`), but the initializer is evaluated as
/// a function that is neither a generator nor async, which has nowhere to
/// suspend.  The initializer throws a TypeError the surrounding code can
/// catch.  The operand stays on the stack, as the expression's value would,
/// for the unreachable code after the throw.
pub(super) fn throw_if_suspending_in_field_initializer(
    fc: &mut FunctionCompiler,
    analysis: &ScopeAnalysis,
    keyword: &str,
) -> Result<bool, CompileError> {
    if !in_field_initializer(fc, analysis) {
        return Ok(false);
    }
    emit_type_error(
        fc,
        &format!("'{keyword}' cannot suspend a class field initializer"),
    )?;
    Ok(true)
}
