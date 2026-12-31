# ES modules — umbrella (program M)

**Status**: Draft 4, 2026-12-30. Umbrella, pre-implementation. Structure review: PASS with two conditions, both applied.
Plan review: done, twelve important and two minor findings, all applied (§9). A light check of §4.1 and §4.9 follows.
Lane: VM P4. Slots: `#11-module-scripts-not-run`, `#11-vm-module-opcode-connects`, `#11-vm-dynamic-import`.

Written at `7cded8300`. The engine files of §1.1 were read at `3df182c6f`, and #1654, the one commit between the two, does
not touch them; what it touches was read again. File names are relative to `crates/script/elidex-js/src` unless they
start with `crates/`, `docs/` or `.claude/`. No cargo command was run: "read" means the code was read at that commit.
Spec numbers and steps are from `.claude/tools/webref` (§11). This plan fixes the design and the split. Each PR below
gets its own plan, and the ones marked edge-dense get their own `/elidex-plan-review` before code.

## §0. What this decides

**Missing in the supported surface.** A `<script type="module">` does not run and nothing says so. `import()` gives
`undefined`. `<script nomodule>` runs, because `nomodule` is not read.

**After this program**: module scripts load, link and evaluate as ECMA-262 §16.2 and HTML §8.1.4 to §8.1.6 say, through
the same script element path that classic scripts take (program S, `docs/plans/2026-12-script-element-umbrella.md`).

**Decided before this plan** (the architect's ruling of 2026-12-20 on script elements and modules; not reopened):

1. Records and graph are in the core VM, in a directory of their own, with no host type. Core calls a trait
   (HostLoadImportedModule) and is answered through FinishLoadingImportedModule. Core never fetches.
2. The module map is per VM and its key holds the document's identity from the start. "Being fetched" is not a VM fact:
   it is in S's fetch seam in the World.
3. Specifier resolution and import maps are in the engine-independent crate of S's algorithm: `elidex-script-element`
   (`crates/dom/elidex-script-element`, read: it exports `prepare`, `ScriptHost`, `ResolvedScript`).
4. A module binding uses GDI-3's binding type. The owner of the invariant is VM P4.
5. `<script type="module">` and `nomodule` land in one PR. That PR waits for S, M1 and
   the network prerequisites of module requests. There is no same-origin-only step.
6. Until top-level `await` is supported, a module that uses it fails loudly as a module error. Until M3, `import()`
   returns a rejected promise.

**The condition of decision 4 is met on main.** The GDI umbrella says that `DeclarativeBinding` is "the first form of
the cell C takes over" (`docs/plans/2026-12-vm-script-global-declaration-instantiation.md` §1.1 and D-2). GDI-3 landed
(#1314). The type's doc in `vm/global_env.rs` says that module environments are to keep their bindings in it.

**Not here, with receivers:**

| Not here | Receiver |
|---|---|
| Import attributes (`with { … }`), JSON modules, synthetic module records | M6. Until then the parser refuses `with` (read: `parser/grammar_tests/defects.rs`) |
| CSS, text and WebAssembly modules | not planned. The module type is refused with a TypeError (HostLoadImportedModule step 7.a.v) |
| Module workers, module service workers | M6; `#11-sw-register-module-type` keeps refusing `type: "module"` until then |
| `integrity`, `nonce`, `referrerpolicy`, `fetchpriority`, Content Security Policy for module requests | X47, as for classic scripts (S §0). M2 reads `crossorigin` into the credentials mode |
| Render blocking of module scripts | `#11-parser-blocking-script-execution`, as in S |
| Source phase imports, `import defer` | not planned; the parser refuses both forms |
| Sloppy semantics | none exist in module code (§2 I8) |

## §1. State on main (read)

### §1.1 The engine

| Part | What it does today | Where |
|---|---|---|
| Parser | Accepts `import` and `export` declarations at the top of a Module only, `import()` with one or two arguments in both goals, and `import.meta` in a Module only. `await` is a keyword at the top of a Module | `parser/module.rs` (`parse_import_declaration`), `parser/primary.rs` (`ExprKind::DynamicImport`, `MetaPropertyKind::ImportMeta`), `parser/mod.rs` (`await_is_keyword`) |
| Parser, known defects | 37 Module rows in `KNOWN_DEFECTS`: `export {b}` of an undeclared name, reserved words and `await` as import or export names, a lone surrogate in a string name, a string name exported without `from`, `export default async` arrows refused, `class C { static { await 1 } }` accepted, a `let` and a `var` of one name accepted, import attributes refused | `parser/grammar_tests/defects.rs` |
| Entry | `parse_module` is `pub(crate)` and only tests call it | `lib.rs` |
| Scope analysis | A Module root is `ScopeKind::Module`, always strict. An import is a `BindingKind::Import` binding of the root. Duplicate exported names are an error (`check_duplicate_export`). `export default <expression>` binds nothing: there is no `*default*` binding | `scope/mod.rs`, `scope/visitor.rs` (`visit_export`) |
| Compiler, declarations | `StmtKind::ImportDeclaration` and `StmtKind::ExportDeclaration` are in the no-op arm of `compile_stmt`. So `export const x = 1` compiles to nothing, the declaration included | `compiler/stmt.rs` |
| Compiler, names | Every binding of a Module root, an import included, is a frame local, and an inner function captures it as an upvalue. `VarLocation::Module` has an arm in `resolve_identifier` that no name reaches, so `Op::GetModuleVar` is never emitted | `compiler/resolve.rs` (`resolve_identifier` steps 1 and 3), `compiler/expr_assign.rs`, `compiler/expr_ops.rs` |
| Compiler, expressions | `import()` and `import.meta` compile to `Op::PushUndefined`. Neither `Op::DynamicImport` nor `Op::ImportMeta` is emitted. A top-level `await` emits a TypeError where it runs (`reject_unsupported_await`) | `compiler/expr.rs`, `compiler/function.rs` |
| Dispatch | `Op::GetModuleVar` reads its operand and pushes `undefined`. `Op::ImportMeta` pushes `undefined`. `Op::DynamicImport` pops and pushes `undefined` | `vm/dispatch.rs` |
| Script table | A row for each registered source, `ScriptKind::Classic` or `ScriptKind::NoScript`. `active_script` and `script_of` answer for classic rows only | `vm/script_table.rs` |
| Binding type | `DeclarativeBinding` (a value or none, mutable or not) with `get_value`, `set_mutable`, `initialize`; its fields are private to `vm/global_env.rs` | `vm/global_env.rs` |
| Exotic objects | No one table of internal methods. Each property path has its own arm for the kinds that differ (§4.6). There is no `Proxy` and no `Reflect` | `vm/ops_property.rs`, `vm/ops_element.rs`, `vm/array_index.rs`, `vm/exotic_define.rs`, `vm/natives_object/` |
| Promises | Capabilities and thenable jobs exist (`run_thenable`) | `vm/natives_promise.rs`, `vm/natives_promise_capability.rs` |
| Strictness | Scripts can be sloppy since the scope analysis says which code is strict; Module code is strict by its root | `scope/mod.rs` |

### §1.2 Program S

| Part of S | On main | Name |
|---|---|---|
| Marks on the element | yes (#1091) | `ScriptState` in `elidex-ecs` |
| Prepare | yes. A module, an import map or speculation rules count as started and do not run. M2b adds step 21, and M3 and M2b carry what steps 25 to 33 read (§4.8); the rest of the steps is X47's | `prepare`, `PreparedScript`, `ScriptSchedule`, `script_type`, `ScriptOptions` in `elidex-script-element` |
| The exit of a native, inserted inline scripts | yes (#1640) | `run_insertions`, `Insertions`, the `inserted` list of `ScriptLists` |
| One entry that runs a script, `currentScript`, events | yes (#1633, #1648) | `execute` of `ResolvedScript`, `ScriptHost` (`run_classic`, `fire`, `queue_error`), `ClassicScript` (the source and the muted errors flag) |
| Decoder for external classic scripts | yes (#1642) | `ScriptEncoding` |
| Inserted external scripts with `async` or *force async*: the request in the World, the set *as soon as possible* (S4a) | yes (#1654). The element is in the document's set, its request is a component on the element, and its row in the VM's table of pending fetches holds the entity. The answer runs in a later turn. The end of the document cancels the row | `start` and `settle` in `crates/dom/elidex-script-element/src/external.rs`, `ScriptHost::{base_url, fetch_script}`, `ScriptLists::as_soon_as_possible`, `ScriptState::preparation_document`, `FetchDestination::Script`, `take_and_cancel_pending_fetches` |
| Inserted external scripts that are not async, the list *in order as soon as possible* (S4b) | comes with S4b | `prepare_inserted` in `crates/dom/elidex-script-element/src/consumer.rs` |
| Parser scripts through the lists, the split of the end of loading (S5) | **no**. `run_initial_scripts` still walks the list | `crates/shell/elidex-shell/src/pipeline.rs` |

So the fetch seam that M2a uses is on main, and M2b still waits for S4b and S5.

**What `import()` needs of a classic script**: its base URL and its options, as well as its text and the muted errors
flag. M3 carries both up to `run_classic` (§4.8).

### §1.3 Premises of this program that the reading corrects

- The map was first drawn with three states: fetching, failed, a record. HTML's has two: a list of waiters, or a module script.
  A failed fetch removes the entry, so a later import asks again (*fetch a single module script*, the response steps 1
  and 9). The value is a module script, which has either a record or a parse error. §4.8 follows HTML.
- "Module scripts are deferred" holds for parser scripts without `async`. An inserted one goes to *in order as soon as
  possible* or *as soon as possible*, and an inline one never runs at once (prepare 36, 37).
- M4 was to wait for thenable handling in promises. That is on main.
- `import()` was to be loud after an earlier slice. It still compiles to `undefined`.

## §2. Coupled invariants

- **I1 once**: a record is evaluated at most once. Its evaluation error is kept and thrown again to every later importer.
- **I2 map per document**: a map entry belongs to one document. An answer for a document that is gone reaches nobody.
- **I3 order**: module script elements run in the order of S's lists, with deferred classic scripts. A slow graph holds
  back only what is after it in the same list.
- **I4 roots**: every value that a record, an environment, a pending load or a pending evaluation holds is reachable for
  the collector.
- **I5 live bindings**: an importer reads the exporter's binding, not a copy, with its not-initialised state.
- **I6 cycles**: load, link and evaluate end on a cyclic graph. The members of a strongly connected component become
  `linked` together. When evaluation pops them, each member becomes `evaluated` or `evaluating-async` for itself
  (InnerModuleEvaluation step 16.b.v and vi), and all get the same cycle root.
- **I7 base URL**: the map is keyed by the request URL; nested specifiers resolve against the response's final URL.
- **I8 realm and strictness**: a record belongs to one realm. Module code is strict whatever the realm allows for scripts,
  and its top-level `this` is `undefined`.
- **I9 running script**: while module code runs, the active script or module is its record, for `import()`,
  `import.meta` and the report of an exception.
- **I10 end of the document**: its map entries, element results, pending loads and fetches go. What the end of a document
  stops is fetches and tasks, not jobs. A record stays only as long as something else reaches it.

| Pair | Where they meet |
|---|---|
| I1 × I6 | A module in a cycle is reached again while it is `evaluating`; InnerModuleEvaluation step 3 returns without running it. The error of one member becomes the error of every member on the stack (Evaluate step 9.a). A member that is evaluated again answers with the promise of its cycle root (Evaluate steps 3 and 4), so it waits for a member with a top-level `await` and fails with it |
| I1 × I2 | "Once" is per map entry, so per document and per (URL, type). Two specifiers that resolve to one URL give one record; the same URL as `json` and as script gives two |
| I1 × I5 | A module whose evaluation threw leaves its later `let` bindings not initialised for good. An importer that reads one gets a ReferenceError, also through the namespace object |
| I1 × I9 | The kept error is the same object each time. Its script is the one set at the first throw, not that of the importer that meets it later |
| I2 × I4 | A pending load holds a promise capability, and the host answers later. The capability is a root for as long as the load is pending, and no longer. Between the end of the load and the run of the element, the element's result is the root (§4.9) |
| I2 × I10 | The host's answer names a load by a token. When the document goes, S4's one cancellation takes its module fetches out of the VM's table of pending fetches, so no answer is delivered; its tokens are dropped with the map. No generation is compared anywhere |
| I2 × I7 | A redirect does not change the key. Two request URLs that redirect to one final URL are two records, as HTML says |
| I2 × I3 | An element's result is ready only when its whole graph has loaded and linked. S's lists already wait for a result; the module result is one more kind |
| I3 × I1 | Two elements that name one URL share the record. The first runs it; the second finds it evaluated, runs nothing, and still fires `load` in its own place in the list |
| I3 × I9 | `document.currentScript` is null while a module script element runs (execute 6, module, step 1) |
| I3 × I10 | An element whose graph is still loading when the document goes never runs and fires no event (S's I4) |
| I3 × I6 | A top-level `await` that is pending holds back nothing but its importers. *Run a module script* returns its promise, and *execute* goes on to `load` and to the next element (HTML §4.12.1.1 execute 6 to 8), so later elements and `DOMContentLoaded` do not wait for it (§13.2.7 steps 7 and 8) |
| I4 × I5 | An environment's values are reached from every function object of the module, not only from the map: a function that outlives the document still reads its module's bindings |
| I4 × I6 | A cycle of records must not keep itself alive: records are marked by the collector like any other node, not counted |
| I4 × I10 | Dropping the document's entries is what makes its records collectable (§4.9) |
| I10 × pending jobs and suspended frames | `Vm::release_document_state` ends the entries, loads and fetches, so no answer comes that would continue an `import()` or a load. A job that is already queued and a frame suspended at an `await` are not stopped by a rule. HTML has none for a promise job: its microtask runs the job without asking about the document (§8.1.6.6.4 HostEnqueuePromiseJob step 2), and so does `drain_microtasks`. They go with the VM, which has one document. *Run a module script* keeps its own check (§8.1.4.4 step 2). Modules add no way of stopping. The end of a bracket (`unbind`) ends none of all this. While a job or a suspended frame waits, the collector reaches its record through it (M3, M4) |
| I5 × I6 | In a cycle an importer can run before the exporter's body. A function declaration of the exporter is already there (InitializeEnvironment step 24.a.iii runs at link); a `let` is not, and reads throw |
| I5 × I8 | An import is immutable in the importer and mutable in the exporter. A write through the import is a TypeError at run time, as all module code is strict |
| I6 × I2 | A load of a cyclic graph asks the host once per (referrer, request) and never waits on itself: `[[Visited]]` and the `new` status stop it |
| I7 × I1 | A parse error belongs to the module script, which stays in the map: every importer gets the same object. A failed resolution is not kept by the importer's record, so each load that meets it makes a new error; only a normal answer is recorded (FinishLoadingImportedModule step 1). Either error becomes the error to rethrow of the root module script of the graph (*fetch the descendants of and link*, steps 2 and 7) |
| I7 × I9 | `import()` in a classic script resolves against that script's base URL and fetches with that script's options, so its row in the script table holds both (§4.8, M3) |
| I8 × I2 | The key holds the document and the record holds the realm. Today a VM has one realm, so the realm is not stored; B1 adds it at the same site as the key's document |
| I8 × I9 | An event handler attribute has no active script of its own. If no script is below it on the stack and none is kept for the job, `import()` there gets the realm as referrer, the document's base URL and the default fetch options (HostLoadImportedModule step 6 not taken) |
| I9 × I4 | A frame that runs module code keeps its record alive through the function it runs |

## §3. Spec coverage map

One row per algorithm. "Touch" names the PR of §5 and the site of §4. Steps are the spec's own numbers. Each PR plan has
the step × branch rows of its part.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §16.2.1.1 Static Semantics: Early Errors | all ten rules, and ModuleExportName | duplicate lexical names; lexical against var; duplicate exports; export of an undeclared name; `super`; `new.target`; labels; private names; a lone surrogate | scope analysis and parser (M1a) | ✓ | yes |
| ECMA-262 §16.2.2.1 Static Semantics: Early Errors | both rules | duplicate bound names; duplicate attribute keys | M1a; the attribute rule is M6's | ✗ (M6) | yes |
| ECMA-262 §16.2.3.1 Static Semantics: Early Errors | both rules | a string or a reserved word as a local name of `export { }` | parser (M1a) | ✓ | yes |
| ECMA-262 §16.2.2.4 Static Semantics: WithClauseToAttributes | — | — | none: `with` is refused by the parser | ✗ (M6) | yes |
| ECMA-262 §16.2.1.7.1 ParseModule ( sourceText, realm, hostDefined ) | 1-12 | errors; an export of an imported name becomes indirect (10.a.ii); `export *`; HasTLA (11) | `VmInner::parse_module` (M1a compiles, M1b makes the record) | ✓ | yes |
| ECMA-262 §16.2.1.4 Static Semantics: ModuleRequests | all productions | a request that is already in the list is left out (ModuleItemList, step 3); the order is that of the first occurrence | `ModuleDeclarations` (M1a); the productions with a WithClause M6a | ✗ (M6) | yes |
| ECMA-262 §16.2.1.3.1 ModuleRequestsEqual ( x, y ) | 1-8 | no attributes until M6, so step 1 decides | `ModuleRequest` (M1a) | ✗ (M6) | yes |
| ECMA-262 §16.2.3.7 Runtime Semantics: Evaluation | all six productions | declaration; default function; default class, named or not; default expression, anonymous function or not | `compile_stmt` (M1a) | ✓ | yes |
| ECMA-262 §16.2.1.14 Runtime Semantics: Evaluation | all | an import declaration is empty | `compile_stmt` (M1a) | ✓ | yes |
| ECMA-262 §9.1.2.6 NewModuleEnvironment ( outerEnv ) | 1-4 | step 3 has no user: no `using` declaration exists | `ModuleEnvironment` (M1b) | ✗ (3) | no |
| ECMA-262 §9.1.1.5.1 GetBindingValue ( name, strict ) | 1-5 | indirect; target environment empty; not initialised | `Op::GetModuleVar` (M1a own slots, M1b indirect) | ✓ | yes |
| ECMA-262 §9.1.1.5.4 GetThisBinding ( ) | 1 | `undefined` | the module frame's `this` (M1b) | ✓ | yes |
| ECMA-262 §9.1.1.5.5 CreateImportBinding ( envRecord, name, targetModule, targetName ) | 1-4 | — | `ModuleSlot::Indirect` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.1 LoadRequestedModules ( [ hostDefined ] ) | 1-5 | — | `load_requested_modules` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.1.1 InnerModuleLoading ( state, module ) | 1-6 | unsupported attribute (2.d.i); already loaded; ask the host; count reaches 0 | `vm/module/graph.rs` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.1.2 ContinueModuleLoading ( state, moduleCompletion ) | 1-4 | not loading any more; normal; throw | `vm/module/graph.rs` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.9 GetImportedModule ( referrer, request ) | 1-4 | — | `ModuleRecord` loaded list (M1b) | ✓ | no |
| ECMA-262 §16.2.1.10 HostLoadImportedModule ( referrer, moduleRequest, hostDefined, payload ) | the four requirements | referrer is a script, a module or the realm; same answer for the same pair | `ModuleLoader::load_imported_module` (M1b); the realm and script referrers M3 | ✓ | yes |
| ECMA-262 §16.2.1.11 FinishLoadingImportedModule ( referrer, moduleRequest, payload, result ) | 1-4 | normal, new or repeated; throw; payload is a graph load or a capability | `finish_loading_imported_module` (M1b); the capability payload M3 | ✓ | yes |
| ECMA-262 §16.2.1.12 AllImportAttributesSupported ( attrs ) | 1-3 | — | `ModuleLoader::supported_import_attributes` (M6a) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.2 Link ( ) | 1-7 | abrupt: every module on the stack back to unlinked | `link_module` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.2.1 InnerModuleLinking ( module, stack, index ) | 1-14 | not cyclic (1) has no user until M6; already linking or later; the component is popped together | `vm/module/graph.rs` (M1b) | ✗ (1: M6) | yes |
| ECMA-262 §16.2.1.7.3.1 InitializeEnvironment ( ) | 1-26 | unresolvable or ambiguous indirect export (1.c); namespace import (7.b); unresolvable import (7.c.iii); an import that resolves to a namespace (7.c.iv); var; lexical; function | `initialize_module_environment` (M1b); 7.b and 7.c.iv M1c | ✓ | yes |
| ECMA-262 §16.2.1.7.2.1 GetExportedNames ( [ exportStarSet ] ) | 1-9 | star cycle; `default` left out of a star | `get_exported_names` (M1c) | ✓ | yes |
| ECMA-262 §16.2.1.7.2.2 ResolveExport ( exportName [ , resolveSet ] ) | 1-10 | circular; local; indirect; indirect namespace; `default` through a star; two stars that agree; two that differ | `resolve_export` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3 Evaluate ( ) | 1-11 | already evaluated or evaluating-async; a capability exists; abrupt; normal | `evaluate_module` (M1b) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3.1 InnerModuleEvaluation ( module, stack, index ) | 1-17 | kept error (2.b); evaluating (3); a required module's cycle root has an error; asynchronous (11.c.v, 12); synchronous (13) | `vm/module/graph.rs` (M1b); 11.c.v and 12 M4 | ✓ | yes |
| ECMA-262 §16.2.1.7.3.2 ExecuteModule ( [ capability ] ) | 1-5 | no top-level `await` (3); with one (4) | `execute_module` (M1b; 4 is M4; 3.f has no user) | ✓ | yes |
| ECMA-262 §16.2.1.5.1 EvaluateModuleSync ( module ) | 1-5 | — | none until a record that is not cyclic exists | ✗ (M6) | no |
| ECMA-262 §16.2.1.6.1.3.2 ExecuteAsyncModule ( module ) | 1-10 | — | M4 | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3.3 GatherAvailableAncestors ( module, execList ) | 1-2 | an ancestor's cycle root has an error; count reaches 0; ancestor has its own `await` | M4 | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3.4 AsyncModuleExecutionFulfilled ( module ) | 1-13 | already evaluated with an error; ancestors in order | M4 | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3.5 AsyncModuleExecutionRejected ( module, error ) | 1-11 | already evaluated; ancestors | M4 | ✓ | yes |
| ECMA-262 §9.6.3 IncrementModuleAsyncEvaluationCount ( ) | all | one count for the agent | a counter of the VM (M4) | ✓ | no |
| ECMA-262 §16.2.1.13 GetModuleNamespace ( module ) | 1-4 | ambiguous names are left out | `get_module_namespace` (M1c) | ✓ | yes |
| ECMA-262 §10.4.6.12 ModuleNamespaceCreate ( module, exports ) | 1-10 | sorted by code unit | M1c | ✓ | yes |
| ECMA-262 §10.4.6.1 [[GetPrototypeOf]] ( ) | 1 | null | M1c (§4.6) | ✓ | yes |
| ECMA-262 §10.4.6.2 [[SetPrototypeOf]] ( proto ) | 1 | null → true; else false | M1c | ✓ | yes |
| ECMA-262 §10.4.6.3 [[IsExtensible]] ( ) | 1 | false | M1c | ✓ | yes |
| ECMA-262 §10.4.6.4 [[PreventExtensions]] ( ) | 1 | true | M1c | ✓ | yes |
| ECMA-262 §10.4.6.5 [[GetOwnProperty]] ( propertyKey ) | 1-5 | symbol; not exported; not initialised throws | M1c | ✓ | yes |
| ECMA-262 §10.4.6.6 [[DefineOwnProperty]] ( propertyKey, propertyDesc ) | 1-9 | symbol; absent; each refused field; same value | M1c | ✓ | yes |
| ECMA-262 §10.4.6.7 [[HasProperty]] ( propertyKey ) | 1-4 | symbol; exported, also when not initialised | M1c | ✓ | yes |
| ECMA-262 §10.4.6.8 [[Get]] ( propertyKey, receiver ) | 1-12 | symbol; not exported; a namespace; environment empty; not initialised | M1c | ✓ | yes |
| ECMA-262 §10.4.6.9 [[Set]] ( propertyKey, value, receiver ) | 1 | false, so a TypeError in module code | M1c | ✓ | yes |
| ECMA-262 §10.4.6.10 [[Delete]] ( propertyKey ) | 1-4 | symbol; exported → false | M1c | ✓ | yes |
| ECMA-262 §10.4.6.11 [[OwnPropertyKeys]] ( ) | 1-3 | exports, then symbols | M1c | ✓ | yes |
| ECMA-262 §7.3.15 SetIntegrityLevel ( obj, level ) | 1-6 | a namespace, sealed or frozen, before and after the bindings are initialised | `Object.seal`, `Object.freeze` through the exotic path (M1c) | ✓ | yes |
| ECMA-262 §7.3.16 TestIntegrityLevel ( obj, level ) | 1-6 | the same | `Object.isSealed`, `Object.isFrozen` (M1c) | ✓ | yes |
| ECMA-262 §28.3 Module Namespace Objects | §28.3.1 | { ¬W, ¬E, ¬C } `"Module"` | M1c | ✓ | no |
| ECMA-262 §13.3.12.1 Runtime Semantics: Evaluation | ImportMeta 1-6 | first read; later reads | `Op::ImportMeta` (M1c) | ✓ | yes |
| ECMA-262 §9.4.1 GetActiveScriptOrModule ( ) | 1-4 | a module row; a classic row; none | `active_script` (M1b) | ✓ | yes |
| ECMA-262 §13.3.10.2 EvaluateImportCall ( specifierExpr [ , optionsExpr ] ) | 1-14 | ToString throws; options not an object; `with` not an object; a value that is not a string; unsupported key | `Op::DynamicImport` (M0: 3-9 and a rejection; M3: all) | ✓ | yes |
| ECMA-262 §13.3.10.3 ContinueDynamicImport ( promiseCapability, moduleCompletion ) | 1-9 | load fails; link throws; evaluation rejects; fulfilled with the namespace | M3 | ✓ | yes |
| WHATWG HTML §8.1.6.7.3 HostLoadImportedModule(referrer, moduleRequest, loadState, payload) | 1-14 | worklet or service worker (2); referrer kinds (6); first request validates all (7); resolution error; type not allowed; fetch answer | `load_imported_module` in `elidex-script-element` (M2a); 2 and the realm referrer M3 | ✓ | yes |
| WHATWG HTML §8.1.6.7.1 HostGetImportMetaProperties(moduleRecord) | 1-6 | `url`, `resolve` | M2a | ✓ | yes |
| WHATWG HTML §8.1.6.7.2 HostGetSupportedImportAttributes() | 1 | `type` | M2a returns none; M6 returns `type` | ✗ (M6) | no |
| WHATWG HTML §8.1.4.1 Scripts | the module script struct | record or parse error; error to rethrow; base URL; fetch options | `ModuleScript` (M2a) | ✓ | yes |
| WHATWG HTML §8.1.4.2 Fetching scripts | fetch an external module script graph; an inline one; the descendants of and link; a single module script 1-13 and the response 1-10; a single imported one | in the map; being fetched; bad status; MIME type; redirect | `elidex-script-element` and S's fetch seam (M2a) | ✗ (worker, worklet, modulepreload graphs: M6; `integrity`: X47) | yes |
| WHATWG HTML §8.1.4.3 Creating scripts | create a JavaScript module script 1-10; create a classic script 1, 5, 6 | scripting disabled; parse error; the base URL of a muted classic script is `about:blank` | M2a; the classic steps M3 | ✗ (the other module kinds) | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | run a module script 1-10 | cannot run; error to rethrow; Evaluate; report | `run_module` of `ScriptHost` (M2a) | ✓ | yes |
| WHATWG HTML §8.1.4.6 Runtime script errors | report an exception | a rejected evaluation promise | the existing report path (M2a) | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare 21, 27, 33, 35.11, 36, 37; execute 5, 6 | `nomodule` on a classic script; module, external and inline; the three lists; `currentScript` null | `prepare`, `execute` of `ResolvedScript` (M2b) | ✗ (22-23, 26, 28-32: X47; importmap: M5) | yes |
| WHATWG HTML §8.1.5.1 The resolution algorithm | resolve a module specifier 1-14; a URL-like one | relative, absolute, bare | `resolve_module_specifier` (M2a without maps: 7, 12-14; M5: all) | ✓ | yes |
| WHATWG HTML §8.1.5.2 Import maps | — | — | M5 | ✓ | yes |
| WHATWG HTML §8.1.5.3 Import map processing model | parse; merge; the resolved module set | — | M5 | ✓ | yes |
| WHATWG HTML §8.1.4.8 Import map parse results | create; register | — | M5 | ✓ | yes |
| WHATWG HTML §2.5.4 CORS settings attributes | the credentials mode of a state | No CORS and Anonymous → `same-origin`; Use Credentials → `include` | the function from `crossorigin` to mode and credentials mode (M3 calls it for classic scripts, M2b for prepare 27) | ✓ | yes |
| WHATWG HTML §4.6.8.12 Link type "modulepreload" | 1-14 | empty `href`; `as` of no use; URL failure; result null or not | M6c | ✓ | yes |

**Breadth**: K = 2 (ECMA-262, WHATWG HTML), M = 69 → SPLIT-DEFAULT. The split is §5: ten units, the largest (M1b) with
17 rows. The `✗` rows name their receiver.

### §3.1 User-input touch audit

Every "yes" row takes page input: module source text, specifier strings, the shape of the graph (cycles, stars,
ambiguity), the response (status, MIME type, redirect), and the time at which answers arrive. The loader's answers are
host input to core: core checks a token before it uses an answer (§4.7) and never trusts the order.

## §4. Design

Each decision names its ground in CLAUDE.md's order: the spec, then the ECS-native principles, then nothing else.

### §4.1 Where things live

| Thing | Form | Place | Ground |
|---|---|---|---|
| Module record, graph algorithms, environment, namespace object | Rust types and functions over `ModuleId` (NEW) | core VM, `vm/module/` (NEW), not behind the `engine` feature | decision 1; it is the language |
| The seam | trait `ModuleLoader` (NEW) | defined in `vm/module/`, held by the VM, implemented by the host and by tests | decision 1 |
| Specifiers, module type, fetch options, import maps | pure functions over strings and URLs | `elidex-script-element` | decision 3; Layering mandate |
| HTML's module algorithms (the host hook's body, fetch a single module script, fetch the descendants and link, run a module script) | functions generic over a trait `ModuleEngine` (NEW) that names the engine's record and error handles | `elidex-script-element` | Layering mandate: an HTML algorithm is not written in `vm/host/` |
| A module script (record or parse error, error to rethrow) | `ModuleScript` (NEW), generic over the engine's handles; its base URL and options are those of its row in the script table (next line), to which it refers. The map and the element results share it; neither has a copy, because the error to rethrow is written after the map has the entry | type in `elidex-script-element`; values in the VM's host data | HTML §8.1.4.1 |
| The base URL and the fetch options of a script, of either kind | fields of the script's row, and nowhere else: `ModuleScript` and the record's `host_defined` name the row | the VM's script table | HTML §8.1.4.1: an item of the script, needed as long as its code can run (§4.8) |
| The owner in a key | `SettingsOwner` (NEW): the owner of the environment's settings, which is the Document of a window and the scope of a worker. Its only value today is the entity of a Document, the identity that the VM's wrapper table uses (`WrapperOwner::Entity`) | `elidex-script-element` | decision 2. No type of M2a names the Document itself, so M6b adds a kind of owner and no new key |
| The module map | `ModuleMap` (NEW): (`SettingsOwner`, request URL, module type) → `ModuleScript` | type in `elidex-script-element`; one instance per VM, in the VM's host data | decision 2; side-store rule, exception (a): it holds per-VM handles |
| The result of a module script element | `ModuleResults` (NEW): the script element's entity → its `ModuleScript`. Inline and external elements both use it; the entry of an external one is the module script that the map has. S's list in the World holds the entity and one of three marks: no result yet, a null result, a module script | one instance per VM, in the VM's host data | side-store rule, exception (a): the value holds a record or an error object, which are handles of one VM, so it cannot be a component. The mark is plain data, so it can |
| The state of one graph load (HTML's *loadState*) | `GraphLoad` (NEW): the error to rethrow, the destination, the owner whose fetches these are | the VM's host data, by number | HTML §8.1.4.2, *fetch the descendants of and link* step 3. The error is a VM value |
| Module requests that are being fetched | `ModuleFetches` (NEW), a component on the entity of the `SettingsOwner`: (URL, type) → the tokens that wait. An index against a second request; it does not own the fetch | `elidex-ecs`, beside `ScriptLists` | decision 2; a fact of one owner, plain data, gone with the entity |
| The request and its answer | S4's: the owner's own network handle, the VM's one table of pending fetches (`pending_fetches`) with one more `FetchDestination`, its one place that takes answers, its one cancellation at the end of a document. The place that receives is the owner's: today the Document's | S's seam, on main since #1654 | decision 5; One issue, one way |
| Marshalling | `ModuleEngine` and `ModuleLoader` implemented by forwarding | `vm/host/` | Layering mandate |

`ModuleLoader` is a plain trait, not a plugin trait: it is a host-defined operation of ECMA-262 with one implementer per
embedding, like `ScriptHost`, not a point where a page or a user adds behaviour.

### §4.2 Records and the status machine (M1b)

`VmInner::modules` (NEW) is a table of `ModuleRecord` (NEW); a `ModuleId` is a row. A record has the fields of ECMA-262
Tables 39, 41 and 53 under their own names: status, evaluation error, DFS ancestor index, requested modules, loaded
modules, cycle root, HasTLA, asynchronous evaluation order, top-level capability, asynchronous parents, pending
asynchronous dependencies, environment, namespace, import meta, the entry lists, and `host_defined`, which names the
record's row in the script table, where the values are that the host gave to `parse_module` (§4.8). The realm is the VM (§2 I8 × I2).

- `ModuleStatus` (NEW) has the seven values of Table 41, and only the algorithms of `vm/module/graph.rs` (NEW) write it.
  Every assertion of the spec's steps is a `debug_assert`.
- There is one record kind, Source Text. A second kind and the "not a Cyclic Module Record" branches come with M6's
  first synthetic record; no trait is built for a kind that does not exist.
- The code of a record is a row of the script table: `ScriptKind::Module` (NEW) holds the `ModuleId`. So
  `active_script` answers for module code, and a thrown error has its module as script, by the code that classic
  scripts use. `ScriptId` becomes the id of either kind.
- **One rule for every walk over the graph.** The page decides how deep each one goes: loading, linking, evaluation,
  ResolveExport, GetExportedNames, GatherAvailableAncestors, AsyncModuleExecutionRejected, and the collector's marking.
  Each one iterates with a stack of its own on the heap, or stands under the check that the interpreter's entry uses
  (`ensure_stack` in `stack_guard.rs`, through `check_entry` in `vm/resource_limit.rs`) and ends in the resource-limit
  error. Marking, GatherAvailableAncestors and AsyncModuleExecutionRejected have no step that can fail, so they iterate.
  M1b's and M4's plans say which form each walk has.
- **Quantities.** M2a's plan decides how limits are treated.
- `Evaluate` always returns a promise, also for a graph without `await` (Evaluate steps 6, 10.c.iii).

### §4.3 What a module compiles to (M1a)

`compile_module` (NEW) returns a `CompiledModule` (NEW): two functions and a table.

- **The body**: the module's statements. An import declaration and `export { … }` with or without `from` emit nothing.
  `export` before a declaration compiles the declaration. `export default` of an expression evaluates it, names an
  anonymous function `default`, and initialises the `*default*` binding; an unnamed default class does the same; a
  default function is a declaration (§16.2.3.7). Its `this` is `undefined`.
- **The instantiation function**: for each top-level function declaration, `Op::Closure` and `Op::InitModuleVar` (NEW).
  Core runs it once, at InitializeEnvironment step 24, in a frame of the module. It exists because the spec creates
  these functions at link, before any module of the graph runs, and a cycle can call one before its module's body ran.
  The functions capture nothing: their outer names are module slots.
- **`ModuleDeclarations`** (NEW): the slots of the environment in the order of the root scope's bindings, each with its
  kind (var, function, let, const, class, import); the requested modules (below); ImportEntries;
  LocalExportEntries, IndirectExportEntries and StarExportEntries as ParseModule step 10 sorts them; HasTLA.
- **The requested modules** are unique, in the order of their first occurrence (§16.2.1.4, by ModuleRequestsEqual). An
  `import` and an `export … from` of one specifier make one request, and the entries of both are kept. So the loader is
  called once per request. M6a compares the attributes too.

Rejected: (a) one function with a prologue, as GDI's D-4. Link and evaluation are apart in time, and other modules run
between them. (b) Creating the function objects in Rust. That is a second closure constructor, which D-4 rejected.

The early error for an undeclared private name (§16.2.1.1) is the parser's check of
`docs/plans/2026-12-vm-class-private-names.md`, which covers both goals; M1a adds rows, not a second check.

The scope analysis gains the `*default*` binding. The no-op arm of `compile_stmt` loses both module statements in M1a,
so that no export compiles to nothing once `parse_module` has a caller.

### §4.4 The environment and how code addresses a binding (M1a, M1b)

**One mechanism with GDI-3's.** A binding of a root scope that is an environment record is no frame local and no
upvalue. GDI-3 made that so for a script's root (`ScopeAnalysis::declares_globals`). M1a makes it so for a Module root:
`build_function_scopes` gives no local to any binding of a `ScopeKind::Module` root, and `resolve_identifier` answers
`VarLocation::Module(position)` for every one of them, from any function of the module. Today's step 3, which is
meant for imports and is never reached, goes.

| | Script root (GDI-3) | Module root (M1) |
|---|---|---|
| Binding state | `DeclarativeBinding` | `DeclarativeBinding`, the same type and the same three functions |
| Store | a `Vec` that only grows, in `GlobalDeclarativeRecord` | a `Vec` of fixed length, in `ModuleEnvironment` (NEW) |
| Address | a name, looked up when the code runs; the position is cached | the position, known when the code is compiled |
| Captured by closures | never | never |
| Not-initialised state | checked at every read and write | the same |

- A slot is `ModuleSlot` (NEW): `Own(DeclarativeBinding)`, or `Indirect { module, position }` for an import
  (CreateImportBinding). ResolveExport ends at a local export, whose local name is never an import (ParseModule step
  10.a.ii), so an indirect slot points at an own slot: one hop. A namespace import is an own, immutable, initialised
  slot (InitializeEnvironment steps 7.b, 7.c.iv).
- The position of an export is known from the exporter's table, so linking needs no environment of the exporter.
  A read through an indirect slot whose target environment is not there throws a ReferenceError (§9.1.1.5.1 step 3.c).
- Ops: `Op::GetModuleVar` (exists, connected here), `Op::SetModuleVar` (NEW), `Op::InitModuleVar`. A read calls
  `get_value`; a write calls `set_mutable`, and a write to an indirect slot is a TypeError after its right side ran.
  Update expressions and patterns use the same three. The position is in the instruction, so there is no inline cache.
- A frame finds its environment through its function: `CompiledFunction::module` (NEW) is set when the code is
  registered, and the frame reads it once when it is pushed. A function called from another module reads its own.
- The record keeps the root's names with their positions. Exports need them, and so does any later reader by name.
- This closes `#11-vm-upvalue-tdz-check` for a module's top-level names, as GDI-3 did for a script's, and takes over
  from `#11-vm-assignment-target-completeness` the three writes to an imported binding.
- **Umbrella C**: a module environment adds a store and an address mode, and no binding state. When C takes the cell
  over, the slot's `Own` arm follows it. The store's place is decided in §9 F1.
- Cost: a root name of a module costs one table read more than a frame local, at every use. M1a's plan sets limits for
  loops at the top of a module, as GDI-3's plan did, and measures them. Block and loop bindings stay frame locals.

### §4.5 ResolveExport, stars, cycles, ambiguity (M1b; GetExportedNames M1c)

`resolve_export` (NEW) is §16.2.1.7.2.2 step by step, with a resolve set of (module, name) pairs. Its answer is one of
four: a binding (module, position), a namespace of a module, null, ambiguous.

- Order: local, then indirect, then `default` gives null, then every star. Two stars agree only if module and binding
  are the same (9.e.iii); ParseModule's rewrite of exported imports is what makes two re-exports of one binding agree.
- A circular request gives null, not an error; the importer's InitializeEnvironment makes it a SyntaxError.
- It has no side effect and its answer for (module, name) never changes after loading, so the linked result is kept in
  the importer's slot and in the namespace's export table (the note of §10.4.6.8 allows it). Nothing resolves at run time.
- `get_exported_names` (NEW) is §16.2.1.7.2.1 with its star set; it keeps ambiguous names, and GetModuleNamespace drops them.

### §4.6 The namespace object and the VM's property paths (M1c)

`ObjectKind::ModuleNamespace` (NEW) holds its module and the sorted export names with their resolved targets. Its
storage holds one property, `@@toStringTag`. Its string-keyed properties are not stored: each is read from the binding.
The VM has no table of internal methods, so each of the eleven is met where its path is (read at `3df182c6f`):

| Internal method | Answer | Paths that must have the arm |
|---|---|---|
| [[Get]] | the binding's value; ReferenceError if not initialised; a symbol is ordinary | named reads (`walk_property` in `vm/ops_property.rs`, which also serves a namespace found on a prototype chain); computed reads (`get_element`, `lookup_element` in `vm/ops_element.rs`); no inline cache entry |
| [[HasProperty]] | true for an export, initialised or not | `op_in`, with a walk of its own that asks for presence and reads no value |
| [[Set]] | false | `ordinary_set_with_throw` (`vm/ops_property.rs`), `set_element`; also as a prototype of the receiver |
| [[Delete]] | false for an export, true for any other string | `try_delete_property` |
| [[GetOwnProperty]] | { value, W, E, ¬C }; throws if not initialised | `own_property` and the descriptor natives (`vm/natives_object/descriptor.rs`), `hasOwnProperty`, `propertyIsEnumerable`, object spread, `Object.assign`, `JSON.stringify` |
| [[DefineOwnProperty]] | the nine steps | `define_exotic` (`vm/exotic_define.rs`) |
| [[OwnPropertyKeys]] | exports in code unit order, then symbols | the key lists of `vm/array_index.rs`, behind `Object.keys`, `for-in`, spread and the two `getOwnProperty…` natives |
| [[GetPrototypeOf]] | null | the object's prototype field, set once |
| [[SetPrototypeOf]] | true for null, false otherwise | `native_object_set_prototype_of` |
| [[IsExtensible]] | false | the object's flag, set once |
| [[PreventExtensions]] | true | `prevent_extensions` (`vm/natives_object/integrity.rs`). `Object.seal` and `Object.freeze` read the storage there (`collect_keys`), which has no export: a namespace goes through [[OwnPropertyKeys]], [[GetOwnProperty]] and [[DefineOwnProperty]] instead. With every binding initialised, `seal` succeeds and `freeze` of a namespace with an export is a TypeError. While one is not, `seal` is a ReferenceError; `freeze` stops at the first name in code unit order: a TypeError if it has a value, a ReferenceError if not (§7.3.15 steps 4 and 5, §10.4.6.6 step 2, §10.4.6.5) |

`has_plain_own_properties` of `ObjectKind` is false for the kind, so no fast path reads its storage as the whole answer.
The VM already has kinds whose names are not in their storage (`has_virtual_names`). The namespace joins them, and all
questions to such an object go through one file, `vm/virtual_own.rs` (NEW), which will also serve `Proxy` (slice plan, row
10b). `docs/plans/2026-12-vm-es-modules-m1c-namespace.md` has the census of the paths; it adds the global
object's record, writes below a namespace and the visibility of a collection's names to this table.

`import.meta` (M1c-3): `Op::ImportMeta` reads the frame's module, creates the object once with a null prototype, asks
the loader's `import_meta_properties` (NEW) for its properties, and keeps it in the record (§13.3.12.1 steps 3 to 6).

### §4.7 The loader trait and both outcomes (M1b)

`load_imported_module` comes with M1b, `import_meta_properties` with M1c and `supported_import_attributes` with M6a: each method
comes with its first caller.

| Method of `ModuleLoader` | Spec | Contract |
|---|---|---|
| `load_imported_module(referrer, request, load_state, token)` | HostLoadImportedModule | `referrer` is `Referrer` (NEW): a module, a script, or the realm. `load_state` is the number that the caller of `load_requested_modules` gave, or none for `import()`. `token` is a `LoadToken` (NEW). The return value is `LoadAnswer` (NEW): the result now, if the host has the module or refuses the request, or "later". A new error is its kind and its text, and core makes the object. The call cannot enter the algorithms of `vm/module/` |
| `import_meta_properties(module)` | HostGetImportMetaProperties | keys and values for a new `import.meta` |
| `supported_import_attributes()` | HostGetSupportedImportAttributes | the same list every time |

**An answer that is known at once comes back at once.** Core performs FinishLoadingImportedModule with it before it
looks at the next request. So when the host's static check refuses the first request, the load is over and no sibling is
asked for (InnerModuleLoading step 2.d.iv). It is a return value and not a call back, so a long chain of known modules
nests no calls (§4.2). A later answer comes through `VmInner::finish_loading_imported_module` (NEW), given the token and
the result, in a task:

- **A record**: FinishLoadingImportedModule step 1 notes it in the referrer's loaded modules, then the load goes on
  (ContinueModuleLoading) or the import call does (ContinueDynamicImport).
- **A thrown value**: the graph load's promise is rejected with it, or the import call's.
- A token that the VM no longer knows does nothing (§2 I2 × I10). A token is used once.

Core keeps what a token stands for (the loading state with its capability and visited list, or the import call's
capability) in a table of pending loads, which is a root (§4.9). What waits for an answer in the host, `ModuleFetches`, holds
tokens only and no VM value.

**An answer after its load is over.** A load that failed goes on receiving answers for the siblings it had asked for.
FinishLoadingImportedModule step 1 still notes a record in the referrer's loaded modules, and ContinueModuleLoading step 1
then stops. So in a live document the token keeps its referrer and request until its answer comes, and nothing else of
the load. The host's step that writes the error to rethrow finds the `GraphLoad` gone and writes nothing.

The host makes records with `VmInner::parse_module` (NEW), given the source and `host_defined`, which is ParseModule: a
`ModuleId`, or the SyntaxError object. Tests use an in-memory loader: a map from specifier to source, with answers in an
order that the test chooses.

### §4.8 Module scripts, the map and the fetch (M2a)

- **Resolve** (`resolve_module_specifier` (NEW), HTML §8.1.5.1): M2a implements steps 7 and 12 to 14, the URL-like
  specifier: absolute, or starting with `/`, `./` or `../`. A bare specifier is the TypeError of step 14. M5 adds the
  steps between. The crate gains the workspace's `url` dependency.
- **The host hook** (HTML §8.1.6.7.3): on the first request of a referrer it validates every request of that referrer
  (step 7), so that one bad specifier stops the graph before any fetch of its siblings. The first error goes to the load
  state, if there is one, and to the caller. Without a load state (`import()`) only the caller gets it.
- **Base URL and fetch options.** A script of either kind has both in its row of the script table, because its code can
  call `import()` or `import.meta.resolve` for as long as it can run, also after its element's result is gone; an inline
  module is in no map at all. For a module they are what the host gives to `parse_module` as `host_defined` (M2a). For a
  classic script M3 adds them to `ScriptKind::Classic`, beside the muted errors flag, and to `ClassicScript`, the
  argument of `ScriptHost::run_classic`. They are required there, as `muted_errors` is: no default, so each caller says
  what it has:

| Classic script | Base URL | Options | What M3 adds |
|---|---|---|---|
| External, inserted or from the parser | the response's URL; `about:blank` if muted (§8.1.4.3 step 1) | the `ScriptOptions` that S4a fixes at preparation | `settle`, the parser's loader and `ResolvedScript` carry both to `run_classic` |
| Inline | the document's base URL at preparation (prepare 36.1) | the same reading of the element (prepare 26 to 33) | `ScriptSource::Inline` carries both beside the text |
| The script of a worker or of a service worker | the response's URL | the default options | the callers in `vm/worker_thread.rs` and `vm/sw_thread.rs` |
| `importScripts` | the response's URL; `about:blank` if muted | the default options | `run_imported_script` in `vm/host/worker_scope.rs` |

  The credentials mode of the options comes from the element's `crossorigin` (§2.5.4) through one function,
  which also gives the mode of the classic request. The options of a request
  that a script makes are a copy of its own, with an empty integrity and the priority `auto` (*get the descendant script
  fetch options*; the integrity of an import map comes with M5).
- **Fetch a single module script**: if the map has the key, answer with that module script. If `ModuleFetches` has it,
  add the token to the waiters. Otherwise write a request for S's seam: mode `cors`, credentials mode from the options,
  destination `script`, and the referrer below. When the answer arrives as a task: a bad status or no body removes the
  entry and answers every waiter with a failure; otherwise the body is decoded as UTF-8, whatever charset the response
  names, a response that is not a JavaScript MIME type gives no module script and removes the entry too, and the rest
  goes to `parse_module`. The MIME check compares the essence (`is_javascript_mime_essence` in `elidex-api-fetch`), so
  parameters do not matter. The check and the decoder of classic scripts (`ScriptOptions::decode`) follow other steps
  and are not used here. The module script's base URL is the response's final URL; the key stays the request URL (§2
  I7).
- **Two uses of a base URL, kept apart.** *Resolving* a specifier uses the base URL of the referencing script, or the API
  base URL of the settings when there is none (*resolve a module specifier* steps 2 and 3). The *referrer of the request*
  has two cases: the base URL of the referencing script when the referrer is a script or a module (HostLoadImportedModule
  step 6.3), and `client` otherwise, that is for the realm as referrer (step 5) and for the first module of an external
  graph (*fetch an external module script graph* step 1). So a request holds a referrer of one of the two kinds, not a URL.
- **The fetch's life is S4's** (S4a, #1654): a module request goes out on the document's own network handle and
  is a row of the same table as `fetch()` and inserted scripts, with a destination of its own. An answer belongs to a
  document because it arrives at that document's receiver, and a document that ends cancels its rows. The VM installs
  its network handle once, before its first request. Neither the request nor the record carries a generation.
- **The owner in the key** is the owner of the environment's settings, today the Document entity (§4.1). The map is
  emptied by `Vm::release_document_state` (§4.9). When B1 adds the realm to the wrapper key, it adds it here at the same
  place and time.
- **Never muted**: *muted errors* is an item of a classic script only (HTML §8.1.4.1). A module is always fetched with CORS,
  so there is nothing to mute.
- **Run a module script** (HTML §8.1.4.4): step 2 asks whether the document may run script. An error to rethrow gives a
  promise rejected with it and nothing runs; otherwise the promise is that of `Evaluate`. Both are reported in one way,
  upon rejection of that promise (step 8), so the report comes in a microtask. No microtask checkpoint of its own: S's
  entry has the rule.
- **The element** (M2b): prepare reads `nomodule` (step 21) and the credentials mode (27), and gives a module element a
  place in one of S's three lists (37). Its result is ready when the whole graph is linked or has failed, for an inline
  one in a task of its own (36). Execute runs it with `currentScript` null and then fires `load` for an external one,
  also when the promise is rejected or still pending; a null result (a fetch that failed) fires `error`. `ScriptHost`
  gains `run_module` (NEW), which takes the element and finds its result in `ModuleResults`. One schedule serves both
  kinds of script.

### §4.9 Roots and lifetimes (M1b; the host's part M2a, the element's M2b)

| Root | From | To |
|---|---|---|
| The map's module scripts: record or parse error, and the error to rethrow | the response is parsed | the end of the document |
| The element results, the same parts | the element's module script exists: for an inline element before its descendants are fetched, for an external one when its own fetch has answered. So nothing between the load, the link, the task that marks the element ready and its turn in the list lacks a root | one of the three cases below |
| The error to rethrow of a `GraphLoad` | the first error | the `GraphLoad` goes (below) |
| Core's table of pending loads: capabilities and visited lists | the load or the `import()` begins | its answer, or the end of the document |
| Frames, running or suspended, and the queue of jobs | as today | as today |

**An element result goes in three cases, and in no other:**

1. The element was executed: *execute the script element* is over for it, also when it returned at step 2 or 4.
2. The element was cancelled: S takes it out of its list without executing it, and tells the host in the same step.
3. `Vm::release_document_state`.

A graph that fails to load after its root was fetched does not end the entry: the mark in S's list then says "null", and
the entry goes when the element is executed (case 1, step 4).

**A `GraphLoad` goes** when the reaction to its loading promise has run to its end, whatever the result: fulfilled (*fetch the
descendants of and link* step 6), rejected with an error to rethrow (7.1, after the error is with the root module script),
or rejected by a failed fetch (7.2). Not when the promise is settled: the reaction is a later job and still reads it. It
goes too when its element is cancelled, and at `release_document_state`. No later answer reads it again (§4.7).

`unbind` is not among them. It closes every bracket, so it runs many times while an element waits for one before it or
for its task. `ModuleResults`, `ModuleMap` and the `GraphLoad`s are of class 2, document lifetime, of the
wrapper-lifetime taxonomy in `vm/lifecycle.rs`: kept across turns until `release_document_state`. That call empties all
three, drops core's pending loads and the entries of `ModuleFetches`, and S4's cancellation in it ends the fetches.

A record is a node that the collector marks, as an upvalue is. It is reached from a map entry, an element result, a
pending load, a frame, a job, a function object whose code is of that module, the `resolve` function of its
`import.meta`, a namespace object, and another record (its loaded modules and its indirect slots). The `resolve`
function names its record itself, so it needs no other root. A marked record marks its environment's values, its
namespace, its `import.meta`, its evaluation error and its capability. Cycles of records need nothing special.

*Asynchronous parents* (M4) lead from a dependency to its importers, so they are marked only while they are needed: from the
moment InnerModuleEvaluation step 11 adds them until AsyncModuleExecutionFulfilled or AsyncModuleExecutionRejected has gone
through them. The list is then emptied, which nothing can observe: both return at step 1 for a record that is evaluated,
and step 11 adds no parent to it. Without that, a dependency that stays in the map would keep the environment of each
inline module that ever imported it.

A record that is not marked loses its values.

After the end of a document, a function of one of its modules that something still holds keeps that record, through it the
records that it imports from, and what their values reach.

### §4.10 Errors

| Error | Made | Kept | Seen by |
|---|---|---|---|
| Parse error | `parse_module`, a SyntaxError | by the module script, one object | every importer; the error to rethrow of each root module script whose graph has it |
| Bad specifier, type not allowed | the host hook, a TypeError, new at each load | while the graph loads by its `GraphLoad`, then by the root module script as its error to rethrow; for `import()` not kept | the element whose graph it is; the caller of `import()` |
| Fetch failure | the host hook, a TypeError | not kept: the entry is removed | the element gets `error`, and nothing is reported; `import()` is rejected with it; a later import asks again |
| Unresolvable or ambiguous name | InitializeEnvironment, a SyntaxError | not kept by core: Link puts the stack back to unlinked. For an element by the root module script, as its error to rethrow | the caller of Link, each time anew |
| Evaluation error | the module's code | by the record, the same value for good | every later importer |
| A refusal of §4.11 | where the table says | as the kind it stands in for | the same |

**Reported in one place.** An error to rethrow and an evaluation error both reach the page through the rejected promise of
*run a module script*, once per element that runs it. An external element then still gets `load`; only a null result gives
`error`. `import()` reports nothing: it rejects the promise of its caller.

A resource limit of the compiler stays a limit and is not turned into a SyntaxError, as for classic scripts.

### §4.11 Refusals, each owned by the PR that first makes the form reachable

| Form | Until | Refusal | Owner |
|---|---|---|---|
| `import(x)` in any code | M3 | the specifier and the options are evaluated, and an error in either is thrown by the call; then ToString runs and the options are read, and an error of either rejects the promise; otherwise the promise is rejected with a TypeError that says dynamic import is not supported (EvaluateImportCall steps 3 to 11 kept) | M0 |
| `new import(x)` in both goals | for good | a SyntaxError before anything runs: ImportCall is a CallExpression, so it is no operand of `new` (§13.3) | M0 |
| `import(...a)` | for good | a SyntaxError: the argument is an AssignmentExpression (§13.3) | the private-names work (`docs/plans/2026-12-vm-class-private-names.md`), before M3 |
| A module with a top-level `await` or `for await` | M4 | its evaluation throws a TypeError before any of its code runs, at the step where the spec would start it asynchronously (InnerModuleEvaluation step 12). The error is kept as its evaluation error. Today's TypeError in the middle of the body goes | M1b |
| `import * as ns`, `export * as ns`, an import that resolves to a namespace | M1c | Link throws a TypeError | M1b |
| The 37 known Module defects of the parser, less import attributes | — | fixed in M1a: none of them is left when `parse_module` gets a caller outside tests | M1a |
| `import … with { }`, `export … from … with { }` | M6 | the parser's SyntaxError, as today | M1a keeps it |
| A bare specifier | M5 | the TypeError of *resolve a module specifier* step 14, which is also the right answer without an import map | M2a |
| `<script type="importmap">` | M5 | counts as started and does not run, as today | M3 keeps it |
| `import()` in a worker or a service worker | M6b; for a service worker for good | TypeError (HTML's hook step 2 for a service worker; VM-defined for a dedicated worker until module workers exist) | M3 |
| A module type other than JavaScript | M6 | TypeError (the host hook, step 7.a.v) | M2a |

## §5. Programs and PRs

"Lines" are estimates of non-test lines. "Plan review" marks the PRs that are edge-dense under this umbrella.

| PR | Scope | Waits for | Lines | First gain a page sees | Plan review |
|---|---|---|---|---|---|
| **M0** `import()` rejects | `ExprKind::DynamicImport` compiles to its operands and `Op::DynamicImport`; the arm makes the rejected promise of §4.11; the parser refuses `new import(x)` in both goals. Written on its branch, not on main yet | nothing | 80 | code that calls `import(x)` gets a promise: a `catch` handler runs | no: one axis |
| **M1a-1** what is refused | the early errors of §16.2.1.1, §16.2.2.1 and §16.2.3.1; the parser's Module defects, with the 44 Script rows that share their sites; one reading of `async(`; HasTLA from the parser | M0, private names PR 2 | 260 | none from modules | yes, one plan for both: scope analysis × lowering × early errors |
| **M1a-2** what a module compiles to | §4.3 and the compile side of §4.4: `compile_module`, both functions, `ModuleDeclarations` with its unique requests and names, every root binding as `VarLocation::Module`, the three ops emitted, `*default*`. Tests read tables and bytecode | M1a-1 | 650 | none | the same plan |
| **M1b** records and the graph | §4.2, the run side of §4.4, §4.5, §4.7, §4.9, §4.10: `vm/module/`, `ModuleLoader`, load, link, InitializeEnvironment, ResolveExport, synchronous evaluation, the kept error, cycles, record marking, module rows in the script table, the form of each walk (§4.2), the refusals of §4.11 for `await` and namespaces. Two PRs with one plan (`2026-12-vm-es-modules-m1b-records.md`): **M1b-1** records and loading, **M1b-2** environment, link and evaluation | M1a | 660 + 950 | none | yes: status × bindings × roots × loader answers |
| **M1c** namespace object, `import.meta` | §4.6: the kind, GetExportedNames, the eleven internal methods at every path, `Object.seal` and `freeze` through them, namespace imports and `export * as`, `Op::ImportMeta`. Three PRs (`docs/plans/2026-12-vm-es-modules-m1c-namespace.md`): the seam for objects with names outside their storage; the namespace; `import.meta` | M1b | 880 | none | yes: internal methods × property paths × not-initialised state |
| **M2a** module scripts in the host | §4.8 without the element: specifier resolution, `SettingsOwner`, `ModuleScript`, `ModuleMap`, `ModuleFetches`, `GraphLoad`, `ModuleEngine`, the host hook, base URL and options of a module's row, fetch a single module script through S's seam, fetch the descendants and link, run a module script, `import.meta.url` and `resolve`, the release at the end of the document, how limits are treated (§4.2). Nothing on a page reaches it until M3; tests drive it with scripted answers | M1c, S4a (landed), the network prerequisites of module requests | 1,100 | none | yes: map × fetch × owner × errors |
| **M3** `import()` | EvaluateImportCall in full, ContinueDynamicImport, the capability payload, script and realm referrers; base URL and options for every classic script, as required fields up to `run_classic` (the table of §4.8) | M2a; S4a (landed), whose options it carries on | 600 | a classic script that calls `import()` gets the module | yes: referrer × payload × promise order |
| **M4** top-level `await` | the body as an asynchronous block, ExecuteAsyncModule, the fulfilled and rejected steps, GatherAvailableAncestors, the order number; top-level `for await` | M1b-2 | 700 | a module that awaits at its top runs (reached by `import()` once M3 is there) | yes: status × order × promise jobs |
| **M2b** `<script type="module">` and `nomodule` | the module branches of prepare (21, 27, 35.11, 36, 37) and of execute (5 and 6); `run_module` of `ScriptHost`; `ModuleResults` and the mark in S's lists | M3, M4, S4b, S5 | 400 | §7 | yes: a per-PR slice of S's lists and events |
| **M5** import maps | parse, merge, register, the resolved module set, resolution with scopes; `type="importmap"` in prepare and execute. It is in use before any module element is: a classic script's `import()` resolves through the map and adds to the resolved module set (*resolve a module specifier* step 13), so the plan states the rule for a map registered after a resolution (*merge existing and new import maps*) with `import()` as the only reader | M3 | 850 | `import()` of a bare name works | yes: normalisation × merge × resolution |
| **M6a** import attributes, JSON modules | `with` in the parser and the AST, ModuleRequestsEqual in full, synthetic records, the second record kind | M3 | 500 | `import("./x.json", { with: { type: "json" } })`, and the same in the modules that it loads | at its start |
| **M6b** module workers | `new Worker(url, { type: "module" })`, module service workers, `import()` in dedicated workers. The worker's scope as a second `SettingsOwner`, with its lifetime and its own way of receiving answers. The first fetch has mode `same-origin` (*fetch a single module script* step 10), its static children `cors`, with the destination and the client of the load state. `import()` in a service worker stays refused | M2b, the network prerequisites of module requests | 600 | module workers start | at its start |
| **M6c** `modulepreload` | fetch a modulepreload module script graph (HTML §4.6.8.12): the module goes into the map that script elements and `import()` use, and a second request for it waits for the first. The link gets `load` or `error` when that one module has answered, not its dependencies, and does not delay the `load` event of the window. The surface: the `load` and `error` events of `<link>`, which another lane builds for style sheet links; M6c uses them and does not build them | M2b, the events of `<link>` | 300 | earlier fetches, and the two events | yes: map × order × events |

- **Why M0 is apart**: its form is reachable today in classic scripts, and it needs nothing of the rest.
- **Why M1 is three**: compile time, run time and the exotic object fail apart, and each has a different reviewer's
  question. M1b is the largest; it is two PRs, cut between loading and linking, where the host stops taking part.
- **Why the element comes after `import()` and top-level `await`**: a page with both bundles runs its `nomodule` one
  today. M2b switches it to the module one, which may call `import()` or await at its top. So M3 and M4 come first. M3
  needs the host hook and the fetch of M2a and nothing of the element.
- **What the switch makes worse, by decision.** A page with a `nomodule` twin is worse after M2b than before it if its module
  bundle needs something that is not there: the twin no longer runs. The forms, each with its receiver:

| Form of the page: a `nomodule` twin, and a module bundle that | After M2b alone | Receiver |
|---|---|---|
| needs an import map: a bare name, or a URL that the map points elsewhere | a bare name: an error and nothing runs. A URL that is mapped: the module at the unmapped URL is fetched | M5 |
| imports with attributes | a SyntaxError and nothing runs | M6a |
| starts a module worker | it runs, and `new Worker(url, { type: "module" })` throws (`validate_worker_type`) | M6b |

  Decision of the PM: M2b does not wait for these receivers. They are named exceptions to the rule that a PR leaves nothing
  worse than before, because pages with module scripts and no twin, where nothing of the modules runs today, are many more
  than pages with a twin. M5 and M6a wait for M3 only and may land on either side of M2b: `import()` in a classic script
  uses both, and neither needs the element. M2b's plan has a test for each form whose receiver has not landed (T28) and lists
  any further form that it finds.
- **Why M2 is two**: M2a changes nothing for a page, so it can land before the module branches of the element.
  M2b is small and flips module and `nomodule` together (decision 5).
- **Each lands right alone**: M1a-1 changes what source is refused and no instruction. After M1a-2 no module code can run:
  the crate hands out nothing of a module that runs, and the new ops' arms answer with an internal error. After
  M1b and M1c modules run in tests only. After M2a nothing reaches the host code. After M3 only `import()` does.
- **Order**: M0 → M1a-1 → M1a-2 → M1b-1 → M1b-2 → M1c → M2a → M3 → M2b → M6b → M6c. M4 any time after M1b-2 and before M2b.
  M2a does not go before M1c: until M1c a namespace is refused, and a page reaches modules from M3 on. M5 and
  M6a any time after M3. Edges from S: S4a → M2a and S4a → M3 (S4a has landed); S4b → M2b and S5 → M2b.
- **For M3's plan**: an event handler attribute has no script of its own, so `import()` in it takes the realm as
  referrer only if no script is below it on the stack or kept for the job (`active_script` in `vm/script_table.rs`;
  ECMA-262 §9.4.1).
- **For M3's plan**: code run by `eval` has the script of its caller (PerformEval step 24), so it takes over that script's
  base URL and options. There is no `eval` yet; the receiver is `docs/plans/2026-12-vm-legacy-semantics.md` (row 13).

## §6. Tests

All module tests of M1 use the in-memory loader. A cell is red at its PR's base unless it says guard.

| Cell | Input | Expected | PR | Pair of §2 |
|---|---|---|---|---|
| T1 | `import(x)` with `x.toString` throwing; `import("a")`; an operand that throws | rejected with that error; rejected with a TypeError; both are promises; the call throws and there is no promise | M0 | — |
| T1b | `new import("a")` in both goals, with a side effect in the argument and a statement before it | a SyntaxError; neither ran | M0 | — |
| T2 | `export const x = 1` | the declaration is compiled; `x` is slot 0; LocalExportEntries has `x` | M1a | — |
| T3 | `let a; function f(){ return a }`, compiled as a Module | no upvalue; both read a module slot | M1a | I5 |
| T4 | each Module row of `KNOWN_DEFECTS`, less the import attribute rows | the row is gone from the table | M1a | — |
| T4b | `import {a} from "x"; import {b} from "y"; export {c} from "x"` | the requests are `x`, `y`; the three entries are there; in M1b the loader is called twice | M1a, M1b | — |
| T5 | `a.js`: `export let n = 1; export function inc(){ n++ }`; `b.js` imports both, calls `inc()`, reads `n` | 2 | M1b | I5 |
| T6 | `b.js`: `import { n } from "./a.js"; n = 2` | TypeError after the right side ran | M1b | I5 × I8 |
| T7 | `a` imports `f` and `v` from `b`, `b` imports `a`; `b`'s body calls a function declaration of `a` and reads a `let` of `a` | the call works; the read is a ReferenceError | M1b | I5 × I6 |
| T8 | a module that throws, imported by two others, evaluated twice | it runs once; both get the same error object | M1b | I1 |
| T9 | `export * from` two modules that both export `x`: from different bindings; from the same binding re-exported; from two bindings of one module, each re-exported as `x` | SyntaxError at link when `x` is imported; no error; SyntaxError | M1b | I6 |
| T10 | `export { a as b } from` in a circle | SyntaxError at link | M1b | I6 |
| T11 | the loader answers in reverse order; answers twice with one token; answers after the load was dropped | the same graph; the second does nothing; nothing happens | M1b | I2 × I10 |
| T11b | the loader refuses the first of three requests at once | rejected with that error; the loader is not called for the second and the third | M1b | I7 × I1 |
| T12 | a collection is forced at each answer of a three-module load and inside the instantiation function | every binding reads back | M1b | I4 |
| T13 | a function of a module is kept by a global; the module's map entry and its importers are dropped; collect | the function still reads and writes its module's `let`; an unrelated record lost its values | M1b | I4 × I10 |
| T13b | a dependency with a top-level `await` stays in the map; its importer, an inline module, has been executed and its element result is gone; collect, once after the dependency fulfilled and once after it rejected | the importer's record lost its values. Collected before the dependency settles: the importer still runs | M4 | I4 × I10 |
| T14 | a module with `await 1` at its top, and an importer | the importer's promise is rejected with a TypeError; no statement of the first ran; its dependencies ran | M1b | I1 |
| T15 | `this` at the top of a module; in an arrow there | `undefined` | M1b | I8 |
| T16 | ten thousand modules: in a chain of imports; in a chain of `export * from`; in a chain of `export { x } from`; then a collection. The answers come at once | each links and evaluates, or ends in the resource-limit error if its walk stands under the check; after the error the VM runs other code. The collection always ends | M1b | I6 |
| T17 | for a namespace `ns`: `Object.keys`, `in`, `delete`, assignment, `Object.defineProperty` with each field, `Object.getOwnPropertyDescriptor` before and after initialisation, `Object.setPrototypeOf(ns, null)` and with an object, spread, `for-in`, `Object.create(ns).x` | the table of §4.6, one assertion per row and path | M1c | I1 × I5 |
| T17b | `Object.seal`, `Object.freeze`, `Object.isSealed`, `Object.isFrozen` of a namespace, before a `let` of the module is initialised and after | before: `seal` and `isSealed` a ReferenceError; `freeze` and `isFrozen` by the first name in code unit order, a ReferenceError if it has no value, else a TypeError and false. After: succeeds, TypeError, true, false | M1c | I1 × I5 |
| T18 | `import.meta` twice in one module, and in two modules | the same object; different objects; prototype null | M1c | I9 |
| T19 | two request URLs that redirect to one URL; one URL imported under two specifiers | two records; one | M2a | I2 × I7 |
| T20 | a module at a redirected URL imports `./x.js` | resolved against the final URL | M2a | I7 |
| T21 | the document ends while a module is fetched; the answer comes later | the row is cancelled once; the map, the pending loads, the `GraphLoad`s and `ModuleFetches` are empty; no record, no evaluation, no event | M2a | I10 |
| T21b | a frame's script waits for an `import()`; the parent removes the frame; the answer comes later | nothing is evaluated, no event, and the promise stays pending: no answer continues it | M3 | I10 × jobs |
| T21c | every fetch of a graph has answered, and its element waits for a slower one before it in the list; then the page navigates | the element never runs and gets no event; its result is gone with the document | M2b | I3 × I10 |
| T21d | `unbind` and a new bracket while a module is fetched, and while an element's result waits | the load goes on; the element runs in its turn | M2a, M2b | I10 |
| T22 | **Retry.** A fetch that fails, then the same import again; an answer that is not JavaScript, then the same import again | a second request is made in both | M2a | I1 × I2 |
| T22b | a module served as `text/javascript; charset=utf-8`; one whose response names another charset | it runs; its text is decoded as UTF-8 | M2a | — |
| T22c | a module that is redirected to another origin, with and without the CORS headers | it runs; the load fails | M2a | I2 × I7 |
| T23 | a parse error in a dependency, imported by two root modules | both have the same SyntaxError object as error to rethrow; nothing runs | M2a | I7 × I1 |
| T23b | a module whose first import has a bad specifier and whose second a good one | a TypeError; no request goes out for either | M2a | I7 × I1 |
| T23c | **Order of events.** External elements, each with: a bad specifier in its graph; a missing export; an error thrown when it runs; a fetch that fails. And `import()` of each | the first three: the error is reported, then `load` fires; the last: `error`, and no report. Each `import()` is rejected and reports nothing itself | M2b, M3 | I3 × I1 |
| T24 | a classic script with `defer`, an external module, an inline module, a classic script; the external module answers last | classic, deferred classic, external module, inline module, then `DOMContentLoaded` | M2b | I3 |
| T25 | a page with a module script and a `nomodule` script | the module runs once; the `nomodule` one does not run | M2b | I3 |
| T26 | `document.currentScript` in a module script; an inserted inline module script | null; it does not run before the inserting call returns | M2b | I3 × I9 |
| T27 | two module elements with one `src` | one evaluation, two `load` events in list order | M2b | I3 × I1 |
| T28 | the switch: a page with a `nomodule` twin whose module bundle needs an import map; import attributes; a module worker | for each form, what the page gets, against what it got before M2b. These are the exceptions of §5, each with its receiver | M2b | I3 |
| T29 | two inserted external modules with `async = false`; the second answers first | the order of insertion | M2b | I3 |
| T30 | a collection is forced after an inline module is linked and before its task; and while its element waits for one before it; the same with a parse error | it runs; the error is reported | M2b | I2 × I4 |
| T31 | an inline module calls `import("./x.js")` and `import.meta.resolve("./x.js")` from a timer, after its element was executed and a collection | both resolve against the document's base URL as it was at preparation | M2b | I7 × I9 |
| T32 | `import()` in an external classic script on another path; in one with `crossorigin="use-credentials"`; in a muted one; in an inline one after `<base>` changed; in a worker's script once M6b is there | resolved against the response's URL; the module request has credentials mode `include`; `./x.js` is a TypeError, since `about:blank` is no base for it; the base URL at preparation; the worker's URL | M3 | I7 × I9 |
| T33 | a collection is forced while a job of `import()` waits in the queue, with nothing else holding the module | the module links and evaluates | M3 | I10 × jobs |
| T33b | the same before the job is queued: an inline module was executed, and only the active script of a reaction on a pending promise, whose callback has no script of its own, still names it (HostMakeJobCallback, HostCallJobCallback); collect, then settle | the callback's `import()` resolves against that module's base URL | M3 | I10 × jobs |
| T33c | the first module of an external graph; a module that it imports; `import()` with the realm as referrer | the referrer of the request: `client`; the importing module's base URL; `client` | M2a, M3 | I7 |
| T33d | a graph load ends in each way: linked; an error to rethrow; a failed fetch; cancelled; the document's end. A sibling answers after a failure | no `GraphLoad` is left; the late record is in the referrer's loaded modules and nothing is evaluated | M2a | I7 × I10 |
| T34 | `export function then(resolve) { resolve(1) }`, and `await import()` of that module | 1: the namespace is taken for a thenable | M3 | — |
| T35 | a collection is forced while a module body is suspended at its top-level `await` | it goes on, and reads its bindings | M4 | I10 × jobs |
| T36 | `a` imports `b` and has a top-level `await`; `b` imports `a` and has none. While `a` waits, `b` is evaluated again | `b` is `evaluated` and `a` is `evaluating-async`; the promise for `b` waits for `a`, and is rejected with the error of `a` if that one throws | M4 | I1 × I6 |
| T37 | two modules without `await` wait for one that has it; two with `await` answer in reverse; one of them is rejected | the released ones run in the order in which their asynchronous evaluation was counted; the rejection reaches its own ancestors only | M4 | I6 |
| T38 | the chains of T16 over a module with `await`, fulfilled and rejected | every ancestor runs, or is rejected; no overflow | M4 | I6 |
| T39 | a module element whose top-level `await` never ends; after it a deferred script and another module element | both run; `load` fires for all external ones; `DOMContentLoaded` fires | M2b | I3 × I6 |

Mutants: imports copied at link → T5. The exporter's slot not checked for initialisation → T7. The error not kept → T8.
Stars compared by module only → T9. Tokens not checked → T11. Records as roots for the life of the VM → T13. The
refusal thrown inside the body → T14. The response URL as key → T19. The request URL as base → T20. `nomodule` read
in another PR than modules → T25. Every request asked for before the first answer is looked at → T11b. Results dropped at
`unbind` → T21d. Results not a root → T30. The options of the default in place of the script's → T32. The status of the
cycle root given to every member → T36.

**Supported-surface tests.** Engine-independent tests in `elidex-script-element` for specifiers, the map, the host hook
and, later, import maps, with a mock `ModuleEngine`. VM tests for the rest.

**WPT and test262: what can run now.** Nothing of either. `crates/tools/elidex-wpt` has one suite, `cascade`
(`src/suites/mod.rs`): cases in JSON that compare computed styles, with no page load and no script. No file of upstream
WPT or of test262 is in the tree, and there is no runner for test262. So the cells above are the guard of this program.
The exit-gates umbrella builds the snapshot of WPT, its runner and the declarations
(`docs/plans/2026-12-m4-12-exit-gates-umbrella.md` §6, G2-1 to G2-3). When these are there, the modules' part is
declared: with M3 the dynamic import tests of `html/semantics/scripting-1/the-script-element/module`; with M2b the rest
of the module part of that directory, less §0's list; with M5 `import-maps`. For test262, M1a's plan says whether a
runner is built and by whom. Its areas would be `language/module-code`, `language/import` and `language/export` with M1,
`language/expressions/import.meta` with M1c, `language/expressions/dynamic-import` with M3, the `top-level-await`
feature with M4, and `import-attributes` and `json-modules` with M6a.

## §7. What a page gets

**No module element runs before M2b**, because prepare returns before step 21 for an element whose type is not classic. M1 is
driven by an in-memory loader, and M2a adds host code that no page reaches. M0 makes `import()` a rejected promise. From M3
on, a classic script that calls it gets the module.

**With M2b**:

- A page whose scripts are module scripts with no `nomodule` twin gets its scripts run.
- A page with both bundles runs the module bundle and no longer the `nomodule` one. The two flip in one PR, so no page
  runs both.
- A page with a twin can end up worse in three forms: its module bundle needs an import map (M5) or import attributes (M6a) and
  that PR has not landed, so neither bundle runs; or it needs a module worker (M6b), so the bundle runs without the worker.
  These are the named exceptions of §5 (T28).
- A module graph on another origin loads under CORS.
- Modules that call `import()` or await at their top run, because M3 and M4 are there first.
- One that imports a bare name is reported as an error; with M5, only if no import map has the name.

## §8. Files and slots

**Files over 1,000 lines that the PRs touch** (`wc -l` at `7cded8300`):

| File | Lines | Touch | Verdict |
|---|---|---|---|
| `vm/dispatch.rs` | 1,047 | M0 and M1: arms of one call each | no split first: the opcode match is a flat case table |
| `vm/mod.rs` | 2,759 | M1b: one field | no seam for a field; `#11-vm-inner-substruct-decomposition` owns the split |
| `vm/gc/collect.rs` | 1,603 | M1b: root entries. Record marking goes in a new file | no split first for a root entry |
| `vm/object_kind.rs` | 1,658 | M1c: one variant | no split: one enum, a flat list of kinds |
| `vm/coerce.rs` | 1,019 | M1c: `find_inherited_property` | split first: the walk over prototypes goes to `vm/property_lookup.rs` |

Near the limit, so new code goes in new files: `compiler/function.rs` (981; `compile_module` goes in `compiler/module.rs`
(NEW)), `vm/gc/trace.rs` (1,000 at `1a5d75437`; split before M1b-2), `crates/shell/elidex-navigation/src/loader.rs` (930), `crates/shell/elidex-shell/src/pipeline.rs` (904).

**Slots, as proposals** (the PM edits the ledgers):

| Slot | Proposal |
|---|---|
| `#11-module-scripts-not-run` | closes with M2b |
| `#11-vm-module-opcode-connects` | the `Op::DynamicImport` half is met by M0, the `Op::ImportMeta` half by M1c with the slot's own conditions (same object, null prototype, one object per record: T18). Closes with M1c, which frees Slice D |
| `#11-vm-dynamic-import` | closes with M3 |
| `#11-vm-parser-early-error-completeness` | its Module rows move to M1a. Of its two Script rows on `import()`, `new import("a")` goes with M0 and `import(...a)` with the private-names work |
| `#11-vm-assignment-target-completeness` | the writes to an imported binding move to M1a and M1b |
| the slot of the `crossorigin` attribute of scripts | append: its function from `crossorigin` to mode and credentials mode is also used by M3 (the options of classic scripts) and M2b (prepare 27). Whichever comes first brings it |
| `#11-vm-upvalue-tdz-check` | append: a module's top-level names leave its population with M1b |
| `#11-sw-register-module-type` | stays; receiver M6b |
| new, one each | top-level `await` (M4), import maps (M5), import attributes and JSON modules (M6a), module workers (M6b), `modulepreload` (M6c) |

## §9. Reviews

### §9.1 Structure review

PASS (architect, 2026-12-30, r1 at `1ccfffbdf`), with two conditions. Both are applied above.

1. **The switch of M2b comes after `import()`** (§5), and after top-level `await`.
2. **No identity in the answer** (§4.8): module fetches use S4's table, taker and cancellation, and the key's document is
   the owner identity of the wrapper table.

Forks that the ruling of 2026-12-20 had left open, with the form taken and the one refused:

- **F1** A module environment is in the record's row (§4.4, §4.9), like GDI's global record (D-2); not a heap object. If
  umbrella C decides for heap environments, both move together.
- **F2** The map holds module scripts, HTML's entry: a record or a parse error (§4.8). This reads "the map holds records" as
  "no fetching state in the VM", which was its point. Not records with parse errors beside them.
- **F3** Before M4 a top-level `await` is refused at the module's own execution step (§4.11); not at ParseModule.
- **F4** HTML's module algorithms are in `elidex-script-element`, generic over `ModuleEngine` (§4.1); not in `vm/host/`.

### §9.2 Plan review

Done on draft 2: twelve important and two minor findings, all adopted. The owners and the final form
are as before. What changed in this draft:

- A home and a root for the module script of an element, and three cases in which its entry goes (§4.1, §4.9).
- The end of a document stops fetches and tasks, not jobs (§2, I10 and its rows).
- Base URL and fetch options are in the row of every script, classic ones included, and reach `run_classic` as required
  fields (§4.8, M3). Edge S4a → M3.
- Errors are held where HTML holds them; no claim is made any more that a failed resolution keeps one object (§2, §4.10).
  An answer known at once is a return value of the loader's call (§4.7).
- One rule for every walk over the graph (§4.2).
- The key's owner is the owner of the environment's settings, not the Document by name (§4.1, M6b).
- The forms of page that the switch of M2b makes worse, named as exceptions (§5, §7). M5 and M6a wait for M3 instead of M2b.
- Members of a cycle change status one by one (§2 I6); unique requests (§4.3); `seal` and `freeze` (§4.6); the scope and the
  review of M6c (§5); the refusal of `new import()` in M0 (§4.11); the test cells T1b to T39 (§6).

A light check of §4.1 and §4.9 on draft 3 gave three important and two minor findings, all adopted in draft 4 without a
change of form: the referrer of a request is `client` or a URL (§4.8); when a `GraphLoad` goes, and what a token keeps
(§4.7, §4.9); asynchronous parents are marked only while they are needed (§4.9); one place for base URL and options (§4.1);
tests T13b and T33b to T33d. There is no further review of this umbrella: each slice's plan gets its own.

M2b's plan also checks that the cancellation of all of a document's elements at once (`crates/dom/elidex-script-element/src/external.rs`)
tells the host of every element (§4.9, case 2).

## §10. Not checked

- No test, probe or benchmark was run. Every "today" is by reading.
- S4b and S5 are not on main, so the *in order* list and the parser's lists that M2b uses are S's plan, not code.
- That the parser refuses source phase imports and `import defer` was inferred from `parse_import_declaration`, not tried.
- The test262 and WPT directory and feature names of §6 are from memory; neither suite is in the tree.
- Whether a script element that waits in one of S's lists can be despawned. The list is what keeps it today for S4a's
  set; M2b's plan checks it for the entry of `ModuleResults`, whose key it is.
- What a worker's `SettingsOwner` is as a value. M6b's plan decides; M2a only leaves room for it.
- How a generator or an asynchronous function of a module gets its frame's module back after a suspension.
- `vm/object_kind.rs` and `vm/coerce.rs` were not read for a seam (§8).
- Line estimates are estimates.

## §11. Measurements

- **Spec** (2026-12-30, `.claude/tools/webref`): `heading ecma262` 16.2, 10.4.6, 13.3.10, 13.3.12, 9.1.1.5, 28.3;
  `heading html` 8.1.4, 8.1.5, 8.1.6, 4.12.1. For draft 3 also `heading ecma262` 16.2.1.4, 7.3.15, 7.3.16, 9.6.3 and
  `heading html` 4.6.8.12, 2.5.4, 8.1.6.6.4, 8.1.7.3, 13.2.7. `body ecma262` on `sec-cyclic-module-records`, LoadRequestedModules,
  InnerModuleLoading, ContinueModuleLoading, `sec-moduledeclarationlinking`, InnerModuleLinking, `sec-moduleevaluation`
  (with ExecuteAsyncModule, GatherAvailableAncestors, AsyncModuleExecutionFulfilled, AsyncModuleExecutionRejected),
  `sec-getexportednames`, `sec-resolveexport`, `sec-source-text-module-record-initialize-environment`,
  `sec-source-text-module-record-execute-module`, GetImportedModule, HostLoadImportedModule,
  FinishLoadingImportedModule, GetModuleNamespace, `sec-module-namespace-exotic-objects`,
  `sec-module-environment-records`, `sec-parsemodule`, `sec-source-text-module-records`, the three Early Errors
  clauses, `sec-evaluate-import-call`, `sec-ContinueDynamicImport`, `sec-meta-properties-runtime-semantics-evaluation`,
  `sec-exports-runtime-semantics-evaluation`, `sec-module-semantics-runtime-semantics-evaluation`, EvaluateModuleSync,
  ModuleRequestsEqual, AllImportAttributesSupported, NewModuleEnvironment, GetActiveScriptOrModule,
  `sec-module-namespace-objects`. `body html` on `hostloadimportedmodule`, `hostgetimportmetaproperties`,
  `hostgetsupportedimportattributes`, `fetching-scripts`, `creating-scripts`, `calling-scripts`,
  `the-resolution-algorithm`, `script-processing-model`, `script-structs`; of `import-map-processing-model`,
  `import-maps` and `import-map-parse-results` only the algorithm names. For draft 3, read in full: `body
  ecma262` on `sec-static-semantics-modulerequests`, SetIntegrityLevel, TestIntegrityLevel, PerformEval step 24, and again the
  loading, evaluation and asynchronous algorithms above; `body html` on `fetching-scripts`, `creating-scripts`,
  `calling-scripts`, `script-structs`, `hostloadimportedmodule`, `hostgetimportmetaproperties`, `hostenqueuepromisejob`,
  `perform-a-microtask-checkpoint`, *prepare* and *execute* of `script-processing-model`, `link-type-modulepreload`,
  `the-end`, `cors-settings-attributes`. `dfn html` 'modulepreload', 'run a module
  script', 'module map', 'report an exception'. `coverage-map` over §3's rows: every row verified.
- **Code** (2026-12-30, the worktree at `3df182c6f`, by reading and `git grep`): the sites of §1; `grep -c '(Module,'
  crates/script/elidex-js/src/parser/grammar_tests/defects.rs` → 37 (control: the same file has Script rows);
  `git grep -n -e 'ObjectKind::Proxy' -- crates/script/elidex-js/src/vm` → 0 (control: `ObjectKind::StringWrapper` hits);
  `wc -l` for §8.
- **Code for draft 3** (2026-12-30, at `7cded8300`, by reading): the diff of #1654; `external.rs`, `consumer.rs`,
  `prepare.rs`, `execute.rs` of `elidex-script-element`; `Vm::release_document_state` and the taxonomy in
  `vm/lifecycle.rs`; `drain_microtasks` and its queue pass in `vm/natives_promise.rs` (no question about the document);
  the marking of `microtask_queue`, `current_microtask` and suspended frames in `vm/gc/roots.rs` and `vm/gc/trace.rs`;
  `vm/script_table.rs`; every maker of a `ClassicScript` (`git grep -n 'ClassicScript *{'`); `stack_guard.rs`,
  `check_entry`; `collect_keys` in `vm/natives_object/integrity.rs`; `validate_worker_type`; `git ls-files | grep -ci
  test262` → 0 (control: `elidex-wpt` → 6). M0's branch was read as a diff.
