//! Expression compilation: ExprKind → bytecode.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::compiled::Constant;
use crate::bytecode::opcode::Op;

use super::function::{in_scope, FunctionCompiler};
use super::resolve::FunctionScope;
use super::{check_step, CompileError, CompileErrorKind, CompileStep};
use crate::scope::{ScopeAnalysis, ScopeKind};
use crate::span::Span;

use super::expr_assign::{compile_assignment, compile_identifier_load};
use super::expr_class_field::throw_if_suspending_in_field_initializer;
use super::expr_function::find_func_scope_for_span;
use super::expr_member::{
    compile_arguments, compile_call_expr, compile_member_ref, compile_optional_chain,
    compile_private_name, CallSite, ChainUse,
};
use super::expr_object::compile_object_expr;
use super::expr_ops::{binary_op_to_opcode, compile_unary_expr, compile_update_expr};

/// Compile the function expression `expr_id` as a closure value created
/// by the spec path `creation`, leaving it on the stack.
///
/// The one route for every function *value* whose creation path is not
/// visible from the expression alone: the `ExprKind::Function` arm of
/// [`compile_expr`] passes [`FunctionCreation::Ordinary`]
/// (InstantiateOrdinaryFunctionExpression), while object-literal methods
/// and accessors — parsed as an ordinary `ExprKind::Function` value —
/// pass [`FunctionCreation::Method`] (DefineMethod /
/// MethodDefinitionEvaluation).  Records the expression's source-map
/// entry the way [`compile_expr`] does.
pub(super) fn compile_function_value(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    expr_id: NodeId<Expr>,
    creation: FunctionCreation,
) -> Result<(), CompileError> {
    let expr = prog.exprs.get(expr_id);
    fc.source_map.add(fc.pc(), expr.span);
    let ExprKind::Function(func) = &expr.kind else {
        return Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!(
                "compile_function_value: expected a function expression at {:?}",
                expr.span
            ),
        });
    };
    compile_function_closure(fc, prog, analysis, func_scopes, func, creation)
}

/// Compile an already-matched `func` as a closure value created by
/// `creation`, leaving it on the stack.  The core of
/// [`compile_function_value`]; [`compile_expr`]'s `ExprKind::Function`
/// arm calls it directly (it has the `func` and has recorded the
/// source-map entry).
fn compile_function_closure(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    func: &Function,
    creation: FunctionCreation,
) -> Result<(), CompileError> {
    let child_func = compile_nested_function(fc, prog, analysis, func_scopes, func, creation)?;
    // A function with a name of its own (§15.2.5) captures it from the scope
    // the analysis made around the function.  Compiling the function first
    // tells whether anything inside it does.
    let own_name = match func.name {
        Some(name) => referenced_own_name(fc, analysis, func_scopes, func.span, name)?,
        None => None,
    };
    let idx = fc.add_constant(Constant::Function(Box::new(child_func)))?;
    let Some((scope_idx, slot)) = own_name else {
        fc.emit_u32(Op::Closure, idx);
        return Ok(());
    };
    in_scope(fc, analysis, func_scopes, scope_idx, |fc, _| {
        fc.emit_u32(Op::Closure, idx);
        // Steps 8 and 11: the binding is initialized with the closure.
        fc.emit_u16(Op::InitLocal, slot);
        fc.emit_u16(Op::SetLocal, slot);
        Ok(())
    })
}

/// The scope and local slot of the own name of the function expression at
/// `span`, if the function compiled for it captures that slot.  A function
/// further in captures the name through this one.
fn referenced_own_name(
    fc: &FunctionCompiler,
    analysis: &ScopeAnalysis,
    func_scopes: &[FunctionScope],
    span: Span,
    name: Atom,
) -> Result<Option<(usize, u16)>, CompileError> {
    let missing = |what: &str| CompileError {
        kind: CompileErrorKind::Syntax,
        message: format!("no {what} found for the function expression at {span:?}"),
    };
    let scope_idx = *analysis
        .expression_scopes
        .get(&(ScopeKind::Block, span))
        .ok_or_else(|| missing("name scope"))?;
    let slot = func_scopes[fc.func_scope_idx]
        .locals
        .get(&(scope_idx, name))
        .ok_or_else(|| missing("name binding"))?
        .slot;
    let child = find_func_scope_for_span(analysis, ScopeKind::Function, span)
        .ok_or_else(|| missing("function scope"))?;
    let captured = func_scopes[child]
        .upvalues
        .iter()
        .any(|upvalue| upvalue.is_local && upvalue.index == slot);
    Ok(captured.then_some((scope_idx, slot)))
}

/// Compile an expression, leaving its value on the stack.
#[allow(clippy::too_many_lines)]
pub fn compile_expr(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    expr_id: NodeId<Expr>,
) -> Result<(), CompileError> {
    check_step(CompileStep::Expr)?;
    let expr = prog.exprs.get(expr_id);
    let span = expr.span;
    fc.source_map.add(fc.pc(), span);

    match &expr.kind {
        ExprKind::Literal(lit) => compile_literal(fc, prog, lit)?,
        ExprKind::Identifier(atom) => {
            compile_identifier_load(fc, prog, analysis, func_scopes, *atom)?;
        }
        ExprKind::This => fc.emit(Op::PushThis),

        ExprKind::Binary { left, op, right } => {
            compile_expr(fc, prog, analysis, func_scopes, *left)?;
            compile_expr(fc, prog, analysis, func_scopes, *right)?;
            fc.emit(binary_op_to_opcode(*op));
        }

        ExprKind::Unary { op, argument } => {
            compile_unary_expr(fc, prog, analysis, func_scopes, *op, *argument)?;
        }

        ExprKind::Logical { left, op, right } => {
            compile_expr(fc, prog, analysis, func_scopes, *left)?;
            let jump_op = match op {
                LogicalOp::And => Op::JumpIfFalse,
                LogicalOp::Or => Op::JumpIfTrue,
                LogicalOp::NullCoal => Op::JumpIfNotNullish,
            };
            // Short-circuit: keep the left value, jump over the RHS.
            // `JumpIfFalse`/`JumpIfTrue` pop their condition, so they need a
            // copy; `JumpIfNotNullish` peeks, and a copy would stay behind.
            if *op != LogicalOp::NullCoal {
                fc.emit(Op::Dup);
            }
            let patch = fc.emit_jump(jump_op);
            fc.emit(Op::Pop); // discard LHS
            compile_expr(fc, prog, analysis, func_scopes, *right)?;
            fc.patch_jump(patch);
        }

        ExprKind::Assignment { left, op, right } => {
            compile_assignment(fc, prog, analysis, func_scopes, *left, *op, *right)?;
        }

        ExprKind::Conditional {
            test,
            consequent,
            alternate,
        } => {
            compile_expr(fc, prog, analysis, func_scopes, *test)?;
            let else_patch = fc.emit_jump(Op::JumpIfFalse);
            compile_expr(fc, prog, analysis, func_scopes, *consequent)?;
            let end_patch = fc.emit_jump(Op::Jump);
            fc.patch_jump(else_patch);
            compile_expr(fc, prog, analysis, func_scopes, *alternate)?;
            fc.patch_jump(end_patch);
        }

        ExprKind::Call { callee, arguments } => {
            compile_call_expr(fc, prog, analysis, func_scopes, *callee, arguments)?;
        }

        ExprKind::New { callee, arguments } => {
            compile_expr(fc, prog, analysis, func_scopes, *callee)?;
            compile_arguments(fc, prog, analysis, func_scopes, arguments, CallSite::New)?;
        }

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
                false,
            )?
            .emit_get(fc, prog)?;
        }

        ExprKind::Array(elements) => {
            fc.emit(Op::CreateArray);
            for elem in elements {
                match elem {
                    Some(ArrayElement::Expression(e)) => {
                        compile_expr(fc, prog, analysis, func_scopes, *e)?;
                        fc.emit(Op::ArrayPush);
                    }
                    Some(ArrayElement::Spread(e)) => {
                        compile_expr(fc, prog, analysis, func_scopes, *e)?;
                        fc.emit(Op::ArraySpread);
                    }
                    None => fc.emit(Op::ArrayHole),
                }
            }
        }

        ExprKind::Object(properties) => {
            compile_object_expr(fc, prog, analysis, func_scopes, properties)?;
        }

        ExprKind::Template(tpl) => {
            // Push quasis and expressions interleaved, then concat.
            let total = tpl
                .quasis
                .len()
                .checked_add(tpl.expressions.len())
                .and_then(|len| u32::try_from(len).ok())
                .ok_or_else(|| CompileError::limit("template piece count"))?;
            for (i, quasi) in tpl.quasis.iter().enumerate() {
                let cooked_u16: Vec<u16> = quasi
                    .cooked
                    .as_ref()
                    .map_or_else(Vec::new, |a| prog.interner.get(*a).to_vec());
                let idx = fc.add_constant(Constant::Wtf16(cooked_u16))?;
                fc.emit_u32(Op::PushConst, idx);
                if i < tpl.expressions.len() {
                    compile_expr(fc, prog, analysis, func_scopes, tpl.expressions[i])?;
                }
            }
            fc.emit_u32(Op::TemplateConcat, total);
        }

        ExprKind::Sequence(exprs) => {
            for (i, &e) in exprs.iter().enumerate() {
                compile_expr(fc, prog, analysis, func_scopes, e)?;
                if i < exprs.len() - 1 {
                    fc.emit(Op::Pop); // discard intermediate values
                }
            }
        }

        ExprKind::Update {
            op,
            prefix,
            argument,
        } => {
            compile_update_expr(fc, prog, analysis, func_scopes, *op, *prefix, *argument)?;
        }

        ExprKind::Await(arg) => {
            if fc.reject_unsupported_await()? {
                return Ok(());
            }
            compile_expr(fc, prog, analysis, func_scopes, *arg)?;
            if !throw_if_suspending_in_field_initializer(fc, analysis, "await")? {
                fc.emit(Op::Await);
            }
        }

        ExprKind::Yield { argument, delegate } => {
            if *delegate {
                // ECMA-262 §15.5.5 steps 5–8. Keep the iterator record
                // on the suspended frame until delegation completes.
                let arg_id = argument.ok_or_else(|| CompileError {
                    kind: CompileErrorKind::Syntax,
                    message: "yield* requires an operand".into(),
                })?;
                compile_expr(fc, prog, analysis, func_scopes, arg_id)?;
                if !throw_if_suspending_in_field_initializer(fc, analysis, "yield*")? {
                    fc.emit(Op::GetIterator);
                    fc.emit(Op::YieldStar);
                }
            } else {
                if let Some(arg) = argument {
                    compile_expr(fc, prog, analysis, func_scopes, *arg)?;
                } else {
                    fc.emit(Op::PushUndefined);
                }
                if !throw_if_suspending_in_field_initializer(fc, analysis, "yield")? {
                    fc.emit(Op::Yield);
                }
            }
        }

        ExprKind::Spread(inner) => {
            // Spread is context-dependent; just compile the inner expression.
            compile_expr(fc, prog, analysis, func_scopes, *inner)?;
        }

        ExprKind::Paren(inner) => {
            compile_expr(fc, prog, analysis, func_scopes, *inner)?;
        }

        ExprKind::MetaProperty(MetaPropertyKind::NewTarget) => {
            // `new.target` ([C11] [[Construct]] step 4) — emits the
            // runtime read of `CallFrame::new_target`.
            fc.emit(Op::NewTarget);
        }
        ExprKind::MetaProperty(MetaPropertyKind::ImportMeta) => {
            // ECMA-262 §13.3.12.1; only module code parses it.
            fc.emit(Op::ImportMeta);
        }
        ExprKind::Super => {
            // Stub. `Super` alone (without a call wrapper) is a syntax
            // error in ECMA-262 but the parser may surface it for
            // `super.method()` (Step-9 deferred, slot
            // `#11-step9-class-extras`); leave as Undefined so the
            // GetSuperProp stub still observes the existing shape.
            fc.emit(Op::PushUndefined);
        }

        ExprKind::DynamicImport { source, options } => {
            // ECMA-262 EvaluateImportCall steps 3-6: the specifier, then
            // the options or undefined when there is no second argument.
            compile_expr(fc, prog, analysis, func_scopes, *source)?;
            match options {
                Some(options) => compile_expr(fc, prog, analysis, func_scopes, *options)?,
                None => {
                    fc.emit(Op::PushUndefined);
                }
            }
            fc.emit(Op::DynamicImport);
        }

        ExprKind::Function(func) => {
            compile_function_closure(
                fc,
                prog,
                analysis,
                func_scopes,
                func,
                FunctionCreation::Ordinary,
            )?;
        }

        ExprKind::Arrow(arrow) => {
            let child_func = compile_arrow_function(fc, prog, analysis, func_scopes, arrow)?;
            let idx = fc.add_constant(Constant::Function(Box::new(child_func)))?;
            fc.emit_u32(Op::Closure, idx);
        }

        ExprKind::OptionalChain { base, chain } => {
            compile_optional_chain(
                fc,
                prog,
                analysis,
                func_scopes,
                *base,
                chain,
                ChainUse::Value,
            )?;
        }

        ExprKind::PrivateIn { name, right } => {
            compile_expr(fc, prog, analysis, func_scopes, *right)?;
            compile_private_name(fc, prog, analysis, func_scopes, *name)?;
            fc.emit(Op::PrivateIn);
        }

        ExprKind::Class(class) => {
            compile_class(fc, prog, analysis, func_scopes, class, false)?;
        }

        // Tagged templates — not yet implemented.
        ExprKind::TaggedTemplate { .. } => {
            fc.emit(Op::PushUndefined);
        }

        ExprKind::Error => fc.emit(Op::PushUndefined),
    }

    Ok(())
}

/// The name of a property key that is written as a name or a string, which
/// [`compile_property_key`] returns as a constant.
pub(super) fn constant_key(key: &PropertyKey) -> Option<Atom> {
    match key {
        PropertyKey::Identifier(name) | PropertyKey::Literal(Literal::String(name)) => Some(*name),
        _ => None,
    }
}

/// §13.2.5 PropertyName. Return a constant name or leave a key on the
/// stack. Numeric literals use the VM's Number and BigInt conversions.
pub(super) fn compile_property_key(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    key: &PropertyKey,
) -> Result<Option<u32>, CompileError> {
    if let Some(name) = constant_key(key) {
        return Ok(Some(fc.add_name_u16(prog.interner.get(name))?));
    }
    match key {
        PropertyKey::Literal(lit @ (Literal::Number(_) | Literal::BigInt(_))) => {
            compile_literal(fc, prog, lit)?;
        }
        PropertyKey::Computed(expr) => compile_expr(fc, prog, analysis, func_scopes, *expr)?,
        _ => {
            return Err(CompileError {
                kind: CompileErrorKind::Syntax,
                message: "unsupported literal property key".into(),
            })
        }
    }
    Ok(None)
}

/// Compile a literal value.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn compile_literal(
    fc: &mut FunctionCompiler,
    prog: &Program,
    lit: &Literal,
) -> Result<(), CompileError> {
    match lit {
        Literal::Number(n) => {
            // Optimize small integers.
            let ni = *n as i64;
            if (ni as f64).to_bits() == n.to_bits()
                && (i64::from(i8::MIN)..=i64::from(i8::MAX)).contains(&ni)
            {
                fc.emit_u8(Op::PushI8, ni as u8);
            } else {
                let idx = fc.add_constant(Constant::Number(*n))?;
                fc.emit_u32(Op::PushConst, idx);
            }
        }
        Literal::String(atom) => {
            let units = prog.interner.get(*atom).to_vec();
            let idx = fc.add_constant(Constant::Wtf16(units))?;
            fc.emit_u32(Op::PushConst, idx);
        }
        Literal::Boolean(true) => fc.emit(Op::PushTrue),
        Literal::Boolean(false) => fc.emit(Op::PushFalse),
        Literal::Null => fc.emit(Op::PushNull),
        Literal::BigInt(atom) => {
            let s = prog.interner.get_utf8(*atom);
            let idx = fc.add_constant(Constant::BigInt(s))?;
            fc.emit_u32(Op::PushConst, idx);
        }
        Literal::RegExp { pattern, flags } => {
            let p = prog.interner.get_utf8(*pattern);
            let f = prog.interner.get_utf8(*flags);
            let idx = fc.add_constant(Constant::RegExp {
                pattern: p,
                flags: f,
            })?;
            fc.emit_u32(Op::PushConst, idx);
        }
    }
    Ok(())
}

// Re-exports from split modules so that existing call-sites keep working.
pub(super) use super::expr_class::compile_class;
pub(super) use super::expr_function::{
    compile_arrow_function, compile_nested_function, FunctionCreation,
};
