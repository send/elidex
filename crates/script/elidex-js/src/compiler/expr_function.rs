//! Nested function and arrow function compilation.

use std::collections::{HashMap, HashSet};

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::bytecode::compiled::{Constant, FunctionName, GlobalDeclarations};
use crate::bytecode::opcode::Op;

use super::function::FunctionCompiler;
use super::legacy::Lowering;
use super::resolve::{resolve_identifier, FunctionScope, VarLocation};
use super::{check_step, CompileError, CompileErrorKind, CompileStep};
use crate::scope::{BindingKind, ScopeAnalysis, ScopeKind};
use crate::span::Span;

use super::expr::compile_expr;
use super::stmt::compile_stmt;
use super::stmt_destructure::compile_destructure_pattern;

/// Emit the formal-parameter prologue, shared by functions and arrows.
///
/// Each formal parameter occupies one positional slot (`slot == index`),
/// already filled by the caller. For each parameter, in source order:
///
/// 1. If it has a default, replace the slot with the default expression
///    when the incoming argument was `undefined` (ES2020: `undefined`
///    only, not `null`).
/// 2. If its pattern is a destructuring (non-`Identifier`) pattern, read
///    the slot and destructure it into the names the pattern declares
///    (allocated outside the `0..arity` positional region by `resolve`).
///
/// Left-to-right, default-then-destructure ordering mirrors §10.2.11
/// FunctionDeclarationInstantiation, so a later parameter's default may
/// observe an earlier parameter's already-destructured bindings.
fn compile_param_prologue(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    params: &[Param],
) -> Result<(), CompileError> {
    for (i, param) in params.iter().enumerate() {
        let slot = parameter_count(i)?;
        if let Some(default_expr) = param.default {
            fc.emit_u16(Op::GetLocal, slot);
            fc.emit(Op::PushUndefined);
            fc.emit(Op::StrictEq);
            let skip = fc.emit_jump(Op::JumpIfFalse);
            compile_expr(fc, prog, analysis, func_scopes, default_expr)?;
            fc.emit_u16(Op::SetLocal, slot);
            fc.emit(Op::Pop);
            fc.patch_jump(skip);
        }
        // Simple identifier params bind their slot directly; only
        // destructuring patterns need an unpacking prologue. `Var` kind
        // selects no `InitLocal` — param bindings carry no TDZ.
        if !param.is_simple_identifier(&prog.patterns) {
            fc.emit_u16(Op::GetLocal, slot);
            compile_destructure_pattern(
                fc,
                prog,
                analysis,
                func_scopes,
                param.pattern,
                VarKind::Var,
            )?;
        }
    }
    Ok(())
}

// ── Function entry and body ────────────────────────────────────────

/// Set the slots of `var`s and function declarations to undefined, except the
/// first `param_count` slots, which hold the arguments
/// (ECMA-262 §10.2.11 FunctionDeclarationInstantiation).
pub(super) fn initialize_var_slots(
    fc: &mut FunctionCompiler,
    func_scopes: &[FunctionScope],
    param_count: usize,
) {
    let mut slots: Vec<u16> = func_scopes[fc.func_scope_idx]
        .locals
        .values()
        .filter(|info| matches!(info.kind, BindingKind::Var | BindingKind::Function))
        .map(|info| info.slot)
        .filter(|&slot| usize::from(slot) >= param_count)
        .collect();
    // `locals` has no order of its own.
    slots.sort_unstable();
    for slot in slots {
        fc.emit(Op::PushUndefined);
        fc.emit_u16(Op::SetLocal, slot);
        fc.emit(Op::Pop);
    }
}

/// Initialize the functions declared directly in `statements`, whose scope is
/// the current one (ECMA-262 §10.2.11 step 37, §14.2.3 step 3.b).  Of several with
/// one name only the last is (§10.2.11 step 14).  Leaves the stack as it was.
///
/// At the top of a script this is the whole of GlobalDeclarationInstantiation
/// (§16.1.7), `var` and lexical names included: the function objects are made
/// first and stay on the stack, and one op checks every name before it creates
/// any.  Making them early cannot be observed: no user code runs, and a refused
/// script leaves them unreachable.
pub(super) fn instantiate_functions(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    statements: &[NodeId<Stmt>],
) -> Result<(), CompileError> {
    let declaration = |stmt_id: NodeId<Stmt>| match &prog.stmts.get(stmt_id).kind {
        StmtKind::FunctionDeclaration(func) => func.name.map(|name| (name, func)),
        _ => None,
    };
    let root = &analysis.scopes[0];
    let is_script_top = fc.current_scope_idx == 0 && root.kind == ScopeKind::Global;
    let mut declarations = GlobalDeclarations::default();
    let mut last = HashMap::new();
    for &stmt_id in statements {
        if let Some((name, _)) = declaration(stmt_id) {
            last.insert(name, stmt_id);
        }
    }
    for &stmt_id in statements {
        let Some((name, func)) = declaration(stmt_id) else {
            continue;
        };
        if last[&name] != stmt_id {
            continue;
        }
        let compiled = compile_nested_function(
            fc,
            prog,
            analysis,
            func_scopes,
            func,
            FunctionCreation::Ordinary,
        )?;
        let const_idx = fc.add_constant(Constant::Function(Box::new(compiled)))?;
        fc.emit_u32_span(Op::Closure, const_idx, prog.stmts.get(stmt_id).span);
        if is_script_top {
            declarations
                .functions
                .push(prog.interner.get(name).to_vec());
            continue;
        }
        let location = resolve_identifier(
            name,
            fc.func_scope_idx,
            fc.current_scope_idx,
            func_scopes,
            analysis,
        )?;
        let VarLocation::Local(slot) = location else {
            return Err(CompileError {
                kind: CompileErrorKind::Syntax,
                message: format!("no slot found for the function at {:?}", func.span),
            });
        };
        fc.emit_u16(Op::SetLocal, slot);
        fc.emit(Op::Pop);
    }
    if is_script_top {
        let mut seen = HashSet::new();
        for binding in &root.bindings {
            let name = binding.name;
            let text = || prog.interner.get(name).to_vec();
            match binding.kind {
                BindingKind::Var if !last.contains_key(&name) && seen.insert(name) => {
                    declarations.vars.push(text());
                }
                BindingKind::Let | BindingKind::Class => declarations.lexical.push((text(), false)),
                BindingKind::Const => declarations.lexical.push((text(), true)),
                _ => {}
            }
        }
        if !root.bindings.is_empty() {
            let table = fc.add_constant(Constant::GlobalDeclarations(Box::new(declarations)))?;
            // One op checks every name, so its span is that of the whole
            // script, from its first statement to its last.
            let span = |id: &NodeId<Stmt>| prog.stmts.get(*id).span;
            if let (Some(first), Some(last)) = (statements.first(), statements.last()) {
                let script = Span::new(span(first).start, span(last).end);
                fc.source_map.add(fc.pc(), script);
            }
            fc.emit_u32(Op::GlobalDeclarationInstantiation, table);
        }
    }
    Ok(())
}

/// Compile the body of a script or a function: its function declarations, its
/// statements, and a return at the end.
pub(super) fn compile_body(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    body: &[NodeId<Stmt>],
) -> Result<(), CompileError> {
    instantiate_functions(fc, prog, analysis, func_scopes, body)?;
    for &stmt_id in body {
        compile_stmt(fc, prog, analysis, func_scopes, stmt_id)?;
    }
    if !fc.ends_with_return() {
        fc.emit(Op::ReturnUndefined);
    }
    Ok(())
}

// ── Nested function compilation ────────────────────────────────────

pub(super) fn find_func_scope_for_span(
    analysis: &ScopeAnalysis,
    kind: ScopeKind,
    span: Span,
) -> Option<usize> {
    let root = *analysis.expression_scopes.get(&(kind, span))?;
    Some(analysis.scope_to_func[root])
}

/// The spec creation path a function object takes, which decides whether
/// MakeConstructor (ECMA-262 §10.2.5) applies to it — the compile-time
/// fact behind [`CompiledFunction::has_construct`].  Every caller of
/// [`compile_nested_function`] names its path; arrows and async arrows
/// (InstantiateArrowFunctionExpression §15.3.4,
/// InstantiateAsyncArrowFunctionExpression §15.9.4) are compiled by
/// [`compile_arrow_function`] and keep the default `false`.
///
/// [`CompiledFunction::has_construct`]: crate::bytecode::compiled::CompiledFunction::has_construct
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FunctionCreation {
    /// InstantiateOrdinaryFunctionObject (§15.2.4) /
    /// InstantiateOrdinaryFunctionExpression (§15.2.5), and their
    /// generator (§15.5.3 / §15.5.4), async generator (§15.6.3 /
    /// §15.6.4) and async (§15.8.2 / §15.8.3) siblings.  Only the
    /// ordinary ones call MakeConstructor, so the bit is set exactly
    /// when the function is neither async nor a generator.
    Ordinary,
    /// DefineMethod (§15.4.4) and MethodDefinitionEvaluation (§15.4.5):
    /// methods, getters, setters, generator / async / async generator
    /// methods — object literal and class alike.  None calls
    /// MakeConstructor.
    Method,
    /// The written class constructor: ClassDefinitionEvaluation
    /// (§15.7.14) creates it by DefineMethod at step 15.a and applies
    /// MakeConstructor at step 17.
    ClassConstructor {
        /// The class has no ClassHeritage and has an instance field, public
        /// or private, or a private instance method or accessor, so the
        /// constructor adds its instance elements before its parameter
        /// prologue.
        initializes_fields: bool,
    },
}

impl FunctionCreation {
    /// MakeConstructor applies to the created function object.
    fn has_construct(self, func: &Function) -> bool {
        match self {
            Self::Ordinary => !func.is_async && !func.is_generator,
            Self::Method => false,
            Self::ClassConstructor { .. } => true,
        }
    }
}

pub(super) fn parameter_count(len: usize) -> Result<u16, CompileError> {
    u16::try_from(len).map_err(|_| CompileError::limit("parameter count"))
}

/// ECMA-262 §15.1.5 `ExpectedArgumentCount`: the parameters before the first
/// one with a default value or the rest parameter.
fn expected_argument_count(params: &[Param]) -> Result<u16, CompileError> {
    let expected = params
        .iter()
        .take_while(|param| param.default.is_none() && !param.rest);
    parameter_count(expected.count())
}

/// Compile a nested `Function` (declaration or expression) into a `CompiledFunction`.
///
/// This is `pub(super)` so that `stmt.rs` can call it for `FunctionDeclaration`.
/// `creation` names the spec creation path and sets
/// `CompiledFunction::has_construct` (see [`FunctionCreation`]).
pub(super) fn compile_nested_function(
    parent_fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    func: &Function,
    creation: FunctionCreation,
) -> Result<crate::bytecode::compiled::CompiledFunction, CompileError> {
    check_step(CompileStep::Function)?;
    let param_count = parameter_count(func.params.len())?;
    let child_func_idx = find_func_scope_for_span(analysis, ScopeKind::Function, func.span)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("no function scope found for span {:?}", func.span),
        })?;

    let root_scope_idx = analysis.function_roots[child_func_idx];
    let is_strict = analysis.scopes[root_scope_idx].is_strict;

    let mut child_fc = FunctionCompiler::new(
        child_func_idx,
        root_scope_idx,
        is_strict,
        parent_fc.lowering,
    );
    if let Some(name) = func.name {
        child_fc.name = FunctionName::Source(prog.interner.get(name).to_vec());
    }
    child_fc.is_async = func.is_async;
    child_fc.is_generator = func.is_generator;

    initialize_var_slots(&mut child_fc, func_scopes, func.params.len());

    // Populate the `arguments` local only when actually referenced.
    // §10.2.11 FunctionDeclarationInstantiation makes the object (step 22)
    // before it binds the parameters (steps 24-28).
    if analysis.scopes[root_scope_idx].uses_arguments {
        let args_atom = prog.atoms.arguments;
        if let Some(info) = func_scopes[child_func_idx]
            .locals
            .get(&(root_scope_idx, args_atom))
        {
            if matches!(info.kind, BindingKind::Implicit) {
                // Emit: CreateArguments → SetLocal → InitLocal → Pop.
                child_fc.needs_arguments = true;
                child_fc.emit(Op::CreateArguments);
                child_fc.emit_u16(Op::SetLocal, info.slot);
                child_fc.emit_u16(Op::InitLocal, info.slot);
                child_fc.emit(Op::Pop);
            }
        }
    }

    if matches!(
        creation,
        FunctionCreation::ClassConstructor {
            initializes_fields: true
        }
    ) {
        // §10.2.2 [[Construct]] step 6.b, for a base constructor: before the
        // parameters are evaluated (step 8).  The spec also defines the fields
        // before it makes `arguments` (step 8, §10.2.11 step 22), but script
        // cannot see the order of those two.  `arguments` comes first so that no
        // frame owns the list of arguments while an initializer runs.
        child_fc.emit(Op::InitializeFields);
        child_fc.emit(Op::Pop);
    }

    // Apply parameter defaults and unpack destructuring patterns.
    compile_param_prologue(&mut child_fc, prog, analysis, func_scopes, &func.params)?;

    compile_body(&mut child_fc, prog, analysis, func_scopes, &func.body)?;

    let mut compiled = child_fc.finish(&func_scopes[child_func_idx])?;
    compiled.span = func.span;
    compiled.param_count = param_count;
    compiled.length = expected_argument_count(&func.params)?;
    compiled.has_rest_param = func.params.last().is_some_and(|p| p.rest);
    compiled.has_construct = creation.has_construct(func);
    // User-written class constructor: marks `home_class` threading
    // ([C16] ClassDefinitionEvaluation — class ctor frames get
    // `CallFrame::home_class = closure_obj_id`).  Set here with its
    // sibling `has_construct`, one site for the creation path.
    compiled.is_class_ctor = matches!(creation, FunctionCreation::ClassConstructor { .. });
    Ok(compiled)
}

/// Compile an arrow function expression into a `CompiledFunction`.
pub(super) fn compile_arrow_function(
    parent_fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    arrow: &ArrowFunction,
) -> Result<crate::bytecode::compiled::CompiledFunction, CompileError> {
    let param_count = parameter_count(arrow.params.len())?;
    let child_func_idx = find_func_scope_for_span(analysis, ScopeKind::Function, arrow.span)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("no function scope found for arrow span {:?}", arrow.span),
        })?;

    let root_scope_idx = analysis.function_roots[child_func_idx];
    let is_strict = analysis.scopes[root_scope_idx].is_strict;

    let mut child_fc = FunctionCompiler::new(
        child_func_idx,
        root_scope_idx,
        is_strict,
        parent_fc.lowering,
    );
    child_fc.is_arrow = true;
    child_fc.is_async = arrow.is_async;

    initialize_var_slots(&mut child_fc, func_scopes, arrow.params.len());

    // Apply parameter defaults and unpack destructuring patterns.
    compile_param_prologue(&mut child_fc, prog, analysis, func_scopes, &arrow.params)?;

    match &arrow.body {
        ArrowBody::Expression(expr_id) => {
            compile_expr(&mut child_fc, prog, analysis, func_scopes, *expr_id)?;
            child_fc.emit(Op::Return); // implicit return of expression value
        }
        ArrowBody::Block(stmts) => {
            compile_body(&mut child_fc, prog, analysis, func_scopes, stmts)?;
        }
    }

    let mut compiled = child_fc.finish(&func_scopes[child_func_idx])?;
    compiled.span = arrow.span;
    compiled.param_count = param_count;
    compiled.length = expected_argument_count(&arrow.params)?;
    compiled.has_rest_param = arrow.params.last().is_some_and(|p| p.rest);
    Ok(compiled)
}

/// Compile the body of a class static block as a function without parameters
/// (ECMA-262 §15.7.12 EvaluateClassStaticBlockBody).  `span` is the span of the
/// class member.
pub(super) fn compile_static_block(
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    statements: &[NodeId<Stmt>],
    span: Span,
    lowering: Lowering,
) -> Result<crate::bytecode::compiled::CompiledFunction, CompileError> {
    let child_func_idx = find_func_scope_for_span(analysis, ScopeKind::StaticBlock, span)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!("no function scope found for static block span {span:?}"),
        })?;

    let root_scope_idx = analysis.function_roots[child_func_idx];
    let is_strict = analysis.scopes[root_scope_idx].is_strict;

    let mut child_fc = FunctionCompiler::new(child_func_idx, root_scope_idx, is_strict, lowering);
    initialize_var_slots(&mut child_fc, func_scopes, 0);
    compile_body(&mut child_fc, prog, analysis, func_scopes, statements)?;
    child_fc.finish(&func_scopes[child_func_idx])
}

#[test]
fn index_width_parameter_count() {
    assert_eq!(parameter_count(65_535).unwrap(), u16::MAX);
    assert!(parameter_count(65_536).unwrap_err().is_resource_limit());
}
