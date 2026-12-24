//! Post-parse scope analysis.
//!
//! Walks the AST to build a scope tree with bindings. Detects:
//! - `var` hoisting to function/global scope
//! - `let`/`const`/`class` block scoping
//! - Function declaration hoisting
//! - Strict mode detection (`"use strict"` directive, modules always strict)
//! - Duplicate `let`/`const` declarations

mod visitor;

use hashbrown::{HashMap, HashSet};

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
// AST module exports 50+ node types used pervasively in scope analysis.
use crate::ast::*;
use crate::atom::Atom;
use crate::error::{JsParseError, JsParseErrorKind, MAX_ERRORS, MAX_NESTING_DEPTH};
use crate::span::Span;

/// Result of scope analysis.
#[derive(Debug)]
pub struct ScopeAnalysis {
    /// Function numbers follow traversal order, starting with the script or module.
    pub(crate) scope_to_func: Vec<usize>,
    pub(crate) function_roots: Vec<usize>,
    /// Only functions, arrows, static blocks and classes. Statement scopes
    /// that share spans continue to use the statement and part below.
    pub(crate) expression_scopes: HashMap<(ScopeKind, Span), usize>,
    pub scopes: Vec<Scope>,
    pub errors: Vec<JsParseError>,
    /// The scopes a statement makes, as indices into `scopes`.  A `try` makes
    /// several with one span, so neither span nor order tells them apart.
    pub stmt_scopes: HashMap<(NodeId<Stmt>, ScopePart), usize>,
}

/// Which of a statement's scopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopePart {
    /// The only scope of a block, a `for` statement or a `switch`.
    Body,
    TryBlock,
    Catch,
    Finalizer,
}

/// A single scope in the scope tree.
#[derive(Debug)]
pub struct Scope {
    pub kind: ScopeKind,
    pub bindings: Vec<Binding>,
    /// O(1) lookup: binding name → index of first binding in `bindings` Vec.
    pub binding_index: HashMap<Atom, usize>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub is_strict: bool,
    pub span: Span,
    /// Whether this is an arrow function scope (arrows don't have own `arguments`).
    pub is_arrow: bool,
    /// Whether the `arguments` identifier is referenced in this function scope.
    pub uses_arguments: bool,
    /// Where the body's bindings start in `bindings`, if the function's
    /// parameter list holds a nested scope (so a closure made there can
    /// outlive the list).  `None` otherwise.
    pub body_bindings_start: Option<usize>,
    /// The names of the `var`s declared inside this scope whose var scope is
    /// farther out: the part of its VarDeclaredNames that a lexical name of
    /// this scope may not repeat ([`ScopeState::declare_var`]).
    var_names_through: HashSet<Atom>,
}

impl Scope {
    /// Whether a closure of another function may capture the binding of
    /// `name` that this scope declares.  Only a slot with such a binding can
    /// have a cell to close.
    #[must_use]
    pub fn is_captured(&self, name: Atom) -> bool {
        self.binding_index
            .get(&name)
            .is_some_and(|&i| self.bindings[i].captured)
    }

    /// Whether `name` stands for two bindings that share one local slot: one
    /// that a closure in the parameter list sees, and a `var` or a function
    /// of the body.  ECMA-262 §10.2.11 step 30 gives the body its own
    /// environment when there are parameter expressions; until the analysis
    /// does too (`#11-vm-parameter-environment-instantiation`), the slot's
    /// closures can't be taken to see one binding.
    #[must_use]
    pub fn body_redeclares(&self, name: Atom) -> bool {
        let Some(start) = self.body_bindings_start else {
            return false;
        };
        self.binding_index.get(&name).is_some_and(|&i| i < start)
            && self.bindings[start..].iter().any(|b| b.name == name)
    }
}

/// Kind of scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScopeKind {
    Global,
    Function,
    Block,
    Catch,
    Module,
    /// ES2022 static initialization block — acts as var hoisting boundary.
    StaticBlock,
    /// A class field's initializer, the body of its own method (ECMA-262
    /// §15.7.10 ClassFieldDefinitionEvaluation steps 2.e-2.f) — a function and
    /// `var` boundary.  A static field has one per member (keyed by the
    /// member's span), the instance fields one per class (keyed by the class's
    /// span).  The computed keys are the function's parameters.
    FieldInitializer,
}

impl ScopeKind {
    /// Whether this scope kind is a var hoisting boundary (function, global,
    /// module, static block, field initializer).
    #[must_use]
    pub fn is_var_boundary(self) -> bool {
        matches!(
            self,
            Self::Function
                | Self::Global
                | Self::Module
                | Self::StaticBlock
                | Self::FieldInitializer
        )
    }
}

/// A binding declaration.
#[derive(Debug, Clone)]
pub struct Binding {
    pub name: Atom,
    pub kind: BindingKind,
    pub span: Span,
    pub is_hoisted: bool,
    /// Set on the first binding of its name in the scope, the one
    /// `binding_index` names.  Read through [`Scope::is_captured`].
    pub(crate) captured: bool,
}

impl Binding {
    /// Whether this is the nameless positional slot of a destructuring
    /// parameter (see [`ScopeState::add_param_placeholder`]): a
    /// [`BindingKind::Param`] with no name. The empty atom is never a valid
    /// identifier, so this uniquely marks a placeholder — `resolve`
    /// reserves an unnamed slot for it rather than a named local.
    #[must_use]
    pub(crate) fn is_param_placeholder(&self) -> bool {
        self.kind == BindingKind::Param && self.name == Atom::EMPTY
    }
}

/// What kind of declaration created this binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingKind {
    Var,
    Let,
    Const,
    Function,
    Param,
    CatchParam,
    Class,
    Import,
    /// A1: Implicit binding (e.g., `arguments` in non-arrow functions).
    /// Not subject to strict-mode `eval`/`arguments` restriction.
    Implicit,
}

impl From<VarKind> for BindingKind {
    fn from(kind: VarKind) -> Self {
        match kind {
            VarKind::Var => Self::Var,
            VarKind::Let => Self::Let,
            VarKind::Const => Self::Const,
        }
    }
}

impl ScopeAnalysis {
    /// The scope holding the binding that `name` refers to from `scope`: the
    /// nearest one, outward, that declares it (GetIdentifierReference,
    /// ECMA-262 §9.1.2.1).  `None` if no scope does.
    pub(crate) fn binding_scope(&self, name: Atom, scope: usize) -> Option<usize> {
        std::iter::successors(Some(scope), |&idx| self.scopes[idx].parent)
            .find(|&idx| self.scopes[idx].binding_index.contains_key(&name))
    }

    /// Whether the binding of `name` that `scope` declares is a property of the
    /// global object: a `var` or function declaration at the top of a script
    /// (ECMA-262 §16.1.7 GlobalDeclarationInstantiation steps 16-17).  Such a
    /// binding has no local slot, and nothing captures it.
    pub(crate) fn is_global_object_binding(&self, scope: usize, name: Atom) -> bool {
        let scope = &self.scopes[scope];
        scope.kind == ScopeKind::Global
            && scope.binding_index.get(&name).is_some_and(|&i| {
                matches!(
                    scope.bindings[i].kind,
                    BindingKind::Var | BindingKind::Function
                )
            })
    }

    /// Mark the bindings that the references of functions nested in the one
    /// that declares them name.
    fn mark_captured(&mut self, references: HashSet<(usize, Atom)>) {
        for (from, name) in references {
            let Some(found) = self.binding_scope(name, from) else {
                continue;
            };
            if self.scope_to_func[found] != self.scope_to_func[from]
                && !self.is_global_object_binding(found, name)
            {
                let scope = &mut self.scopes[found];
                scope.bindings[scope.binding_index[&name]].captured = true;
            }
        }
    }

    /// For each scope with a part that the walk did not visit, mark every
    /// binding that part can see in other functions, as if it named them all.
    /// Returns how many scopes this looked at.
    ///
    /// This is temporary: the walk stops at `MAX_NESTING_DEPTH`, which a long
    /// member or call chain of a valid program reaches.  It goes, with
    /// `ScopeState::unseen`, when `#11-vm-frontend-left-spine-iterative` lets
    /// the walk reach every node.
    pub(crate) fn mark_unseen(&mut self, unseen: impl IntoIterator<Item = usize>) -> usize {
        // A scope done once has all its ancestors done too.
        let mut done = HashSet::new();
        let mut looked_at = 0;
        for scope in unseen {
            let root = self.function_roots[self.scope_to_func[scope]];
            let mut current = self.scopes[root].parent;
            while let Some(idx) = current {
                looked_at += 1;
                if !done.insert(idx) {
                    break;
                }
                let outer = &mut self.scopes[idx];
                for &binding in outer.binding_index.values() {
                    outer.bindings[binding].captured = true;
                }
                current = outer.parent;
            }
        }
        looked_at
    }
}

/// Analyze scopes of a parsed program.
pub(crate) fn analyze(program: &Program) -> ScopeAnalysis {
    let mut state = ScopeState::new(program);

    let root_kind = match program.kind {
        ProgramKind::Module => ScopeKind::Module,
        ProgramKind::Script => ScopeKind::Global,
    };
    // §10.2.1: all code is strict.  `has_use_strict` is still invoked on
    // nested function bodies so `"use strict"` parses and triggers
    // §14.1.2 non-simple-parameter validation.
    state.push_scope(root_kind, true, Span::new(0, u32::MAX));

    for &stmt_id in &program.body {
        visitor::visit_stmt(program, &mut state, stmt_id);
    }

    state.pop_scope();

    let mut analysis = ScopeAnalysis {
        scope_to_func: state.scope_to_func,
        function_roots: state.function_roots,
        expression_scopes: state.expression_scopes,
        scopes: state.scopes,
        errors: state.errors,
        stmt_scopes: state.stmt_scopes,
    };
    // Names are resolved only now, when every declaration is in place.
    analysis.mark_captured(state.references);
    analysis.mark_unseen(state.unseen);
    analysis
}

/// Mutable state for scope analysis, separated from the read-only `Program`
/// so that visitor functions can hold shared borrows on the AST while mutating state.
pub(super) struct ScopeState {
    scope_to_func: Vec<usize>,
    function_roots: Vec<usize>,
    expression_scopes: HashMap<(ScopeKind, Span), usize>,
    pub(super) scopes: Vec<Scope>,
    pub(super) scope_stack: Vec<usize>,
    pub(super) errors: Vec<JsParseError>,
    stmt_scopes: HashMap<(NodeId<Stmt>, ScopePart), usize>,
    /// The identifier references made in nested functions, as (scope, name).
    references: HashSet<(usize, Atom)>,
    /// The scopes with a part below the recursion limit.  Temporary: see
    /// [`ScopeAnalysis::mark_unseen`].
    unseen: HashSet<usize>,
    pub(super) depth: u32,
    /// B8: track exported names for duplicate detection across export statements.
    pub(super) exported_names: HashSet<Atom>,
    /// Pre-looked-up atom for the "default" export name.
    pub(super) default_atom: Atom,
}

impl ScopeState {
    fn new(program: &Program) -> Self {
        Self {
            scope_to_func: Vec::new(),
            function_roots: Vec::new(),
            expression_scopes: HashMap::new(),
            scopes: Vec::new(),
            scope_stack: Vec::new(),
            errors: Vec::new(),
            stmt_scopes: HashMap::new(),
            references: HashSet::new(),
            unseen: HashSet::new(),
            depth: 0,
            exported_names: HashSet::new(),
            default_atom: program.atoms.default,
        }
    }

    /// M7: Check if error limit has been reached.
    pub(super) fn at_error_limit(&self) -> bool {
        self.errors.len() >= MAX_ERRORS
    }

    pub(super) fn current_scope(&self) -> usize {
        // S3: fallback to global scope (index 0) if stack is empty due to error recovery
        self.scope_stack.last().copied().unwrap_or(0)
    }

    fn push_expression_scope(&mut self, kind: ScopeKind, is_strict: bool, span: Span) {
        let index = self.push_scope(kind, is_strict, span);
        self.expression_scopes.entry((kind, span)).or_insert(index);
    }

    fn push_scope(&mut self, kind: ScopeKind, is_strict: bool, span: Span) -> usize {
        let idx = self.scopes.len();
        let parent = self.scope_stack.last().copied();
        let owner = if kind.is_var_boundary() {
            self.function_roots.push(idx);
            self.function_roots.len() - 1
        } else {
            parent.map_or(0, |p| self.scope_to_func[p])
        };
        self.scope_to_func.push(owner);
        self.scopes.push(Scope {
            kind,
            bindings: Vec::new(),
            binding_index: HashMap::new(),
            parent,
            children: Vec::new(),
            is_strict,
            span,
            is_arrow: false,
            uses_arguments: false,
            body_bindings_start: None,
            var_names_through: HashSet::new(),
        });
        if let Some(parent_idx) = parent {
            self.scopes[parent_idx].children.push(idx);
        }
        self.scope_stack.push(idx);
        idx
    }

    /// Push a scope that a statement makes, as strict as the one around it.
    pub(super) fn push_stmt_scope(
        &mut self,
        stmt: NodeId<Stmt>,
        part: ScopePart,
        kind: ScopeKind,
        span: Span,
    ) {
        let idx = self.push_scope(kind, self.is_strict(), span);
        self.stmt_scopes.insert((stmt, part), idx);
    }

    pub(super) fn pop_scope(&mut self) {
        // S3: guard against empty stack from error recovery ASTs
        self.scope_stack.pop();
    }

    /// Note that the current scope refers to `name`.  A reference made in the
    /// outermost function cannot capture, so it is not kept.
    pub(super) fn record_reference(&mut self, name: Atom) {
        let scope = self.current_scope();
        if self.scope_to_func[scope] != 0 {
            self.references.insert((scope, name));
        }
    }

    /// Enter a recursive visit level.  Returns false at the maximum depth, in
    /// which case nothing was entered and there is no level to leave, and the
    /// current scope is noted as having an unvisited part.
    pub(super) fn enter_recursion(&mut self) -> bool {
        if self.depth >= MAX_NESTING_DEPTH {
            let scope = self.current_scope();
            self.unseen.insert(scope);
            return false;
        }
        self.depth += 1;
        true
    }

    /// Leave a recursive visit level.
    pub(super) fn leave_recursion(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub(super) fn is_strict(&self) -> bool {
        self.scopes[self.current_scope()].is_strict
    }

    /// Find nearest function or global scope for var hoisting.
    pub(super) fn var_scope(&self) -> usize {
        for &idx in self.scope_stack.iter().rev() {
            if self.scopes[idx].kind.is_var_boundary() {
                return idx;
            }
        }
        self.current_scope()
    }

    /// M3: Check for duplicate exported name and emit error if found.
    pub(super) fn check_duplicate_export(&mut self, prog: &Program, name: Atom, span: Span) {
        if self.at_error_limit() {
            return;
        }
        if !self.exported_names.insert(name) {
            let s = prog.interner.get_utf8(name);
            self.errors.push(JsParseError {
                kind: JsParseErrorKind::DuplicateBinding,
                span,
                message: format!("Duplicate export name '{s}'"),
            });
        }
    }

    pub(super) fn add_binding(
        &mut self,
        prog: &Program,
        scope_idx: usize,
        name: Atom,
        kind: BindingKind,
        span: Span,
        hoisted: bool,
    ) {
        if self.at_error_limit() {
            return;
        }
        // B17/B2: `eval` and `arguments` cannot be bound with let/const/class/param/function in strict mode
        if matches!(
            kind,
            BindingKind::Let
                | BindingKind::Const
                | BindingKind::Class
                | BindingKind::Param
                | BindingKind::Function
        ) && (name == prog.atoms.eval || name == prog.atoms.arguments)
            && self.is_strict()
        {
            let name_str = prog.interner.get_utf8(name);
            self.errors.push(JsParseError {
                kind: JsParseErrorKind::StrictModeViolation,
                span,
                message: format!("Cannot bind '{name_str}' in strict mode"),
            });
            return;
        }

        // O(1) conflict detection via binding index.
        if let Some(&existing_idx) = self.scopes[scope_idx].binding_index.get(&name) {
            let existing = &self.scopes[scope_idx].bindings[existing_idx];
            let conflict = match kind {
                // B23: import conflicts with any existing binding;
                // let/const/class conflict with any existing binding
                BindingKind::Import
                | BindingKind::Let
                | BindingKind::Const
                | BindingKind::Class => true,
                // var conflicts with existing lexical or import
                BindingKind::Var => matches!(
                    existing.kind,
                    BindingKind::Let
                        | BindingKind::Const
                        | BindingKind::Class
                        | BindingKind::Import
                ),
                // function conflicts with lexical/import, and with another function where it is
                // lexical itself: in a block and at the top of a module (ECMA-262 §8.2.6, §8.2.10)
                BindingKind::Function => match existing.kind {
                    // ECMA-262 §14.15.1: direct lexical declarations of the catch block.
                    BindingKind::CatchParam
                    | BindingKind::Let
                    | BindingKind::Const
                    | BindingKind::Class
                    | BindingKind::Import => true,
                    BindingKind::Function => {
                        let scope = self.scopes[scope_idx].kind;
                        scope == ScopeKind::Module || !scope.is_var_boundary()
                    }
                    _ => false,
                },
                // Param conflicts with existing import, or with another Param in strict mode
                BindingKind::Param => {
                    existing.kind == BindingKind::Import
                        || (self.scopes[scope_idx].is_strict && existing.kind == BindingKind::Param)
                }
                // CatchParam only conflicts with existing import
                BindingKind::CatchParam => existing.kind == BindingKind::Import,
                // Implicit (e.g. `arguments`) is silently overridden by any explicit binding
                BindingKind::Implicit => false,
            };
            if conflict {
                self.duplicate_binding(prog, name, span);
                return;
            }
        }
        if self.scopes[scope_idx].var_names_through.contains(&name) {
            self.duplicate_binding(prog, name, span);
            return;
        }

        // Insert into index before pushing (index points to first binding with this name).
        let next_idx = self.scopes[scope_idx].bindings.len();
        self.scopes[scope_idx]
            .binding_index
            .entry(name)
            .or_insert(next_idx);
        self.scopes[scope_idx].bindings.push(Binding {
            name,
            kind,
            span,
            is_hoisted: hoisted,
            captured: false,
        });
    }

    /// Reserve an anonymous positional slot for a destructuring parameter.
    ///
    /// A formal parameter occupies exactly one positional argument slot,
    /// filled by the caller in source order. A simple `Identifier` param
    /// names its slot directly via [`Self::add_binding`]; a destructuring
    /// (pattern) param has no single name for its slot, so this records a
    /// nameless [`BindingKind::Param`] placeholder. `resolve` allocates one
    /// local slot per placeholder, keeping subsequent simple params aligned
    /// to their positional index, while the pattern's own bindings are
    /// registered separately and land *after* the positional region.
    ///
    /// The placeholder is pushed directly (bypassing `add_binding`): it is
    /// never referenced by name and `Atom::EMPTY` is not a valid identifier,
    /// so it must not enter `binding_index` (where, under all-strict code,
    /// two placeholders would otherwise collide as duplicate params).
    pub(super) fn add_param_placeholder(&mut self, scope_idx: usize, span: Span) {
        if self.at_error_limit() {
            return;
        }
        self.scopes[scope_idx].bindings.push(Binding {
            name: Atom::EMPTY,
            kind: BindingKind::Param,
            span,
            is_hoisted: false,
            captured: false,
        });
    }

    fn duplicate_binding(&mut self, prog: &Program, name: Atom, span: Span) {
        let s = prog.interner.get_utf8(name);
        self.errors.push(JsParseError {
            kind: JsParseErrorKind::DuplicateBinding,
            span,
            message: format!("Duplicate binding '{s}'"),
        });
    }

    /// Declare a `var` in the var scope, past the scopes between that and the
    /// current one.
    ///
    /// A lexical name of a scope that is passed may not be the same: ECMA-262
    /// §14.2.1 (a block), §14.12.1 (a `switch`), §14.7.4.1 and §14.7.5.1 (the
    /// head of a `for` against its body), §14.15.1 (a `catch`).  The name is
    /// noted in each of them, so that [`Self::add_binding`] finds a lexical
    /// one that comes later.
    ///
    /// The exception is a `CatchParam`, the parameter that is one identifier:
    /// §14.15.1 lets a `var` of the block repeat that name where the host
    /// supports `var` statements in catch blocks, as this one does.  It is that
    /// early-error rule itself, so it is core.
    pub(super) fn declare_var(&mut self, prog: &Program, name: Atom, span: Span) {
        if self.at_error_limit() {
            return;
        }
        let target = self.var_scope();
        for position in (0..self.scope_stack.len()).rev() {
            let idx = self.scope_stack[position];
            if idx == target {
                break;
            }
            let scope = &mut self.scopes[idx];
            // Nothing conflicts with a catch parameter and stays in the list, so
            // the first binding of the name tells.
            let lexical = scope
                .binding_index
                .get(&name)
                .is_some_and(|&i| scope.bindings[i].kind != BindingKind::CatchParam);
            if lexical {
                self.duplicate_binding(prog, name, span);
                return;
            }
            scope.var_names_through.insert(name);
        }
        self.add_binding(prog, target, name, BindingKind::Var, span, true);
    }
}

/// Check for "use strict" directive prologue.
pub(super) fn has_use_strict(prog: &Program, body: &[NodeId<Stmt>]) -> bool {
    // "use strict" is pure ASCII — use a const UTF-16 array to avoid
    // allocating inside the loop.
    const USE_STRICT_U16: &[u16] = &[
        b'u' as u16,
        b's' as u16,
        b'e' as u16,
        b' ' as u16,
        b's' as u16,
        b't' as u16,
        b'r' as u16,
        b'i' as u16,
        b'c' as u16,
        b't' as u16,
    ];
    for &stmt_id in body {
        let stmt = prog.stmts.get(stmt_id);
        if let StmtKind::Expression(expr_id) = &stmt.kind {
            let expr = prog.exprs.get(*expr_id);
            if let ExprKind::Literal(Literal::String(s)) = expr.kind {
                if prog.interner.get(s) == USE_STRICT_U16 {
                    return true;
                }
                continue; // other string directives
            }
        }
        break; // non-directive statement
    }
    false
}

#[cfg(test)]
mod tests;
