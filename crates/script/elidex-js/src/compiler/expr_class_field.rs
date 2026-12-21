//! Class fields: their keys, and static fields' definitions (ECMA-262
//! §15.7.10 ClassFieldDefinitionEvaluation, §7.3.32 DefineField).
//!
//! A computed key is evaluated once, where its element is defined in the
//! first walk of the class body, and waits in a hidden local of the enclosing
//! function.  A static field is defined in the second walk: one with an
//! initializer by calling the initializer's own function with the class as
//! the receiver, one without in place.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::compiled::{CompiledFunction, Constant};
use crate::bytecode::opcode::Op;
use crate::scope::{ScopeAnalysis, ScopeKind};

use super::expr::{compile_expr, compile_property_key};
use super::expr_assign::emit_type_error;
use super::expr_class::compile_class;
use super::expr_function::{find_func_scope_for_span, initialize_var_slots};
use super::function::FunctionCompiler;
use super::resolve::FunctionScope;
use super::{CompileError, CompileErrorKind};

/// First walk: evaluate a field's computed key (ECMA-262 §15.7.10 step 1;
/// ComputedPropertyName evaluation, §13.2.5.5 step 3, ends in
/// `? ToPropertyKey`), so its conversion runs
/// once, when the element is defined.  A static field's key is kept in a
/// hidden local of the enclosing function, returned, for the second walk; an
/// instance field's is dropped (nothing defines instance fields yet).
/// Leaves the stack as it was; does nothing for a key that is not computed.
pub(super) fn evaluate_field_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    key: &PropertyKey,
    is_static: bool,
) -> Result<Option<u16>, CompileError> {
    let PropertyKey::Computed(expr) = key else {
        return Ok(None);
    };
    compile_expr(fc, prog, analysis, func_scopes, *expr)?;
    fc.emit(Op::ToPropertyKey);
    if !is_static {
        fc.emit(Op::Pop);
        return Ok(None);
    }
    let slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    fc.emit_u16(Op::SetLocal, slot);
    fc.emit(Op::Pop);
    Ok(Some(slot))
}

/// A static field: a public one's key and whether it is computed (then
/// `key_slot` holds the converted key), or a private one's name.
pub(super) enum StaticField<'a> {
    Public {
        key: &'a PropertyKey,
        key_slot: Option<u16>,
    },
    /// The value stays an ordinary property named after the private name
    /// without its `#` until private names are implemented.
    Private(crate::atom::Atom),
}

/// Second walk: define a static field on the class at TOS (ECMA-262 §15.7.14
/// step 32.a.i DefineField with the class as receiver).  Stack: `[ctor]` →
/// `[ctor]`.
pub(super) fn define_static_field(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: &StaticField<'_>,
    value: Option<NodeId<Expr>>,
    span: crate::span::Span,
) -> Result<(), CompileError> {
    fc.emit(Op::Dup); //                                   [ctor ctor]
    let Some(value) = value else {
        // §7.3.32 step 4.a: no initializer, the value is undefined.
        push_key(fc, prog, analysis, func_scopes, field)?; // [ctor ctor key] ([ctor ctor] if private)
        fc.emit(Op::PushUndefined);
        emit_definition(fc, prog, field)?; //              [ctor ctor]
        fc.emit(Op::Pop); //                               [ctor]
        return Ok(());
    };
    let child = compile_field_initializer(prog, analysis, func_scopes, field, value, span)?;
    let const_idx = fc.add_constant(Constant::Function(Box::new(child)))?;
    fc.emit_u32(Op::Closure, const_idx); //                [ctor ctor init]
                                         // §7.3.32 step 3.a: Call(initializer, receiver).  The computed key is the
                                         // function's argument (VM-defined: the spec keeps it in the field record).
    let argc = match field {
        StaticField::Public {
            key_slot: Some(slot),
            ..
        } => {
            fc.emit_u16(Op::GetLocal, *slot); //           [ctor ctor init key]
            1
        }
        _ => 0,
    };
    let call_ic = fc.alloc_call_ic_slot()?;
    fc.emit_u8_u32(Op::CallMethod, argc, call_ic); //      [ctor undefined]
    fc.emit(Op::Pop); //                                   [ctor]
    Ok(())
}

/// Push a static field's key: from its hidden local if computed, else the
/// literal (a numeric literal is converted where it is used).
fn push_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: &StaticField<'_>,
) -> Result<(), CompileError> {
    match field {
        StaticField::Public {
            key_slot: Some(slot),
            ..
        } => fc.emit_u16(Op::GetLocal, *slot),
        StaticField::Public { key, .. } => {
            if let Some(idx) = compile_property_key(fc, prog, analysis, func_scopes, key)? {
                fc.emit_u32(Op::PushConst, idx);
            }
        }
        // The private name is the operand of its definition instead.
        StaticField::Private(_) => {}
    }
    Ok(())
}

/// Define the field on the object under its key and value: `[obj key value
/// -- obj]` for a public field, `[obj value -- obj]` for a private one,
/// whose name is the operand (`push_key` pushes nothing for it).
///
/// PrivateFieldAdd (ECMA-262 §7.3.27) does not depend on the object being
/// extensible, so a private field does not go through the public
/// definition's checks.  Until private names have their own storage (slice
/// plan row 5), its value stays a named property under the bare name,
/// defined as before.
fn emit_definition(
    fc: &mut FunctionCompiler,
    prog: &Program,
    field: &StaticField<'_>,
) -> Result<(), CompileError> {
    match field {
        StaticField::Private(name) => {
            let idx = fc.add_name_u16(prog.interner.get(*name))?;
            fc.emit_u32(Op::DefineProperty, idx);
        }
        StaticField::Public { .. } => fc.emit(Op::DefineField),
    }
    Ok(())
}

/// Compile a static field's initializer as the body of its own method
/// (ECMA-262 §15.7.10 steps 2.a-2.f), together with the definition the
/// field makes (§7.3.32 steps 3 and 6):
/// `PushThis; key; value; DefineField; Pop; ReturnUndefined`.  Defining
/// inside the function keeps the computed key a local of the function
/// while the initializer runs.  `span` is the member's span, the key of the
/// field's `FieldInitializer` scope.
fn compile_field_initializer(
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    field: &StaticField<'_>,
    value: NodeId<Expr>,
    span: crate::span::Span,
) -> Result<CompiledFunction, CompileError> {
    let child_func_idx = find_func_scope_for_span(analysis, ScopeKind::FieldInitializer, span)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("no function scope found for field initializer span {span:?}"),
        })?;
    let root_scope_idx = analysis.function_roots[child_func_idx];
    let mut child_fc = FunctionCompiler::new(child_func_idx, root_scope_idx, true);
    let computed = matches!(
        field,
        StaticField::Public {
            key_slot: Some(_),
            ..
        }
    );
    let param_count = u16::from(computed);
    initialize_var_slots(&mut child_fc, func_scopes, usize::from(param_count));

    let fc = &mut child_fc;
    fc.emit(Op::PushThis); //                              [this]
    if computed {
        // The parameter slot of the analysis's placeholder.
        fc.emit_u16(Op::GetLocal, 0); //                   [this key]
    } else {
        push_key(fc, prog, analysis, func_scopes, field)?; // [this key] ([this] if private)
    }
    let anonymous = anonymous_definition(prog, value);
    // §10.2.9 SetFunctionName step 3: a private name names a function after
    // its description, `#` included.  The property key stays the bare name,
    // so the description goes above it while the value is named.
    let private_description = match (field, anonymous) {
        (StaticField::Private(name), Some(_)) => {
            let mut description = vec![u16::from(b'#')];
            description.extend_from_slice(prog.interner.get(*name));
            let idx = fc.add_name_u16(&description)?;
            fc.emit_u32(Op::PushConst, idx); //            [this description]
            true
        }
        _ => false,
    };
    // §10.2.1.3 EvaluateBody of an Initializer, step 3.a: NamedEvaluation
    // (§8.4.5) of an anonymous function definition.
    match anonymous {
        Some(AnonymousDefinition::Class(class)) => {
            compile_class(fc, prog, analysis, func_scopes, class, true)?;
        }
        Some(AnonymousDefinition::Function) => {
            compile_expr(fc, prog, analysis, func_scopes, value)?;
            fc.emit(Op::SetFunctionName);
        }
        None => compile_expr(fc, prog, analysis, func_scopes, value)?,
    } //                                                   [this key value]
    if private_description {
        fc.emit_u8(Op::PopUnder, 1);
    }
    emit_definition(fc, prog, field)?; //                  [this]
    fc.emit(Op::Pop);
    fc.emit(Op::ReturnUndefined);

    let mut compiled = child_fc.finish(&func_scopes[child_func_idx])?;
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
fn anonymous_definition(prog: &Program, mut expr: NodeId<Expr>) -> Option<AnonymousDefinition<'_>> {
    loop {
        match &prog.exprs.get(expr).kind {
            ExprKind::Paren(inner) => expr = *inner,
            ExprKind::Class(class) if class.name.is_none() => {
                return Some(AnonymousDefinition::Class(class));
            }
            ExprKind::Function(function) if function.name.is_none() => {
                return Some(AnonymousDefinition::Function);
            }
            ExprKind::Arrow(_) => return Some(AnonymousDefinition::Function),
            _ => return None,
        }
    }
}

/// Whether `fc` compiles a field initializer's own function.
pub(super) fn in_field_initializer(fc: &FunctionCompiler, analysis: &ScopeAnalysis) -> bool {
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
/// suspend.  Class evaluation throws a TypeError the surrounding code can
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
