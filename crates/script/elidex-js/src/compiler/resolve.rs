//! Variable resolution: maps identifier references to storage locations.
//!
//! Uses the scope analysis output to determine whether each identifier
//! is a local, upvalue (closure capture), global, or module variable.

use std::collections::HashMap;

use super::CompileError;
use crate::atom::Atom;
use crate::scope::{BindingKind, ScopeAnalysis, ScopeKind};

/// Where a variable lives at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarLocation {
    /// Local stack slot in the current frame.
    Local(u16),
    /// Captured from an enclosing scope via upvalue chain.
    Upvalue(u16),
    /// Global variable (looked up by name at runtime).
    Global,
    /// Module-level binding (import or top-level module declaration).
    Module(u16),
}

/// Tracks local slot assignments and upvalue chains for a single function.
#[derive(Debug)]
pub struct FunctionScope {
    /// Maps (scope_idx, binding name) → local slot info.
    /// Using scope_idx as part of the key allows block-scoped shadowing
    /// (e.g. `let x` in an inner block gets a separate slot from an
    /// outer `let x`).
    pub locals: HashMap<(usize, Atom), LocalInfo>,
    /// Upvalue descriptors for this function.
    pub upvalues: Vec<UpvalueInfo>,
    /// Maps (scope index the captured binding lives in, binding name) →
    /// upvalue index (for dedup).
    upvalue_map: HashMap<(usize, Atom), u16>,
    /// Next available local slot.
    pub next_local: u16,
    /// Index in ScopeAnalysis::function_roots.
    owner: usize,
    /// Whether this function is strict mode.
    pub is_strict: bool,
}

/// Information about a local variable.
#[derive(Debug, Clone, Copy)]
pub struct LocalInfo {
    /// The local slot index.
    pub slot: u16,
    /// The binding kind (var, let, const, param, etc.).
    pub kind: BindingKind,
    /// Whether this binding requires TDZ checks.
    pub needs_tdz: bool,
}

/// Information about an upvalue capture.
#[derive(Debug, Clone, Copy)]
pub struct UpvalueInfo {
    /// If true, captures from the immediately enclosing function's locals.
    /// If false, captures from the enclosing function's upvalues (transitive).
    pub is_local: bool,
    /// Index into parent's locals (if is_local) or parent's upvalues.
    pub index: u16,
    /// The binding kind being captured.
    pub kind: BindingKind,
    /// Whether the slot holds one binding until the entry of its scope is
    /// closed (`CloseLocal` / `FreshLocal`), so that every closure made until
    /// then captures the same one.
    pub one_binding: bool,
}

impl FunctionScope {
    /// Create a new function scope.
    fn new(owner: usize, is_strict: bool) -> Self {
        Self {
            locals: HashMap::new(),
            upvalues: Vec::new(),
            upvalue_map: HashMap::new(),
            next_local: 0,
            owner,
            is_strict,
        }
    }

    /// Reserve one local slot with no associated name, returning its index.
    ///
    /// Used for the anonymous positional slot of a destructuring parameter
    /// (see `ScopeState::add_param_placeholder`): the caller fills it with
    /// the incoming argument, and the parameter prologue reads it by slot
    /// index (`GetLocal i`) before destructuring — it is never resolved by
    /// name, so no `locals` entry is created.
    pub fn reserve_slot(&mut self) -> Result<u16, CompileError> {
        let slot = self.next_local;
        self.next_local = slot
            .checked_add(1)
            .ok_or_else(|| CompileError::limit("local slot count"))?;
        Ok(slot)
    }

    /// Allocate a local slot for a binding in a specific scope.
    pub fn add_local(
        &mut self,
        scope_idx: usize,
        name: Atom,
        kind: BindingKind,
    ) -> Result<u16, CompileError> {
        let slot = self.reserve_slot()?;
        let needs_tdz = matches!(
            kind,
            BindingKind::Let | BindingKind::Const | BindingKind::Class
        );
        self.locals.insert(
            (scope_idx, name),
            LocalInfo {
                slot,
                kind,
                needs_tdz,
            },
        );
        Ok(slot)
    }

    /// Look up a local by name, searching from a specific scope outward
    /// through parent scopes within this function.
    #[must_use]
    pub fn get_local_from_scope(
        &self,
        name: Atom,
        scope_idx: usize,
        analysis: &ScopeAnalysis,
    ) -> Option<&LocalInfo> {
        self.find_local_from_scope(name, scope_idx, analysis)
            .map(|(_, info)| info)
    }

    /// As [`Self::get_local_from_scope`], but also returns the index of the
    /// scope the binding lives in (its own scope, not the starting scope).
    #[must_use]
    pub fn find_local_from_scope(
        &self,
        name: Atom,
        scope_idx: usize,
        analysis: &ScopeAnalysis,
    ) -> Option<(usize, &LocalInfo)> {
        let mut current = Some(scope_idx);
        while let Some(idx) = current {
            if analysis.scope_to_func.get(idx) != Some(&self.owner) {
                break;
            }
            if let Some(info) = self.locals.get(&(idx, name)) {
                return Some((idx, info));
            }
            current = analysis.scopes[idx].parent;
        }
        None
    }

    /// Add an upvalue capture, returning its index. Deduplicates.
    pub fn add_upvalue(
        &mut self,
        scope_idx: usize,
        name: Atom,
        info: UpvalueInfo,
    ) -> Result<u16, CompileError> {
        let key = (scope_idx, name);
        if let Some(&idx) = self.upvalue_map.get(&key) {
            return Ok(idx);
        }
        let idx =
            u16::try_from(self.upvalues.len()).map_err(|_| CompileError::limit("upvalue index"))?;
        self.upvalues.push(info);
        self.upvalue_map.insert(key, idx);
        Ok(idx)
    }
}

/// Build function scopes from scope analysis.
///
/// Walks the scope tree and groups scopes into function boundaries.
/// Each function scope gets local slot assignments for all bindings
/// declared within it.
///
/// Scope analysis assigns each scope to its function before emission.
pub fn build_function_scopes(analysis: &ScopeAnalysis) -> Result<Vec<FunctionScope>, CompileError> {
    let scopes = &analysis.scopes;
    let scope_to_func = &analysis.scope_to_func;
    let mut func_scopes: Vec<_> = analysis
        .function_roots
        .iter()
        .enumerate()
        .map(|(owner, &root)| FunctionScope::new(owner, scopes[root].is_strict))
        .collect();

    // Allocate local slots for bindings in each function.
    // Params must be allocated first (slots 0..N) so that `call_internal`
    // can copy arguments directly into param slots.
    for (scope_idx, scope) in scopes.iter().enumerate() {
        let func_idx = scope_to_func[scope_idx];
        let func = &mut func_scopes[func_idx];

        // First: allocate one slot per positional parameter, in source
        // order. A nameless placeholder (`Atom::EMPTY`) marks the
        // anonymous slot of a destructuring param — reserve it unnamed so
        // each one gets a distinct slot (they cannot be deduplicated by
        // name) and the prologue can read it by index. The pattern's own
        // names are ordinary `Param` bindings registered *after* these, so
        // they fall outside the `0..arity` positional region.
        for binding in &scope.bindings {
            if binding.is_param_placeholder() {
                func.reserve_slot()?;
                continue;
            }
            if binding.kind != BindingKind::Param {
                continue;
            }
            if func.locals.contains_key(&(scope_idx, binding.name)) {
                continue;
            }
            func.add_local(scope_idx, binding.name, binding.kind)?;
        }
    }
    for (scope_idx, scope) in scopes.iter().enumerate() {
        let func_idx = scope_to_func[scope_idx];
        let func = &mut func_scopes[func_idx];

        // Then: allocate all non-Param bindings.
        for binding in &scope.bindings {
            if binding.kind == BindingKind::Param {
                continue;
            }
            // visit_pattern_binding has already hoisted every var to its
            // function root. Parameters are also there, and nested lexical
            // bindings with the same name belong to different slots.
            if func.locals.contains_key(&(scope_idx, binding.name)) {
                continue;
            }
            func.add_local(scope_idx, binding.name, binding.kind)?;
        }
    }

    Ok(func_scopes)
}

fn module_index(index: usize) -> Result<u16, CompileError> {
    u16::try_from(index).map_err(|_| CompileError::limit("module binding index"))
}

/// Resolve an identifier reference to its storage location.
///
/// `current_func_idx` is the index into the `func_scopes` array.
/// `current_scope_idx` is the current lexical scope position within the
/// function — resolution walks from this scope upward through parent scopes,
/// preventing references to bindings in sibling or descendant block scopes.
///
/// Walks outward through enclosing functions to find the binding.
///
/// Spec basis: this statically mirrors GetIdentifierReference's outward walk
/// over `[[OuterEnv]]` (ECMA-262 §9.1.2.1). The walk starts from the
/// closure's lexical position because a closure's `[[Environment]]` is the
/// LexicalEnvironment running at its creation: InstantiateArrowFunctionExpression
/// step 2 takes it as `envRecord` and step 5 passes it to OrdinaryFunctionCreate
/// as the environment argument; the function-expression and declaration paths
/// do the same.
pub fn resolve_identifier(
    name: Atom,
    current_func_idx: usize,
    current_scope_idx: usize,
    func_scopes: &mut [FunctionScope],
    analysis: &ScopeAnalysis,
) -> Result<VarLocation, CompileError> {
    // 1. Check current function's locals, walking from current scope upward.
    //    `in_scope` updates `current_scope_idx` on entry to and exit from a
    //    scope, so `get_local_from_scope` correctly limits resolution to the
    //    current scope chain.
    if let Some(info) =
        func_scopes[current_func_idx].get_local_from_scope(name, current_scope_idx, analysis)
    {
        return Ok(VarLocation::Local(info.slot));
    }

    // 2. Walk enclosing functions outward.
    // Keep the path for capture installation instead of walking it again.
    let mut owner = current_func_idx;
    let mut captures = Vec::new();
    while let Some(enc_scope_idx) = analysis.scopes[analysis.function_roots[owner]].parent {
        captures.push(owner);
        let enc_func_idx = analysis.scope_to_func[enc_scope_idx];
        // `enc_scope_idx` is the closure's lexical position in the enclosing
        // function: the closure's `[[Environment]]` is the LexicalEnvironment
        // running at its creation (OrdinaryFunctionCreate's env argument), so
        // resolve from there outward over `[[OuterEnv]]` (GetIdentifierReference;
        // same walk as step 1), and key the upvalue chain on the binding's own
        // scope.
        if let Some((binding_scope_idx, info)) =
            func_scopes[enc_func_idx].find_local_from_scope(name, enc_scope_idx, analysis)
        {
            return create_upvalue_chain(
                name,
                &captures,
                binding_scope_idx,
                info.slot,
                info.kind,
                func_scopes,
                analysis,
            );
        }
        owner = enc_func_idx;
    }

    // 3. Check for module scope.
    if let Some(root_scope) = analysis.scopes.first() {
        if root_scope.kind == ScopeKind::Module {
            if let Some(&binding_idx) = root_scope.binding_index.get(&name) {
                let binding = &root_scope.bindings[binding_idx];
                if binding.kind == BindingKind::Import {
                    return Ok(VarLocation::Module(module_index(binding_idx)?));
                }
            }
        }
    }

    // 4. Not found — it's a global.
    Ok(VarLocation::Global)
}

/// Create upvalue chain from the function where the binding lives
/// to the function that references it.
fn create_upvalue_chain(
    name: Atom,
    captures: &[usize],
    source_scope_idx: usize,
    source_slot: u16,
    source_kind: BindingKind,

    func_scopes: &mut [FunctionScope],
    analysis: &ScopeAnalysis,
) -> Result<VarLocation, CompileError> {
    let source_scope = &analysis.scopes[source_scope_idx];
    let one_binding = !source_scope.body_redeclares(name);

    // First link: capture from source function's local.
    let mut prev_index = source_slot;
    let mut is_local = true;

    for &func_idx in captures.iter().rev() {
        let uv_info = UpvalueInfo {
            is_local,
            index: prev_index,
            kind: source_kind,
            one_binding,
        };
        let uv_idx = func_scopes[func_idx].add_upvalue(source_scope_idx, name, uv_info)?;
        prev_index = uv_idx;
        is_local = false; // subsequent captures are from upvalues, not locals
    }

    Ok(VarLocation::Upvalue(prev_index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analyze_scopes, parse_script};

    /// Helper: parse JS, analyze scopes, build function scopes.
    fn setup(source: &str) -> (ScopeAnalysis, Vec<FunctionScope>) {
        let output = parse_script(source);
        assert!(
            output.errors.is_empty(),
            "parse errors: {:?}",
            output.errors
        );
        let analysis = analyze_scopes(&output.program);
        assert!(
            analysis.errors.is_empty(),
            "scope errors: {:?}",
            analysis.errors
        );
        let func_scopes = build_function_scopes(&analysis).unwrap();
        (analysis, func_scopes)
    }

    #[test]
    fn global_reference() {
        let (analysis, _func_scopes) = setup("console.log(x);");
        assert!(analysis.scopes[0].bindings.is_empty());
    }

    #[test]
    fn local_var() {
        let (_analysis, func_scopes) = setup("var x = 1;");
        assert_eq!(func_scopes.len(), 1);
        assert_eq!(func_scopes[0].locals.len(), 1);
        assert_eq!(func_scopes[0].next_local, 1);
    }

    #[test]
    fn local_let_const() {
        let (_analysis, func_scopes) = setup("let x = 1; const y = 2;");
        assert_eq!(func_scopes[0].locals.len(), 2);
        for info in func_scopes[0].locals.values() {
            assert!(info.needs_tdz);
        }
    }

    #[test]
    fn function_creates_new_scope() {
        let (_analysis, func_scopes) = setup("function foo(a) { let b = a; }");
        assert!(func_scopes.len() >= 2);
        assert!(func_scopes[1].locals.len() >= 2);
    }

    #[test]
    fn nested_function_upvalue() {
        let source = "function outer() { let x = 1; function inner() { return x; } }";
        let output = parse_script(source);
        assert!(output.errors.is_empty());
        let analysis = analyze_scopes(&output.program);
        assert!(analysis.errors.is_empty());
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        assert!(func_scopes.len() >= 3);

        // Use the program's interner to find the exact Atom for "x".
        let x_atom = output.program.interner.lookup("x");
        assert!(
            func_scopes[1]
                .get_local_from_scope(x_atom, analysis.function_roots[1], &analysis)
                .is_some(),
            "outer should have local 'x'"
        );

        let root_scope = analysis.function_roots[2];
        let loc = resolve_identifier(x_atom, 2, root_scope, &mut func_scopes, &analysis).unwrap();
        assert!(matches!(loc, VarLocation::Upvalue(_)));
    }

    #[test]
    fn var_not_tdz() {
        let (_, func_scopes) = setup("var x = 1;");
        for info in func_scopes[0].locals.values() {
            assert!(!info.needs_tdz);
        }
    }

    #[test]
    fn param_not_tdz() {
        let (_, func_scopes) = setup("function f(_a, _b) {}");
        assert!(func_scopes.len() >= 2);
        for info in func_scopes[1].locals.values() {
            assert!(!info.needs_tdz);
        }
    }

    #[test]
    fn index_width_local_count_and_module_index() {
        let mut scope = FunctionScope::new(0, false);
        scope.next_local = u16::MAX - 1;
        assert_eq!(scope.reserve_slot().unwrap(), u16::MAX - 1);
        assert!(scope
            .add_local(0, Atom(1), BindingKind::Let)
            .unwrap_err()
            .is_resource_limit());
        assert_eq!(scope.next_local, u16::MAX);
        assert!(scope.locals.is_empty());
        assert_eq!(module_index(65_535).unwrap(), u16::MAX);
        assert!(module_index(65_536).unwrap_err().is_resource_limit());
    }

    #[test]
    fn index_width_last_capture_can_be_reused_when_full() {
        let mut scope = FunctionScope::new(0, false);
        let info = UpvalueInfo {
            is_local: true,
            index: 0,
            kind: BindingKind::Let,
            one_binding: true,
        };
        scope.upvalues.resize(65_535, info);
        for _ in 0..2 {
            assert_eq!(scope.add_upvalue(0, Atom(1), info).unwrap(), u16::MAX);
        }
        assert!(scope
            .add_upvalue(0, Atom(2), info)
            .unwrap_err()
            .is_resource_limit());
        assert_eq!(scope.upvalues.len(), 65_536);
    }
}
