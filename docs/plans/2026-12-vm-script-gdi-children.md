# GDI-1a / GDI-1b / GDI-2 / GDI-3 — script global declaration instantiation (per-PR plan, umbrella §5)

**Status**: Rev 3 (2026-12-20: B(a) first, GDI-2 smaller, the handler body's check moved to P0b-VM-1 (PM 2183); the plan review's findings, §11), plan (pre-implementation; edge-dense: umbrella §2). Owner: VM P4.
Umbrella: `docs/plans/2026-12-vm-script-global-declaration-instantiation.md` (Rev 4, not ratified). This memo is the
one plan for the umbrella's four children; its plan-review is each child's (the R-JS precedent,
`docs/plans/2026-11-vm-native-construct-r-js.md` §1.2). Each child is its own PR, cut from `origin/main` after its
predecessor lands.

**Base.** Code anchors at **`043d3d59`** (#1058), paths under `crates/script/elidex-js/src/` unless absolute; a count that
names `29f47113` was measured there on 2026-12-01. R-JS-1 (#952) is on main: `FrameThisEnv::bound` (`vm/frame.rs:127`)
and `Op::reads_this_environment` exist. `run_function` still takes `this: JsValue` (`vm/interpreter.rs:301-306`). Each child
re-reads its anchors at its own base, which by then holds the capture fix, microtask PR 1,
`#11-vm-const-assignment-runtime-throw` and B(a) (`docs/plans/2026-12-vm-analyzed-scope-entry.md`, in B(a)'s PR) (umbrella
§5). B(a) moves code this memo cites in `compiler/mod.rs`, `compiler/expr_function.rs`, `compiler/stmt.rs` and
`compiler/expr_class.rs`.

**Spec numbers.** Printed by `.claude/tools/webref aoid ecma262 <AO>` or `heading`; steps by `webref body` (umbrella
§10, and §10 here). Steps in the spec's a / i / 1 notation.

## §0. Frame

**Carried in from the umbrella (not re-opened here)**: the defect and premises (umbrella §0, §0.1 P-1 … P-8); the
scope and its outs (§1); the eight axes and their pairs (§2); D-1 the object record is the global object, D-2 the
declarative record and the C edge, D-3 by-name resolution with the declarative record first, D-4 one instantiation
opcode after `Op::Closure`, D-5 declaration conflicts, D-6 eval's contract, D-7 one entry,
D-8 the global object's storage, D-9 the left side resolved first, D-10 the Window's descriptors and
the re-bind contract (§4); the order GDI-1a → GDI-1b → GDI-2 → GDI-3 (§5); landing obligations (§6); residue R-1 … R-6 (§8).

**Settled order (2026-12-24)**: **GDI-1a → read cache → GDI-1b-W → GDI-2 → GDI-3 → GDI-1b-R**; umbrella §5 defines the pieces. For this memo: W1-W7 of
§4.1b are 1b-W; W8-W10 are 1b-R; W11, W12 and `Op::IncGlobal` / `Op::DecGlobal` go with GDI-2. GDI-2 and GDI-3 wrote a global name with `Op::SetGlobal`
where §4.2 and §4.3 name `Op::ResolveGlobal` / `Op::SetGlobalRef`; 1b-R emits that pair, with L22 and that part of S24, and leaves
`Op::SetGlobal` to the `for (x of o)` heads.

**Children.**

| Child | Axes (umbrella §2) | Delivers | Closes / discharges | Size |
|---|---|---|---|---|
| **GDI-1a** object record | A1, A4 (object arm), A7 (built-ins) | every `globals` entry an own property of the global object with its attributes; the map, its syncs, its fallback read and its root deleted; the three global opcodes over the object record (`vm/global_env.rs` (NEW)); storage is the existing `PropertyDictionary` | umbrella D-1, D-8; its own memo `docs/plans/2026-12-vm-global-object-record.md` | **3 days** |
| **GDI-1b** Window names, held reference | A1 (host descriptors, re-bind), A4 (assignment) | `install_window_own_members` (NEW); `Vm::bind` without a property write; `Op::ResolveGlobal`, `Op::SetGlobalRef`, `Op::IncGlobal`, `Op::DecGlobal` (NEW) | umbrella D-9, D-10; cells W1-W12 | **2 days** |
| **GDI-2** ScriptEvaluation, var / function | A3 (var, function), A5 (steps 5-10, 16-17), A8 | `run_script` = ScriptEvaluation with the global `this`; root var / function names off the frame; `Op::GlobalDeclarationInstantiation` (NEW) with steps 8 / 10's TypeErrors; D-5's two early-error rules; the pinning tests re-expected | the real-page silent-wrong (var, function, `this`); cells S1-S25 (no S20) | **3.5 days** |
| **GDI-3** declarative record | A2, A3 (lexical), A4 (declarative arm), A5 (steps 1-4, 15), A6, A7 (record) | `GlobalDeclarativeRecord` / `DeclarativeBinding` (NEW); root let / const / class off the frame; `Op::InitializeGlobalBinding` (NEW); steps 3 / 4's SyntaxErrors; TDZ, const TypeError, `typeof`; root (d) re-pointed | the slot (umbrella §6 close); cells L1-L22 | **3 days** |

Each size includes the child's red-cell commit, its `/pre-push` and its one Codex code gate. Sized here: 3 + 2 + 3.5 + 3 =
11.5 days (§8).

## §1. What the children share (mechanism detail the umbrella leaves open)

### §1.1 `vm/global_env.rs` (NEW, GDI-1a; grown by the others)

The Global Environment Record's operations live in one core module (not `vm/host/`: ECMAScript core, Layering mandate):

- GDI-1a (`docs/plans/2026-12-vm-global-object-record.md` §1, §3.2, §3.3): `VmInner::get_global_binding` (NEW),
  `VmInner::set_global_binding` (NEW), `VmInner::typeof_global_binding` (NEW) over the object record only, one call from
  each of the three arms; `VmInner::define_global_property` (NEW), the one install helper for global properties, with
  explicit `PropertyAttrs`. It runs at registration and from `Vm::set_global`; GDI-1b removes the property write that a
  bind makes (`install_document_global`).
- GDI-1b: `GlobalReference` (NEW: `Unresolvable`, `Object`; GDI-3 adds `Declarative`) with its conversion to and from the
  integer on the VM stack; `VmInner::resolve_global_binding` (NEW, §9.1.1.4.1's order); `set_global_binding` takes the
  reference as an argument; `VmInner::update_global_binding` (NEW), the body of `Op::IncGlobal` / `Op::DecGlobal`.
- GDI-2: `VmInner::global_declaration_instantiation` (NEW) and the four AOs it calls for var / function —
  `can_declare_global_var`, `can_declare_global_function`, `create_global_var_binding`,
  `create_global_function_binding` (all NEW), each doc naming its AO and number.
- GDI-3: `GlobalDeclarativeRecord` (NEW), `DeclarativeBinding` (NEW) with its three methods, the declarative arms of
  the GDI-1 functions, `VmInner::initialize_global_binding` (NEW), and steps 3 / 4 / 15 inside
  `global_declaration_instantiation`.

### §1.2 The declarations table (GDI-2, filled by GDI-3)

`GlobalDeclarations` (NEW, `bytecode/compiled.rs`) — `vars: Vec<name>` (declaredVariableNames, steps 2 / 10, source order,
deduplicated, minus function names), `functions: Vec<name>` (funcsToInitialize's names in its order, step 8), and from GDI-3
`lexical: Vec<(name, is_const)>` (LexicallyDeclaredNames with IsConstantDeclaration, step 1 / 15.b.i) — carried
as `Constant::GlobalDeclarations(Box<GlobalDeclarations>)` (NEW) in the script's top-level constant pool. The compiler
builds it from scope analysis's root scope when the root is `ScopeKind::Global`: `Var` bindings → `vars`,
top-level `StmtKind::FunctionDeclaration`s → step 8's order (scan in reverse, keep the first seen per name, insert at
the front), `Let` / `Const` / `Class` → `lexical` (GDI-3). Names are `Wtf16` like the other name constants.

### §1.3 The prologue (GDI-2)

At its base B(a)'s `compile_body` compiles every body as `instantiate_functions`, the statements, `ReturnUndefined`, and
the script root goes through it too. GDI-2 gives `instantiate_functions` one more case: when the current scope is a
`ScopeKind::Global` root it emits one `Op::Closure <idx>` per entry of §1.2's `functions`, in that order, then
`Op::GlobalDeclarationInstantiation <table idx>` (nothing for a script without a top-level declaration). The script-only `Op::SetGlobal` it emits at
B(a)'s base goes: no other scope's function resolves to a global. A module root, a function, an arrow, a static block and
every block keep B(a)'s form. `initialize_var_slots` still runs first; for a script it then sees only the functions of nested
blocks, which are frame locals, so nothing outside the frame happens before the instantiation. At run time the op peeks the `functions.len()` closures below its own top-of-stack, runs every check, then
creates bindings (15 → 16 → 17) and pops the closures (umbrella D-4). The op is the first one with an effect outside the frame;
its error goes through `throw_error` and, with no handler in the frame, ends `run_function` with the error (ScriptEvaluation
step 12 abrupt → step 17).

## §2. Coupled invariants → cells

The axes and pairs are the umbrella's §2 (not restated). Each pair with a runtime consequence maps to cells here.
"Red" = expected at the child's base, "green" = after the child; every expectation below is a **code read**, confirmed
by the child's red-cell commit (the #650 practice) — none was run for this memo (no cargo here).

| Pair | Cells | Child |
|---|---|---|
| A1×A2 (shadowing; var non-configurable) | L5, L3 | GDI-3 |
| A1×A4 (HasProperty with the chain; Set false → TypeError; the held reference) | GDI-1a memo G5, G7-G9; W8-W12 | GDI-1a, GDI-1b |
| A1×A5 (checks read own descriptors) | S6, S6b, S7, S8, S17, S18, L6, L21 | GDI-2, GDI-3 |
| A1×A7 (built-ins rooted by the global object) | GDI-1a memo G14, G15 | GDI-1a |
| A1×A8 (host Rust API; re-bind writes no property) | GDI-1a memo G12, G13, G17; W2 | GDI-1a, GDI-1b |
| A2×A3 (closures read by name) | L14, L16 | GDI-3 |
| A2×A4 (declarative first) | L5 | GDI-3 |
| A2×A5 (step 15 after checks) | L7 | GDI-3 |
| A2×A6 / A5×A6 (TDZ; permanent TDZ) | L8, L9 | GDI-3 |
| A2×A7 (root (d)) | L13 | GDI-3 |
| A3×A5 (step 8 order; early errors before any list) | S10, S11, S19, S21 | GDI-2 |
| A3×A6 (nested scopes entered, B(a)) | L18-L20 | GDI-3 |
| A3×A8 (module roots unchanged) | S14b | GDI-2 |
| A4×A6 (`typeof` of TDZ; a held reference and a declarative binding that appears under it) | L9, L22 | GDI-3 |
| A5×A7 (closures on the stack) | S9 under GC (S9b) | GDI-2 |
| A5×A8 (abrupt GDI is the script's completion; rethrow; a handler body declares nothing) | S6, S13b, S22 | GDI-2 |
| A6×A8 (strict const write) | L10 | GDI-3 |
| A7×A8 (global `this`) | S12 | GDI-2 |

## §3. Spec coverage map

Step × branch rows, each with its child and site. The umbrella's §3 is the program map at AO altitude.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §16.1.6 ScriptEvaluation ( scriptRecord ) | 6-7, 10 | the script context's environments are the global one | `VmInner::run_script` → `run_function` with `this` = global object (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.6 ScriptEvaluation ( scriptRecord ) | 12-13, 17 | GDI abrupt → evaluation skipped; normal → body | the prologue op's `throw_error` (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 1-2 | LexicallyDeclaredNames / VarDeclaredNames | `GlobalDeclarations` built in `compile` (GDI-2 vars, GDI-3 lexical) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 3.a | lexical name already a global lexical → SyntaxError | `global_declaration_instantiation` (GDI-3) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 3.b-3.d | restricted global property → SyntaxError | `global_declaration_instantiation` (GDI-3) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 4.a | var / function name already a global lexical → SyntaxError | `global_declaration_instantiation` (GDI-3) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 8.a.i-iv | reverse order, last wins; CanDeclareGlobalFunction false → TypeError (8.a.iv.2) | compiler order (§1.2) + `global_declaration_instantiation` (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 10.a.i.1.a-c | not a function name; CanDeclareGlobalVar false → TypeError (10.a.i.1.b); dedup | `global_declaration_instantiation` (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 12 | not strict (B.3.2.2) | none: core scripts are strict (umbrella P-5) | ✗ (compat) | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 15.b.i-ii | const → CreateImmutableBinding(name, true); else CreateMutableBinding(name, false) | `global_declaration_instantiation` (GDI-3) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 16.a-c | InstantiateFunctionDeclaration (the prologue's closures), CreateGlobalFunctionBinding | `global_declaration_instantiation` (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 17.a | CreateGlobalVarBinding(name, false) | `global_declaration_instantiation` (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.12 HasLexicalDeclaration ( envRecord, name ) | 1-2 | — | `GlobalDeclarativeRecord` has (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.13 HasRestrictedGlobalProperty ( envRecord, name ) | 3-6 | absent / configurable → false; else true | own-property read of `global_object` (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.14 CanDeclareGlobalVar ( envRecord, name ) | 3-5 | own → true; else IsExtensible | `can_declare_global_var` (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.15 CanDeclareGlobalFunction ( envRecord, name ) | 3-7 | absent → IsExtensible; configurable → true; {W, E} data → true; else false | `can_declare_global_function` (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.16 CreateGlobalVarBinding ( envRecord, name, deletable ) | 3-6 | own or non-extensible → no-op; else {undefined, W, E, ¬C} | `create_global_var_binding` (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.17 CreateGlobalFunctionBinding ( envRecord, name, value, deletable ) | 3-7 | absent / configurable → {value, W, E, ¬C}; else {value}; then Set | `create_global_function_binding` (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.1 HasBinding ( name ) | 2, 4 | declarative hit; object record HasProperty | the `vm/global_env.rs` functions (GDI-1a object, GDI-3 declarative) | ✓ | yes |
| ECMA-262 §9.1.1.4.2 CreateMutableBinding ( name, deletable ) | 2-3 | `let` / `class` | step 15 (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.3 CreateImmutableBinding ( name, strict ) | 2-3 | `const` | step 15 (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.4 InitializeBinding ( name, value ) | 2 | declarative (the only case compiled code reaches) | `Op::InitializeGlobalBinding` (NEW, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.5 SetMutableBinding ( name, value, strict ) | 2, 4 | declarative / object | `set_global_binding` (GDI-1a, GDI-1b's reference, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.6 GetBindingValue ( name, strict ) | 2, 4 | declarative / object | `get_global_binding` (GDI-1a, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.9 GetThisBinding ( ) | 1 | — | the script frame's `this` (GDI-2) | ✓ | no |
| ECMA-262 §9.1.1.1.6 GetBindingValue ( name, strict ) | 2-3 | uninitialized → ReferenceError | `DeclarativeBinding` (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.1.5 SetMutableBinding ( name, value, strict ) | 2-5 | uninitialized → ReferenceError; mutable; immutable + strict → TypeError | `DeclarativeBinding` (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.2.6 GetBindingValue ( name, strict ) | 2-4 | missing → ReferenceError (3.b); 3.a not strict | `get_global_binding` (GDI-1a) | ✗ (3.a compat) | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2-4 | missing at the write → ReferenceError; Set(…, true) | `set_global_binding` (GDI-1a; GDI-1b for a held reference) | ✓ | yes |
| ECMA-262 §7.3.4 Set ( obj, propertyKey, value, throw ) | 2 | [[Set]] false, throw → TypeError | `set_global_binding` (GDI-1a) | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2.a, 6 | unresolvable + strict → ReferenceError; 2.b-2.d not strict | `set_global_binding` on an `Unresolvable` reference (GDI-1b) | ✗ (compat) | yes |
| ECMA-262 §6.2.5.5 GetValue ( refRecord ) | 2, 6 | unresolvable → ReferenceError | `get_global_binding` (GDI-1a) | ✓ | yes |
| ECMA-262 §13.5.3.1 Runtime Semantics: Evaluation | 2.a, 3 | unresolvable → "undefined"; uninitialized → ReferenceError | `typeof_global_binding` (GDI-1a, GDI-3) | ✓ | yes |
| ECMA-262 §6.2.5.8 InitializeReferencedBinding ( refRecord, value ) | — | global lexical | `Op::InitializeGlobalBinding` from `compile_pattern_store` (GDI-3) | ✓ | yes |
| ECMA-262 §15.7.15 Runtime Semantics: BindingClassDeclarationEvaluation | 4-5 | global class | `Op::InitializeGlobalBinding` from the class-declaration arm (GDI-3) | ✓ | yes |
| ECMA-262 §9.3.3 SetDefaultGlobalBindings ( realmRecord ) | 2.a-c | §19.1 value properties / §18 default | `define_global_property` (GDI-1a) | ✓ | no |
| ECMA-262 §19.1.4 undefined | — | { ¬W, ¬E, ¬C } (and §19.1.2 Infinity, §19.1.3 NaN) | `PropertyAttrs::BUILTIN` (GDI-1a) | ✓ | no |
| ECMA-262 §19.1.1 globalThis | — | { W, ¬E, C } | `PropertyAttrs::METHOD` (GDI-1a) | ✓ | no |
| ECMA-262 §16.1.1 Static Semantics: Early Errors | — | var-boundary function duplicates allowed; block duplicates rejected | `ScopeState::add_binding` (GDI-2) | ✓ | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | `=` 1.a, 1.d, 1.e | unresolvable at the left side, resolvable after the right | `compile_assignment` → `Op::ResolveGlobal` / `Op::SetGlobalRef` (GDI-1b) | ✗ (patterns: `#11-vm-assignment-target-completeness`) | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | compound 1-4, 9 | unresolvable throws at GetValue, before the right side | `compile_assignment` (GDI-1b) | ✓ | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | logical 1-3, 5, 6 | short circuit / assign | `emit_logical_assign_tail`, `LogicalStore::GlobalRef` (NEW, GDI-1b) | ✓ | yes |
| ECMA-262 §13.4.2.1 Runtime Semantics: Evaluation | 1-8 | ToNumeric, then PutValue on the same reference | `Op::IncGlobal` / `Op::DecGlobal` (GDI-1b) | ✗ (BigInt: R-6) | yes |
| ECMA-262 §14.3.2.1 Runtime Semantics: Evaluation | 2, 5 | ResolveBinding before the initializer | the `var` arm of `compiler/stmt.rs` (GDI-2) | ✓ | yes |
| ECMA-262 §14.3.3.3 Runtime Semantics: KeyedBindingInitialization | 2 | ResolveBinding before GetV and the default | `compile_pattern_store` (GDI-2) | ✓ | yes |
| ECMA-262 §8.6.3 Runtime Semantics: IteratorBindingInitialization | SingleNameBinding 2 | ResolveBinding before the iterator step and the default | `compile_pattern_store` (GDI-2) | ✓ | yes |
| ECMA-262 §14.2.1 Static Semantics: Early Errors | — | a lexical name also in VarDeclaredNames, both orders | `ScopeState` (GDI-2) | ✓ | yes |
| ECMA-262 §14.12.1 Static Semantics: Early Errors | — | the same over a CaseBlock | `ScopeState` (GDI-2) | ✓ | yes |
| ECMA-262 §14.7.4.1 Static Semantics: Early Errors | — | `for (let x;;) { var x }` | `ScopeState` (GDI-2) | ✓ | yes |
| ECMA-262 §14.7.5.1 Static Semantics: Early Errors | — | `for (let x of o) { var x }` | `ScopeState` (GDI-2) | ✓ | yes |
| ECMA-262 §10.2.11 FunctionDeclarationInstantiation ( func, argList ) | 14 | duplicates allowed, the last one wins | `ScopeState::add_binding` (GDI-2) over B(a)'s `instantiate_functions` | ✗ (the other steps untouched) | yes |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value 3.7, 3.9 | not a FunctionBody → null; parameter `event` | P0b-VM-1's `compile_function_expression` (GDI-2: cell S22 only) | ✗ (R-2) | yes |
| WHATWG HTML §10.3.1 Importing scripts and libraries | 6.2 | the imported script's var / function persist; its GDI error rethrown | `native_import_scripts` → `run_script` (GDI-2) | ✓ | yes |
| Web IDL §3.8 Platform objects implementing interfaces | define the global property references 3.1.3 | DefineMethodProperty(target, id, interfaceObject, false) | `define_global_property` (GDI-1a) | ✓ | no |
| Web IDL §3.7.6 Attributes | define the attributes 1.4-1.7 | accessor { E, C unless unforgeable } | `install_window_own_members` (NEW, GDI-1b) | ✗ (R-1) | yes |
| Web IDL §3.7.6 Attributes | attribute setter 4.5.8 | [PutForwards]: Get, TypeError if not an object, Set | the `location` setter (GDI-1b) | ✓ | yes |
| Web IDL §3.7.7 Operations | define the operations 1.4 | { W, E, C } | `PropertyAttrs::DATA` (GDI-1a) | ✗ (R-1: prototype-placed ones) | no |

**Breadth**: K = 3 (ECMA-262, WHATWG HTML, Web IDL), M = 57 → SPLIT-DEFAULT; split into the four children above
(GDI-1a: 13 rows, GDI-1b: 9, GDI-2: 23, GDI-3: 18, counting a row once per child that touches it). GDI-2 is the widest
and stays one PR: its early errors must not land after its global properties. GDI-1a's own coverage map (12 rows) is §3 of
`docs/plans/2026-12-vm-global-object-record.md`; its rows stay here because the later children extend the same functions.

### §3.1 User-input touch audit

Every "yes" row takes page script: a declaration list, and the global object's own-property state another script
left (`Object.defineProperty`, `Object.preventExtensions`, `delete`, plain assignment). The throw path of Set exists at base: `ordinary_set`
returns a TypeError for a non-writable property and for a getter-only accessor (`vm/ops_property.rs:421-446`), so
`set_global_binding` reaches it and builds none (GDI-1a memo G5; cell W5).

## §4. The children

### §4.1a GDI-1a — the object record (3 days)

Carved out: `docs/plans/2026-12-vm-global-object-record.md` (2026-12-24) holds its decisions, change list, attribute table, tests, cost
conditions and definition of done.

### §4.1b GDI-1b — the Window's names and the held reference (2 days)

**Changes.**
- `vm/host/window.rs`: `install_window_own_members` (NEW) replaces `install_window_self_ref` (`:614-618`) and runs at the
  same place in `register_globals`' Window arm. It defines umbrella D-10's table on `global_object`. `top` leaves
  `WINDOW_RO_ACCESSORS`, `name` leaves `WINDOW_RW_ACCESSORS` (the list is then empty and goes), and
  `install_event_handler_attrs` gets `global_object` as its target. `PropertyAttrs::WEBIDL_UNFORGEABLE_ACCESSOR` (NEW,
  `vm/shape.rs`, { E, ¬C }, accessor).
- `vm/host/location.rs:324-326`: the map insert becomes `VmInner::location_instance` (NEW); the `location` setter (NEW)
  does the [PutForwards] steps: Get `location`, TypeError if not an object, `Set(Q, "href", V, false)`. A worker's
  `location` stays GDI-1a's data property (plain `readonly` in the IDL, R-1).
- `vm/host/globals.rs:39-50` `install_document_global` and its call (`vm/vm_api.rs:361`) removed. `Vm::bind` instead writes
  `VmInner::associated_document` (NEW) = the wrapper from `create_element_wrapper`. `bind_worker` writes nothing.
  `vm/gc/collect.rs` adds both new fields to the root list that holds `screen_instance` (`:466`).
- `vm/host/worker_scope.rs:51` and the service worker scope's `on*` install (`vm/host/service_worker/mod.rs`): the target
  is `global_object` for the attributes of the [Global] interface only; WorkerGlobalScope's stay on the scope prototype
  (umbrella D-10).
- `bytecode/opcode.rs`, `bytecode/disasm.rs`, `vm/dispatch.rs`: `Op::ResolveGlobal`, `Op::SetGlobalRef` (each a u32
  name and a u32 inline cache slot), `Op::IncGlobal` / `Op::DecGlobal` (the same, then a u8 prefix) (all NEW), one arm each, with rows in every exhaustive
  classification.
- `compiler/expr_assign.rs` `compile_assignment` (`:201-246`): when `resolve_identifier` answers `Global`, umbrella D-9's
  lowerings for `=`, `op=` and the logical forms. `LogicalStore::GlobalRef` (NEW): `ref_slots()` 1. The `Global` arm of
  `compile_identifier_store` then has no assignment caller; what is left of it serves the `for` heads.
- `compiler/expr_ops.rs:198-212`: the `Global` arm emits `Op::IncGlobal` / `Op::DecGlobal`.
- Re-expected: `vm/tests/tests_window_iframe_props.rs:169` `name_accessor_lives_on_window_prototype` (`name` is now own);
  `vm/tests/tests_document_global.rs:31/89/102` and `vm/tests/tests_gc_audit.rs:205` read `document` through `vm.eval`,
  because `Vm::get_global` calls no getter. `iframe_accessors_live_on_window_prototype` (`:84`) reads `parent` and stays.
- New file `vm/tests/tests_global_reference.rs` (NEW) for W8-W12; W1-W7 go in `vm/tests/tests_window_global.rs`.

**Cells** (bound Window unless stated):
- W1 for `window`, `document`, `location`, `top`: `typeof d.get === 'function' && d.enumerable === true && d.configurable
  === false` for the own descriptor `d`, `d.set === undefined` except for `location`; and `delete globalThis.document`
  throws a TypeError — red → green.
- W2 `document.mark = 1`, unbind, bind the same document again, collect: `document.mark === 1` and the four descriptors
  are unchanged. Then (Rust) the same VM bound to a second document: `document` is the second one's wrapper and the
  getter's identity is the same — red (a data property re-written by each bind) → green.
- W3 `name` is an own accessor, configurable, with a setter; `window.name = 'a3'; name === 'a3'`; `'name' in
  Object.getPrototypeOf(window)` is false — red → green.
- W4 (a page with an http URL) `location = '#w4'` enqueues one navigation to that URL, and `location` is still the
  same object — red (the map value is replaced by the string) → green.
- W5 `try { window = 1; false } catch (e) { e instanceof TypeError }` → true; the same for `document` and `top` — red for
  `window` and `document` → green.
- W6 `Object.getOwnPropertyDescriptor(globalThis, 'onload').set` is a function, and a handler set by `window.onload = f`
  still fires — red for the first, both for the second.
- W7 (worker) `typeof document === 'undefined' && !('document' in globalThis)`; `onmessage` is own and
  `onerror` is not (it is on the scope prototype) — both, red, guard.
- W8 `try { m8 = (globalThis.m8 = 1, 2); 'none' } catch (e) { e instanceof ReferenceError && globalThis.m8 === 1 }` →
  true: the right side ran, its property stays, the assignment throws — red (writes 2) → green.
- W9 `globalThis.g9 = 1; try { g9 = (delete globalThis.g9, 2); false } catch (e) { e instanceof ReferenceError && !('g9' in
  globalThis) }` → true — both (guard for the second HasProperty).
- W10 `try { n10 += (globalThis.ran10 = 1) } catch (e) { e instanceof ReferenceError && !('ran10' in globalThis) }` → true,
  the same with `??=`, — both. `globalThis.q10 = 1; [q10 ||= 2, 3].join() === '1,3'` and `q10 &&= 5` → 5 — both (the
  reference slot leaves the stack on both paths). `try { n10b ||= 1 }` → ReferenceError — both.
- W11 `globalThis.s11 = '5'; s11++` → 5 and `s11 === 6`; `--s11` → 5 — red (`"51"`) → green. With `globalThis.o11 = {
  valueOf() { delete globalThis.o11; return 1 } }`, `o11++` throws a ReferenceError — red → green.
- W12 in a function, `let l = '5'; l++; l` → 6, and `x = v` on a local emits no `ResolveGlobal` (compiler test) — both.

**Mutants**: MW1 `Op::ResolveGlobal` emitted after the right side → W8. MW2 `Op::ResolveGlobal` throws on `Unresolvable` →
W8 (`m8` absent). MW3 `set_global_binding` skips the second HasProperty → W9. MW4 `Vm::bind` defines `document` as data →
W1, W2. MW5 `document` configurable → W1 (and S17 in GDI-2). MW6 the `location` setter replaces instead of forwarding →
W4. MW7 `update_global_binding` without the numeric conversion → W11. MW8 the short-circuit path without `PopUnder` → W10.

**DoD.** All cells green. `git grep -n -w install_document_global -- crates` → 0 (control at `043d3d59`: 3 lines).
`git grep -n -w define_global_property -- crates/script/elidex-js/src/vm/vm_api.rs` → `Vm::set_global*` only, reviewed on the
diff: no call is reachable from `Vm::bind` or `bind_worker`. `mise run ci` green.

### §4.2 GDI-2 — ScriptEvaluation, var and function declarations (3.5 days)

**Changes.**
- `vm/interpreter.rs` `run_script` (`:85-88`): ScriptEvaluation. Doc: §16.1.6 steps 6-7 / 12-13 / 17 and HTML "run a
  classic script" step 7; `this` = `JsValue::Object(self.global_object)` through R-JS-1's `FrameThisEnv::bound` (R-JS-1 surface) — GetThisEnvironment reaches the global environment, GetThisBinding §9.1.1.4.9 returns [[GlobalThisValue]],
  which is the global object (InitializeHostDefinedRealm step 14.a; umbrella R-3). `eval`'s and `run_function`'s docs
  name it.
- `compiler/resolve.rs` `build_function_scopes` (`:233-253`): no local for a `Var` or `Function` binding of scope 0 when
  `scopes[0].kind == ScopeKind::Global`. Doc: GlobalDeclarationInstantiation steps 16-17 put them in the object record.
- `compiler/expr_function.rs` `instantiate_functions` (B(a)'s): §1.3's script-root case, which builds §1.2's table; `Constant::GlobalDeclarations` (NEW) and `GlobalDeclarations` (NEW) in
  `bytecode/compiled.rs`; `bytecode/disasm.rs` prints it.
- `bytecode/opcode.rs`: `Op::GlobalDeclarationInstantiation` (NEW), u32 operand (`operand_size`), and its row in every
  exhaustive classification at the base (R-JS-1's `Op::reads_this_environment` (R-JS-1 surface): does not read the this-environment).
- `vm/dispatch.rs`: the arm calls `global_declaration_instantiation(func_id, idx)`.
- `vm/global_env.rs`: §1.1's GDI-2 functions. `global_declaration_instantiation`: steps 8.a.iv (over `functions`) and
  10.a.i.1 (over `vars`) — checks only, all before step 16; then step 16 (for each name, CreateGlobalFunctionBinding
  with the matching closure from the stack, attributes `{value, W, E, ¬C}` or `{value}`, then Set) and step 17
  (CreateGlobalVarBinding: own or non-extensible → nothing, else `{undefined, W, E, ¬C}`); then pops the closures.
  `PropertyAttrs::GLOBAL_BINDING` (NEW) (`vm/shape.rs`, `{W, E, ¬C}`). Each AO's `deletable` argument is not a
  parameter: core passes `false` only (umbrella D-6); the doc names the sloppy-eval caller that would add it.
- D-5's duplicate-function rule is on main already (`scope/mod.rs` `ScopeState::add_binding`); S10 and S19 guard it.
- `scope/mod.rs`, `scope/visitor.rs:586-602`: umbrella D-5's walk. `ScopeState::declare_var` (NEW) goes from the current
  scope to `var_scope()`, errors on a lexical binding of the name in a scope it passes (it replaces `check_var_catch_conflict`,
  whose exception for a catch parameter that is one identifier it keeps), records the name in
  `Scope::var_names_through` (NEW), then calls `add_binding` on the target. `add_binding` of a lexical kind checks the set
  of its own scope.
- `compiler/stmt.rs` (the `var` arm) and `compiler/stmt_destructure.rs` `compile_pattern_store`: a `Var` target that resolves
  to `Global` uses `Op::ResolveGlobal` before the initializer, or before the value read and the default for a pattern
  element; the pattern keeps the reference in a temporary local, as it does for a computed key today.
- Re-expected (cell S15): `vm/tests/tests_clone_node.rs` `clone_node_allocates_distinct_entity` (`:200-233`) declares
  `var orig` / `var clone` and reads them by name in the later evals; the comment `:206-210` goes.
  `vm/tests/tests_base_href.rs` `base_element_reparented_mid_document_updates_first_base_winner` (`:456`) reads `a`
  / `b` by name in its later evals instead of `globalThis.__phase1_*`; the comment `:462-463` goes.
  `crates/script/elidex-js/benches/dom_collection.rs:130-134`'s comment says function declarations persist (the
  bootstrap may keep `globalThis.X =`; the comment must not state the old behaviour).
- Re-expected, because they pin the old error or the local form: `scope/tests.rs:699`
  `duplicate_function_declaration_error` (becomes a block case); `compiler/resolve.rs:481` `local_var`;
  `compiler/mod.rs:242` `compile_var_decl`, `:270` `compile_for_loop`, `:358` `compile_assignment`, `:364`
  `compile_compound_assignment` (by-name opcodes, or the source moved inside a function where the test is about locals);
  `compiler/resolve.rs:530` `var_not_tdz` (moved inside a function, otherwise its loop runs over nothing); the comment of
  C1-7 in `vm/tests/tests_this_environment.rs:255-258`.
- New file `vm/tests/tests_script_evaluation.rs` (NEW) + `mod` line; S13 goes in `vm/tests/tests_worker.rs` beside
  `import_scripts_fetches_validates_and_runs` (`:308`), reusing `with_worker_vm` / `js_response` / `eval_bool_on`.

**Cells** (each across separate `vm.eval` calls on one VM unless it says one script):
- S1 `var ready = true` / `typeof ready` → `"boolean"` — red (`"undefined"`) → green.
- S2 (engine, bound window) `var ready2 = 5` / `window.ready2 === 5 && globalThis.ready2 === 5` — red → green.
- S3 `function f(){ return 1 }` / `f()` → 1 — red (umbrella P-1: a local; the second eval throws ReferenceError) →
  green.
- S4 descriptors after `var v; function g(){}`: `v` → `{writable: true, enumerable: true, configurable: false}`, `g` the
  same — red → green.
- S5 `var keep = 1` / `var keep; keep` → 1 (CreateGlobalVarBinding is a no-op on an own property) — red → green.
- S6 `Object.defineProperty(globalThis, 'nf', { value: 1, writable: false, enumerable: false, configurable: false })` /
  `var before6 = 1; function nf(){}` → the second eval is `Err` with a TypeError, and a third eval
  `'before6' in globalThis` → false (all-or-nothing) — red (no check; and `before6` is a local) → green.
- S6b (worker) `globalThis.f6 = 1` / `Object.preventExtensions(globalThis)` / `function f6(){} var n6` → TypeError at
  10.a.i.1.b: the function passes 8.a.iv, the var fails. Afterwards `f6 === 1`, its descriptor is still { W, E, C } and
  `'n6' in globalThis` is false — red → green. S6 cannot show this, since it fails at step 8.
- S7 `function undefined(){}` → TypeError; afterwards `undefined === void 0` — red (accepted, as a local) → green.
  Needs GDI-1a (the own non-configurable `undefined`).
- S8 (worker: on a Window `preventExtensions` must itself throw, umbrella R-3) `Object.preventExtensions(globalThis)`
  / `var z8` → TypeError; and on a fresh VM, `var parseInt; typeof parseInt` → `"function"` (own property:
  CanDeclareGlobalVar true, CreateGlobalVarBinding no-op) — red → green for both halves.
- S9 one script `var a9; function b9(){}`, then `Object.keys(globalThis).filter(k => k === 'a9' || k === 'b9').join()`
  → `"b9,a9"` (step 16 before 17) — red (neither is a property) → green.
- S9b (GC) the same with three function declarations whose bodies are large enough to force a collection at the second
  `Op::Closure` (the `tests_coroutine_creation_gc.rs` pattern of forcing GC at allocation k); afterwards each function
  returns its own constant — green (new code; guards that the closures on the stack are roots).
- S10 one script `function d(){ return 1 } function d(){ return 2 } d()` → 2; inside a function body the same → 2;
  `{ function e(){} function e(){} }` stays a SyntaxError (block; control); a module root (`compile` over
  `parse_module`, compile-only) stays a scope error — red (scope error) → green for the first two, both for the controls.
- S11 one script `var e11 = 1; function e11(){}`, then `typeof e11` → `"number"` (step 16 creates the function, the var
  statement assigns) — red (local) → green.
- S12 `this === globalThis` → true; `(() => this)() === globalThis` → true — red (`undefined`) → green.
- S13 (worker, `vm/tests/tests_worker.rs`) a helper body `var importedVar = 42; function importedFn(){ return 7 }`;
  after `importScripts('helper.js')`, `importedVar === 42 && importedFn() === 7` — red → green.
- S13b (worker) a helper body `function undefined(){}` → `try { importScripts('bad.js') } catch (e) { e instanceof
  TypeError }` → true (run a classic script with rethrow errors, step 8.1) — red → green.
- S14 an inline event handler attribute still compiles and fires: `vm/tests/tests_event_handler_attrs.rs`,
  `tests_event_handler_attrs_once.rs` (`c4_first_insertion_keeps_compiled_handler`, `:90`),
  `tests_event_handler_attrs_scripting_gates.rs`, `tests_event_handler_attrs_window_delegating.rs` unchanged — both. (No
  test names `lazy_compile_handler`, so a grep for it finds none.)
- S14b a module root compiles to today's bytecode (a compiler unit test: `compile` over `parse_module("export function
  m(){}")` emits no `GlobalDeclarationInstantiation`) — both.
- S15 the two re-expected tests (Changes) — green, and red if GDI-2's resolver change is reverted (mutant M2-7).
- S17 (bound Window) `globalThis.ran17 = 1; function document(){}` → `Err` TypeError; then `'ran17' in globalThis` is false
  and `document.nodeType === 9`; the same for `window`, `location`, `top` — red (accepted, as a local) → green.
- S18 (bound Window) `var name = 1` / `typeof name === 'string' && name === '1' && window.name === '1'`; `var onload =
  function () {}` sets the Window's handler; `var location; location === window.location` (nothing changes) — red for the
  first two → green. (Worker) `var onmessage = f` registers the handler — red → green.
- S19 duplicates in the other var boundaries: `class C { static { function f(){ return 1 } function f(){ return 2 } this.n =
  f() } } C.n` → 2, and `(() => { return g(); function g(){ return 1 } function g(){ return 2 } })()` → 2 — red (scope
  error) → green. That their functions exist at all, and the static block's isolation and capture, are B(a)'s tests and are
  not repeated here.
- S21 one script each: `globalThis.ran21 = 1; { let x21; var x21; }`, the same with `{ var x21; let x21; }`, `{ function
  x21(){} var x21 }`, `{ let x21; { var x21 } }`, `switch (1) { case 1: let x21; var x21 }`, `for (let x21;;) { var x21 }`,
  `for (let x21 of []) { var x21 }` → SyntaxError, then neither `ran21` nor `x21` is in `globalThis` — red (they run) →
  green. Controls, both: `{ let x } var x`; `try {} catch (e) { var e }` keeps its present answer.
- S22 an element with `onclick` = `}); var trapped = 1; (function(){`: reading `el.onclick` → null, `'trapped' in
  globalThis` is false, and a later `var trapped = 2` works; the same with `let trapped` (then `let trapped = 2` runs) —
  red → green. Controls, both: `return false`, `// end comment`, `if (event) { this.hit = 1 }`.
- S23 (Rust, growth) 70 scripts of 1,000 distinct `var` each, every name read back by a last script; the shape count does
  not grow with the names; §6's ratios measured on this form too — green (new code; the shaped-global mutant, GDI-1a memo §6).
- S24 one script `globalThis.seen24 = 0; var { a: r24 = (seen24 = 1) } = {}; var [t24 = 2] = []; [r24, t24, seen24].join()`
  → `"1,2,1"` — both (guard: the reference kept in the temporary local is consumed, and the operand stack is level). Which
  binding a pattern writes when one appears during the default is L22's.
- S25 `var s25 = '5'; s25++; s25` → 6 — both (a local at base, `Op::IncGlobal` after; without GDI-1b it would turn into
  `"51"`).
- S16 `let L16 = 1` / `typeof L16` → `"undefined"` — both at GDI-2 (the lexical axis is untouched, umbrella §5); a
  comment names GDI-3 as the child that flips it (GDI-3's L1).

**Mutants**:
- M2-1 create each function binding inside the step-8 loop, before step 10's checks → S6b.
- M2-2 step 17 before step 16 → S9.
- M2-3 `PropertyAttrs::DATA` for global var bindings → S4.
- M2-4 `this` = `undefined` in `run_script` → S12.
- M2-5 D-5 not applied (the conflict at every scope) → S10.
- M2-6 step 8 scanned forward (first declaration wins) → S10 (`d()` → 1).
- M2-7 `build_function_scopes` keeps root var locals → S1, S15.
- M2-8 the closures popped before step 16: survives, no cell can tell. Steps 16 and 17 allocate no object, so nothing collects
  there; S9b's collections are at the `Op::Closure`s, whose earlier results are on the stack.
- M2-9 the duplicate rule lifted for the script root only → S10 (function body), S19.
- M2-10 the script root keeps B(a)'s `Op::Closure` / `Op::SetGlobal` form → S3, S4.
- M2-11 the walk checks only the block that holds the `var` → S21 (`{ let x21; { var x21 } }`). M2-12 the set is not
  recorded → S21 (the `var` first order).
- M2-13 the handler body compiled with `compile_script` again (P0b-VM-1's check undone) → S22.
- M2-14 `document` installed configurable → S17.

**DoD.** All cells green. `git grep -n -w GlobalDeclarationInstantiation -- crates/script/elidex-js/src` → the op's
definition, its classification rows, its emit, its arm and docs (control at base: 0); `git grep -n -P
'run_function\(' -- crates/script/elidex-js/src/vm` → its definition and `run_script` only (control at base: the same
two, `vm/interpreter.rs:87/301`); `/usr/bin/grep -rn -i -e 'not persist' -e "don't persist" -e 'own script scope'
crates/script/elidex-js` → 0 (control at base: `tests_clone_node.rs:209`, `tests_base_href.rs:463`,
`dom_collection.rs:132`); `git grep -n 'function (event)' -- crates/script/elidex-js/src/vm/host` → 0 in code (control at base:
`event_handler_attrs.rs:684`); the module-root guard S14b; the growth conditions and the benchmark reading (§6); `mise run ci` green.

### §4.3 GDI-3 — the declarative record (3 days)

**Base.** `#11-vm-const-assignment-runtime-throw` and B(a) (`#11-vm-compiler-skips-analyzed-scopes`) are on main since before
GDI-1a, so GDI-3 waits for GDI-2 only. It relies on B(a) entering every scope: otherwise a name declared in a `switch` or
`finally` body would be resolved from the root scope and become a global binding by accident (umbrella §1.1; guards L18-L20).

**Changes.**
- `vm/global_env.rs`: `GlobalDeclarativeRecord` (NEW): a `Vec` of `DeclarativeBinding`s and a map from `StringId` to the
  position; `DeclarativeBinding` (NEW): `{ value: Option<JsValue> (None = uninitialized), mutable: bool }` with
  `get_value` (§9.1.1.1.6 steps 2-3), `set_mutable` (§9.1.1.1.5 steps 3-5; every binding here is strict — a `const` was
  created with `strict = true` and core code is strict — so step 5 always throws), `initialize` (InitializeBinding). The
  first two answer with `BindingRefusal` (NEW), which `VmInner` turns into the ReferenceError or the TypeError that
  names the binding. The type's doc states umbrella D-2's edge: this is the first form of the cell umbrella C takes
  over, C extends it, and module environments (unit M1, after GDI-3) hold their bindings in it; neither mints a second
  binding state. It names no global-record concept, so both can use it as it is. `get_global_binding`,
  `set_global_binding`, `update_global_binding` and `typeof_global_binding` ask the record first (§9.1.1.4.1 / .5 / .6
  step 2); a write goes through `set_mutable`, which checks TDZ and `const` at the write. (1b-R adds
  `resolve_global_binding` and `GlobalReference` (NEW); `set_global_binding` then takes the reference.) `initialize_global_binding` (NEW) is §9.1.1.4.4
  step 2. `global_declaration_instantiation` gains steps 3 (3.a HasLexicalDeclaration, 3.b HasRestrictedGlobalProperty —
  an own `[[GetOwnProperty]]` read of `global_object`, absent or configurable → false — 3.d SyntaxError), 4 (4.a over
  var and function names) and 15, in the spec's order: 3, 4, then GDI-2's 8 and 10, then 15, 16, 17.
- **The inline caches of global names.** Core never deletes a declarative binding and the record's `Vec` only grows, so
  a position (an index, never a pointer) names one binding for the life of the VM. `LayoutId::Declarative` (NEW,
  `vm/ic.rs`) stands for the record: a miss that finds the name there caches that layout, the position and
  `ICHolder::Own`; a position above `u16` is not cached. No property storage has that layout, so no property cache can
  hit on such an entry. A hit (`ic_declarative` (NEW), the one guard of the record, for reads, writes and updates) reads
  the binding itself: an uninitialized one, and for a write an immutable one, leaves the fast path, which throws. An
  entry for the object record has to stop hitting when the declarative record gains its name. Step 15 sees to that: when
  it creates at least one binding, which is after every check of §16.1.7, the global object loses its layout number (a
  global object that still has a shape becomes a dictionary). A hit on the object record therefore needs no guard for
  shadowing, only the comparison that tells the two records apart, and a refused script changes neither the record nor
  a cache. `Op::InitializeGlobalBinding` runs once for each declaration and has no cache. `typeof` has none either.
- `vm/mod.rs`: `VmInner::global_declarative: GlobalDeclarativeRecord` (NEW) + doc; `vm/init.rs`: its init.
- `vm/gc/roots.rs`: `GcRoots::global_declarative` (NEW); root (d), which marks the global object, marks every
  initialized binding's value too;
  `vm/gc/collect.rs`: the literal's field.
- `compiler/resolve.rs` `build_function_scopes`: no local for any binding of a `Global` root (GDI-2's rule widened to
  `Let`, `Const`, `Class`, so that the scope alone decides: `ScopeAnalysis::declares_globals` (NEW)).
- `compiler/expr_function.rs` `instantiate_functions`: §1.2's `lexical` filled from the root's `Let` / `Const` / `Class`
  bindings (`is_const` for `Const`).
- `compiler/expr_assign.rs` `compile_identifier_store`, `Global` arm, for an initialization: `Let` / `Const` →
  `Op::InitializeGlobalBinding` (InitializeReferencedBinding §6.2.5.8, from LexicalDeclaration evaluation §14.3.1.2);
  `Var` → `Op::SetGlobal` (GDI-2's, unchanged). `compiler/stmt.rs` class declaration → `compile_pattern_store` as for a
  `let` (BindingClassDeclarationEvaluation §15.7.15), so its own copy of the store goes. Every other `Global` store is an
  assignment and is unchanged: `Op::SetGlobal`, also for a `for` head (`compiler/stmt_loop.rs:348`), which asks the
  record first through the same function. A `for (let …)` head is a loop-scope local, not a root binding.
- `bytecode/opcode.rs`: `Op::InitializeGlobalBinding` (NEW), u32 operand, its classification rows; `vm/dispatch.rs`
  arm → `initialize_global_binding`.
- `vm/vm_api.rs` `Vm::get_global`: the declarative record first (an uninitialized binding → `None`).
- Re-expected: `vm/tests/tests_url.rs:829-831` (the `searchParams` back-edge test) declares `let p` and reads it in the
  later eval; the comment goes. `vm/tests/tests_this_environment.rs` C1-7 uses a top-level `let`. The census of §9 Q-5:
  each test that reuses one VM with a repeated top-level `let` / `const` / `class` name (or `let` after `var`) is fixed
  in its fixture (distinct names or a fresh VM), listed in the PR body with the reason "cross-script redeclaration is a
  SyntaxError (GlobalDeclarationInstantiation step 3.a / 3.d / 4.a)".
- Re-expected: `compiler/resolve.rs:489` `local_let_const` and `compiler/mod.rs:248` `compile_let_decl` (locals only inside a
  function now); `vm/tests/tests_closure_resolution.rs:147` (`let top = 3` at top level is a SyntaxError on a Window: the
  name changes).
- New file `vm/tests/tests_global_lexical.rs` (NEW) + `mod` line: the cells, and the tests of the caches.

**Cells**:
- L1 `let L1 = 1` / `typeof L1 === 'number' && L1 === 1 && globalThis.L1 === undefined` — red (`L1` unresolvable) →
  green. GDI-2's S16 flips with it (re-expected to `"number"`).
- L2 `let r = 1` / `let r = 2` → the second eval `Err` SyntaxError; third eval `r` → 1 — red (runs) → green.
- L3 `var v3` / `let v3` → SyntaxError (3.d: a var property is non-configurable) — red → green.
- L4 `let v4` / `var v4` → SyntaxError (4.a); `let f4` / `function f4(){}` → SyntaxError (4.a) — red → green.
- L5 `globalThis.p5 = 1` / `let p5 = 2; p5` → 2 / `p5 === 2 && globalThis.p5 === 1` (note 2: a direct property is
  shadowed; declarative first) — red → green.
- L6 one script each: `let undefined = 1`, `const NaN = 0`, `class Infinity {}` → SyntaxError (3.d) — red (they run as
  locals) → green. Needs GDI-1a.
- L7 `var okv; let undefined;` → SyntaxError, then `'okv' in globalThis` → false — red → green.
- L8 one script `function rd(){ return tz } let ok8; try { rd() } catch (e) { ok8 = e instanceof ReferenceError }
  let tz = 1; ok8` → true — red (an upvalue read, no TDZ: `#11-vm-upvalue-tdz-check`) → green. Control, both: the same
  shape inside a function body stays as it is (that slot's).
- L9 `let pt = (() => { throw 1 })()` → `Err`; then `try { typeof pt; false } catch (e) { e instanceof ReferenceError }`
  → true; `let pt = 2` → SyntaxError (3.a); `try { pt = 3; false } catch (e) { e instanceof ReferenceError }` → true —
  red → green.
- L10 `const c1 = 1` / `try { c1 = 2; false } catch (e) { e instanceof TypeError }` → true; one script `const c2 = 1;
  try { c2 = 2 } catch (e) { e instanceof TypeError }` → true (a runtime TypeError, not a CompileError) — red (the
  first: ReferenceError, unresolvable) → green; the second is green already once
  `#11-vm-const-assignment-runtime-throw` has landed (a CompileError before it) and is then a guard.
- L11 `typeof notDeclaredAnywhere === 'undefined'` — both (guard).
- L12 `class K {}` / `typeof K === 'function' && globalThis.K === undefined` — red → green.
- L13 (GC; also a `const` and a class) `let held = { tag: 42 }`; `vm.inner.collect_garbage()` and allocation churn;
  `held.tag === 42` — red (unresolvable) → green; mutant M3-5.
- L14 `let n = 1; function get(){ return n }` / `n = 5; get()` → 5 — red → green.
- L15 the re-expected `tests_url.rs` test — green; red under M3-7.
- L16 `function useLater(){ return later }` / `let later = 9; useLater()` → 9 — red → green.
- L17 `let [da, db] = [1, 2]` / `da + db` → 3 — red → green.
- L18 same name: one script `switch (1) { case 1: let x18 = 1; break } let x18 = 2; x18` → 2, and a later script reads 2;
  with `const` inside the `switch` the same — both at a base that holds B(a) (guard for the dependency).
- L19 different name: `switch (1) { case 1: let y19 = 1; break } typeof y19` → `"undefined"`, also in a later script; and
  inside the case `y19` reads 1 — both, guard as L18.
- L20 `try {} finally { let z20 = 1 } let z20 = 2; z20` → 2, and the same for a `catch` body and a `try` body — both: a
  regression guard for B(a), which owns the scopes of `try`.
- L21 (bound Window) one script each: `let window = 1`, `let document = 1`, `const location = 1`, `class top {}` →
  SyntaxError (3.d) and nothing is created; `let name = 1` runs (configurable), `name === 1`, `window.name === ''` — red →
  green. Needs GDI-1b.
- L22 (worker, `importScripts` as the right side) helper `let q22 = 5`: `globalThis.q22 = 1` / `q22 = (importScripts('q.js'),
  2)` → `globalThis.q22 === 1` and `q22 === 2` (the reference has the global environment, whose SetMutableBinding asks the
  declarative record at the write, §9.1.1.4.5 steps 1-2); helper `let m22 = 5`: `m22 =
  (importScripts('m.js'), 2)` → ReferenceError and `m22 === 5`; `globalThis.v22 = 1` / `var v22 = (importScripts('v.js'), 2)`
  with helper `let v22 = 5` → `globalThis.v22 === 1` and `v22 === 2`, and the same with `var { a: v22 = … } = {}` — red →
  green.

**Mutants**:
- M3-1 object record before the declarative record → L5.
- M3-2 step 4 skipped → L4.
- M3-3 step 15 creates initialized `undefined` bindings → L8, L9.
- M3-4 `const` created mutable → L10.
- M3-5 root (d) skips the record → L13 (to confirm red at the implementation head with forced reuse; precedent C1-9).
- M3-6 step 15 before step 3's checks → L7.
- M3-7 `build_function_scopes` keeps root lexical locals → L1, L15.
- M3-8 the `Object` arm of `set_global_binding` does not ask the declarative record → L22.
- M3-9 the `switch` arm or `compile_finalizer` does not enter its scope (B(a) undone) → L18-L20.
- For the caches: the layout number kept in step 15; the initialized check, or the `mutable` check, left out at a hit;
  the number taken away before the checks; step 15 before step 8; a position cut to `u16`.

**Cells of the caches** (one function's places, warm from `globalThis.x`): a later `let x` is what its read, write, `++`,
`--` and `typeof` reach, and `globalThis.x` keeps its value and still reads and writes by itself; every place throws in
the TDZ and for good after an initializer that threw; a write to a `const` throws each time; a value that only a cached
write put in the record survives a collection; the same for an inherited property and for a global object with a shape; a
refused script leaves the record, the layout number and the filled entries as they were; adding names changes no
position (a unit test in `vm/global_env.rs`).

**Limits**, against the PR's base (time / instructions): a top-level `s = s + i` loop with `let` 1.7 / 1.8, a top-level
`s = f(s)` loop with `let` 1.5 / 1.5, an ordinary inline script and the same loops inside a function 1.03 / 1.03.

**DoD.** All cells green; GDI-2's S16 re-expected. `/usr/bin/grep -rn -i -e 'script-local' -e 'not persist' -e "don't
persist" -e 'own script scope' crates/script/elidex-js` → 0 (umbrella §6 close check; control at base: the four P-8
sites); `git grep -n 'vm-script-global-declaration-instantiation' -- crates` → only what 1b-R is to do (none at GDI-3:
0; the slot stays open until 1b-R); `git grep -n -w DeclarativeBinding -- crates/script/elidex-js/src` →
`vm/global_env.rs` and the cache guard in `vm/dispatch_ic.rs` only; the census list in the PR body; the benchmark
reading (§6); `mise run ci` green.

## §5. Files and 1000-line verdicts

GDI-1a's files are re-counted at `0cea50198` in §8 of its own memo; where the two differ, that one is right. `vm/gc/trace.rs`
and the dictionary storage are no longer touched.

`git show 043d3d59:<f> | wc -l` for the files of the table and the five counts marked † (2026-12-20); the rest
`29f47113` (2026-12-01). Over 1000:

| File | Lines | Touch | Verdict |
|---|---|---|---|
| `vm/dispatch.rs` | 1119 | GDI-1a: the three global arms' bodies move to `vm/global_env.rs` (each arm one call; net about −45); GDI-1b: three arms, one call each; GDI-2 / GDI-3: one arm each | no prereq split: the opcode match is a flat case table (CLAUDE.md exemption) and GDI-1a shrinks the file |
| `vm/mod.rs` | 2755 | GDI-1a: the `globals` field removed, two `mod` lines added; GDI-1b: two fields + docs; GDI-3: one field + doc | no seam for these touches; the decomposition is `#11-vm-inner-substruct-decomposition`'s |
| `vm/gc/collect.rs` | 1411 | GDI-1a: one `GcRoots` literal line removed; GDI-1b: two root entries; GDI-3: one added | no seam for a literal field; pre-existing size not this program's to split (the touch is one line, below a real cohesion question) |

Under 1000 and touched: `vm/value.rs` 963,
`vm/shape_ops.rs` 621, `vm/host/events.rs` 875, `vm/natives_json/parse.rs` 572, `vm/host/location.rs` 345,
`vm/host/globals.rs` 52, `vm/host/event_handler_attrs.rs` 706, `vm/host/worker_scope.rs` 493,
`vm/host/service_worker/mod.rs` 464, `compiler/expr_assign.rs` 477, `compiler/expr_ops.rs` 290, `compiler/expr_class.rs`
657, `compiler/expr_function.rs` 336, `compiler/function.rs` 504, `parser/function.rs` 596 (these at `043d3d59`,
2026-12-20), `vm/globals.rs` 973† (GDI-1a rewrites lines in place; DoD checks ≤ 1000), `vm/coerce.rs` 977†
(not touched unless `get_property`'s signature must change — not planned), `scope/mod.rs` 431, `scope/visitor.rs`
675, `compiler/mod.rs` 384, `compiler/resolve.rs` 545, `compiler/stmt.rs` 708†, `compiler/stmt_destructure.rs`
233, `bytecode/opcode.rs` 742†, `bytecode/compiled.rs` 231, `bytecode/disasm.rs` 229, `vm/interpreter.rs` 345†,
`vm/vm_api.rs` 776, `vm/init.rs` 866, `vm/shape.rs` (one constant), `vm/gc/roots.rs` 575, `vm/dispatch_ic.rs` 342,
`vm/dispatch_objects.rs` 448, `vm/ops_property.rs` 572, `vm/natives_object/descriptor.rs` 505,
`vm/natives_object/iteration.rs` 226, `vm/globals_install.rs` 176, `vm/globals_fundamentals.rs` 420,
`vm/globals_primitives.rs` 391, `vm/globals_errors.rs` 132, `vm/globals_async.rs` 107, `vm/host/window.rs` 810, the other
`vm/host/**` registration files (one line each, GDI-1a), `vm/tests/tests_clone_node.rs` 295, `vm/tests/tests_base_href.rs`
633, `vm/tests/tests_url.rs` 857, `vm/tests/tests_worker.rs`, `vm/gc/tests.rs` 695,
`crates/script/elidex-js/benches/dom_collection.rs` 219. New: `vm/global_env.rs`,
four test files. Each child re-runs
the counts at its base.

## §6. Cost: acceptance conditions and the benchmark reading

**Conditions (for `var` in GDI-2, S23).** GDI-1a's acceptance conditions are §5 of its own memo (loops and start-up, 1.05).
The growth conditions below were written for a base whose dictionary was searched linearly and whose slot number wrapped.
Main has since gained `PropertyDictionary` (`vm/value/dictionary.rs`: indexed, compacted at half) and the bound in
`begin_shape_transition`, so GDI-1a builds nothing for them and does not add the benchmark; a 70,000-name run through
`globalThis[...]` passes on main already. The existing benchmark cannot show them:
`benches/dom_collection.rs` calls `vm.get_global` outside the measured loop (`:147`) and its loop variables are function
locals. New benchmark `crates/script/elidex-js/benches/global_object_growth.rs` (NEW), N = 2,000 / 8,000 / 32,000, names
`g0 … gN`, number values, release build, each time the median of 15 runs:

| Condition | What runs | Threshold (growth rule) | Where |
|---|---|---|---|
| C-1 memory | add N globals one by one through `define_global_property` | `shapes.len()` unchanged for every N; entry vector ≤ 2 × live entries + 8 | GDI-1a memo G18; the unit tests of `vm/value/dictionary.rs` (CI) |
| C-2 no wrap | 70,000 globals, over several scripts of at most 10,000 names (R-5's limit), every one read back | all equal | cell S23 (CI) |
| C-3 add | time T(N) of adding N | T(4N) / T(N) ≤ 8 for both steps (linear 4, quadratic 16) | benchmark, PR body |
| C-4 delete | time of deleting all N, first to last, then last to first | T(4N) / T(N) ≤ 8 | benchmark, PR body |
| C-5 lookup after a delete | delete one global, then 1,000,000 reads by name spread over the N, through `get_global_binding` | time per read at 4N ≤ 2 × at N (indexed 1, scan 4) | benchmark, PR body |

C-1 and C-2 are counts and gate in CI. C-3 to C-5 are ratios on one machine in one run; they are not a CI gate, but the PR
does not land while one fails. A script-level form of C-3 (`for (let i = 0; i < N; i++) globalThis['g' + i] = i`, inside a
function) is reported beside it. The control that shows the failure needs
a base before `PropertyDictionary`.

**The write cache (GDI-2, PM 3282).** A top-level `var` was a frame local, and the loops of a script now read and write
the global object. `Op::SetGlobal`, `Op::IncGlobal` and `Op::DecGlobal` carry an inline cache slot, as `Op::GetGlobal`
does. The slot is filled by a miss that found an own data property. A hit needs the layout guard shared with reads
(`ic_guard`) and, read at each hit, that the property is still a writable data property: a dictionary keeps its layout
number when only attributes change. A hit writes the value in place and leaves the layout number alone. An update of a
Number checks the guard once; any other old value can run script in ToNumeric, so the write looks the name up again.

Limits, against the PR's base (time / instructions): a top-level `s = s + i` loop 1.7 / 1.8, a top-level `s = f(s)` loop
1.5 / 1.5, an ordinary inline script and the same loops inside a function 1.03 / 1.03. What remains above a frame local is
`#11-vm-global-var-access-cost`. Tests: `vm/tests/tests_global_write_cache.rs`.

**Reading, not a gate (each child).** `cargo bench -p elidex-js --bench dom_collection` before and after, in the PR body
(the toolchain version printed in the same command). The limits above are the gate.

## §7. Overlaps

- **R-JS-1** (landed, #952): GDI-2 uses its `FrameThisEnv::bound` for the global `this`, and its exhaustive
  `Op::reads_this_environment` gets a row for each new op. **R-JS-2, R-JS-3**: shared files, no contract; whichever lands
  second takes in main. They follow GDI-2 in the PM's order (umbrella §5).
- **`#11-vm-const-assignment-runtime-throw`**, then **B(a)** land before GDI-1a (umbrella §1.1). GDI-1b and GDI-2 edit compiler
  files B(a) has just rewritten, from a base that holds it.
- **X1**: the same compiler files, no contract; whichever lands second takes in main.
- **P0a-1** (landed `c74d6db8`): `with_call_mode` and the compile-error kinds (`VmInner::eval`) unchanged; the GDI
  errors are runtime SyntaxError / TypeError objects through `throw_error`, not `CompileErrorKind::Syntax` (a parse
  error stays a compile error).
- **Timer cadence PR-1 … PR-4**: `drain_timers` calls user callbacks with `this` = the global object
  (`vm/natives_timer.rs:496`); no shared code. Whichever lands second rebases.
- **CS cite-sweep lane**: none of its open units cites a file GDI rewrites a cite in (to confirm against its SSoT at each
  child's base).

## §8. Dates

Sized here: GDI-1a 3 days, GDI-1b 2 days, GDI-2 3.5 days, GDI-3 3 days (11.5 in all), each including its red-cell commit,
`/pre-push` and its one Codex code gate. GDI-2 has the block early errors and the resolve-first `var`
beside the instantiation; the body helper and the static block are B(a)'s. R-6 and R-4 (umbrella §8) are not in these sizes.
The order is umbrella §5's; calendar dates are the PM's, and the size is measured again after GDI-1a lands.

## §9. Facts to measure (scout questions; umbrella §9 has the program-wide ones)

- Q-1 **answered by a run** (2026-12-24): `'Array' in globalThis` is false at base.
- Q-2 **answered by reading**: Set's throw path exists (`vm/ops_property.rs:421-446`, §3.1).
- Q-3 **answered**: the list is §4 of the GDI-1a memo; it is R-1's starting list.
- Q-4 **answered**: S14 names the handler tests.
- Q-6 (GDI-1b) The tests that read a Window name through `Vm::get_global` besides the four listed in §4.1b, and any that read
  `document` before the first bind (there the getter answers `undefined`, where base throws a ReferenceError).
- Q-5 (GDI-3) = umbrella S-5 (the repeat-declaration census), run at GDI-3's red-cell commit.
- Answered here: umbrella S-3 — the worker `importScripts` fixture exists (`vm/tests/tests_worker.rs:308`,
  `import_scripts_fetches_validates_and_runs`, whose helper body `globalThis.imported = 42` is itself the workaround);
  S13 / S13b reuse it.

## §10. Measurements (provenance)

- Spec: umbrella §10's commands, plus (2026-12-01) `aoid ecma262` Set (§7.3.4), BindingClassDeclarationEvaluation
  (§15.7.15), InitializeBoundName (§8.6.2.1), InitializeReferencedBinding (§6.2.5.8); `heading ecma262 14.3.1.2`; `body
  ecma262` on `sec-set-o-p-v-throw`, BindingClassDeclarationEvaluation,
  `sec-let-and-const-declarations-runtime-semantics-evaluation`; `heading ecma262 19.1` (19.1.1 globalThis's attributes
  read with `body ecma262 sec-global-object`).
- Code (2026-12-01, `git show 29f47113:<path>` / `git grep … 29f47113`): §4's anchors; §5's line counts; the worker
  fixture (`vm/tests/tests_worker.rs:289-345`); `PropertyAttrs` constants (`vm/shape.rs:48-110`);
  `upsert_data_property` (`vm/shape_ops.rs:534`); `Constant` (`bytecode/compiled.rs:138-154`).
- 2026-12-20: spec by umbrella §10's second list; code at `043d3d59` by reading (the anchors of §4.1a's storage list, §4.1b,
  GDI-2's and GDI-3's added changes, the tests named as re-expected). No cell, test or benchmark was run.

## §11. Plan-review findings and where each is answered

| Finding | Answer | Section |
|---|---|---|
| CRIT 1 Window names | own accessors by `install_window_own_members`; `Vm::bind` writes `associated_document`, no property; the own descriptor is the only judge | umbrella D-10; §4.1b W1-W7; S17, S18, L21 |
| IMP 1 B(a) before GDI-3 | B(a) lands before GDI-1a; same-name, different-name and `finally` regression guards | umbrella §1.1, §5; §4.3 L18-L20 |
| IMP 2 left side first | `Op::ResolveGlobal` / `Op::SetGlobalRef`, `Op::IncGlobal` / `Op::DecGlobal`; per-form table | umbrella D-9; §4.1b W8-W12; S24, L22 |
| IMP 3 static block functions | B(a)'s `compile_body` and the block's own function scope; GDI-2 lifts the duplicate error | umbrella §1.1, D-5; §4.2 S19 |
| IMP 4 block early errors | `ScopeState::declare_var` walk and `var_names_through` | umbrella D-5; §4.2 S21 |
| IMP 5 cost | main's `PropertyDictionary`; conditions C-1 … C-5 | umbrella D-8; GDI-1a memo §5; §6; S23 |
| IMP 6 handler body | P0b-VM-1's `compile_function_expression` (PM 2183 moved the check there) | umbrella D-7; §4.2 S22 |
| MIN 1 the 87 lines | 80 inserts, 6 read-backs, 1 comment; read-backs use the returned id | umbrella P-6; GDI-1a memo §1.1 |
| MIN 2 tests | re-expected tests named; S6b for step 10 | §4.1b, §4.2, §4.3 |
| MIN 3 WindowProxy | S8 and S6b run in a worker; R-3 states the difference | umbrella §1, R-3; §4.2 |
| MIN 4 operations, named access | { W, E, C } for operations; named access stays on the prototype side | umbrella D-1, §1 Out; GDI-1a memo §4, G3 |
