# Script global declaration instantiation — umbrella (`#11-vm-script-global-declaration-instantiation`)

**Status**: Rev 4 (2026-12-20: B(a) lands before GDI-1 and owns the body helper and the static block; the plan review's findings are mapped in the per-PR memo §11), umbrella (PM 1342), pre-implementation. Not ratified. Lane: VM P4.
Slot owner: VM P4 (registered PM 1342, 2026-12-01; order: §5). Edge-dense (§2:
eight coupled axes), so the work is this umbrella plus one per-PR plan with four children, each child its own PR,
reviewed before code (CLAUDE.md "Edge-dense work"; `.claude/skills/elidex-plan-review/SKILL.md` "When to invoke", the
base case for a per-PR slice under an approved umbrella):

- **GDI-1a** — the global object is the object record (`VmInner::globals` retired as a binding store), on indexed
  dictionary storage.
- **GDI-1b** — the Window's own descriptors, what a re-bind may touch, and the reference held across a right side.
- **GDI-2** — ScriptEvaluation: the one entry, the global `this`, var and function declarations in the object record.
- **GDI-3** — the global declarative record: let / const / class, their TDZ, the cross-script early errors.

GDI-1a has its own memo, `docs/plans/2026-12-vm-global-object-record.md`.
"GDI-1" means GDI-1a and GDI-1b together. The other three are planned in `docs/plans/2026-12-vm-script-gdi-children.md` (one
per-PR memo, as R-JS: `docs/plans/2026-11-vm-native-construct-r-js.md`); its `/elidex-plan-review` is each child's.
This umbrella holds what the children share and states it once: the defect, the premises measured, the representation,
the §2 edge-matrix, the decisions with their rejected options, the §3 coverage map at AO altitude, the slice order,
the landing obligations, the slot-ledger row and the residue. The per-PR memo holds cells, mutants, DoD, anchors and
day sizes and does not restate these sections.

## §0. Context

**Base**: `origin/main` at **`043d3d59`** (#1058). Every `file:line` below is at `043d3d59`; a count or a command
that names `29f47113` (#818) was measured there on 2026-12-01 and is re-run at each child's base. Paths are under
`crates/script/elidex-js/src/` unless absolute. Spec numbers are printed by `.claude/tools/webref aoid ecma262 <AO>` or
`heading ecma262 <n>`; step prose by `webref body` (§10 lists the commands). Step numbers use the spec's own a / i / 1
notation (GlobalDeclarationInstantiation step 8.a.iv.2 is the TypeError of CanDeclareGlobalFunction).

**The defect.** A classic script's top level runs as a function frame. `VmInner::eval` (`vm/interpreter.rs:36`)
compiles the source and calls `VmInner::run_script` (`:85-88`), which registers the top-level `CompiledFunction` and
calls `run_function` (`:301-325`) with `this = undefined`. The compiler allocates every binding of the script's root
scope (`ScopeKind::Global`, `scope/mod.rs:120-123`) as a frame local (`compiler/resolve.rs` `build_function_scopes`,
second pass `:233-253`), so `resolve_identifier` (`:275`) returns `VarLocation::Local` for every top-level `var`, `let`,
`const`, `class` and `function`, and `compile` (`compiler/mod.rs:78`) initialises the var slots (`:92-103`) and hoists
function declarations into locals (`:105-143`). Nothing outlives the frame. No Global Environment Record exists:
`git grep -n -e GlobalDeclarationInstantiation -e CreateGlobalVarBinding -e CanDeclareGlobal -e HasRestrictedGlobal
29f47113 -- crates` → 0 lines (control: `-e ScriptEvaluation` → the doc comments in `vm/interpreter.rs`). The shell runs
each `<script>` as its own `engine.eval` (`crates/shell/elidex-shell/src/pipeline.rs:353-355` →
`ElidexJsEngine::eval`, `engine.rs:200` → `Vm::eval`), so on real pages:

- `<script>var ready = true</script><script>typeof ready</script>` gives `"undefined"`, and `window.ready` is undefined
  (spec: `"boolean"`, and `true` — a global var is an own property of the global object, GlobalDeclarationInstantiation
  step 17.a → CreateGlobalVarBinding).
- A top-level `function f(){}` does not persist either (§0.2 P-1; the PM's ledger row says it does).
- `<script>let x = 1</script><script>let x = 2</script>` runs (spec: SyntaxError, step 3.a); reading another script's
  `let` throws a ReferenceError (spec: its value).
- Top-level `this` is `undefined` (spec: the global environment's [[GlobalThisValue]], §9.1.1.4.9 GetThisBinding).

A second, structural defect underlies the first fix: the realm's standard globals are not properties of the global
object. `undefined`, `NaN`, `Infinity`, every `register_global_function` native and every constructor are inserted only
into `VmInner::globals: HashMap<StringId, JsValue>` (`vm/mod.rs:202`; `vm/globals.rs:76-84`,
`vm/globals_install.rs:21-28`), a map that `Op::GetGlobal` (`vm/dispatch.rs:177-202`), `Op::SetGlobal` (`:203-229`),
`Op::TypeOfGlobal` (`:384-407`) and `globalThis.<name>` reads (`vm/ops_property.rs:120-127`) consult beside the global
object, and that the sync sites (nine at `29f47113`, eight at `0cea50198`) keep in step with the object's data properties (§0.1 P-6). GlobalDeclarationInstantiation's
checks read the global object's own property descriptors (HasRestrictedGlobalProperty, CanDeclareGlobalVar,
CanDeclareGlobalFunction, §9.1.1.4.13-15); against the map they answer as if `undefined` did not exist, so
`function undefined(){}` would be accepted and would replace `undefined`. The object record must be the global object
before GlobalDeclarationInstantiation can be written over it (GDI-1a, §5), and a Window's own protected names must be in it
(GDI-1b): otherwise `function document(){}` in one script would replace `document` for every later one.

### §0.1 Premises measured (code read at `29f47113`, line references moved to `043d3d59`; cells confirm each at its child's base)

| # | Claim | Result |
|---|---|---|
| P-1 | top-level function declarations persist (brief; PM ledger row "a function persists (SetGlobal)") | **False by code read.** `bind_and_visit_function` (`scope/visitor.rs:422-428`) binds the name in the root scope as `BindingKind::Function`; `build_function_scopes` gives it a local (`compiler/resolve.rs:233-253`), so the hoist loop's `resolve_identifier` returns `Local` and emits `SetLocal` (`compiler/mod.rs:128-131`); the `Global` arm (`:132-137`) is reached only for a name scope analysis did not bind. Corroborated by the comment at `crates/script/elidex-js/benches/dom_collection.rs:131-134` ("top-level `function` bindings don't leak onto globalThis"). GDI-2's cell S3 confirms it red at its base. Not a decision input: function and var move together in GDI-2 either way |
| P-2 | top-level `var` / `let` / `const` / `class` are frame locals | ✓ `compiler/resolve.rs:233-253`; `compiler/mod.rs:92-103` |
| P-3 | entries that run a classic script | `VmInner::eval` (`vm/interpreter.rs:36`, called by `Vm::eval` `vm/vm_api.rs:17`, `ElidexJsEngine::eval` `engine.rs:212`, `vm/worker_thread.rs:200`, `vm/sw_thread.rs:212`); `importScripts` (`vm/host/worker_scope.rs:470-475`, `compile_script` + `run_script`); and one caller that is not a script, `VmInner::lazy_compile_handler` (`vm/host/event_handler_attrs.rs:683-690`, a `(function (event) {…})` wrapper run through `run_script`). Command: `git grep -n -e 'run_script(' -e 'compile_script(' 29f47113 -- 'crates/*.rs' ':!*/tests/*' ':!*tests.rs'` → lines `interpreter.rs:40/47/85`, `vm_api.rs:22/26`, `worker_scope.rs:470/475`, `event_handler_attrs.rs:685/686`, `compiler/mod.rs:166/192` (control: the definition `compiler/mod.rs:166` hits) |
| P-4 | top-level `this` | `run_function(func_id, JsValue::Undefined, &[])` (`vm/interpreter.rs:87`) → `undefined` |
| P-5 | every script is strict in core | ✓ `scope/mod.rs:127` pushes the root scope with `is_strict = true` ("§10.2.1: all code is strict") |
| P-6 | the `globals` map's population | 105 non-test lines read or write `.globals` (`git grep -n -P '\.globals\b' 29f47113 -- crates/script/elidex-js/src ':!*/vm/tests/*' ':!*/vm/gc/tests.rs' \| wc -l`; control: the same pattern on `vm/dispatch.rs` → 3, lines `:180/:211/:387`). Of them 87 are in 60 files under `vm/host/` and `vm/globals*.rs` (verified 2026-12-01: the same command piped to `grep -c -E '/vm/host/\|/vm/globals'` → 87, and with `git grep -l` → 60): 80 registration inserts, 6 read-backs of a constructor just registered (`vm/host/array_buffer.rs:120`, `event_source.rs:155`, `events_misc.rs:218`, `file_reader.rs:159`, `indexeddb/register.rs:325`, `websocket.rs:217`) and one comment (`file_reader.rs:158`) (verified 2026-12-20 by reading each line and the next one for `insert`); the other 18 are the three opcode reads (`vm/dispatch.rs:180/211/387`), the nine sync sites, ten lines (`vm/dispatch_ic.rs:146`, `vm/dispatch_objects.rs:32/53/84/178`, `vm/natives_object/descriptor.rs:225/228`, `vm/natives_object/iteration.rs:125`, `vm/ops_property.rs:377/568`), the fallback read (`vm/ops_property.rs:124`), the GC root (`vm/gc/roots.rs:281`, `vm/gc/collect.rs:50`) and `Vm::set_global_checked` / `Vm::get_global` (`vm/vm_api.rs:762/768`); 14 test lines in 5 files (verified 2026-12-01, `git grep -c -P '\.globals\b' 29f47113 -- crates/script/elidex-js/src/vm/tests crates/script/elidex-js/src/vm/gc/tests.rs`). **At `0cea50198`** (verified 2026-12-24): 118 lines in 74 files, of them 8 sync lines (`vm/natives_object/` no longer writes the map) and 15 test lines in 6 files; the list by kind is §1.1 of the GDI-1a memo |
| P-7 | strict-mode duplicate function declarations at a var boundary are rejected | **Defect found here.** `ScopeState::add_binding` (`scope/mod.rs:295-303`) makes a `Function` binding conflict with an existing `Function` in strict code at every scope kind, so `function d(){} function d(){}` at script top level is a scope error. Spec: top-level function declarations are VarScopedDeclarations (GlobalDeclarationInstantiation step 8.a.ii: "If there are multiple function declarations for the same name, the last declaration is used"; §16.1.1 checks only LexicallyDeclaredNames for duplicates). GDI-2 owns it for every var boundary (§4 D-5) |
| P-9 | a `var` that passes a block's `let` of the same name is an early error | **Defect found by the plan review.** `scope/visitor.rs:586-602` adds a `var` straight to `var_scope()`; `add_binding` (`scope/mod.rs:276-304`) compares names of one scope only, and the one check on the way is the catch parameter's (`:367-395`). So `{ let x; var x }` and `{ var x; let x }` compile (§14.2.1: SyntaxError). GDI-2 owns it (§4 D-5) |
| P-10 | a static block and a block-bodied arrow create their function declarations | **False by code read.** The hoist loop is in `compile` and `compile_nested_function` only. `compiler/expr_class.rs:465-483` compiles a static block statement by statement in the parent's scope, `compile_arrow_function` initialises vars and hoists nothing, and the declaration statement itself emits nothing (`compiler/stmt.rs:37-39`). **B(a) owns it** and lands before GDI-1 (§1.1) |
| P-11 | a global assignment uses the reference its left side resolved to | **False by code read.** Simple assignment compiles the right side and then emits `Op::SetGlobal` (`compiler/expr_assign.rs:231-241`, `:98-102`), which resolves the name then. `++` / `--` on a global or an upvalue emits `PushI8 1; Add` (`compiler/expr_ops.rs:83-103`, `:198-212`), and `op_add` concatenates (`vm/ops.rs:337-351`), so `s = "5"; s++` gives `"51"`; a frame local's `Op::IncLocal` converts first and gives 6 (`vm/dispatch.rs:415-432`). GDI-1b owns the global forms (§4 D-9) |
| P-8 | two tests and two more comments pin the defect | `vm/tests/tests_clone_node.rs:206-211` and `vm/tests/tests_base_href.rs:462-463` (`var` does not persist; the tests work around it through `globalThis.<name>`); also `vm/tests/tests_url.rs:829-831` ("`let` declarations are script-local") and `crates/script/elidex-js/benches/dom_collection.rs:130-134` (functions). Command: `/usr/bin/grep -rn -i -e 'not persist' -e "don't persist" -e 'script-local' -e 'own script scope' crates/script/elidex-js` → those four sites (control: the same command on `crates/script/elidex-js/src/vm/tests/tests_clone_node.rs` alone → 1) |

### §0.2 What the slot's registration text carries that this plan corrects

- "a function persists (SetGlobal)" — P-1.
- "early errors at steps 3.1, 3.2, 4.1, 8, 10" — re-read by AO name: the SyntaxErrors are steps **3.a**
  (HasLexicalDeclaration), **3.d** (after **3.b**'s HasRestrictedGlobalProperty) and **4.a**; the TypeErrors are
  **8.a.iv.2** (CanDeclareGlobalFunction, called at 8.a.iv.1) and **10.a.i.1.b** (CanDeclareGlobalVar, called at
  10.a.i.1.a). Step **12** (block-level functions) is normative-optional and applies only when the script is not strict
  (§1 Out).
- The two pinning tests do not assert the defect; they assert around it and say why (P-8). Re-expecting them means
  removing the workaround so they depend on the fix (GDI-2's cell S15).

## §1. Scope (the program)

**In** (core; every script is strict, P-5):

- The realm's **Global Environment Record** (§9.1.1.4): [[ObjectRecord]] over the global object, [[DeclarativeRecord]],
  [[GlobalThisValue]] (NewGlobalEnvironment, §9.1.2.5), with its concrete methods HasBinding, CreateMutableBinding,
  CreateImmutableBinding, InitializeBinding, SetMutableBinding, GetBindingValue, GetThisBinding (§9.1.1.4.1-6, .9) and
  the AOs HasLexicalDeclaration, HasRestrictedGlobalProperty, CanDeclareGlobalVar, CanDeclareGlobalFunction,
  CreateGlobalVarBinding, CreateGlobalFunctionBinding (§9.1.1.4.12-17).
- **The object record is the global object** (GDI-1): the clause-19 properties and the host's global property
  references are own properties of the global object with their specified attributes (SetDefaultGlobalBindings §9.3.3;
  §18's default attribute rule; §19.1's value properties; Web IDL §3.8 "define the global property references"); the
  `globals` map is retired as a store. The global object's storage is indexed and creates no shape per name (§4 D-8).
- **The Window's protected names** (GDI-1b): `window`, `document`, `location` and `top` are own, non-configurable
  accessors and `name` and the event handler attributes are own accessors with their setters, so the checks of steps
  3.b, 8.a.iv and 10.a.i read the right answer from the object itself (§4 D-10).
- **The reference held across a right side** (§13.15.2, PutValue §6.2.5.6; GDI-1b): simple, compound and logical
  assignment, and update expressions, on a global name (§4 D-9).
- **ScriptEvaluation** (§16.1.6) as the one entry for every classic script (P-3), with the script context's
  VariableEnvironment and LexicalEnvironment the global environment (steps 6-7) and its `this` the
  [[GlobalThisValue]] (GDI-2).
- **GlobalDeclarationInstantiation** (§16.1.7) steps 1-11 and 13-18, all-or-nothing, with every SyntaxError and
  TypeError step (GDI-2: steps 5-10, 16-17; GDI-3: steps 1-4, 15).
- Identifier resolution for global names: the compiler's `VarLocation::Global` for every name a classic script's root
  scope declares, and the runtime order of §9.1.1.4.1 HasBinding (declarative record first, then the object record) for
  reads, writes, `typeof` and initialization (§4 D-3).
- The declarative record's TDZ and immutability (GetBindingValue / SetMutableBinding of §9.1.1.1.6 / §9.1.1.1.5,
  reached through §9.1.1.4.5-6), `typeof` on an unresolvable name and on an uninitialized global binding (§13.5.3.1).
- GC rooting of the declarative record and of the function objects GlobalDeclarationInstantiation creates.
- Every caller of P-3 reaches ScriptEvaluation: windows, dedicated and service workers, `importScripts` (HTML "import
  scripts into worker global scope" step 6.2 runs each fetched script through "run a classic script", whose step 7 is
  ScriptEvaluation). Workers need no work of their own: they enter through the same `VmInner::eval` / `run_script`.
- The duplicate-function-declaration over-rejection at var boundaries (P-7) and the block early errors for `let`
  against `var` (P-9) (GDI-2). The functions a block, an arrow body or a static block declares (P-10) are B(a)'s (§1.1).
- An inline event handler's body declares nothing globally: P0b-VM-1's check, guarded here by cell S22 (§4 D-7).

**Out**, each with its reason:

- **Module scripts**: a Module Record's top-level declarations live in the module's own environment, created by
  InitializeEnvironment, whose outer is the global environment; ScriptEvaluation and GlobalDeclarationInstantiation are
  never run for them, so the spec forces nothing here. `ScopeKind::Module` roots keep their locals; GDI changes
  nothing on that path (`resolve_identifier`'s step 3, `compiler/resolve.rs:319-329`, untouched). Owner of module
  evaluation: the ES-modules umbrella (`#11-vm-module-opcode-connects`, `#11-vm-dynamic-import`).
- **Sloppy semantics** (CLAUDE.md "Core vs compat split"; LegacySemantics compat plugin): GlobalDeclarationInstantiation
  step 12 (B.3.2.2 block-level functions, normative-optional, "If strict is false"); PutValue step 2.b-2.d (an
  unresolvable write creating a global property when not strict); Object Environment Record GetBindingValue step 3.a
  (`undefined` for a missing binding when not strict); `delete <identifier>` (an early error in strict code, so core
  never reaches the global record's DeleteBinding, §9.1.1.4.7). None is built and none is stubbed.
- **`eval`** (owner `#11-vm-function-constructor-global`, which charters strict direct and strict-source indirect
  `eval` as core): no `eval` exists today (`git grep -n '"eval"' 29f47113 -- crates/script/elidex-js/src/vm ':!*/tests/*'`
  → 0). The decision on the interaction is §4 D-6: core strict eval never instantiates into the global record, and the
  record exposes to that umbrella exactly the by-name runtime resolution this program builds.
- **[[GlobalThisValue]] as a WindowProxy**: HTML makes the Window's global `this` the WindowProxy; elidex has no object
  distinct from the global object for it (`globalThis` is the global object, `vm/globals.rs:112-115`), so
  InitializeHostDefinedRealm step 14.a applies (thisValue is the global object) and the script frame's `this` is
  `VmInner::global_object` (D-2, D-7). No field is added for a value that has no second source; a WindowProxy, when it
  exists, adds it at that site. Differences a script can see before any navigation: `Object.preventExtensions` on a
  Window must throw a TypeError, because WindowProxy's [[PreventExtensions]] returns false (HTML §7.2.3.4; ECMA-262
  §20.1.2.20 step 3), and here it succeeds (residue R-3).
- **The other [Global] members' shape** (residue R-1, §8): Web IDL puts a [Global] interface's members on the object
  itself. GDI-1b does that for the names that decide a declaration's outcome or whose setter a declaration must reach
  (§4 D-10). The read-only and [Replaceable] rest (`self`, `parent`, `innerWidth`, `navigator`, …) keeps today's place:
  an own data property for a map value, an accessor on `Window.prototype` for the others. They need their [Replaceable]
  setter steps in the same change, otherwise `var self = this` would start to throw.
- **Named access on the Window** (HTML §7.2.2.3): element names are properties of the named properties object, which is on
  the prototype side (Web IDL §3.7.4). elidex has no such object today (`Window.prototype` chains straight to
  `EventTarget.prototype`, `vm/host/window.rs:542-551`). The own-property checks of GlobalDeclarationInstantiation never
  see these names, with or without the object; HasBinding will, through the ordinary prototype walk, once the object
  exists. No DOM lookup is written in the VM here.
- **The rest of inline event handler compilation** (residue R-2, §8): the function's name, the scope chain and `onerror`'s five parameters.
- **A fast path for global reads** beyond today's (hash lookups, the same cost class as the `globals` probe
  they replace): stated, not built (§4 D-3 "Cost"); each child records a benchmark reading (per-PR memo §6).

### §1.1 Split against the related slots (the PM edits the ledgers at landing; no memo here edits a ledger)

| Slot | Edge |
|---|---|
| `#11-vm-declarative-environment-and-capture-representation` (umbrella C) | **new edge** (§4 D-2): GDI-3 mints the declarative binding state and its three concrete methods (`DeclarativeBinding` (NEW)); C's derivation extends that type for slotted function / block records and mints no second binding-state kind. `DeclarativeBinding` (value, initialized or not, mutable or not) is the **first form of the cell C takes over**. The global record's container (name-keyed, realm-level) is GDI's; C's containers are C's. Same shape as PM 883 D1 for R-JS-1's `ObjectKind::ThisEnvironment` (R-JS-1 surface) |
| module environments (unit M1 of the ES-modules work: `#11-vm-module-opcode-connects`, `#11-vm-dynamic-import`) | **new edge**: M1 comes after GDI-3 and reuses `DeclarativeBinding` for a module's own bindings; it mints no binding state. Module Script top levels never run ScriptEvaluation or GlobalDeclarationInstantiation (§1 Out) |
| `#11-vm-function-constructor-global` (eval / `Function`) | **contract edge** (§4 D-6): the strict eval children resolve through the global record by name (the `GetGlobal` / `SetGlobal` / `TypeOfGlobal` path); EvalDeclarationInstantiation step 3 and CreateGlobalVarBinding with `deletable = true` are reached only by sloppy eval (PerformEval step 19 makes a strict eval's variableEnv its new lexicalEnv), so they are the LegacySemantics plugin's |
| `#11-vm-upvalue-tdz-check` | GDI-3 removes script-top-level names from the upvalue population (a closure reads them by name, with the declarative record's TDZ), so the row's probe `let f = () => x; f(); let x = 1` turns green **at script top level** by GDI-3; the row's own defect (an upvalue read with no uninitialized state) stands for function and block bindings, and its probes re-derive inside a function (§6 GDI-3) |
| `#11-vm-const-assignment-runtime-throw` | GDI-3 makes an assignment to a script-top-level `const` a runtime TypeError (§9.1.1.1.5 step 5.b through §9.1.1.4.5 step 2.a); the `CompileError` at `compile_identifier_store` (`compiler/expr_assign.rs:58`) is the row's for function and block `const`. **Order edge**: the row lands before GDI-3, which edits the same store code and keeps one way to refuse a `const` assignment, a TypeError at run time |
| `#11-vm-upvalue-identity-dedup` (the capture PR, PM 2096; branch `vm-share-captured-bindings`, field `one_binding`) | lands before GDI-1 and shares one cell among closures over a binding outside loops. GDI-2 and GDI-3 take script-top-level names out of the upvalue population, so that sharing then applies to function and block bindings only; its tests keep their cells inside functions |
| `#11-vm-compiler-skips-analyzed-scopes` (B(a)) | **order edge**: B(a) lands before GDI-1a. It owns: every scope entry (`with_scope`: Block, `for`, `switch`, the three parts of `try`); the one body helper (`compile_body`, `instantiate_functions`, `initialize_var_slots` in `compiler/expr_function.rs`); functions in arrow bodies; the static block's own function index and root scope. GDI-2 builds on it: the script root's instantiation replaces what `instantiate_functions` emits there (per-PR memo §1.3), and D-5 keeps only the two early-error rules. GDI-3 needs the scope entries: without them `switch (1) { case 1: let x = 1; break } let x = 2` would initialize the outer global binding twice, and an inner name with no outer twin would have no binding |
| `#11-vm-block-declaration-instantiation` (B(b)) | closed by B(a)'s PR: a block's functions are initialized at its entry and stay frame locals of the block's scope. Nothing in GDI changes them; a probe written at script top level gets a global outer binding instead of a local one |
| `#11-vm-abrupt-exit-leaves-handler-and-operands` (X1) | no edge. X1 comes after B(a), which takes the `try`, `catch` and `finally` scopes from it. Textual overlap in the compiler and the opcode table; whichever lands second takes in main |
| VM P4 slice 2b (static-block lowering, `docs/plans/2026-07-vm-p4-slice-plan.md`) | no edge. B(a) takes its function-scope half; the class name's inner binding, the home object and `await` stay with their owners. GDI-2 only lifts the duplicate-function error for a static block (D-5) |
| `#11-vm-assignment-target-completeness` | destructuring, parenthesized and call targets are not lowered today (`emit_unsupported`). When it lowers them, a global name inside them uses D-9's `Op::ResolveGlobal` / `Op::SetGlobalRef`; it adds no late-resolving store |
| `#11-vm-closure-resolution-lexical-position` | probes and cells written at script top level change what their outer binding is (a global binding, not a frame local); observable results stay unless a cell reuses one VM across evals (§6 GDI-3 census) |
| `#11-vm-globals-registration-structure` | GDI-1a rewrites the install helper and each `globals.insert` line in place; its trigger ("adds a registration phase or a new install loop … or takes `vm/globals.rs` past 1000 lines") fires only if GDI-1a adds a loop or crosses 1000 (973 at `043d3d59`); GDI-1a checks both (GDI-1a memo §9) |
| `#11-event-handler-attribute-edge-cases` | P0b-VM-1 rejects a body that closes its function (D-7); the rest, residue R-2, joins it as a facet (§8) |
| `#11-vm-inner-substruct-decomposition` | GDI-1b adds two fields and GDI-3 one to `VmInner` (`vm/mod.rs`, 2755 lines); no seam for that touch (per-PR memo §5) |

## §2. Coupled invariants (edge-dense enumeration)

| Axis | Invariant |
|---|---|
| A1 object record | the global object's own properties are the object record's bindings; no second store answers for them; the clause-19 / Web IDL attributes hold; its own descriptor is the only judge of what a script may declare; a re-bind of the VM adds, changes and removes none of them |
| A2 declarative record | one realm-level record of named bindings, each uninitialized or initialized, mutable or immutable; never a property; created only by GlobalDeclarationInstantiation step 15 |
| A3 resolver / frame | no name declared by a classic script's root scope is a frame local or an upvalue; every reference to such a name compiles to a by-name global operation; block and function bindings are unchanged |
| A4 resolution order | every global read, write, `typeof` and initialization asks the declarative record first, then the object record (§9.1.1.4.1 / .4-.6); unresolvable reads and strict writes throw ReferenceError; `typeof` of an unresolvable name is `"undefined"`; an assignment writes through the reference its left side resolved to before the right side ran |
| A5 instantiation | GlobalDeclarationInstantiation's checks (steps 1-10) all run before any binding is created; creation follows steps 15 → 16 → 17; nothing user-visible runs in between |
| A6 TDZ / immutability | an uninitialized declarative binding throws ReferenceError on read, write and `typeof`; an immutable one throws TypeError on write; a binding left uninitialized by an abrupt script stays so |
| A7 GC | every value the declarative record holds is a root; every function object step 16 creates is reachable from the VM stack or the global object at each allocation |
| A8 entry / boundary | one ScriptEvaluation entry for every classic script; its `this` is [[GlobalThisValue]]; core never reaches step 12, sloppy PutValue or a deletable global binding; eval consumes A4 and adds no global instantiation path |

**Pairs (28)**:

| Pair | Intersection |
|---|---|
| A1×A2 | a name may be both a configurable own property and a declarative binding (GlobalDeclarationInstantiation note 2: a property created directly on the global object may be shadowed); a var / function property is non-configurable (steps 16-17 pass `deletable = false`), so step 3.d forbids a later `let` of it; so is a Window's own `document` (D-10) |
| A1×A3 | the compiler cannot know which properties exist, so a `Global` location never assumes the object record; the runtime asks (A4) |
| A1×A4 | the object record's HasBinding is HasProperty (the prototype chain counts: `Window.prototype` accessors resolve), its write is Set with `strict = true`, so a `false` from Set (a non-writable `undefined`) is a TypeError (PutValue step 6 → §9.1.1.2.5 step 4 → Set step 2's throw). Between resolving and writing, the property can go: §9.1.1.2.5 step 2 asks again and step 3 throws a ReferenceError |
| A1×A5 | the checks read own descriptors (HasOwnProperty / [[GetOwnProperty]] / IsExtensible) of the global object; only GDI-1's own properties make step 3.d and steps 8.a.iv / 10.a.i answer for the built-ins (GDI-1a) and the Window's names (GDI-1b) |
| A1×A6 | object-record bindings have no TDZ: a var property exists, `undefined`, from step 17 on |
| A1×A7 | built-ins are rooted through the global object (`mark_object(roots.global_object)`, `vm/gc/roots.rs:305`) once the map's root loop (`:281`) stops holding them |
| A1×A8 | `Vm::set_global` / `Vm::get_global` (the host's Rust API) become a host-defined own data property and a global-record read; no host API writes beside the object (§4 D-1); `Vm::bind` writes host data, never a property (D-10) |
| A2×A3 | a closure reads another script's (or its own script's) top-level `let` by name; nothing captures the declarative record, so umbrella C's capture problem does not touch it (§4 D-2) |
| A2×A4 | declarative first: a `let p` shadows an earlier `globalThis.p`, and a later script's `p` sees the `let` |
| A2×A5 | step 15 creates the bindings uninitialized after every check passed; steps 3.a and 4.a read the record before |
| A2×A6 | the record's binding state is the TDZ: `Uninitialized` until InitializeBinding at the declaration's evaluation |
| A2×A7 | the record's values are marked by root (d) (`vm/gc/roots.rs:298`), re-pointed from the map to the record |
| A2×A8 | the record lives exactly as long as the realm's global object (one `VmInner`); no reset of its own (§9 S-4) |
| A3×A4 | resolution moves from compile time (slot) to run time (name) for root-scope names only; reads, writes and `typeof` go through D-3's and D-9's by-name opcodes and nothing else |
| A3×A5 | the compiler supplies the step 1 / 2 / 5 lists (LexicallyDeclaredNames, VarDeclaredNames, VarScopedDeclarations) from scope analysis's root scope, and the step-8 order (last declaration wins, first-element insert); the early errors of §14.2.1 must reject the script before these lists exist (D-5) |
| A3×A6 | the frame's TDZ bits (`InitLocal` / `CheckTdz`) no longer guard root-scope names; the record's state does. A nested scope the compiler does not enter would fall through to the root's record; B(a) enters them all (§1.1) |
| A3×A7 | top-level function declarations capture no upvalue (their outer is the global environment), so step 16's function objects come from `Op::Closure` with an empty capture list |
| A3×A8 | `ScopeKind::Module` roots keep their locals; only `ScopeKind::Global` roots change |
| A4×A5 | GlobalDeclarationInstantiation calls the record's methods directly; it never goes through the opcodes |
| A4×A6 | a held reference to a declarative binding is checked for TDZ and immutability when it is written, after the right side; `typeof` of an uninitialized binding is a ReferenceError (§13.5.3.1 step 3 → GetValue → GetBindingValue step 2), not `"undefined"` |
| A4×A7 | a read returns the record's value onto the VM stack; no temporary escapes unrooted; a held reference is a small integer, not an object |
| A4×A8 | the eval children resolve through A4's path; a strict eval's own declarations go to its new declarative environment (PerformEval step 19) |
| A5×A6 | a script whose evaluation throws before a declaration's InitializeBinding leaves that binding uninitialized for good: step 3.a forbids redeclaring it, and reads throw |
| A5×A7 | step 16's function objects are created before the checks run and sit on the VM stack until step 16 defines them (§4 D-4); a failed check leaves them garbage |
| A5×A8 | an event handler's body is one function (P0b-VM-1's check), so it has no global declarations (D-7). The instantiation is the first thing the script frame does; its SyntaxError / TypeError is the script's abrupt completion (ScriptEvaluation step 12 → 13 skipped → 17), reported by the caller (HTML "run a classic script" step 8) or rethrown by `importScripts` (step 6.2, rethrow errors) |
| A6×A7 | an uninitialized binding holds no value to mark |
| A6×A8 | strict-only core: every write is strict, so an immutable binding's write always throws (§9.1.1.1.5 step 5.b) |
| A7×A8 | the entry pushes the global `this` (an object already rooted as the global object) into the frame |

## §3. Spec coverage map

Program-wide, one row per algorithm, at AO altitude; the step × branch rows with their sites are the per-PR memo's §3.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §16.1.6 ScriptEvaluation ( scriptRecord ) | 6-7, 12-13, 17 | GDI abrupt / normal; empty → undefined (13.b, unchanged) | `VmInner::run_script` (GDI-2) | ✓ | yes |
| ECMA-262 §16.1.7 GlobalDeclarationInstantiation ( script, envRecord ) | 1-11, 13-18 | SyntaxError 3.a / 3.d / 4.a (GDI-3); TypeError 8.a.iv.2 / 10.a.i.1.b (GDI-2); step 12 compat | `Op::GlobalDeclarationInstantiation` (NEW) | ✓ | yes |
| ECMA-262 §9.1.2.5 NewGlobalEnvironment ( obj, thisValue ) | 1-8 | — | `VmInner::global_object` + `VmInner::global_declarative` (NEW) at realm init (GDI-3) | ✓ | no |
| ECMA-262 §9.1.1.4.1 HasBinding ( name ) | 1-4 | declarative hit / object record | the three global opcodes (GDI-3 adds the declarative arm) | ✓ | yes |
| ECMA-262 §9.1.1.4.3 CreateImmutableBinding ( name, strict ) | 1-3 | `const` | step 15 (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.2 CreateMutableBinding ( name, deletable ) | 1-3 | `let`, `class` | step 15 (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.4 InitializeBinding ( name, value ) | 1-5 | declarative only from compiled code | `Op::InitializeGlobalBinding` (NEW, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.5 SetMutableBinding ( name, value, strict ) | 1-4 | declarative / object | `Op::SetGlobalRef` (NEW, GDI-1b), `Op::SetGlobal` (GDI-1a); GDI-3 adds the declarative arm | ✓ | yes |
| ECMA-262 §9.1.1.4.6 GetBindingValue ( name, strict ) | 1-4 | declarative / object | `Op::GetGlobal` (GDI-1a, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.9 GetThisBinding ( ) | 1 | — | the script frame's `this` (GDI-2) | ✓ | no |
| ECMA-262 §9.1.1.4.12 HasLexicalDeclaration ( envRecord, name ) | 1-2 | — | steps 3.a / 4.a (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.13 HasRestrictedGlobalProperty ( envRecord, name ) | 1-6 | absent / configurable / not | step 3.b (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.4.14 CanDeclareGlobalVar ( envRecord, name ) | 1-5 | own / extensible | step 10.a.i.1.a (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.15 CanDeclareGlobalFunction ( envRecord, name ) | 1-7 | absent / configurable / {W, E} data / else | step 8.a.iv.1 (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.16 CreateGlobalVarBinding ( envRecord, name, deletable ) | 1-6 | exists → no-op | step 17.a (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.1.4.17 CreateGlobalFunctionBinding ( envRecord, name, value, deletable ) | 1-8 | absent-or-configurable / else | step 16.c (GDI-2) | ✓ | yes |
| ECMA-262 §9.1.2.1 GetIdentifierReference ( envRecord, name, strict ) | 1-5 | the global environment is the end of the chain | `resolve_identifier` step 4 (`Global`) (GDI-2, GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.1.6 GetBindingValue ( name, strict ) | 2-3 | uninitialized → ReferenceError | the declarative record (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.1.5 SetMutableBinding ( name, value, strict ) | 2-5 | uninitialized / mutable / immutable | the declarative record (GDI-3) | ✓ | yes |
| ECMA-262 §9.1.1.2.6 GetBindingValue ( name, strict ) | 2-4 | missing → ReferenceError (strict); 3.a compat | `Op::GetGlobal` object arm (GDI-1a) | ✗ (3.a compat) | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2-4 | missing → ReferenceError; Set false → TypeError | `set_global_binding` (NEW), object arm (GDI-1a) | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2.a, 6 | unresolvable strict; 2.b-2.d compat | `Op::SetGlobalRef` (NEW, GDI-1b) | ✗ (2.b-2.d compat) | yes |
| ECMA-262 §13.5.3.1 Runtime Semantics: Evaluation | 2.a, 3 | `typeof` unresolvable / uninitialized | `Op::TypeOfGlobal` (GDI-1a, GDI-3) | ✓ | yes |
| ECMA-262 §9.4.3 GetThisEnvironment ( ) | 1-2 | the script's this-environment is the global one | the script frame (GDI-2) | ✓ | yes |
| ECMA-262 §9.3.1 InitializeHostDefinedRealm ( ) | 13-18 | thisValue = global object | `VmInner::register_globals` (GDI-1a, GDI-2) | ✓ | no |
| ECMA-262 §9.3.3 SetDefaultGlobalBindings ( realmRecord ) | 1-2 | §19.1 value properties / §18 defaults | the install helper (GDI-1a) | ✓ | no |
| ECMA-262 §19.1.4 undefined | — | { ¬W, ¬E, ¬C } (also §19.1.2, §19.1.3) | install (GDI-1a) | ✓ | no |
| ECMA-262 §18 ECMAScript Standard Built-in Objects | — | default { W, ¬E, C } | install (GDI-1a) | ✓ | no |
| ECMA-262 §16.1.1 Static Semantics: Early Errors | — | single-script lexical duplicates (unchanged); var-boundary function duplicates allowed | `ScopeState::add_binding` (GDI-2) | ✓ | yes |
| ECMA-262 §19.2.1.1 PerformEval ( source, strictCaller, direct ) | 17-19 | strict → variableEnv = lexicalEnv | none (contract, §4 D-6) | ✗ (eval's) | yes |
| ECMA-262 §19.2.1.4 EvalDeclarationInstantiation ( body, variableEnv, lexicalEnv, privateEnv, strict ) | 3 | strict false only | none (compat) | ✗ (compat) | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | 1 (`=`), 1-9 (compound), 1-6 (logical) | reference first, value after | `Op::ResolveGlobal` / `Op::SetGlobalRef` (NEW, GDI-1b); patterns are `#11-vm-assignment-target-completeness`'s | ✗ (patterns) | yes |
| ECMA-262 §13.4.2.1 Runtime Semantics: Evaluation | 1-8 | ToNumeric once; same for §13.4.3.1, §13.4.4.1, §13.4.5.1 | `Op::IncGlobal` / `Op::DecGlobal` (NEW, GDI-1b) | ✓ | yes |
| ECMA-262 §14.3.2.1 Runtime Semantics: Evaluation | 2, 5 | ResolveBinding before the initializer | `compile_pattern_store` and the `var` arm (GDI-2) | ✓ | yes |
| ECMA-262 §14.2.1 Static Semantics: Early Errors | — | a block's lexical name also var-declared inside it; same for §14.12.1, §14.7.4.1, §14.7.5.1 | `ScopeState` (GDI-2) | ✓ | yes |
| ECMA-262 §10.2.11 FunctionDeclarationInstantiation ( func, argList ) | 14 | duplicate declarations allowed, the last one wins | `ScopeState::add_binding` (GDI-2); creation at step 37 is B(a)'s `instantiate_functions` | ✗ (the other steps untouched) | yes |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value 3.7, 3.9 | not a FunctionBody → null | `lazy_compile_handler` (P0b-VM-1; GDI-2: cell S22) | ✗ (R-2) | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | run a classic script 7-8 | rethrow errors false / true | `ElidexJsEngine::eval`, `native_import_scripts` (unchanged callers) | ✓ | yes |
| WHATWG HTML §10.3.1 Importing scripts and libraries | import scripts into worker global scope 6.2 | rethrow | `native_import_scripts` → `run_script` | ✓ | yes |
| Web IDL §3.8 Platform objects implementing interfaces | define the global property references 3.1.3, 5.3 | DefineMethodProperty(…, false) | the install helper (GDI-1a) | ✓ | no |
| Web IDL §3.7.6 Attributes | define the attributes 1.4-1.7 | accessor, E, C unless unforgeable; [PutForwards] setter | `install_window_own_members` (NEW, GDI-1b) | ✗ (R-1) | yes |
| Web IDL §3.7.7 Operations | define the operations 1.4 | { W, E, C } unless unforgeable | the install helper (GDI-1a) | ✗ (prototype-placed ones, R-1) | no |

**Breadth**: K = 3 (ECMA-262, WHATWG HTML, Web IDL), M = 42 → SPLIT-DEFAULT; split into four children (§5). The `✗`
rows are the compat branches (§1 Out), the eval-owned rows (§4 D-6) and those that name their receiver.

### §3.1 User-input touch audit

Every "yes" row is reachable from page script: a declaration in one `<script>` against the state another left, and
`Object.defineProperty` / `Object.preventExtensions` / `delete` on `globalThis` between scripts (the inputs to steps
3.b, 8.a.iv.1 and 10.a.i.1.a). A Proxy global object is not reachable (the global object is a `HostObject` the VM
allocates, `vm/globals.rs:66-71`), so step 11's note applies: no abrupt completion after the checks. Adjacent lax
surface: `Op::SetGlobal` today creates an own property through `set_property_val` when the name lives only in the map
(`vm/dispatch.rs:208-222`), so `undefined = 1` silently rebinds `undefined` — GDI-1a closes it (GDI-1a memo, row G5).

## §4. Design decisions (umbrella altitude)

Each decision carries its lens: one line per CLAUDE.md Design-philosophy principle, in order. A principle with nothing to
say is omitted.

### D-1 The object record is the global object; `VmInner::globals` is retired as a store (GDI-1a)

The Global Environment Record's [[ObjectRecord]] is an Object Environment Record whose binding object is the global
object (Table 18; NewGlobalEnvironment step 1). So the global object's own properties are the bindings, with their
attributes; a parallel map is a second store with a hand-maintained sync (eight sites today, P-6) and, for every built-in, the
only store. GDI-1a installs every map entry as an own property of the global object with its specified attributes
(§19.1 value properties { ¬W, ¬E, ¬C } = `PropertyAttrs::BUILTIN`; §18's default { W, ¬E, C } = `PropertyAttrs::METHOD`
for ECMAScript constructors and functions; Web IDL interface objects and namespaces by DefineMethodProperty with `enumerable =
false`, the same triple; host operations — `queueMicrotask`, the four timer functions, `fetch`, `structuredClone` — by "define
the operations" step 1.4 { W, E, C } = `PropertyAttrs::DATA`; host values that Web IDL models as attributes become { W, E,
C } data properties pending D-10 and R-1),
deletes the field, the sync writes, the fallback read and the map's GC root, and re-points `Vm::set_global` (a
host-defined property, InitializeHostDefinedRealm step 18, { W, E, C }) and `Vm::get_global` (the global record's
read, without throwing).

- Spec: decides it — Table 18 and SetDefaultGlobalBindings make the global object the store.
- ECS-native: the map is VM-internal realm state, not entity state; retiring it removes a side-store rather than adding one.
- One issue, one way (Design discipline): one store for global object bindings; the sync sites go.
- Ideal over pragmatic: rejects keeping the map as a read cache — a cache needs every sync to stay correct forever.
- **Rejected**: (a) keep the map and add the checks' answers to it (a third answer for "does `undefined` exist"); (b)
  map as cache invalidated by a version counter (an optimisation without a measured need, §1 Out).

### D-2 The declarative record: a realm-level, name-keyed record of `DeclarativeBinding`s, on `VmInner` (GDI-3)

The Global Environment Record's three fields map onto `VmInner` without a wrapper: [[ObjectRecord]] is
`VmInner::global_object` itself (an Object Environment Record over it with `withEnvironment = false` has no other
state); [[GlobalThisValue]] is the same object (InitializeHostDefinedRealm step 14.a; R-3); [[DeclarativeRecord]] is
`VmInner::global_declarative: GlobalDeclarativeRecord` (NEW, GDI-3) — `StringId` → `DeclarativeBinding`. No field is
moved and none is added for a value with a single source. `DeclarativeBinding` (NEW) is the binding state of a Declarative Environment Record —
a value, initialized or not, mutable or not — with the three concrete methods' semantics
(GetBindingValue §9.1.1.1.6, SetMutableBinding §9.1.1.1.5, InitializeBinding) as its functions.

**Side-store → component verdict** (CLAUDE.md "Side-store→component 判定ルール"): **not a component**. The record holds
`JsValue`s, i.e. per-VM `ObjectId`s — exception (a), a per-VM identity handle — and it is not per-entity state at all:
it belongs to the realm (one per `VmInner`), exists in worker VMs that have no Window entity, and is ECMAScript core,
not host bridge state, so it is a `VmInner` field (ungated, like `global_object`), not `HostData`. The record is not a
side-store keyed by entity; the rule's question does not arise beyond (a).

**Relation to umbrella C** (`#11-vm-declarative-environment-and-capture-representation`): C owns the runtime
representation of declarative environments and their closure capture. The global record shares the binding semantics
(TDZ, immutability) with every declarative record, and shares nothing of capture (nothing captures it, §2 A2×A3) or of
addressing (by name, at run time; C's records are addressed by compiled slot). So GDI mints the binding state type, which is
**the first form of the cell C takes over**, and C extends it; the container stays GDI's. A module environment (unit M1,
after GDI-3) holds its bindings in the same type.

- Spec: silent on representation; requires the same binding semantics for every Declarative Environment Record.
- ECS-native: VM-internal realm state; exception (a) (above).
- ScriptSession boundary: untouched (no DOM / OM state).
- One issue, one way: one binding-state type for every declarative record (C extends it), one container per addressing
  mode.
- Ideal over pragmatic: rejects waiting for C (C's derivation has not started; the binding state is the part both need
  and GDI can mint it whole now).
- **Rejected**: (a) the record as an `ObjectKind` heap object (R-JS-1's `ThisEnvironment` is one because arrows share
  it; nothing shares the global record, so a heap object adds a GC kind and an indirection for no holder); (b) global
  lexicals as non-enumerable properties of a hidden object (would make HasBinding of the declarative record an
  [[GetOwnProperty]] and leak the binding into the object model); (c) GDI waits for C (blocks a silent-wrong fix on an
  undated derivation).
- **Ratification needed** (PM): the edge on C's ledger row (§7), as PM 883 D1 recorded R-JS-1's.

### D-3 Resolution: `VarLocation::Global` by name, declarative record first (GDI-2 / GDI-3)

`build_function_scopes` allocates no local for a binding of a `ScopeKind::Global` root scope (GDI-2: `Var` and
`Function`; GDI-3: `Let`, `Const`, `Class`); `resolve_identifier` then reaches step 4 for those names from any function
of the script, and the compiler emits the by-name opcodes: `Op::GetGlobal`, `Op::TypeOfGlobal`, D-9's reference ops for
assignments and updates, `Op::SetGlobal` where nothing runs between resolving and writing (a `for` head), and
`Op::InitializeGlobalBinding` (NEW, GDI-3) for the lexical declaration's InitializeBinding. At run time each op
runs §9.1.1.4.1's order: the declarative record's HasBinding, then the object record (HasProperty, then Get / Set with
`strict = true`). An unresolvable read throws ReferenceError (GetValue step 2); an unresolvable write throws
ReferenceError (PutValue step 2.a); `typeof` of an unresolvable name answers `"undefined"` (§13.5.3.1 step 2.a).

**Cost.** A global read is one hash probe in the global object's index (D-8), then the prototype chain on a miss; GDI-3 adds
one probe of the declarative record before it. Today the same op probes the `globals` map first, so a read stays in the
same cost class. The object record has a per-op inline cache for reads (#1257) and writes (GDI-2, per-PR memo §6). GDI-3
extends both to the declarative record, whose positions never change, as core never deletes a declarative binding. When a
script adds names to it, the global object gets a new layout number, so that no cached property answers for a name that is
now declarative; no version counter is compared at a hit (per-PR memo §4.3). The cost
conditions that must hold are D-8's; each child also records the `dom_collection` benchmark reading (per-PR memo §6).

- Spec: decides the order (§9.1.1.4.1) and that global names resolve at run time (other scripts' declarations are not
  known when this script compiles).
- One issue, one way: one by-name path for every global name; no slot-addressed second path for the script's own lets.
- **Rejected**: slot-addressing a script's own top-level lets at compile time (a second path, and wrong once another
  script's `let` of the same name is a SyntaxError that must be detected at its GDI, not at this script's compile).

### D-4 GlobalDeclarationInstantiation is one opcode, its function objects made by `Op::Closure` before it (GDI-2 / GDI-3)

The script's top-level code begins with `Op::Closure` for each function in funcsToInitialize order (step 8's order: the
last declaration of a name, first-element insert, computed by the compiler), then `Op::GlobalDeclarationInstantiation
<idx>` (NEW), whose operand indexes a `Constant::GlobalDeclarations` (NEW) holding the lexical names with
IsConstantDeclaration (step 1, 13-15), the var names (step 2, 9-10) and the function names (step 8). The op's Rust body
runs steps 3, 4, 8.a.iv, 10.a.i.1 — every check, creating nothing — then step 15, step 16 (CreateGlobalFunctionBinding
with the closures on the stack, popped after) and step 17, in that order. Creating the function objects before the
checks is unobservable (OrdinaryFunctionCreate runs no user code; a failed check leaves them garbage), and keeps one
closure constructor: `create_closure` is frame-bound (`vm/ops.rs:825`), and step 16 in Rust would need a second,
frame-free one. Insertion order on the global object follows the spec (functions at 16 before vars at 17), which
`Object.keys(globalThis)` observes (per-PR memo cell S9).

- Spec: decides the order of checks and creations and the all-or-nothing outcome (note 2).
- One issue, one way: one closure constructor; one Rust function implementing the AO.
- **Rejected**: (a) checks in Rust before the frame, creation in bytecode (splits one AO across two mechanisms and needs
  three opcodes); (b) step 16 in Rust (a second closure constructor); (c) vars in Rust, functions in bytecode after
  (insertion order 17 before 16, observable).

### D-5 Declaration conflicts: duplicate functions, and `var` against `let` (GDI-2)

`ScopeState::add_binding` treats `Function` against `Function` as a conflict in strict code at every scope. At a var
boundary (`ScopeKind::is_var_boundary`: script root, function, module, static block) function declarations are
VarScopedDeclarations and duplicates are allowed (step 8.a.ii; FunctionDeclarationInstantiation keeps the last the same
way); in a block they are LexicallyDeclaredNames and a duplicate is an early error. GDI-2 makes the conflict depend on
the scope kind, for every var boundary at once (One issue, one way: one rule; the function-body case is the same defect).
A module's top-level function declarations are lexical in a Module (`ModuleItem` LexicallyDeclaredNames), so the module
root keeps the rejection: the rule is "Global root or function or static block", stated by its spec basis in the code.

**The allowed duplicate runs with B(a)'s helper.** `instantiate_functions` compiles the function declarations of a body in
source order and stores each in its binding, so the last one wins, as FunctionDeclarationInstantiation step 14 asks. It is
called through `compile_body` for a function, an arrow body and a static block, so lifting the conflict is the whole change
there. At the script root the same call emits D-4's instantiation instead.

**A `var` is checked on its way out of blocks.** A block's lexical name that is also var-declared inside the block is an
early error (§14.2.1; §14.12.1 for `switch`; §14.7.4.1 and §14.7.5.1 for a `for` head against its body). `Scope` gains the
set `var_names_through` (NEW). Declaring a `var` walks the scope stack from the current scope to the var scope: in each
scope passed, a `let`, `const`, `class` or function binding of that name is the error, and the name is added to the set.
`add_binding` of a lexical name to a block scope whose set has the name is the same error. That covers both orders. A
catch parameter that is one identifier is no conflict (§14.15.1). The error is a compile-time one, so no statement runs and
no binding is created.

### D-6 `eval`: out, with the contract stated

A strict eval — the only eval core has (I-6; `#11-vm-function-constructor-global`) — sets variableEnv to its new
lexicalEnv (PerformEval step 19), so it never instantiates into the global record; its free names resolve outward to
the global environment, i.e. through D-3's by-name path. EvalDeclarationInstantiation step 3 (var vs global lexical)
runs only when `strict` is false, and the deletable global var binding it creates is the sloppy half. So this program
builds nothing for eval and the eval children need nothing more than D-3's opcodes and the record's methods; they
call the record's functions in `vm/global_env.rs` (NEW) if they compile names into their own environment chain.

- Spec: decides it (PerformEval steps 13-19).
- Core vs compat: the sloppy branches are LegacySemantics'.

### D-7 One entry (GDI-2)

`VmInner::run_script` becomes ScriptEvaluation: it pushes the script frame with `this` = `VmInner::global_object` (the
script context's this-environment is the global one, GetThisEnvironment; GetThisBinding §9.1.1.4.9) and runs the code,
whose first op is the instantiation (D-4). Every P-3 caller keeps calling it.

- Spec: ScriptEvaluation is the one algorithm for classic scripts (HTML "run a classic script" step 7).
- One issue, one way: one entry for running compiled code.
- **An inline event handler's body** must not reach the script's top level, or reading the attribute would leave a
  permanent `var` (GDI-3: `let`). P0b-VM-1 (branch `vm-guard-p0b-vm1`, on main before GDI-2) owns that check:
  `compile_function_expression` (`compiler/mod.rs`) accepts only a source that is one function expression, so a body that
  closes its function is a syntax error and the handler is null (HTML §8.1.8.1 step 3.7). GDI-2 adds no parse entry for
  it and keeps cell S22 as the guard that such a body declares nothing.

### D-8 Storage of the global object: indexed dictionary (GDI-1a)

Adding a property to a shaped object clones the previous shape's tables, so N globals added one by one would keep O(N²)
entries while no transition limit applies (registration). The global object is therefore created with dictionary storage at
`register_globals`: adding a global makes no shape and uses no u16 slot.

The storage exists on main: `PropertyDictionary` (`vm/value/dictionary.rs`), entries in insertion order with an index from
key to position, a hole on delete and compaction at half. `reconfigure_property` updates it, so `Object.freeze` works on it.
The `DictionaryStorage` that this plan proposed before 2026-12-24 is not built. What GDI-1a changes in it (the hasher), the
cost of a read step by step and the acceptance conditions are in the GDI-1a memo, §1 and §5.

- Spec: silent on storage; the property order ([[OwnPropertyKeys]]) is kept by the entry order.
- One issue, one way: the one dictionary kind serves every object; no second store for globals.
- **Rejected**: (a) a `HashMap` of globals beside the object (the store D-1 retires); (b) a shaped global object that
  becomes a dictionary at the transition limit (two behaviours for an object known to be large, and no limit applies during
  registration).
- **Large ordinary objects** (R-4): already served by the same storage; `begin_shape_transition` moves an object to it at
  the transition limit or at the last u16 slot.

### D-9 An assignment resolves its left side first (GDI-1b)

§13.15.2 evaluates the left side to a Reference Record, then the right side, then PutValue on that record. A frame local,
an upvalue or a module import is fixed at compile time, so only a global name can change in between. For those:

- `Op::ResolveGlobal <name, ic>` (NEW) pushes the reference: `GlobalReference` (NEW, `vm/global_env.rs`) `Unresolvable`,
  `Object` or `Declarative(position)`. `Object` means that the name was resolvable when the left side was evaluated and
  was not in the declarative record then. On the stack it is a small integer no script can read. It never throws for an
  unresolvable name. Its cache holds the position in the declarative record, or the place of the found property, own or
  inherited; a miss that finds nothing leaves it.
- `Op::SetGlobalRef <name, ic>` (NEW), `[ref value -- value]`: `Unresolvable` → ReferenceError (PutValue step 2.a);
  `Object` → the declarative record is asked first, and its SetMutableBinding writes the name if it has it by now
  (§9.1.1.4.5 steps 1-2); else HasProperty again, a miss is a ReferenceError (§9.1.1.2.5 steps 2-3), then Set with throw.
  `Declarative` → that record's SetMutableBinding.
- A `Declarative` reference names its binding, so `Op::SetGlobalRef` writes there and uses no cache. Its cache serves
  `Object` only, holds only an own data property and is never read as a declarative entry. It is not filled for a name of
  the declarative record, and a script that declares a lexical name takes the global object's layout number away, so a hit
  is never on the property of a name that the declarative record has.

| Form | Spec | Lowering | Covered by |
|---|---|---|---|
| `x = v` | §13.15.2 `=` steps 1.a, 1.d, 1.e | ResolveGlobal, v, SetGlobalRef | GDI-1b |
| `x op= v` | steps 1, 2 (GetValue), 3, 9 | ResolveGlobal, GetGlobal, v, op, SetGlobalRef. An unresolvable name throws at GetValue, before `v` | GDI-1b |
| `x &&= v`, `\|\|=`, `??=` | steps 1, 2, then short circuit, else 5-6 | ResolveGlobal, GetGlobal, test, v, SetGlobalRef; `LogicalStore::GlobalRef` (NEW) has one reference slot, so the short-circuit path emits `Op::PopUnder 1` | GDI-1b |
| `x++`, `--x`, … | §13.4.2.1 steps 1, 2 (ToNumeric of GetValue), PutValue last | `Op::IncGlobal` / `Op::DecGlobal` (NEW), name and prefix flag, as `Op::IncProp`; the reference stays in Rust across the conversion, which can run script | GDI-1b |
| `var x = v` | §14.3.2.1 steps 2, 5 | as `x = v` | GDI-2 (at base a root `var` is a local) |
| `var {a = v} = o`, `var [a = v] = o` | §14.3.3.3 step 2, §8.6.3 SingleNameBinding step 2: ResolveBinding before the value is read and before the default runs | ResolveGlobal into a temporary local, value, default, then GetLocal, Swap, SetGlobalRef | GDI-2 |
| `[x] = v`, `({a: x} = v)` | §13.15.5.x: the target is evaluated before its value is read | not lowered today (`emit_unsupported`) | `#11-vm-assignment-target-completeness`, with these ops (§1.1) |
| `for (x of o)`, `for (var x of o)` | §14.7.5.7: the head is resolved after the next value and written at once | `Op::SetGlobal` = resolve and put with nothing in between | unchanged |

- Spec: decides it.
- One issue, one way: both store ops end in one Rust function, `set_global_binding`, which takes the reference.
- **Rejected**: (a) throw at ResolveGlobal (the right side must run first for `=`); (b) a check at SetGlobal that the name
  was present before (the same information, found too late).

### D-10 The Window's own descriptors and the re-bind contract (GDI-1b)

The own descriptor on the global object is the only judge of what a script may declare. There is no list of reserved
names. So the descriptor must be right before GDI-2 starts creating properties. `install_window_own_members` (NEW,
`vm/host/window.rs`), called once at registration for the Window scope only, defines on `global_object`:

| Name | Descriptor | Getter / setter |
|---|---|---|
| `window` | accessor { E, ¬C } | returns the global object; no setter |
| `document` | accessor { E, ¬C } | returns `VmInner::associated_document` (NEW, `Option<ObjectId>`, a GC root like `screen_instance`); `undefined` before the first bind (VM-defined); no setter |
| `location` | accessor { E, ¬C } | returns `VmInner::location_instance` (NEW, same kind of field); the setter is [PutForwards=href]: Get `location`, TypeError if not an object, `Set(Q, "href", V, false)` (Web IDL §3.7.6, attribute setter step 4.5.8) |
| `top` | accessor { E, ¬C } | today's getter, moved off `Window.prototype`; no setter |
| `name` | accessor { E, C } | today's getter and setter (`vm/host/window.rs:510-525`), moved off `Window.prototype` |
| the event handler attributes | accessor { E, C } | today's pair; `install_event_handler_attrs` gets the global object as its target instead of `Window.prototype` |

The first four are [LegacyUnforgeable] in the IDL. `name` and the event handlers are there because
CreateGlobalVarBinding keeps an existing own property, so `var name = 1` and `var onload = f` reach the setter; with
an inherited accessor they would create an own data property that hides it, for this script and every later one. In a
worker the same holds for the handler attributes of the interface that is declared [Global]: `onmessage` and
`onmessageerror` of DedicatedWorkerGlobalScope, and the ones ServiceWorkerGlobalScope declares, move to the global
object. Those of WorkerGlobalScope (`onerror`, `onlanguagechange`, `onoffline`, `ononline`, `onrejectionhandled`,
`onunhandledrejection`) stay on the scope prototype: that interface is not [Global], and Web IDL §3.8 puts only a [Global]
interface's own regular members on the object (`docs/plans/2026-12-vm-global-object-record.md` E-7).
The natives are the existing host functions; no algorithm is added to `vm/host/`.

Results: `function document(){}` → CanDeclareGlobalFunction false (accessor, non-configurable) → TypeError before any
binding or statement; `let top` → step 3.d SyntaxError (GDI-3); `var document` → allowed and changes nothing;
`window = 1` → TypeError (no setter); `function name(){}` → allowed, replaces the accessor (configurable), as the spec
says.

**Re-bind contract.** `Vm::bind` runs at every script boundary. It may write host data, the global `HostObject`'s
`entity_bits` and `associated_document`. It defines, redefines and deletes no property of the global object.
`Vm::install_document_global` (`vm/host/globals.rs:39-50`) and its call (`vm/vm_api.rs:361`) are removed. After an unbind,
`document` keeps answering the last bound document's wrapper, as today.

- Spec: Web IDL decides the descriptors; HTML says the Window's Document is a fact the getter reads.
- ECS-native: `associated_document` holds a per-VM `ObjectId` and is a realm fact, exception (a), as `screen_instance`; the
  document itself stays an entity.
- Layering: registration and marshalling only.
- **Rejected**: (a) a list of names GDI refuses (a second judge that must follow the IDL by hand); (b) re-defining
  `document` at each bind (`upsert_data_property` overwrites non-configurable properties, `vm/shape_ops.rs:534-580`, so it
  would undo whatever the checks protected).

## §5. Split and order

- **Settled order (2026-12-24)**: **GDI-1a → read cache → GDI-1b-W → GDI-2 → GDI-3 → GDI-1b-R**. Where the text below or the per-PR memo names
  another order or another child for a piece, this line wins. The read cache is its own PR (`docs/plans/2026-12-vm-global-object-record.md`
  §1, §9). GDI-1b is two PRs: **1b-W**, the Window's names (D-10), and **1b-R**, the held reference (D-9: `Op::ResolveGlobal`,
  `Op::SetGlobalRef`). `Op::IncGlobal` / `Op::DecGlobal` go with GDI-2.
- **GDI-1a → GDI-1b → GDI-2 → GDI-3**, each cut from `origin/main` after its predecessor lands (no stacked branches).
- **Place in the lane** (the PM's order): the capture fix → microtask PR 1 → B(a) (right after
  `#11-vm-const-assignment-runtime-throw`) → GDI-1a → GDI-1b → R-6 (a small PR; R-4 needs none) →
  GDI-2 → R-JS-2 → R-JS-3 → class fields → private names. **GDI-3** waits for GDI-2, `#11-vm-const-assignment-runtime-throw`
  and B(a); the last two are on main before GDI-1a starts, so only GDI-2 is left to wait for. The one thing GDI needs from
  the R-JS chain is R-JS-1's `FrameThisEnv::bound` (`vm/frame.rs:127`), on main since #952.
- **What each child holds on its own after landing**: GDI-1a — the standard globals are own properties with their
  attributes, `undefined = 1` throws, the map is gone, and adding or deleting many globals is linear. The Window's names
  are { W, E, C } data as their map values were, so nothing is newly protected and nothing newly exposed. GDI-1b — the
  Window's names are protected by their own descriptors, a bind touches no property, and an assignment to a global name
  writes through the reference that its left side resolved to (D-9). GDI-2 and GDI-3 as in the list at the top.
- **Why GDI-1 is two PRs**: the store and its cost (A1, A7) and the descriptors plus the reference (A1×A8, A4) fail
  independently, touch different layers (core storage; host install and compiler), and 1a alone already edits about 60
  files.
- **Why GDI-1 first**: GDI-2's checks read the global object's own descriptors (§2 A1×A5); without GDI-1,
  `function undefined(){}` passes CanDeclareGlobalFunction and replaces `undefined` (a regression from base, where it is
  only a local); without GDI-1b the same holds for `document`.
- **Why GDI-2 before GDI-3**: var persistence is the silent-wrong on real pages (paydown (c)); GDI-3's step 3.b / 3.d
  needs the non-configurable var properties GDI-2 creates to be testable across scripts (cell L3).
- **The intermediate after GDI-2**: top-level `let` / `const` / `class` are still frame locals; var and function are not.
  That is each axis moved whole, not two mechanisms for one axis: the lexical axis is untouched until GDI-3. Its one
  cross-axis gap — a later script's `let x` over an earlier `var x` runs where step 3.d throws — is the base behaviour,
  and GDI-2's cell S16 records it for GDI-3 to flip.
- **Why not one PR**: M = 42 over K = 3 (§3, SPLIT-DEFAULT); the object record, the host names and references, the var
  / function axis and the lexical axis fail independently (each child's red cells stay red when only another child
  lands). Each child is a terminal unit under this umbrella (the skill's base case).
- Each child runs `/pre-push` and one Codex code gate (GDI-1a, GDI-1b, GDI-2, GDI-3: four gates); a child that needs a
  decision this umbrella does not make returns to plan-review for that delta.

## §6. Landing obligations

- **GDI-1a's landing**: tell the owner of `#11-vm-globals-registration-structure` whether GDI-1a fired its trigger, and
  record the measurements in the PR body (GDI-1a memo §5, §8, §9).
- **GDI-1b's landing**: R-6 can start (it follows directly); tell L3 which names are now own accessors of the global
  object, that `Vm::bind` defines no property, that `Vm::install_document_global` is gone, and that R-1 holds the rest
  (the message names the install helper). Tell the owner of `#11-vm-assignment-target-completeness` D-9's rule.
- **GDI-2's landing**: the two pinning tests are re-expected in GDI-2 itself (cell S15) and the
  `dom_collection.rs` comment rewritten; the PM appends to this slot's row that var and function persist and the
  lexical axis remains (GDI-3). Tell the owner of `#11-vm-function-constructor-global` the contract of D-6;
  the owner of `#11-event-handler-attribute-edge-cases` facet R-2.
- **GDI-3's landing**: close this slot (close text below). Tell the owners of `#11-vm-upvalue-tdz-check`,
  `#11-vm-const-assignment-runtime-throw` and
  `#11-vm-closure-resolution-lexical-position` the edges of §1.1 (their top-level probes re-derive inside a function).
  Record C's edge (§7) on C's row and M1's reuse on the modules row. `vm/tests/tests_url.rs:829-831` is re-expected in
  GDI-3 (cell L15).
  - **Close check** (run on GDI-3's head): `git grep -n 'vm-script-global-declaration-instantiation' <head> -- crates`
    → 0 (no code names this slot as a receiver); `/usr/bin/grep -rn -i -e 'not persist' -e "don't persist" -e
    'script-local' -e 'own script scope' crates/script/elidex-js` → 0 (control on `29f47113`: the four P-8 sites).
  - **Close text**: "Closed by GDI-3 (#<PR>, <sha>): the global object is the object record and holds the Window's
    protected names (GDI-1a, GDI-1b), ScriptEvaluation and var / function declarations (GDI-2) and the declarative
    record with its TDZ and cross-script early errors (GDI-3) are on main. What remains is not this slot's: step 12
    and the sloppy branches → LegacySemantics compat; eval → `#11-vm-function-constructor-global`; the other [Global]
    member accessors → R-1; the handler's name and scope chain →
    `#11-event-handler-attribute-edge-cases`." (The PM fills in the PR number and the sha.)
- PR bodies: each child's red / green record and mutation table (per-PR memo).

## §7. Slot-ledger row and ledger edits (listed, not made)

**Repo ledger** (`docs/plans/2026-07-vm-p4-slot-ledger.md`, a new row, keyed by id; the recorder applies it at this
plan's landing; the PM's ledger keeps its registration row of 2026-12-01 and gains a pointer to this file):

> | `#11-vm-script-global-declaration-instantiation` | **(registered PM 1342)** A classic script's top level runs as a
> function frame, so top-level `var` / `function` / `let` / `const` / `class` die with the frame, top-level `this` is
> `undefined`, and no cross-script early error exists; the standard globals live in `VmInner::globals` beside the global
> object. Governing: ECMA-262 §16.1.6 ScriptEvaluation, §16.1.7 GlobalDeclarationInstantiation, §9.1.1.4 Global
> Environment Records, §9.3.3 SetDefaultGlobalBindings. Umbrella `docs/plans/2026-12-vm-script-global-declaration-instantiation.md`,
> children GDI-1a / GDI-1b / GDI-2 / GDI-3 in `docs/plans/2026-12-vm-script-gdi-children.md`. Edges: `DeclarativeBinding` is the
> first form of umbrella C's cell, and module environments (M1) reuse it (§4 D-2); `#11-vm-const-assignment-runtime-throw` and
> `#11-vm-compiler-skips-analyzed-scopes` land before GDI-1a. | GDI-1a's start (after B(a)) | landing + 30 d |

**Other rows** (the PM's text, at the landings of §6): C (`#11-vm-declarative-environment-and-capture-representation`,
the edge of D-2); `#11-vm-function-constructor-global` (the contract of D-6); `#11-vm-upvalue-tdz-check`,
`#11-vm-const-assignment-runtime-throw`, `#11-vm-compiler-skips-analyzed-scopes` and
`#11-vm-assignment-target-completeness` (§1.1); the modules rows (M1's reuse); `#11-event-handler-attribute-edge-cases` (R-2).

## §8. Residue

| # | Defect (pre-existing, adjacent) | Receiver |
|---|---|---|
| R-1 | The read-only and [Replaceable] [Global] members are not own accessors of the global object: map values become own { W, E, C } data (`navigator`, `history`, a worker's `self`, …), the others and the operations of `WINDOW_METHODS` stay on `Window.prototype` (`vm/host/window.rs:542`). Web IDL [Global] puts them on the object, and a [Replaceable] attribute's setter replaces the property by data (§3.7.6, attribute setter step 4.5.5); the two must come together, or `var self = this` throws. So `navigator = 1` succeeds where the spec throws. The names that decide a declaration's outcome are GDI-1b's, not here (D-10) | `#11-webidl-global-interface-members-own` (L3, 2027-03-31) |
| R-2 | The function's name (P0b-VM-1 reports the SyntaxError of "get the current value of the event handler" step 3.7), the scope chain, `onerror`'s parameters | `#11-event-handler-attribute-edge-cases`, its facets |
| R-3 | [[GlobalThisValue]] is the global object, not a WindowProxy. Observable before any navigation: `Object.preventExtensions(globalThis)` must throw a TypeError on a Window (§1 Out) | no slot (B1's navigation work owns WindowProxy identity) |
| R-4 | **Solved on main** (checked 2026-12-24): an ordinary object used as a large map moves to `PropertyDictionary` at the transition limit; 70,000 properties written and read back are equal | `#11-vm-large-object-shape-growth` (VM P4, 2027-01-31): propose to close |
| R-5 | `add_constant` (`compiler/function.rs`) searches linearly and wraps its u16 index past 65,535 constants in one function, silently. A script with that many distinct names meets it before any global does | `#11-vm-constant-pool-index-wrap` (VM P4, 2027-01-31). The next PR that touches `add_constant` makes the overflow an error; the wider index belongs to the branch-width PR |
| R-6 | `++` / `--` on an upvalue uses the same `Add` sequence as P-11, so `"5"` captured by a closure gives `"51"`; and the local form converts with `to_number`, which throws for a BigInt (`vm/dispatch.rs:415-465`) | `#11-vm-update-expression-tonumeric` (VM P4, 2027-01-15), directly after GDI-1b, whose `Op::IncGlobal` calls one helper that slot can use for all forms |

## §9. Facts to measure (scout questions, before or at each child)

- S-1 (GDI-1a) **answered**: 15 test lines in 6 files (GDI-1a memo §1.1); no test asserts that a built-in is not a property.
- S-2 (GDI-1a) **answered by a run** (2026-12-24): false and `undefined` at base.
- S-3 (GDI-2) Whether a test fixture exists for a worker that calls `importScripts` — **answered** (per-PR memo §9): `vm/tests/tests_worker.rs:308` `import_scripts_fetches_validates_and_runs`; S13 / S13b reuse it.
- S-4 (GDI-3) Whether the shell reuses one `VmInner` (one global object) across a navigation; if it does, the
  declarative record persists across documents exactly as the global object's properties already do (A2×A8), a
  pre-existing defect whose receiver is B1, not this slot.
- S-5 (GDI-3) The census of tests that run several `eval`s on one VM with the same top-level `let` / `const` / `class`
  name, or a `let` after a `var` of the same name: after GDI-3 those are SyntaxErrors. Measured by running the crate's
  suite at GDI-3's red-cell commit and classifying each new failure (fixture reuse vs regression).
- S-7 (GDI-2) The census of scripts in tests and fixtures that the new block early errors reject (P-9), and of top-level
  `function` / `var` names that meet a Window's own accessor, measured at GDI-2's red-cell commit.
- S-6 (GDI-3) Whether `elidex-wpt` runs testharness and the test file as separate scripts in one VM (then GDI-2 is what
  makes harness functions visible to the test).

## §10. Measurements (provenance)

- **Spec** (2026-12-01, `.claude/tools/webref`): `aoid ecma262` on ScriptEvaluation (§16.1.6),
  GlobalDeclarationInstantiation (§16.1.7), NewGlobalEnvironment (§9.1.2.5), CreateGlobalVarBinding (§9.1.1.4.16),
  CreateGlobalFunctionBinding (§9.1.1.4.17), CanDeclareGlobalVar (§9.1.1.4.14), CanDeclareGlobalFunction (§9.1.1.4.15),
  HasLexicalDeclaration (§9.1.1.4.12), HasRestrictedGlobalProperty (§9.1.1.4.13), GetIdentifierReference (§9.1.2.1),
  ResolveBinding (§9.4.2), PerformEval (§19.2.1.1), EvalDeclarationInstantiation (§19.2.1.4),
  InitializeHostDefinedRealm (§9.3.1), SetDefaultGlobalBindings (§9.3.3), ParseScript (§16.1.5), GetThisEnvironment
  (§9.4.3), ResolveThisBinding (§9.4.4), GetGlobalObject (§9.4.6), ScriptIsStrict (§16.1.2), LexicallyDeclaredNames
  (§8.2.6), VarDeclaredNames (§8.2.8), IsConstantDeclaration (§8.2.3), InstantiateFunctionDeclaration (§8.6.1),
  DefineMethodProperty (§10.2.8), HostEnsureCanCompileStrings (§19.2.1.2); `SetRealmGlobalObject` → not an AO in this
  edition. `heading ecma262` 9.1.1.4, 9.1.1.2, 19, 19.1, 13.5.3, 16.1.1, 18. `body ecma262` on ScriptEvaluation,
  GlobalDeclarationInstantiation, `sec-global-environment-records`, the nine `sec-global-environment-records-*` methods
  read here, HasLexicalDeclaration, HasRestrictedGlobalProperty, CanDeclareGlobalVar, CanDeclareGlobalFunction,
  CreateGlobalVarBinding, CreateGlobalFunctionBinding, NewGlobalEnvironment, GetIdentifierReference,
  `sec-object-environment-records-hasbinding-n`, `…-getbindingvalue-n-s`, `…-setmutablebinding-n-v-s`,
  `sec-declarative-environment-records-getbindingvalue-n-s`, `…-setmutablebinding-n-v-s`, PutValue, GetValue,
  `sec-typeof-operator-runtime-semantics-evaluation`, SetDefaultGlobalBindings, InitializeHostDefinedRealm, PerformEval,
  EvalDeclarationInstantiation, `sec-scripts-static-semantics-early-errors`, `sec-undefined`, `sec-global-object`,
  `sec-ecmascript-standard-built-in-objects`. `dfn html` 'run a classic script' (§8.1.4.4), 'import scripts into worker
  global scope' (§10.3.1); `body html` run-a-classic-script, import-scripts-into-worker-global-scope,
  getting-the-current-value-of-the-event-handler; `heading html 8.1.8.1`; `dfn webidl` 'define the global property
  references' (§3.8), `body webidl define-the-global-property-references`. `coverage-map` over §3's rows.
- **Spec** (2026-12-20, same tool): `body ecma262` on the Evaluation clauses of §13.15.2, §13.4.2.1, §14.3.2.1, §14.12.4;
  the Early Errors of §14.2.1, §14.12.1, §14.7.4.1, §14.7.5.1; KeyedBindingInitialization, IteratorBindingInitialization
  (§8.6.3), ForIn/OfBodyEvaluation (§14.7.5.7), ClassStaticBlockDefinitionEvaluation, EvaluateClassStaticBlockBody,
  FunctionDeclarationInstantiation, Object.preventExtensions (§20.1.2.20). `body webidl` on `define-the-attributes`,
  `define-the-operations`, `Global`, `LegacyUnforgeable`, `PutForwards`, `Replaceable`, `named-properties-object`,
  `js-platform-objects`; `idl html Window`, `WorkerGlobalScope`, `DedicatedWorkerGlobalScope`; `heading html 7.2.3.4`,
  `8.1.8.1`; `body html` on `dom-window`, `dom-name`, named access. Preflight over §3: K = 3, M = 42.
- **Code** (2026-12-01, worktree at `29f47113`; line references moved to `043d3d59` on 2026-12-20 by a line diff of each
  file, and the `.globals` population re-counted there: 119 lines with tests, as at `29f47113`): the anchors of §0 / §0.1 by `git show 29f47113:<path>` and `git grep
  … 29f47113`; the P-6 and P-8 commands as written there, each with its control. 2026-12-20 at `043d3d59`: the
  anchors of P-9 … P-11 and of D-5, D-7 … D-10, by reading; nothing was run.
