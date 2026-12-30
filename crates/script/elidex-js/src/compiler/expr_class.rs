//! Class compilation: class declarations and expressions.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::bytecode::compiled::{Constant, FunctionName};
use crate::bytecode::opcode::Op;

use super::function::{in_scope, FunctionCompiler};
use super::resolve::FunctionScope;
use super::{check_step, CompileError, CompileErrorKind, CompileStep};
use crate::scope::{BindingKind, PrivateKind, ScopeAnalysis, ScopeKind};
use crate::span::Span;

use super::expr::{compile_expr, compile_property_key};
use super::expr_class_field::{
    define_static_field, evaluate_field_key, set_instance_elements, Field,
};
use super::expr_function::{compile_nested_function, compile_static_block, FunctionCreation};

// ── Class compilation ──────────────────────────────────────────────

/// Class-heritage classification (ECMA-262 §15.7.14
/// ClassDefinitionEvaluation step 8).
///
/// Three syntactic forms, three runtime shapes:
/// - `None`: no `extends` clause → base class. `ctor.__proto__ =
///   %Function.prototype%` (default), `ctor.prototype.__proto__ =
///   %Object.prototype%` (default), default ctor is BASE.
/// - `Null`: `extends null` (literal). `ctor.__proto__ =
///   %Function.prototype%` (default), `ctor.prototype.__proto__ =
///   null` (§15.7.14 step 8.f). VM-defined BASE synthesis here is a
///   conformance defect (R-JS C-3). Step 18 makes the constructor
///   derived. With the original constructor parent, the default
///   constructor throws TypeError at step 14.a.4.iii because
///   %Function.prototype% is not a constructor.
/// - `Expr(super_id)`: derived class with constructor heritage.
///   `ctor.__proto__ = super`, `ctor.prototype.__proto__ =
///   super.prototype`, default ctor is DERIVED (`super(...args)`).
enum ClassHeritage {
    None,
    Null,
    Expr(NodeId<Expr>),
}

fn classify_heritage(prog: &Program, super_class: Option<NodeId<Expr>>) -> ClassHeritage {
    let Some(super_id) = super_class else {
        return ClassHeritage::None;
    };
    match &prog.exprs.get(super_id).kind {
        ExprKind::Literal(Literal::Null) => ClassHeritage::Null,
        _ => ClassHeritage::Expr(super_id),
    }
}

/// Build a synthesized default-class-constructor `CompiledFunction`
/// with the spec-required common attributes (class-ctor flag, strict
/// mode) auto-filled. Callers supply only the body bytecode + the
/// 3 shape parameters that differ between DERIVED (1 rest param) and
/// BASE (no params) (D-17b R9 G9-helper extraction — Copilot /review
/// Sug#4 close).
///
/// `is_class_ctor: true` is consumed by
/// `VmInner::push_js_call_frame` for the ECMA-262 §10.2.1 step 4
/// "class constructor invoked without `new`" TypeError guard and to
/// thread `CallFrame::home_class` for `super()` resolution (\[C16\]
/// ClassDefinitionEvaluation). The function/ctor body's implicit
/// fall-through return goes through
/// [`crate::vm::frame::FrameKind::Function`]'s `Op::ReturnUndefined`
/// arm (returns literal Undefined regardless of `is_class_ctor`).
/// ECMA-262 §15.7.14 ClassDefinitionEvaluation step 14.b creates a
/// built-in default constructor (§10.3.2 `[[Construct]]`). VM-defined
/// JS body synthesis relies on `complete_inline_frame` or `construct_synchronous`
/// to supply the object after that body returns. `is_strict: true`
/// reflects ECMA-262 §15.7 ClassBody strict-mode region.
fn synthesize_default_class_ctor(
    bytecode: Vec<u8>,
    name: FunctionName,
    span: Span,
    param_count: u16,
    local_count: u16,
    has_rest_param: bool,
) -> crate::bytecode::compiled::CompiledFunction {
    crate::bytecode::compiled::CompiledFunction {
        bytecode,
        name,
        span,
        param_count,
        local_count,
        has_rest_param,
        is_class_ctor: true,
        is_derived_ctor: false,
        // ClassDefinitionEvaluation step 14.b creates the default
        // constructor by CreateBuiltinFunction and step 17 applies
        // MakeConstructor (§10.2.5 branch 2.a).
        has_construct: true,
        is_strict: true,
        ..Default::default()
    }
}

/// Compile a class declaration or expression.
///
/// Desugars the class into existing opcodes, after the heritage and the cells of
/// the private names of its fields and of its brands:
/// 1. Compile the constructor (or create a default one) as a function →
///    `Closure`, which also makes the prototype object
/// 2. Link both to the superclass
/// 3. Define the elements in two walks (ECMA-262 §15.7.14 steps 26-32)
///
/// `named_by_key_below`: the class is an anonymous one that NamedEvaluation
/// (§8.4.5) names after the property key just below it on the stack.
///
/// Stack effect: pushes the constructor (class) value.
pub(super) fn compile_class(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    class: &Class,
    named_by_key_below: bool,
) -> Result<(), CompileError> {
    check_step(CompileStep::Class)?;
    // ECMA-262 §15.7.14 steps 1-2 and 8.a: the heritage and the elements are
    // evaluated in classEnv, the scope the analysis made with the class's span
    // (it holds the class's own name, uninitialized until step 28.a).  The
    // elements are also inside the scope of the class body, which holds the
    // private names; the heritage is not (step 8.b).
    let scope_of = |kind| {
        analysis
            .expression_scopes
            .get(&(kind, class.span))
            .copied()
            .ok_or_else(|| CompileError {
                kind: CompileErrorKind::Syntax,
                message: format!("no {kind:?} scope for the class at {:?}", class.span),
            })
    };
    let class_scope = scope_of(ScopeKind::Block)?;
    let body_scope = scope_of(ScopeKind::ClassBody)?;
    in_scope(fc, analysis, func_scopes, class_scope, |fc, func_scopes| {
        let heritage = classify_heritage(prog, class.super_class);
        let super_slot = match heritage {
            ClassHeritage::Expr(super_id) => {
                Some(compile_heritage(fc, prog, analysis, func_scopes, super_id)?)
            }
            ClassHeritage::None | ClassHeritage::Null => None,
        };
        in_scope(fc, analysis, func_scopes, body_scope, |fc, func_scopes| {
            compile_class_body(
                fc,
                prog,
                analysis,
                func_scopes,
                class,
                named_by_key_below,
                class_scope,
                &heritage,
                super_slot,
            )
        })
    })
}

/// Evaluate a ClassHeritage expression into a hidden local and check that it
/// can be a heritage.  Leaves nothing on the stack.
fn compile_heritage(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    super_id: NodeId<Expr>,
) -> Result<u16, CompileError> {
    // ECMA-262 §15.7.14 ClassDefinitionEvaluation step 8.c: the ClassHeritage
    // expression is evaluated **exactly once**.  Stash the super value in a
    // temp local so both prototype splices read from it instead of
    // re-emitting (and re-evaluating) the expression.
    let super_slot = func_scopes[fc.func_scope_idx].reserve_slot()?;
    compile_expr(fc, prog, analysis, func_scopes, super_id)?; // [super]

    // `Op::SetLocal` is peek-then-store (stack effect `[value -- value]`).
    fc.emit_u16(Op::SetLocal, super_slot); //                    [super]

    // Step 8: the heritage value must be either `null` (step 8.f) or a
    // constructor (step 8.g throws).  Non-constructable callables (Symbol /
    // BigInt / arrow fn) throw TypeError at class-definition time — NOT later
    // at super() dispatch.  `Op::AssertConstructor` pops the duplicate left by
    // `SetLocal`, so the splice reads the validated value via `GetLocal`.
    fc.emit(Op::AssertConstructor); //                            []
    Ok(super_slot)
}

/// Make the name cell of each private field and each brand of the current
/// scope, the class body's, and store it in its binding (ECMA-262 §15.7.14
/// steps 4-6).  The functions of methods and accessors are stored when their
/// elements are evaluated.  Stack: `[]`.
fn emit_private_names(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &[FunctionScope],
) -> Result<(), CompileError> {
    let scope = fc.current_scope_idx;
    for binding in &analysis.scopes[scope].bindings {
        let cell = matches!(
            binding.kind,
            BindingKind::PrivateName {
                kind: PrivateKind::Field,
                ..
            } | BindingKind::PrivateBrand
        );
        if !cell {
            continue;
        }
        if let Some(info) = func_scopes[fc.func_scope_idx]
            .locals
            .get(&(scope, binding.name))
        {
            let slot = info.slot;
            let idx = fc.add_name_u16(prog.interner.get(binding.name))?;
            fc.emit_u32(Op::NewPrivateName, idx); //      [name]
            fc.emit_u16(Op::SetLocal, slot);
            fc.emit_u16(Op::InitLocal, slot);
            fc.emit(Op::Pop); //                          []
        }
    }
    Ok(())
}

/// Make the function of the private method or accessor half `function` and
/// store it in its binding: it touches neither the class nor its prototype
/// (ECMA-262 §15.7.14 step 26).  `[ -- ]`
#[allow(clippy::too_many_arguments)]
fn define_private_method(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    name: Atom,
    function_name: Atom,
    kind: MethodKind,
    function: &Function,
) -> Result<(), CompileError> {
    let scope = fc.current_scope_idx;
    let declared = &analysis.scopes[scope];
    let pair = declared.binding_index.get(&name).is_some_and(|&index| {
        matches!(
            declared.bindings[index].kind,
            BindingKind::PrivateName {
                kind: PrivateKind::Pair { .. },
                ..
            }
        )
    });
    // The setter of a pair has a binding of its own, named as its function.
    let binding = if pair && kind == MethodKind::Set {
        function_name
    } else {
        name
    };
    let slot = func_scopes[fc.func_scope_idx]
        .locals
        .get(&(scope, binding))
        .map(|info| info.slot)
        .ok_or_else(|| CompileError {
            kind: CompileErrorKind::Syntax,
            message: format!(
                "private name {} has no binding",
                prog.interner.get_utf8(name)
            ),
        })?;
    let mut child = compile_nested_function(
        fc,
        prog,
        analysis,
        func_scopes,
        function,
        FunctionCreation::Method,
    )?;
    child.name = FunctionName::Source(prog.interner.get(function_name).to_vec());
    let idx = fc.add_constant(Constant::Function(Box::new(child)))?;
    fc.emit_u32(Op::Closure, idx); //                      [function]
    fc.emit_u16(Op::SetLocal, slot);
    fc.emit_u16(Op::InitLocal, slot);
    fc.emit(Op::Pop); //                                   []
    Ok(())
}

/// `[ -- brand]`: load `brand` of the class body scope, the current one.
/// `false`, and nothing is emitted, if the class has no method or accessor of
/// that placement.
fn load_brand(fc: &mut FunctionCompiler, func_scopes: &[FunctionScope], brand: Atom) -> bool {
    let Some(slot) = func_scopes[fc.func_scope_idx]
        .locals
        .get(&(fc.current_scope_idx, brand))
        .map(|info| info.slot)
    else {
        return false;
    };
    fc.emit_u16(Op::GetLocal, slot);
    true
}

/// The rest of `compile_class`, in the scope of the class body.  `super_slot`
/// is the local that holds the value of a heritage expression.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn compile_class_body(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    class: &Class,
    named_by_key_below: bool,
    class_scope: usize,
    heritage: &ClassHeritage,
    super_slot: Option<u16>,
) -> Result<(), CompileError> {
    // Before any closure of the class: each captures the names and brands it
    // uses.
    emit_private_names(fc, prog, analysis, func_scopes)?;

    // 1. Find and compile the constructor method, or create a default one.
    let constructor = class.body.iter().find(|m| {
        matches!(
            m.kind,
            ClassMemberKind::Method {
                kind: MethodKind::Constructor,
                ..
            }
        )
    });

    // §15.7.14 steps 14.b and 15.d: the constructor, written or default, has
    // the class's name.
    let class_name = class.name.map_or_else(FunctionName::default, |name| {
        FunctionName::Source(prog.interner.get(name).to_vec())
    });

    // §10.2.2 [[Construct]] step 6.b, for a base constructor.  A derived one
    // (`extends null` included, §15.7.14 step 18) defines the fields after
    // `super()`.
    let initializes_fields = matches!(heritage, ClassHeritage::None)
        && class.body.iter().any(|member| {
            matches!(
                member.kind,
                ClassMemberKind::Property {
                    is_static: false,
                    ..
                } | ClassMemberKind::PrivateField {
                    is_static: false,
                    ..
                } | ClassMemberKind::PrivateMethod {
                    is_static: false,
                    ..
                }
            )
        });
    if let Some(ctor_member) = constructor {
        if let ClassMemberKind::Method { function, .. } = &ctor_member.kind {
            let mut child = compile_nested_function(
                fc,
                prog,
                analysis,
                func_scopes,
                function,
                FunctionCreation::ClassConstructor { initializes_fields },
            )?;
            child.is_derived_ctor = class.super_class.is_some();
            child.name = class_name;
            // §15.7.14 step 16: a written constructor's text is the class's.
            child.span = class.span;
            let idx = fc.add_constant(Constant::Function(Box::new(child)))?;
            fc.emit_u32(Op::Closure, idx);
        }
    } else if super_slot.is_some() {
        // Default DERIVED constructor synthesis ([C16] §15.7.14
        // default-constructor branch when ClassHeritage is present):
        // modeled on `constructor(...args) { super(...args); }`.
        // Emitted as direct bytecode (no AST round-trip) so we don't
        // duplicate the parser's NodeId arena. Rest-param packing at
        // frame entry (Stage 0) materializes the `args` array in
        // slot 0; SuperCallSpread consumes it and propagates the
        // outer NewTarget via the dispatch-class core. Trailing
        // `Pop; ReturnUndefined`: discard the super-call return value
        // and yield literal Undefined. §15.7.14 steps 14.a.4.iv and
        // 14.a.6–7 initialize and return the object from Construct.
        // Both dispatch paths read the receiver installed by super().
        let bytecode = vec![
            Op::GetLocal as u8,
            0,
            0, // u16 LE slot 0
            Op::SuperCallSpread as u8,
            Op::InitializeFields as u8, // §15.7.14 step 14.a.6
            Op::Pop as u8,
            Op::Pop as u8,
            Op::ReturnUndefined as u8,
        ];
        let mut default_derived_ctor = synthesize_default_class_ctor(
            bytecode, class_name, class.span, /* param_count */ 1, // (...args)
            /* local_count */ 1, // slot 0 for args
            /* has_rest_param */ true,
        );
        default_derived_ctor.is_derived_ctor = true;
        let idx = fc.add_constant(Constant::Function(Box::new(default_derived_ctor)))?;
        fc.emit_u32(Op::Closure, idx);
    } else {
        // VM-defined BASE synthesis: empty body, then receiver substitution
        // for Undefined. Only absent ClassHeritage takes the base path
        // in §15.7.14 steps 14.a.5.ii and 14.a.6–7. Including literal
        // `extends null` here is a conformance defect (R-JS C-3).
        // Step 18 requires derived, so with the original parent the
        // default constructor must throw TypeError (14.a.4.iii).
        let mut bytecode = Vec::new();
        if initializes_fields {
            // Step 14.a.6.
            bytecode.extend([Op::InitializeFields as u8, Op::Pop as u8]);
        }
        bytecode.push(Op::ReturnUndefined as u8);
        let default_ctor = synthesize_default_class_ctor(
            bytecode, class_name, class.span, /* param_count */ 0, /* local_count */ 0,
            /* has_rest_param */ false,
        );
        let idx = fc.add_constant(Constant::Function(Box::new(default_ctor)))?;
        fc.emit_u32(Op::Closure, idx);
    }
    // Stack: [constructor]
    if named_by_key_below {
        // §15.7.14 step 14.b (CreateBuiltinFunction with className) or 15.d
        // (SetFunctionName): the constructor is named when it is created,
        // before any element is evaluated, so a static element sees the name
        // and can replace or delete it.
        fc.emit(Op::SetFunctionName);
    }

    // 2. Super-class chain setup ([C16] ClassDefinitionEvaluation —
    // `constructorParent` = super_class for derived classes (so
    // `MyEl.__proto__ === HTMLElement` & static-method inheritance
    // works) + `protoParent` = `super_class.prototype` (so
    // `MyEl.prototype.__proto__ === HTMLElement.prototype` & instance
    // method inheritance works).
    match heritage {
        // No clause: the default chain, from %Object.prototype%.  An
        // expression is spliced below, from its local.
        ClassHeritage::None | ClassHeritage::Expr(_) => {}
        ClassHeritage::Null => {
            // `extends null` (ECMA-262 §15.7.14 ClassDefinitionEvaluation
            // step 8.f): protoParent = null (8.f.i), ctorParent =
            // %Function.prototype% (8.f.ii). The
            // closure's `[[Prototype]]` already defaults to
            // %Function.prototype%, so we only splice
            // `ctor.prototype.[[Prototype]] = null`. A user-written
            // `super()` then resolves to %Function.prototype% via
            // GetSuperConstructor, and SuperCall evaluation (ECMA-262
            // §13.3.7.1) step 5 throws TypeError because
            // IsConstructor(%Function.prototype%) is false — before
            // Construct (step 6); spec-mandated.
            fc.emit(Op::Dup); //                          [ctor ctor]
            let proto_name = fc.add_name("prototype")?;
            let ic1 = fc.alloc_ic_slot()?;
            fc.emit_u32_u32(Op::GetProp, proto_name, ic1); // [ctor ctor.prototype]
            fc.emit(Op::PushNull); //                     [ctor ctor.prototype null]
            fc.emit(Op::SetPrototype); //                 [ctor ctor.prototype]
            fc.emit(Op::Pop); //                          [ctor]
        }
    }
    if let Some(super_slot) = super_slot {
        // Runtime null-branch: if heritage evaluated to null, take
        // the same path as `ClassHeritage::Null` (protoParent =
        // null, constructorParent defaults to %Function.prototype%).
        // JumpIfNullish leaves the value on the stack so each
        // branch independently discards it (D-17b R20 G20-1).
        fc.emit_u16(Op::GetLocal, super_slot); //                     [ctor super]
        let null_branch = fc.emit_jump(Op::JumpIfNullish); //         [ctor super]

        // Non-null branch: super is a constructor.
        fc.emit(Op::Pop); //                          [ctor]
                          // First splice: ctor.prototype.__proto__ = super.prototype.
        fc.emit(Op::Dup); //                          [ctor ctor]
        let proto_name = fc.add_name("prototype")?;
        let ic1 = fc.alloc_ic_slot()?;
        fc.emit_u32_u32(Op::GetProp, proto_name, ic1); // [ctor ctor.prototype]
        fc.emit_u16(Op::GetLocal, super_slot); //       [ctor ctor.prototype super]
        let proto_name2 = fc.add_name("prototype")?;
        let ic2 = fc.alloc_ic_slot()?;
        fc.emit_u32_u32(Op::GetProp, proto_name2, ic2); // [ctor ctor.prototype super.prototype]
        fc.emit(Op::SetPrototype); //                 [ctor ctor.prototype]
        fc.emit(Op::Pop); //                          [ctor]

        // Second splice: ctor.__proto__ = super.
        fc.emit(Op::Dup); //                          [ctor ctor]
        fc.emit_u16(Op::GetLocal, super_slot); //       [ctor ctor super]
        fc.emit(Op::SetPrototype); //                 [ctor ctor]
        fc.emit(Op::Pop); //                          [ctor]

        let end_jump = fc.emit_jump(Op::Jump);

        // Null branch (jump target from JumpIfNullish).
        fc.patch_jump(null_branch);
        fc.emit(Op::Pop); //                          [ctor]  (drop super=null)
                          // ctor.prototype.[[Prototype]] = null; ctor.__proto__
                          // defaults to %Function.prototype% so no second splice.
        fc.emit(Op::Dup); //                          [ctor ctor]
        let proto_name3 = fc.add_name("prototype")?;
        let ic3 = fc.alloc_ic_slot()?;
        fc.emit_u32_u32(Op::GetProp, proto_name3, ic3); // [ctor ctor.prototype]
        fc.emit(Op::PushNull); //                     [ctor ctor.prototype null]
        fc.emit(Op::SetPrototype); //                 [ctor ctor.prototype]
        fc.emit(Op::Pop); //                          [ctor]

        fc.patch_jump(end_jump);
    }

    // 3. First walk, in source order (§15.7.14 step 26): define the methods
    // and accessors, and evaluate the fields' computed keys
    // (ClassElementEvaluation, §15.7.13), which wait in hidden locals.
    let mut key_slots: Vec<Option<u16>> = Vec::with_capacity(class.body.len());
    for member in &class.body {
        let key_slot = match &member.kind {
            // Nothing to define in this walk: the constructor was made in
            // step 1, and private fields and static blocks wait for the second.
            ClassMemberKind::Method {
                kind: MethodKind::Constructor,
                ..
            }
            | ClassMemberKind::PrivateField { .. }
            | ClassMemberKind::StaticBlock(_)
            | ClassMemberKind::Empty => None,
            ClassMemberKind::PrivateMethod {
                name,
                function_name,
                function,
                kind,
                ..
            } => {
                define_private_method(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    *name,
                    *function_name,
                    *kind,
                    function,
                )?;
                None
            }
            ClassMemberKind::Method {
                key,
                function,
                kind,
                is_static,
                ..
            } => {
                let child = compile_nested_function(
                    fc,
                    prog,
                    analysis,
                    func_scopes,
                    function,
                    FunctionCreation::Method,
                )?;
                let const_idx = fc.add_constant(Constant::Function(Box::new(child)))?;

                if *is_static {
                    // Static method: define on the constructor itself.
                    // Stack: [ctor]
                    fc.emit(Op::Dup); // [ctor ctor]
                    emit_class_method_define(
                        fc,
                        prog,
                        analysis,
                        func_scopes,
                        key,
                        *kind,
                        const_idx,
                    )?;
                    // After: [ctor target]
                    fc.emit(Op::Pop); // [ctor]
                } else {
                    // Prototype method: define on constructor.prototype.
                    // Stack: [ctor]
                    fc.emit(Op::Dup); // [ctor ctor]
                    let proto_name = fc.add_name("prototype")?;
                    {
                        let ic = fc.alloc_ic_slot()?;
                        fc.emit_u32_u32(Op::GetProp, proto_name, ic);
                    } // [ctor proto]
                    emit_class_method_define(
                        fc,
                        prog,
                        analysis,
                        func_scopes,
                        key,
                        *kind,
                        const_idx,
                    )?;
                    // After: [ctor proto]
                    fc.emit(Op::Pop); // [ctor]
                }
                None
            }
            ClassMemberKind::Property { key, .. } => {
                evaluate_field_key(fc, prog, analysis, func_scopes, key)?
            }
        };
        key_slots.push(key_slot);
    }

    // Stack: [constructor]. This is the class value.

    // §15.7.14 step 28: initialize the class's own name binding, after every
    // element is defined (a computed key reading the name throws) and before
    // any static element runs (one reading the name sees the class).
    if let Some(name) = class.name {
        if let Some(info) = func_scopes[fc.func_scope_idx]
            .locals
            .get(&(class_scope, name))
        {
            let slot = info.slot;
            fc.emit(Op::Dup); // keep class on stack
            fc.emit_u16(Op::InitLocal, slot);
            fc.emit_u16(Op::SetLocal, slot);
            fc.emit(Op::Pop); // pop the dup
        }
    }

    // §15.7.14 steps 29 and 30: record the brand of the instance methods and
    // the instance fields before any static element runs (one can construct an
    // instance).
    if load_brand(fc, func_scopes, prog.atoms.instance_brand) {
        fc.emit(Op::SetInstanceBrand); //                  [ctor]
    }
    set_instance_elements(fc, prog, analysis, func_scopes, class, &key_slots)?;

    // Step 31: the class gets its static methods and accessors before any
    // static element runs.
    if load_brand(fc, func_scopes, prog.atoms.static_brand) {
        fc.emit(Op::AddPrivateBrand); //                   [ctor]
    }

    // 4. Second walk, in source order (§15.7.14 step 32): the static fields
    // and static blocks, each with the class as `this`.
    for (member, key_slot) in class.body.iter().zip(key_slots) {
        match &member.kind {
            ClassMemberKind::Property {
                key,
                value,
                is_static: true,
                ..
            } => {
                let field = Field::Public { key, key_slot };
                define_static_field(fc, prog, analysis, func_scopes, field, *value, member.span)?;
            }
            ClassMemberKind::PrivateField {
                name,
                value,
                is_static: true,
            } => {
                let field = Field::Private(*name);
                define_static_field(fc, prog, analysis, func_scopes, field, *value, member.span)?;
            }
            ClassMemberKind::StaticBlock(stmts) => {
                // Static blocks execute as strict, with `this` bound to the class.
                // Compile as a separate function scope (IIFE) for correct
                // var-hoisting and scope isolation, then immediately call
                // with the constructor as `this`.
                // Stack: [ctor]
                fc.emit(Op::Dup); // [ctor ctor] — keep ctor, use copy as this

                let child = compile_static_block(
                    prog,
                    analysis,
                    func_scopes,
                    stmts,
                    member.span,
                    fc.lowering,
                )?;
                let const_idx = fc.add_constant(Constant::Function(Box::new(child)))?;
                fc.emit_u32(Op::Closure, const_idx); // [ctor ctor closure]
                {
                    let call_ic = fc.alloc_call_ic_slot()?;
                    fc.emit_u8_u32(Op::CallMethod, 0, call_ic);
                } // [ctor result] — this=ctor
                fc.emit(Op::Pop); // [ctor] — discard result
            }
            _ => {}
        }
    }

    Ok(())
}

/// Emit a method definition on a target object (class prototype or constructor).
///
/// Stack on entry: `[target]`. Stack on exit: `[target]`.
/// Handles both computed and static keys, and getter/setter kinds.
fn emit_class_method_define(
    fc: &mut FunctionCompiler,
    prog: &Program,
    analysis: &ScopeAnalysis,
    func_scopes: &mut [FunctionScope],
    key: &PropertyKey,
    kind: MethodKind,
    closure_const_idx: u32,
) -> Result<(), CompileError> {
    let name = compile_property_key(fc, prog, analysis, func_scopes, key)?;
    fc.emit_u32(Op::Closure, closure_const_idx);
    // §15.7.13 ClassElementEvaluation passes enumerable=false.
    if let Some(idx) = name {
        let op = match kind {
            MethodKind::Get => Op::DefineGetter,
            MethodKind::Set => Op::DefineSetter,
            _ => Op::DefineMethod,
        };
        fc.emit_u32_u8(op, idx, 0);
    } else {
        match kind {
            MethodKind::Get => fc.emit_u8(Op::DefineComputedGetter, 0),
            MethodKind::Set => fc.emit_u8(Op::DefineComputedSetter, 0),
            _ => fc.emit(Op::DefineComputedMethod),
        }
    }
    Ok(())
}
