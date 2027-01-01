//! AST visitor free functions for scope analysis.
//!
//! All visitor functions take `(&Program, &mut ScopeState)` separately,
//! allowing shared borrows on AST nodes while mutating scope state.

use hashbrown::HashMap;

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
// AST module exports 50+ node types used pervasively in scope analysis.
use crate::ast::*;
use crate::atom::Atom;
use crate::span::Span;

use super::{
    binding_scope, private_key, BindingKind, PrivateKind, ScopeKind, ScopePart, ScopeState,
};

/// Visit a statement for scope analysis.
#[allow(clippy::too_many_lines)]
// Single match dispatcher over token/AST variants.
pub(super) fn visit_stmt(prog: &Program, state: &mut ScopeState, stmt_id: NodeId<Stmt>) {
    if !state.enter_recursion() {
        return;
    }

    let stmt = prog.stmts.get(stmt_id);
    let span = stmt.span;

    match &stmt.kind {
        StmtKind::Error
        | StmtKind::Empty
        | StmtKind::Debugger
        | StmtKind::Break(_)
        | StmtKind::Continue(_) => {}

        StmtKind::Expression(e) | StmtKind::Throw(e) => visit_expr(prog, state, *e),
        StmtKind::Return(arg) => {
            if let Some(a) = arg {
                visit_expr(prog, state, *a);
            }
        }

        StmtKind::If {
            test,
            consequent,
            alternate,
        } => {
            visit_expr(prog, state, *test);
            visit_stmt(prog, state, *consequent);
            if let Some(alt) = alternate {
                visit_stmt(prog, state, *alt);
            }
        }

        StmtKind::While { test, body } | StmtKind::DoWhile { body, test } => {
            visit_expr(prog, state, *test);
            visit_stmt(prog, state, *body);
        }
        StmtKind::With { object, body } => {
            visit_expr(prog, state, *object);
            visit_stmt(prog, state, *body);
        }
        StmtKind::Labeled { body, .. } => visit_stmt(prog, state, *body),

        StmtKind::VariableDeclaration { kind, declarators } => {
            let binding_kind = BindingKind::from(*kind);
            for d in declarators {
                visit_pattern_binding(prog, state, d.pattern, binding_kind);
                if let Some(i) = d.init {
                    visit_expr(prog, state, i);
                }
            }
        }

        StmtKind::Block(body) => {
            state.push_stmt_scope(stmt_id, ScopePart::Body, ScopeKind::Block, span);
            for &s in body {
                visit_stmt(prog, state, s);
            }
            state.pop_scope();
        }

        StmtKind::For {
            init,
            test,
            update,
            body,
        } => {
            state.push_stmt_scope(stmt_id, ScopePart::Body, ScopeKind::Block, span);
            if let Some(init) = init {
                match init {
                    ForInit::Declaration { kind, declarators } => {
                        let bk = BindingKind::from(*kind);
                        for d in declarators {
                            visit_pattern_binding(prog, state, d.pattern, bk);
                            if let Some(i) = d.init {
                                visit_expr(prog, state, i);
                            }
                        }
                    }
                    ForInit::Expression(e) => visit_expr(prog, state, *e),
                }
            }
            if let Some(t) = test {
                visit_expr(prog, state, *t);
            }
            if let Some(u) = update {
                visit_expr(prog, state, *u);
            }
            visit_stmt(prog, state, *body);
            state.pop_scope();
        }

        StmtKind::ForIn { left, right, body }
        | StmtKind::ForOf {
            left, right, body, ..
        } => {
            state.push_stmt_scope(stmt_id, ScopePart::Body, ScopeKind::Block, span);
            match left {
                ForInOfLeft::Declaration { kind, pattern } => {
                    visit_pattern_binding(prog, state, *pattern, (*kind).into());
                }
                ForInOfLeft::Pattern(e) => visit_expr(prog, state, *e),
            }
            visit_expr(prog, state, *right);
            visit_stmt(prog, state, *body);
            state.pop_scope();
        }

        StmtKind::Switch {
            discriminant,
            cases,
        } => {
            visit_expr(prog, state, *discriminant);
            state.push_stmt_scope(stmt_id, ScopePart::Body, ScopeKind::Block, span);
            for case in cases {
                if let Some(t) = case.test {
                    visit_expr(prog, state, t);
                }
                for &s in &case.consequent {
                    visit_stmt(prog, state, s);
                }
            }
            state.pop_scope();
        }

        StmtKind::Try {
            block,
            handler,
            finalizer,
        } => {
            state.push_stmt_scope(stmt_id, ScopePart::TryBlock, ScopeKind::Block, span);
            for &s in block {
                visit_stmt(prog, state, s);
            }
            state.pop_scope();

            if let Some(h) = handler {
                state.push_stmt_scope(stmt_id, ScopePart::Catch, ScopeKind::Catch, h.span);
                if let Some(p) = h.param {
                    // ECMA-262 §14.15.2 creates every name of a pattern
                    // uninitialized, and §14.15.1 rejects a repeated name and
                    // one that the block declares again: the rules of `let`.
                    // `CatchParam` is the parameter that is one identifier.
                    let kind = match prog.patterns.get(p).kind {
                        PatternKind::Identifier(_) => BindingKind::CatchParam,
                        _ => BindingKind::Let,
                    };
                    visit_pattern_binding(prog, state, p, kind);
                }
                for &s in &h.body {
                    visit_stmt(prog, state, s);
                }
                state.pop_scope();
            }

            if let Some(f) = finalizer {
                state.push_stmt_scope(stmt_id, ScopePart::Finalizer, ScopeKind::Block, span);
                for &s in f {
                    visit_stmt(prog, state, s);
                }
                state.pop_scope();
            }
        }

        StmtKind::ImportDeclaration(decl) => {
            let scope = state.current_scope();
            for spec in &decl.specifiers {
                let (name, spec_span) = match spec {
                    ImportSpecifier::Default(n, s) | ImportSpecifier::Namespace(n, s) => (*n, *s),
                    ImportSpecifier::Named { local, span, .. } => (*local, *span),
                };
                state.add_binding(prog, scope, name, BindingKind::Import, spec_span, false);
            }
        }

        StmtKind::ExportDeclaration(decl) => {
            visit_export(prog, state, decl, span);
        }

        StmtKind::FunctionDeclaration(func) => {
            bind_and_visit_function(prog, state, func, span);
        }
        StmtKind::ClassDeclaration(class) => {
            bind_and_visit_class(prog, state, class, span);
        }
    }

    state.leave_recursion();
}

/// Visit an export declaration.
fn visit_export(prog: &Program, state: &mut ScopeState, decl: &ExportDecl, span: Span) {
    match &decl.kind {
        ExportKind::Declaration(s) => {
            register_export_declaration_names(prog, state, *s);
            visit_stmt(prog, state, *s);
        }
        ExportKind::Default(e) => {
            state.check_duplicate_export(prog, state.default_atom, span);
            bind_default_export(prog, state, BindingKind::Let, span);
            visit_expr(prog, state, *e);
        }
        ExportKind::DefaultFunction(f) => {
            state.check_duplicate_export(prog, state.default_atom, span);
            if f.name.is_none() {
                bind_default_export(prog, state, BindingKind::Function, span);
            }
            bind_and_visit_function(prog, state, f, span);
        }
        ExportKind::DefaultClass(c) => {
            state.check_duplicate_export(prog, state.default_atom, span);
            if c.name.is_none() {
                bind_default_export(prog, state, BindingKind::Class, span);
            }
            bind_and_visit_class(prog, state, c, span);
        }
        ExportKind::Named { specifiers, source } => {
            for s in specifiers {
                state.check_duplicate_export(prog, s.exported, s.span);
                if source.is_none() {
                    state.exported_locals.push((s.local, s.span));
                }
            }
        }
        ExportKind::AllFrom { .. } => {}
        ExportKind::NamespaceFrom { exported, .. } => {
            state.check_duplicate_export(prog, *exported, span);
        }
    }
}

/// Declare `*default*`, the binding of the value of an `export default` that
/// has no name of its own.  A named function or class has its name as its only
/// binding.  IsConstantDeclaration (ECMA-262 §8.2.3) is false for every form.
fn bind_default_export(prog: &Program, state: &mut ScopeState, kind: BindingKind, span: Span) {
    let scope = state.current_scope();
    state.add_binding(prog, scope, prog.atoms.default_binding, kind, span, false);
}

/// Visit an expression for scope analysis.
#[allow(clippy::too_many_lines)]
// Single match dispatcher over token/AST variants.
pub(super) fn visit_expr(prog: &Program, state: &mut ScopeState, expr_id: NodeId<Expr>) {
    if !state.enter_recursion() {
        return;
    }

    let expr = prog.exprs.get(expr_id);
    if let ExprKind::Identifier(name) = expr.kind {
        state.record_reference(name);
    }
    match &expr.kind {
        // ECMA-262 §15.7.1: ContainsArguments (§15.7.9) of a
        // ClassStaticBlockStatementList or of a field's Initializer is a
        // Syntax Error.  ContainsArguments looks into arrows but not into
        // ordinary functions or methods, which stop the walk below.
        ExprKind::Identifier(name) if *name == prog.atoms.arguments => {
            if !state.at_error_limit() {
                for &idx in state.scope_stack.iter().rev() {
                    match state.scopes[idx].kind {
                        kind @ (ScopeKind::StaticBlock | ScopeKind::FieldInitializer) => {
                            let place = if kind == ScopeKind::StaticBlock {
                                "class static blocks"
                            } else {
                                "class field initializers"
                            };
                            state.errors.push(crate::error::JsParseError {
                                kind: crate::error::JsParseErrorKind::UnexpectedToken,
                                span: expr.span,
                                message: format!("'arguments' is not allowed in {place}"),
                            });
                            break;
                        }
                        // Mark the enclosing non-arrow function scope as using `arguments`.
                        // Arrows don't have their own `arguments` — continue walking.
                        ScopeKind::Function if !state.scopes[idx].is_arrow => {
                            state.scopes[idx].uses_arguments = true;
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }

        ExprKind::Error
        | ExprKind::Identifier(_)
        | ExprKind::Literal(_)
        | ExprKind::This
        | ExprKind::Super
        | ExprKind::MetaProperty(_) => {}

        ExprKind::Unary { argument, .. }
        | ExprKind::Update { argument, .. }
        | ExprKind::Await(argument)
        | ExprKind::Spread(argument)
        | ExprKind::Paren(argument) => visit_expr(prog, state, *argument),

        ExprKind::PrivateIn { name, right } => {
            visit_private_reference(prog, state, *name, false);
            visit_expr(prog, state, *right);
        }

        ExprKind::Yield { argument, .. } => {
            if let Some(a) = argument {
                visit_expr(prog, state, *a);
            }
        }

        // The parser builds `a + b + …` without nesting, so the left operands can be deeper
        // than the recursion limit.
        ExprKind::Binary { .. } | ExprKind::Logical { .. } => {
            let mut leftmost = expr_id;
            let mut rights = Vec::new();
            while let ExprKind::Binary { left, right, .. } | ExprKind::Logical { left, right, .. } =
                &prog.exprs.get(leftmost).kind
            {
                leftmost = *left;
                rights.push(*right);
            }
            visit_expr(prog, state, leftmost);
            for right in rights.into_iter().rev() {
                visit_expr(prog, state, right);
            }
        }

        ExprKind::DynamicImport { source, options } => {
            visit_expr(prog, state, *source);
            if let Some(o) = options {
                visit_expr(prog, state, *o);
            }
        }

        ExprKind::Conditional {
            test,
            consequent,
            alternate,
        } => {
            visit_expr(prog, state, *test);
            visit_expr(prog, state, *consequent);
            visit_expr(prog, state, *alternate);
        }

        ExprKind::Assignment { left, right, .. } => {
            visit_expr(prog, state, *left);
            visit_expr(prog, state, *right);
        }

        ExprKind::Member {
            object, property, ..
        } => {
            visit_expr(prog, state, *object);
            match property {
                MemberProp::Expression(e) => visit_expr(prog, state, *e),
                MemberProp::PrivateIdentifier(name) => {
                    visit_private_reference(prog, state, *name, true);
                }
                MemberProp::Identifier(_) => {}
            }
        }

        ExprKind::Array(elems) => {
            for elem in elems.iter().flatten() {
                match elem {
                    ArrayElement::Expression(e) | ArrayElement::Spread(e) => {
                        visit_expr(prog, state, *e);
                    }
                }
            }
        }

        ExprKind::Object(props) => {
            for prop in props {
                if let PropertyKey::Computed(e) = &prop.key {
                    visit_expr(prog, state, *e);
                }
                if let Some(v) = prop.value {
                    visit_expr(prog, state, v);
                }
            }
        }

        ExprKind::Sequence(exprs) => {
            for &e in exprs {
                visit_expr(prog, state, e);
            }
        }

        ExprKind::Template(tl) => {
            for &e in &tl.expressions {
                visit_expr(prog, state, e);
            }
        }

        ExprKind::TaggedTemplate { tag, template } => {
            visit_expr(prog, state, *tag);
            for &e in &template.expressions {
                visit_expr(prog, state, e);
            }
        }

        ExprKind::OptionalChain { base, chain } => {
            visit_expr(prog, state, *base);
            for part in chain {
                match part {
                    OptionalChainPart::Member {
                        property: MemberProp::Expression(e),
                        ..
                    } => visit_expr(prog, state, *e),
                    OptionalChainPart::Call(args) => {
                        for arg in args {
                            match arg {
                                Argument::Expression(e) | Argument::Spread(e) => {
                                    visit_expr(prog, state, *e);
                                }
                            }
                        }
                    }
                    OptionalChainPart::Member {
                        property: MemberProp::PrivateIdentifier(name),
                        ..
                    } => visit_private_reference(prog, state, *name, true),
                    OptionalChainPart::Member { .. } => {}
                }
            }
        }

        ExprKind::Call { callee, arguments } | ExprKind::New { callee, arguments } => {
            visit_expr(prog, state, *callee);
            for arg in arguments {
                match arg {
                    Argument::Expression(e) | Argument::Spread(e) => {
                        visit_expr(prog, state, *e);
                    }
                }
            }
        }

        ExprKind::Function(f) => visit_function_expression(prog, state, f),
        ExprKind::Class(c) => visit_class(prog, state, c),
        ExprKind::Arrow(arrow) => {
            let body = match &arrow.body {
                ArrowBody::Block(body) => Some(body),
                ArrowBody::Expression(_) => None,
            };
            let is_strict = function_strictness(prog, state, &arrow.params, body, arrow.span);
            state.push_expression_scope(ScopeKind::Function, is_strict, arrow.span);
            let arrow_scope_idx = state.current_scope();
            state.scopes[arrow_scope_idx].is_arrow = true;
            visit_params(prog, state, &arrow.params);
            match &arrow.body {
                ArrowBody::Expression(e) => visit_expr(prog, state, *e),
                ArrowBody::Block(stmts) => {
                    for &s in stmts.iter() {
                        visit_stmt(prog, state, s);
                    }
                }
            }
            state.pop_scope();
        }
    }

    state.leave_recursion();
}

/// Bind a function declaration name in the current scope and visit its body.
fn bind_and_visit_function(prog: &Program, state: &mut ScopeState, func: &Function, span: Span) {
    if let Some(name) = func.name {
        let scope = state.current_scope();
        state.add_binding(prog, scope, name, BindingKind::Function, span, false);
    }
    visit_function(prog, state, func);
}

/// Bind a class declaration name in the current scope and visit its body.
fn bind_and_visit_class(prog: &Program, state: &mut ScopeState, class: &Class, span: Span) {
    if let Some(name) = class.name {
        let scope = state.current_scope();
        state.add_binding(prog, scope, name, BindingKind::Class, span, false);
    }
    visit_class(prog, state, class);
}

/// A function expression with a name has a scope around the function that
/// holds the name (ECMA-262 §15.2.5 InstantiateOrdinaryFunctionExpression,
/// steps 4 and 5; §15.5.4, §15.6.4 and §15.8.3 for generator, async generator
/// and async expressions), keyed by the function's span.  The function's own
/// bindings are inside it, so any of them can use the same name.
fn visit_function_expression(prog: &Program, state: &mut ScopeState, func: &Function) {
    let Some(name) = func.name else {
        visit_function(prog, state, func);
        return;
    };
    state.push_expression_scope(ScopeKind::Block, state.is_strict(), func.span);
    // CreateImmutableBinding(name, false): a write from strict code throws a
    // TypeError, as a write to a `const` does.  Core runs all code with the
    // strict store; a write from code that is not strict is
    // `#11-vm-legacy-function-name-binding-write`.
    let scope = state.current_scope();
    state.add_binding(prog, scope, name, BindingKind::Const, func.span, false);
    visit_function(prog, state, func);
    state.pop_scope();
}

/// Whether the code of a function with `params` is strict (ECMA-262 §11.2.2):
/// the code around it is, or its body has a Use Strict Directive.  `body` is
/// `None` for an arrow function with an expression body, which can have none.
///
/// The directive with parameters that are not simple is an early error, whatever
/// the code around: §15.2.1, §15.3.1, §15.4.1, §15.5.1, §15.6.1, §15.8.1 and
/// §15.9.1.
fn function_strictness(
    prog: &Program,
    state: &mut ScopeState,
    params: &[Param],
    body: Option<&CodeBody>,
    span: Span,
) -> bool {
    let directive = body.is_some_and(CodeBody::contains_use_strict);
    if directive && has_non_simple_params(prog, params) && !state.at_error_limit() {
        state.errors.push(crate::error::JsParseError {
            kind: crate::error::JsParseErrorKind::StrictModeViolation,
            span,
            message: "\"use strict\" not allowed in function with non-simple parameters".into(),
        });
    }
    state.is_strict() || directive
}

/// Visit a function's parameters and body in its own scope.  It binds no name:
/// a declaration's name belongs to the enclosing scope, an expression's to the
/// scope `visit_function_expression` makes.
fn visit_function(prog: &Program, state: &mut ScopeState, func: &Function) {
    let is_strict = function_strictness(prog, state, &func.params, Some(&func.body), func.span);

    state.push_expression_scope(ScopeKind::Function, is_strict, func.span);

    // ECMA-262 §10.2.11 FunctionDeclarationInstantiation: non-arrow functions have an implicit `arguments` binding.
    {
        let scope = state.current_scope();
        let arguments_atom = prog.interner.lookup("arguments");
        state.add_binding(
            prog,
            scope,
            arguments_atom,
            BindingKind::Implicit,
            func.span,
            false,
        );
    }

    visit_params(prog, state, &func.params);

    for &s in func.body.iter() {
        visit_stmt(prog, state, s);
    }

    state.pop_scope();
}

/// Register formal-parameter bindings for a function or arrow, in two
/// phases so the positional-slot layout matches the runtime calling
/// convention (`arg[i]` → `slot[i]`, for `i < arity`).
///
/// Phase 1 (source order) reserves one positional slot per formal
/// parameter: a simple `Identifier` param binds its slot by name; any
/// other (destructuring) pattern gets a nameless placeholder slot via
/// [`ScopeState::add_param_placeholder`]. Param-level default
/// expressions are visited here too.
///
/// Phase 2 registers the names declared *inside* destructuring patterns
/// (and visits their nested defaults). Because these are registered
/// after every positional slot, `resolve` allocates them *after* the
/// `0..arity` region — so a destructuring param's bindings never steal a
/// positional slot from a later simple param (the bug where `([a,b]) =>`
/// behaved like `(a, b) =>`).
fn visit_params(prog: &Program, state: &mut ScopeState, params: &[Param]) {
    // Phase 1: one positional slot per formal parameter.
    for param in params {
        if param.is_simple_identifier(&prog.patterns) {
            visit_pattern_binding(prog, state, param.pattern, BindingKind::Param);
        } else {
            let scope = state.current_scope();
            state.add_param_placeholder(scope, prog.patterns.get(param.pattern).span);
        }
        if let Some(d) = param.default {
            visit_expr(prog, state, d);
        }
    }
    // Phase 2: names bound by destructuring patterns (post-positional).
    for param in params {
        if !param.is_simple_identifier(&prog.patterns) {
            visit_pattern_binding(prog, state, param.pattern, BindingKind::Param);
        }
    }
    let idx = state.current_scope();
    let scope = &mut state.scopes[idx];
    if !scope.children.is_empty() {
        scope.body_bindings_start = Some(scope.bindings.len());
    }
}

fn visit_class(prog: &Program, state: &mut ScopeState, class: &Class) {
    // B26: the class scope (ECMA-262 §15.7.14 ClassDefinitionEvaluation
    // step 2, classEnv) holds the class's own name (step 3.a), which stays
    // uninitialized until step 28.a.  The ClassHeritage is evaluated with
    // classEnv as the LexicalEnvironment (step 8.a), so it resolves in this
    // scope too: a read of the name there is a TDZ read, and a closure made
    // there captures the binding.
    // B9: class bodies are always strict (ECMA-262 §15.7.1).
    state.push_expression_scope(ScopeKind::Block, true, class.span);
    if let Some(name) = class.name {
        // Step 3.a creates it with CreateImmutableBinding(classBinding, true):
        // a write to it throws a TypeError, as a `const` one does.  The outer
        // binding of a class declaration stays mutable.
        let scope = state.current_scope();
        state.add_binding(prog, scope, name, BindingKind::Const, class.span, false);
    }
    if let Some(sc) = class.super_class {
        visit_expr(prog, state, sc);
    }
    // §15.7.14 step 8.b: the heritage is evaluated with the private names
    // around the class, so its own scope comes after it.
    state.push_expression_scope(ScopeKind::ClassBody, true, class.span);
    bind_private_names(prog, state, class);
    visit_class_body(prog, state, class);
    state.pop_scope();
    state.pop_scope();
}

/// Declare the class body's private names (ECMA-262 §15.7.14 steps 5-6), one
/// binding per spelling, before any element is visited.  Methods and accessors
/// add the brand of their placement, and a getter and setter pair the binding of
/// the setter's function.
fn bind_private_names(prog: &Program, state: &mut ScopeState, class: &Class) {
    let scope = state.current_scope();
    // The setters' function names, for the pairs.
    let mut setters = HashMap::new();
    for member in &class.body {
        let Some((name, method)) = member.private_name() else {
            continue;
        };
        let is_static = match member.kind {
            ClassMemberKind::PrivateField { is_static, .. } => is_static,
            ClassMemberKind::PrivateMethod {
                is_static,
                function_name,
                kind,
                ..
            } => {
                if kind == MethodKind::Set {
                    setters.insert(name, function_name);
                }
                is_static
            }
            _ => continue,
        };
        let kind = match method {
            None => PrivateKind::Field,
            Some(MethodKind::Get) => PrivateKind::Getter,
            Some(MethodKind::Set) => PrivateKind::Setter,
            Some(MethodKind::Method | MethodKind::Constructor) => PrivateKind::Method,
        };
        let Some(&index) = state.scopes[scope].binding_index.get(&name) else {
            let binding = BindingKind::PrivateName { kind, is_static };
            state.add_binding(prog, scope, name, binding, member.span, false);
            let key = private_key(&prog.atoms, name, kind, is_static);
            if !state.scopes[scope].binding_index.contains_key(&key) {
                let brand = BindingKind::PrivateBrand;
                state.add_binding(prog, scope, key, brand, member.span, false);
            }
            continue;
        };
        // The one repetition that the parser accepts (§15.7.1): the other half
        // of an accessor, with the same `static`.
        let binding = &mut state.scopes[scope].bindings[index];
        let BindingKind::PrivateName {
            kind: first,
            is_static,
        } = binding.kind
        else {
            continue;
        };
        if !matches!(
            (first, kind),
            (PrivateKind::Getter, PrivateKind::Setter) | (PrivateKind::Setter, PrivateKind::Getter)
        ) {
            continue;
        }
        let Some(&setter) = setters.get(&name) else {
            continue;
        };
        binding.kind = BindingKind::PrivateName {
            kind: PrivateKind::Pair { setter },
            is_static,
        };
        let half = BindingKind::PrivateSetter;
        state.add_binding(prog, scope, setter, half, member.span, false);
    }
}

/// Note a use of a private name, so that the functions between it and the class
/// body capture what the use loads: the key, and for a member reference
/// (`member`) the functions of the name too.  `#x in o` loads the key only.  It
/// reports nothing: the parser has refused every undeclared name (ECMA-262
/// §15.7.7).
fn visit_private_reference(prog: &Program, state: &mut ScopeState, name: Atom, member: bool) {
    let Some(scope) = binding_scope(&state.scopes, name, state.current_scope()) else {
        return;
    };
    let declaring = &state.scopes[scope];
    let Some(&index) = declaring.binding_index.get(&name) else {
        return;
    };
    let BindingKind::PrivateName { kind, is_static } = declaring.bindings[index].kind else {
        return;
    };
    state.mark_private_captured(scope, private_key(&prog.atoms, name, kind, is_static));
    if member {
        for closure in kind.closures(name).into_iter().flatten() {
            state.mark_private_captured(scope, closure);
        }
    }
}

fn visit_class_body(prog: &Program, state: &mut ScopeState, class: &Class) {
    for member in &class.body {
        if let ClassMemberKind::Method {
            key: PropertyKey::Computed(key),
            ..
        }
        | ClassMemberKind::Property {
            key: PropertyKey::Computed(key),
            ..
        } = &member.kind
        {
            visit_expr(prog, state, *key);
        }
        match &member.kind {
            ClassMemberKind::Method { function: f, .. }
            | ClassMemberKind::PrivateMethod { function: f, .. } => {
                visit_function(prog, state, f);
            }
            ClassMemberKind::Property {
                value: Some(v),
                is_static: true,
                key,
                ..
            } => {
                let computed = matches!(key, PropertyKey::Computed(_));
                visit_field_initializer(prog, state, member.span, *v, computed, None);
            }
            ClassMemberKind::PrivateField {
                name,
                value: Some(v),
                is_static: true,
            } => visit_field_initializer(prog, state, member.span, *v, false, Some(*name)),
            ClassMemberKind::StaticBlock(stmts) => {
                // B9: class body is always strict
                state.push_expression_scope(ScopeKind::StaticBlock, true, member.span);
                for &s in stmts {
                    visit_stmt(prog, state, s);
                }
                state.pop_scope();
            }
            _ => {}
        }
    }
    visit_instance_initializers(prog, state, class);
}

/// The instance fields' initializers share one function scope, keyed by the
/// class's span: one function defines all the fields (ECMA-262 §7.3.33
/// InitializeInstanceElements step 4), so a class with a field has the scope
/// even if none has an initializer.  Its parameters are the computed keys, in
/// source order.  The function reads the name of each private field it
/// defines, with or without an initializer, although the source has no
/// reference there.
fn visit_instance_initializers(prog: &Program, state: &mut ScopeState, class: &Class) {
    let mut public = false;
    let mut private_names = Vec::new();
    let mut computed_keys = Vec::new();
    let mut values = Vec::new();
    for member in &class.body {
        match &member.kind {
            ClassMemberKind::Property {
                key,
                value,
                is_static: false,
                ..
            } => {
                public = true;
                if matches!(key, PropertyKey::Computed(_)) {
                    computed_keys.push(member.span);
                }
                values.extend(*value);
            }
            ClassMemberKind::PrivateField {
                name,
                value,
                is_static: false,
            } => {
                private_names.push(*name);
                values.extend(*value);
            }
            _ => {}
        }
    }
    if !public && private_names.is_empty() {
        return;
    }
    state.push_expression_scope(ScopeKind::FieldInitializer, true, class.span);
    let scope = state.current_scope();
    for span in computed_keys {
        state.add_param_placeholder(scope, span);
    }
    for name in private_names {
        visit_private_reference(prog, state, name, false);
    }
    for value in values {
        visit_expr(prog, state, value);
    }
    state.pop_scope();
}

/// A static field's initializer: its own function scope, keyed by the
/// member's span, whose one parameter is the computed key.  `private_name` is
/// the name of a private field, which the function reads to define it.
fn visit_field_initializer(
    prog: &Program,
    state: &mut ScopeState,
    span: Span,
    value: NodeId<Expr>,
    computed_key: bool,
    private_name: Option<Atom>,
) {
    state.push_expression_scope(ScopeKind::FieldInitializer, true, span);
    if computed_key {
        let scope = state.current_scope();
        state.add_param_placeholder(scope, span);
    }
    if let Some(name) = private_name {
        visit_private_reference(prog, state, name, false);
    }
    visit_expr(prog, state, value);
    state.pop_scope();
}

/// S4: Check if a function has non-simple parameters (destructuring, default, rest).
fn has_non_simple_params(prog: &Program, params: &[Param]) -> bool {
    params
        .iter()
        .any(|p| p.rest || p.default.is_some() || !p.is_simple_identifier(&prog.patterns))
}

/// What is left of a pattern, for [`visit_pattern_binding`].
enum PatternPart {
    Pattern(NodeId<Pattern>),
    /// A default value or a computed key.
    Expr(NodeId<Expr>),
}

/// Declare the names of a pattern and visit its expressions, in source order.
///
/// It is a loop, so it declares every name of the pattern, whatever the nesting:
/// the positions and the exports of a module's names need them all.
fn visit_pattern_binding(
    prog: &Program,
    state: &mut ScopeState,
    pat_id: NodeId<Pattern>,
    kind: BindingKind,
) {
    let mut todo = Vec::new();
    let mut next = Some(PatternPart::Pattern(pat_id));
    while let Some(part) = next {
        // The parts of a pattern are put on the stack from the last.
        let added = todo.len();
        match part {
            PatternPart::Expr(e) => visit_expr(prog, state, e),
            PatternPart::Pattern(id) => {
                let pat = prog.patterns.get(id);
                match &pat.kind {
                    PatternKind::Error => {}
                    PatternKind::Identifier(name) => {
                        if kind == BindingKind::Var {
                            state.declare_var(prog, *name, pat.span);
                        } else {
                            let scope = state.current_scope();
                            state.add_binding(prog, scope, *name, kind, pat.span, false);
                        }
                    }
                    PatternKind::Assign { left, right } => {
                        todo.push(PatternPart::Pattern(*left));
                        todo.push(PatternPart::Expr(*right));
                    }
                    PatternKind::Array { elements, rest } => {
                        for element in elements.iter().flatten() {
                            todo.push(PatternPart::Pattern(element.pattern));
                            todo.extend(element.default.map(PatternPart::Expr));
                        }
                        todo.extend(rest.map(PatternPart::Pattern));
                    }
                    PatternKind::Object { properties, rest } => {
                        for prop in properties {
                            if let PropertyKey::Computed(key) = &prop.key {
                                todo.push(PatternPart::Expr(*key));
                            }
                            todo.push(PatternPart::Pattern(prop.value));
                        }
                        todo.extend(rest.map(PatternPart::Pattern));
                    }
                }
            }
        }
        todo[added..].reverse();
        next = todo.pop();
    }
}

/// A2: Register all declared names from `export const/let/var/function/class` as exported.
fn register_export_declaration_names(
    prog: &Program,
    state: &mut ScopeState,
    stmt_id: NodeId<Stmt>,
) {
    let stmt = prog.stmts.get(stmt_id);
    match &stmt.kind {
        StmtKind::VariableDeclaration { declarators, .. } => {
            for d in declarators {
                collect_pattern_export_names(prog, state, d.pattern, stmt.span);
            }
        }
        StmtKind::FunctionDeclaration(f) => {
            if let Some(n) = f.name {
                state.check_duplicate_export(prog, n, stmt.span);
            }
        }
        StmtKind::ClassDeclaration(c) => {
            if let Some(n) = c.name {
                state.check_duplicate_export(prog, n, stmt.span);
            }
        }
        _ => {}
    }
}

/// R7: Collect binding names from a pattern and register as exports.
fn collect_pattern_export_names(
    prog: &Program,
    state: &mut ScopeState,
    pat_id: NodeId<Pattern>,
    span: Span,
) {
    let mut names = Vec::new();
    crate::parser::Parser::collect_binding_names(&prog.patterns, pat_id, &mut names);
    for name in names {
        state.check_duplicate_export(prog, name, span);
    }
}
