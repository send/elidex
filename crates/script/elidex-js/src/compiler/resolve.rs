//! Variable resolution: maps identifier references to storage locations.
//!
//! Uses the scope analysis output to determine whether each identifier
//! is a local, upvalue (closure capture), global, or module variable.

use hashbrown::HashMap;

use super::{CompileError, CompileErrorKind};
use crate::atom::Atom;
use crate::scope::{BindingKind, ScopeAnalysis, ScopeKind};

/// Where a variable lives at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarLocation {
    /// Local stack slot in the current frame.
    Local(u16),
    /// Captured from an enclosing scope via upvalue chain.
    Upvalue(u16),
    /// A name of the global environment, looked up at runtime: a `var` or
    /// function that a script declares at its top, or a name that nothing in
    /// the source declares.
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
    pub(super) fn new(owner: usize) -> Self {
        Self {
            locals: HashMap::new(),
            upvalues: Vec::new(),
            upvalue_map: HashMap::new(),
            next_local: 0,
            owner,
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
        let found = analysis.binding_scope(name, scope_idx)?;
        if analysis.scope_to_func[found] != self.owner {
            return None;
        }
        self.locals.get(&(found, name)).map(|info| (found, info))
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
/// declared within it, except those at the top of a script or module
/// (`ScopeAnalysis::is_environment_root`).
///
/// Scope analysis assigns each scope to its function before emission.
pub fn build_function_scopes(analysis: &ScopeAnalysis) -> Result<Vec<FunctionScope>, CompileError> {
    let scopes = &analysis.scopes;
    let scope_to_func = &analysis.scope_to_func;
    let mut func_scopes: Vec<_> = (0..analysis.function_roots.len())
        .map(FunctionScope::new)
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
        if analysis.is_environment_root(scope_idx) {
            continue;
        }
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

pub(super) fn module_index(index: usize) -> Result<u16, CompileError> {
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
    // 1. Find the binding, from the current scope outward.  The scope
    //    analysis marks captured bindings by the same search.
    //    `in_scope` updates `current_scope_idx` on entry to and exit from a
    //    scope, so it is the reference's lexical position.
    if let Some(found) = analysis.binding_scope(name, current_scope_idx) {
        let scope = &analysis.scopes[found];
        match scope.kind {
            ScopeKind::Global => return Ok(VarLocation::Global),
            ScopeKind::Module => {
                let position = scope.binding_index[&name];
                return Ok(VarLocation::Module(module_index(position)?));
            }
            ScopeKind::Function
            | ScopeKind::Block
            | ScopeKind::Catch
            | ScopeKind::StaticBlock
            | ScopeKind::FieldInitializer
            | ScopeKind::ClassBody => {}
        }
        let owner = analysis.scope_to_func[found];
        let info = func_scopes[owner].locals[&(found, name)];
        if owner == current_func_idx {
            return Ok(VarLocation::Local(info.slot));
        }
        // 2. It belongs to an enclosing function: capture it through every
        //    function from this one out to that one.  A closure's
        //    `[[Environment]]` is the LexicalEnvironment running at its
        //    creation (OrdinaryFunctionCreate's env argument), so the parent
        //    of a function's root scope is where the closure was made.
        let captures: Vec<usize> = std::iter::successors(Some(current_func_idx), |&func| {
            let parent = analysis.scopes[analysis.function_roots[func]].parent?;
            Some(analysis.scope_to_func[parent])
        })
        .take_while(|&func| func != owner)
        .collect();
        return create_upvalue_chain(
            name,
            &captures,
            found,
            info.slot,
            info.kind,
            func_scopes,
            analysis,
        );
    }

    // 3. Not found — it's a global.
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
    // No `CloseLocal` is emitted for an unmarked binding, so a capture of one
    // would leave its cell shared between entries.  This says the analysis and
    // the compiler disagree; it is not a verdict about the source.
    if !source_scope.is_captured(name) {
        return Err(CompileError {
            kind: CompileErrorKind::Syntax,
            message: "the scope analysis did not mark a captured binding".to_string(),
        });
    }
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
    use super::super::function::FunctionCompiler;
    use super::*;
    use crate::vm::CompileOptions;
    use crate::{analyze_scopes, parse_module, parse_script};
    use std::collections::HashSet;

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
    fn declarations_at_the_top_of_a_script_take_no_slot() {
        let (_analysis, func_scopes) =
            setup("var x = 1; let l; const c = 1; function f() { var y; }");
        assert_eq!(func_scopes.len(), 2);
        assert!(func_scopes[0].locals.is_empty());
        assert_eq!(func_scopes[0].next_local, 0);
        // `y` and `arguments`.
        assert_eq!(func_scopes[1].locals.len(), 2);
        // The one local is the class's own binding of its name, in its body.
        let (_analysis, func_scopes) = setup("class K {}");
        assert_eq!(func_scopes[0].next_local, 1);
        assert!(func_scopes[0].locals.keys().all(|(scope, _)| *scope != 0));
    }

    #[test]
    fn declarations_at_the_top_of_a_module_take_no_slot() {
        let output = parse_module(
            "import i from 'm'; var x = 1; let l; const c = 1; \
             function f() { var y; l; } export default 1;",
        );
        assert!(output.errors.is_empty(), "{:?}", output.errors);
        let analysis = analyze_scopes(&output.program);
        assert!(analysis.errors.is_empty(), "{:?}", analysis.errors);
        let mut func_scopes = build_function_scopes(&analysis).unwrap();
        assert_eq!(func_scopes.len(), 2);
        assert!(func_scopes[0].locals.is_empty());
        assert_eq!(func_scopes[0].next_local, 0);
        // The address of each root name is its position, also from a function,
        // which captures none.
        let inner = analysis.function_roots[1];
        for (position, name) in ["i", "x", "l", "c", "f"].into_iter().enumerate() {
            let atom = output.program.interner.lookup(name);
            let expected = VarLocation::Module(u16::try_from(position).unwrap());
            for (func, scope) in [(0, 0), (1, inner)] {
                let location = resolve_identifier(atom, func, scope, &mut func_scopes, &analysis);
                assert_eq!(location.unwrap(), expected, "{name} from {func}");
            }
        }
        assert!(func_scopes[1].upvalues.is_empty());
        assert!(analysis.scopes[0].bindings.iter().all(|b| !b.captured));
    }

    #[test]
    fn local_let_const() {
        let (_analysis, func_scopes) = setup("{ let x = 1; const y = 2; }");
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
    fn capture_of_an_unmarked_binding_is_an_error() {
        let source = "{ let x; (() => x); }";
        let output = parse_script(source);
        let mut analysis = analyze_scopes(&output.program);
        for scope in &mut analysis.scopes {
            for binding in &mut scope.bindings {
                binding.captured = false;
            }
        }
        let error = super::super::compile(
            &output.program,
            &analysis,
            source,
            CompileOptions::not_installed(),
        )
        .unwrap_err();
        assert_eq!(error.kind, super::super::CompileErrorKind::Syntax);
    }

    /// The bindings the analysis marked, and those the compiled script captures.
    fn marked_and_captured(source: &str) -> [HashSet<(usize, Atom)>; 2] {
        let (program, analysis, mut func_scopes) = {
            let output = parse_script(source);
            assert!(output.errors.is_empty(), "{source}: {:?}", output.errors);
            let analysis = analyze_scopes(&output.program);
            assert!(
                analysis.errors.is_empty(),
                "{source}: {:?}",
                analysis.errors
            );
            let func_scopes = build_function_scopes(&analysis).unwrap();
            (output.program, analysis, func_scopes)
        };
        let mut fc = FunctionCompiler::new(0, 0, true, super::super::legacy::Lowering::declines());
        super::super::initialize_var_slots(&mut fc, &func_scopes, 0);
        super::super::compile_body(
            &mut fc,
            &program,
            &analysis,
            &mut func_scopes,
            &program.body,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let marked = analysis
            .scopes
            .iter()
            .enumerate()
            .flat_map(|(index, scope)| {
                scope
                    .binding_index
                    .keys()
                    .filter(|&&name| scope.is_captured(name))
                    .map(move |&name| (index, name))
            })
            .collect();
        let captured = func_scopes
            .iter()
            .flat_map(|func| func.upvalue_map.keys().copied())
            .collect();
        [marked, captured]
    }

    /// Every construct that the compiler resolves names in, apart from those
    /// that are marked without being compiled: a tagged template, a dynamic
    /// import, and a function declaration that a later one of the same name
    /// replaces.
    #[test]
    fn the_marked_bindings_are_the_captured_ones() {
        let sources = [
            "let y, z; (() => y);",
            "let y; (() => { y = 1; });",
            "let y; (() => { y += 1; y ??= 1; y &&= 1; y++; --y; });",
            "let y, z; (() => [typeof y, delete z.p]);",
            "let y, z, k; (() => ({ y, ...z, [k]: 1 }));",
            "let y, z, f; (() => [`${y}`, z?.p, z?.[y], f?.(y), f(...z), new f(y)]);",
            "let y, k; (() => { const [a = y] = []; const { [k]: b } = {}; });",
            "let y, z; (a = y, [b = z] = []) => a;",
            "let y, k, z; (() => { [y, z[k]] = []; ({[k]: y = z} = {}); });",
            "let y, t, u; (() => { for (let i = y; i < t; i = u) {} });",
            "let y, z; (() => { for (const k in y) {} for (const v of z) {} });",
            "let y; (async () => { for await (const v of y) {} });",
            "let y; for (const v of [() => y]) {}",
            "let y, k, m; class C extends (() => y)() { [(() => k)()]() { return m; } }",
            "let y, k; (class { [k] = y; });",
            "let y, k, z; (class { static [k] = y; static { z; } });",
            "(class C { static me() { return C; } });",
            "let y; class D { m() { return D; } } (() => y);",
            "(() => y); let y;",
            "let y; (() => () => y);",
            "let y; for (;;) { try { break; } finally { (() => y); } }",
            "{ function g() {} (() => g); }",
            "try {} catch (e) { (() => e); }",
            "let y; try {} catch ({ a, b = () => y }) { (() => a); }",
            "let y, k; (() => { try {} catch ([{ [k]: a = y }]) {} });",
            "function f() { return () => arguments; }",
            "{ let y; (() => y); } { let y; }",
            "let y; ((y) => y);",
            "var y; var y; (() => y);",
            "(() => { var y; var y; (() => y); });",
            "function f(a, b) { var a; return () => a; }",
            "(function g() { return () => g; });",
            "function f() { function g() {} return function () { g(); f(); }; }",
            "(class { #x; });",
            "let y; (class { #x = y; static #z = 1; static #w; m() { return this.#x; } });",
            "(class C { #x = 1; static has(o) { return #x in o; } });",
            "(class { #x; m() { this.#x++; this.#x += 1; delete this.#x; return () => this.#x; } });",
            "(class { #m() {} f(o) { return () => o.#m(); } });",
            "(class { get #g() { return 1 } f() { return this.#g; } });",
            "(class { get #a() { return 1 } set #a(v) {} f() { return this.#a; } });",
            "(class { get #a() { return 1 } set #a(v) {} f() { this.#a = 1; this.#a++; } });",
            "(class { #m() {} static has(o) { return #m in o; } });",
            "(class { static #m() {} static f() { return () => this.#m(); } });",
            "(class { #m() { return this.#m; } #n() {} });",
            "(class { #m() {} f() { return class { #n() {} g(o) { o.#m(); this.#n(); } }; } });",
            "(class { #x; #m() {} f() { return this.#x; } });",
        ];
        let mut wrong = Vec::new();
        for source in sources {
            let [marked, captured] = marked_and_captured(source);
            if marked != captured {
                wrong.push(format!(
                    "marked {marked:?}, captured {captured:?}: {source}"
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn var_not_tdz() {
        let (_, func_scopes) = setup("(() => { var x = 1; });");
        assert_eq!(func_scopes[1].locals.len(), 1);
        for info in func_scopes[1].locals.values() {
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
        let mut scope = FunctionScope::new(0);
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
        let mut scope = FunctionScope::new(0);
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
