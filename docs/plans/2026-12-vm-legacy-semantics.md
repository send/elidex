# LegacySemantics — how code that is not strict gets its meaning (umbrella)

**Status**: accepted, pre-implementation. Lane: VM P4. The architect's structure review passed the structure with four
conditions, which this text meets. `/elidex-plan-review` passed on 2026-12-26 (five axes, then a re-check of the changed
text), and its findings are worked in. Edge-dense (§2: seven coupled axes), so the work is this umbrella plus one per-PR plan for each PR of §6
that changes the compiler or the VM, each reviewed before code (CLAUDE.md "Edge-dense work").

**Binding input**: the architect's ruling `2026-12-25-legacy-semantics-boundary-and-start.md`, section r2 and its
correction; the structure review `2026-12-vm-legacy-semantics.md-9d76960e5.md`; the cause confirmed on a real page; the
user's decision that `var` hoisting is core. This plan does not reopen r2; §1 restates it as the program's rules.

Paths without a crate are relative to `crates/script/elidex-js/src/`. Code was read at `22952b3ee`; what this plan cites
from files that changed after that was read again at `5859c86b2`. A statement that names no commit holds at both.
Nothing was built or run; every statement about what a change will do is a prediction and is marked so where it matters.

## §0. Context

Core runs every script as strict mode code. `scope::analyze` (`crates/script/elidex-js/src/scope/mod.rs`) makes the root
scope with `is_strict = true` for scripts and modules alike, and the lexer and the parser reject every form that only
strict code forbids. For a script without a directive this is VM-defined: ECMA-262 §11.2.2 calls such code non-strict,
and it is a defect against the specification. Most classic scripts on real pages carry no Use Strict Directive, so the
first `name = value` on a name that nothing declares throws a ReferenceError and the script stops there. The own page
`undeclared-assignment-stops-script.html` (PM folder, `handoff/ci-tools/g3/own-pages/`) shows it; its control page with
`var` passes. One real page was recorded with the same error (three loads, three lines). Counts for the other sites of
the 100-site gate do not exist yet (§10).

**Position.** The supreme goal is not touched: this is language semantics inside the VM, with no entity state and no
ScriptSession operation. The program serves exit criterion (b), the 100-site gate: while this hole is open a page
stops at its first such statement and the defects behind it stay unseen. What the program must protect is the
core/compat split: core stays an engine for strict code, and what non-strict code needs is absent from a build
without the feature (R-3).

## §1. Scope and the rules of the program

In: the strictness determination (core); the lowering stage and the form of what LegacySemantics owns; the first
slice; the complete list of differences with a receiver for each; the docs correction.

Out: every difference of §5 without a slice (each has a slot); the AnnexB plugin; relaxing any syntax.

Rules (r2, restated; each is checked per PR, §6):

- **R-1** The choice is made at compile time, per source region. No instruction, inline-cache path or frame reads
  strictness at run time.
- **R-2** The determination is core and says only what the source is. It comes first.
- **R-3** What LegacySemantics owns does not exist in a build without `compat-webapi`, and is emitted only by the
  lowering stage, only when `installs_es(EsSpecLevel::LegacySemantics)` is true for the realm that compiles. The policy
  itself exists only with `engine`, so the condition in code is
  `cfg(all(feature = "engine", feature = "compat-webapi"))`, as on `install_legacy_string_methods`
  (`vm/globals_primitives.rs`). In this plan "the feature" means both.
- **R-4** The instruction list of strict code does not change by one byte, in any build, under any policy.
- **R-5** Core functions are shared, not copied. No branch for legacy behaviour enters the body of a core instruction.
- **R-6** A difference is switched on only when its slice passes all its pairs. A difference without a slice behaves
  as on main and has a row with a slot (§5). An entry that cannot give a difference its meaning yet compiles without
  LegacySemantics: that is the code of handler attributes (D-3). A loud error never becomes a silent wrong write on
  main. No text says "supports non-strict scripts" until the rows are 0 and that gate is gone.
- **R-7** Rejected and not revisited: a generic escape instruction, a new `FrameKind`, a run-time hook table, a
  run-time strictness branch, source rewriting.

## §2. Coupled invariants

Axes: **A1** determination (what the source is) · **A2** lowering choice (what is emitted at a site) · **A3** policy
and build (mode, feature) · **A4** the reference held across the right-hand side · **A5** inline caches · **A6**
syntax acceptance (lexer, parser, scope errors) · **A7** entries (script, handler attribute, worker script, dynamic
code).

All 21 pairs:

| Pair | Intersection, in one line |
|---|---|
| A1×A2 | The lowering reads the strictness of the **scope of the site**, never the function's flag: a class inside a non-strict function is strict (§4 D-4, row 3). |
| A1×A3 | The determination is the same in every build and mode. Only A2 and A6 depend on A3. |
| A1×A4 | No intersection, because ResolveBinding (§9.4.2) finds the same binding in both modes. Strictness enters at the consuming instruction (A2×A4). |
| A1×A5 | No intersection, because a cache records a layout and a position, never strictness, and no two sites share a cache slot. |
| A1×A6 | Once A1 is true, the scope errors that read it would relax. They stop reading it and stay unconditional until a syntax slice (D-4, readers R1/R2). |
| A1×A7 | Every entry is a Script-goal parse today; the handler attribute's function is strict only by its own body's directive. A module root stays strict. |
| A2×A3 | The lowering is active only if the feature is compiled in **and** the realm's policy installs LegacySemantics; otherwise a non-strict site gets today's instructions. |
| A2×A4 | The reference is produced by the unchanged core `Op::ResolveGlobal`; only the instruction that consumes it differs (D-2). |
| A2×A5 | The legacy instruction owns an IC slot of the same kind and count as the core one at that site, and reaches the caches through the core helpers (D-2). |
| A2×A6 | No slice of this umbrella relaxes syntax, so a site that is lowered is always one the strict parser already accepts. |
| A2×A7 | The code of a handler attribute is compiled without LegacySemantics, so the lowering declines at each of its sites whatever their strictness (D-3). At every other entry only the options and the scope decide. |
| A3×A4 | No intersection, because the reference is made by a core instruction that every build has. The policy picks only what consumes it (A2×A3). |
| A3×A5 | Compiled code is never shared between realms (no cache today, D-3), so an IC never sees code compiled under another policy. |
| A3×A6 | A legacy form of syntax is accepted only if the determination says non-strict, the policy admits LegacySemantics and the feature is built. So the parser and the scope analysis get the same options as the compiler (D-5). |
| A3×A7 | The policy is a fact of the VM that compiles. One function turns it into compile options; no entry calls the compiler without options. The one named exception is the handler attribute (D-3). |
| A4×A5 | The fast path of the store must give the result of the slow path for all three reference kinds, including after the right-hand side removed or added the binding. |
| A4×A6 | No intersection in this umbrella, because every form that holds a reference across a right side is accepted today. The first form that brings an environment of its own (`with`) returns to the structure review (D-1). |
| A4×A7 | Event handler attributes. HTML §8.1.8.1 (get the current value of the event handler, step 3.9) puts object environments of the document, the form owner and the element between a handler and the global environment. Main makes none of them, so a free name that the element binds would be taken for unresolvable, and a non-strict write would create a wrong global. Therefore PR-3 leaves handler code as it is (D-3). Facet 1 of `#11-event-handler-attribute-edge-cases` makes the environments and removes the gate; its plan covers a write to such an environment from a body that is not strict (§5 rows 4–6 and 21). |
| A5×A6 | No intersection, because a cache slot belongs to an instruction. Accepting a form creates none. |
| A5×A7 | The code of one entry holds caches for names that the code of another entry creates or shadows. A read cache never remembers a miss, and a new global property clears the layout number of the global object (D-2). |
| A6×A7 | Dynamic code entries do not exist yet (no `eval` global, `Function` throws, string timers throw); each has a slot (§5). When one is built it passes the options to the parser too (A3×A6). |

## §3. Spec coverage map

Program-wide, at algorithm altitude. Step × branch rows with their sites belong to the per-PR plans.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §11.2.1 Directive Prologues and the Use Strict Directive | — | exact code points, no EscapeSequence or LineContinuation | parser marks the directive; `scope::has_use_strict` deleted (PR-2) | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | global / module / class / function code, with a function's own name in its code (§11.2) (eval and dynamic function: no entry yet) | `scope::analyze` root, `scope/visitor.rs` function, arrow, class (PR-2) | ✗ (eval, Function constructor: slots) | yes |
| ECMA-262 §15.2.1 Static Semantics: Early Errors | — | directive with non-simple parameters; the same rule in §15.4.1 (methods), §15.5.1, §15.6.1 and §15.8.1 (generators, async) | `visit_function` (kept; one function for all of them) | ✓ | yes |
| ECMA-262 §15.3.1 Static Semantics: Early Errors | — | arrow: directive with non-simple parameters; the same rule for async arrows in §15.9.1 | arrow arm of `visit_expr` (PR-2, missing today) | ✓ | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | 1.a–1.f (plain `=`) | left side first, value once | `compile_assignment` (unchanged order) | ✓ | yes |
| ECMA-262 §9.4.2 ResolveBinding ( name [ , envRecord ] ) | 3–4 | [[Strict]] recorded in the reference | `Op::ResolveGlobal` (unchanged; the flag lives in the choice of the consuming instruction) | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2, 6 | unresolvable: 2.a strict / 2.b–2.d non-strict; environment reference | `Op::SetGlobalRef` (core, unchanged) / `Op::LegacySetGlobalRef` (NEW, PR-3) | ✗ (step 3, property references: slot) | yes |
| ECMA-262 §9.1.1.4.5 SetMutableBinding ( name, value, strict ) | 1–4 | the declarative record is asked at the write (steps 1–2), then the object record (steps 3–4) | shared core lookup; on main the `Object` arm of `VmInner::set_global_binding` skips steps 1–2, which `#11-vm-global-store-rechecks-declarative-record` corrects before PR-3 (§6) | ✓ | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2–4 | stillExists false: throw (strict) / go on (non-strict); Set with `throw` = strict | legacy body (NEW, PR-3) over `VmInner::set_named` | ✓ | yes |
| ECMA-262 §9.1.1.1.5 SetMutableBinding ( name, value, strict ) | 2–5 | strict binding (`const`): TypeError in both; uninitialized: ReferenceError in both | shared `DeclarativeBinding::set_mutable` | ✗ (step 1, missing binding: needs sloppy eval, slot) | yes |
| ECMA-262 §7.3.4 Set ( obj, propertyKey, value, throw ) | 1–3 | `throw` false: a refused write is silent, an abrupt setter still propagates | `VmInner::set_named::<false>` (exists) | ✓ | yes |
| ECMA-262 §C The Strict Mode of ECMAScript | all 17 items | each has a row in §5, except the last one, which is no difference to build | — (list, not a touch) | ✓ | — |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value of the event handler, step 3.9 | OrdinaryFunctionCreate: strictness from the body | `lazy_compile_handler` compiles without LegacySemantics (PR-3); the scope of step 3.9 is facet 1 of its slot | ✗ (step 3.9 scope: slot) | yes |

**Breadth**: K=2 specs, M=13 entries → an umbrella with one PR per slice (§6), not a single PR.

### §3.1 User-input touch audit

- `Op::LegacySetGlobalRef` (NEW): name and value are script-controlled; the reference under the value is made only by
  `Op::ResolveGlobal` and no script can read or forge it (`GlobalReference::to_stack_value`).
- Adjacent existing code: `VmInner::set_named` runs `check_window_write` before the write. The legacy body calls
  `set_named`, so that check is not bypassed. Exposure change: none (prediction; a pair in PR-3 covers it).

## §4. Design decisions

### D-1 The form of what LegacySemantics owns

| Option | What it is | Lens |
|---|---|---|
| **A** | Named instructions that exist only under the feature, plus core instructions wherever the meaning is equal. One instruction per operation, each with a fixed stack effect. | Core vs compat split: meets R-3 and R-5 (a separate arm, not a branch in a core body). One issue, one way: the same shape as every core instruction. Plugin-first: built-in, static dispatch. Ideal over pragmatic: fits. **Chosen.** |
| B | A core instruction with one more static argument (a `throw` flag on `SetGlobalRef`). | Breaks R-4 (the operand changes strict bytes) and R-5 (the branch is in a core body). Rejected. |
| C | A call of a hidden native through `Op::Call`. | The internal reference would travel as an ordinary argument; `Constant` has no native value (`bytecode/compiled.rs`); a frame appears where the spec has none. Rejected. |
| D | One prefix instruction under the feature, followed by a compat-owned sub-opcode. | Keeps core files smaller, but it is an instruction that can carry anything the compat side adds later: R-7's escape instruction in a closed coat. The reader of the core enum cannot see what exists. Rejected. |
| E | A second compiler path or interpreter loop for non-strict functions. | Copies core (R-5); two ways to compile one construct. Rejected. |

The chosen form, concretely:

- **Instructions.** `Op` (`crates/script/elidex-js/src/bytecode/opcode.rs`) gains variants under the `cfg` of R-3,
  placed after every core variant so that no core discriminant moves (R-4). `Op::from_byte` accepts up to the last
  variant of the build. Each legacy variant has its arm in `Op::operand_size` and `Op::reads_this_environment` under the
  same `cfg`; its stack effect is in its comment, as for every core variant (there is no table of stack effects). At
  `5859c86b2` the last core variant is `Op::ToNumeric`.
- **Bodies.** A module `vm/legacy/` (NEW), compiled only under the feature, owns the body of each legacy instruction.
  The arm in `vm/dispatch.rs` decodes the operands and calls it, as core arms do. The body calls core functions
  (name resolution, `[[Set]]`, the IC helpers); it holds no copy of them.
- **Emission: the lowering stage.** One type, `Lowering` (NEW, `compiler/legacy.rs`), is held by `FunctionCompiler`.
  It is built from the compile options (D-3) after scope analysis and before any bytecode. The core compiler asks it
  at each seam through one method per kind of site; a method either emits the legacy instructions for that site and
  says so, or declines, and then the core compiler emits what it emits today. Only `Lowering` emits a legacy
  instruction. In a build without the feature `Lowering` is a zero-sized type whose methods always decline. This is a
  closed set of methods fixed at build time, not a table of hooks: nothing is registered and nothing is looked up at
  run time.
- **When a method accepts.** Only if the options say LegacySemantics is installed **and** the scope of the site is
  non-strict (`analysis.scopes[fc.current_scope_idx].is_strict` is false) **and** the site's difference is switched
  on (R-6). For strict code the answer is always "decline", so R-4 holds by construction; §6 pins it by test.
- **Object-level behaviour (a later slice, mapped `arguments`).** The same fence: an `ObjectKind` variant under
  the feature, whose internal methods live in `vm/legacy/`. The VM selects an exotic object's internal methods by
  matching on `ObjectKind` inside the property operations (`vm/ops_property.rs`, `vm/ops_element.rs`,
  `vm/natives_object/descriptor.rs`). A legacy kind enters the same way: one arm per internal method, forwarding to
  the compat module. This is selection by the kind of the object, which is how ECMA-262 §10.4 defines exotic objects;
  it is not a strictness test, and strict code that receives such an object must reach these methods (the spec
  requires it). So it meets r2 3(b), which forbids a branch on strictness (structure review §2 (a)).
  **Precedent**, read at `5859c86b2`: `ObjectKind::Storage` exists only under `compat-webapi`. It enters the selection
  through the arms of `supports`, `named_only` and `prefix` in `vm/host/legacy_own.rs`, which the shared functions ask
  (`ordinary_set_with_throw` and `write_data_to_receiver` in `vm/ops_property.rs`, `define_exotic` in
  `vm/exotic_define.rs`, `vm/array_index.rs`), and through arms of its own in `get_property_val`,
  `try_delete_property`, `VmInner::set_named`, `set_element`, `try_host_property` and `op_in`.
  It also has arms in `gc/trace.rs` and `vm/host/serialized_value/classify.rs`, and one in `try_define` of
  `legacy_own.rs`.
  **Conditions**, which the plan of the mapped-`arguments` slice meets:
  - an arm only passes on to a function of `vm/legacy/`; it decides nothing itself;
  - no value that the map decides is reached through a read cache or a write cache, the fast path of the caches gets no
    new branch, and the kind keeps the ordinary `[[PreventExtensions]]`. Today's `ObjectKind::Arguments` shows how: its
    index values live in the `values` of the kind and not in the property storage, and a cache records only a position
    in the storage. Its named properties are ordinary storage and may be cached;
  - the plan lists every place that chooses by kind (`ObjectKind::Arguments` is matched in eight files:
    `vm/array_index.rs`, `vm/dispatch_objects.rs`, `vm/gc/trace.rs`, `vm/host/serialized_value/classify.rs`,
    `vm/natives_object/descriptor.rs`, `vm/natives_symbol.rs`, `vm/ops_element.rs`, `vm/shape_ops.rs`), and each
    internal method has a test, because a forgotten arm is a silent error;
  - the slice returns to structure review.
  Moving every exotic kind behind one internal-method dispatch is not a prerequisite. It would be a core refactor
  without a legacy motive.

**Forms that are not designed yet.** The two forms above are an instruction and an object kind. Later slices need five
more. For each of them three things hold: it is **not designed** here; it has the **fence** that the choice is made at
compile time from the realm's options, no core path tests strictness at run time, and nothing of it is in a build
without the feature; and its first slice **returns to the structure review**.

| Form | Rows | What is open |
|---|---|---|
| Accepted syntax | 1–3, 8, 9, 12, 15, 17, 18, 26, 28, 29 | how the lexer and the parser get the determination and the options (D-5) |
| The set of bindings | 18, 27, 29; perhaps 22, 23 | scope analysis makes the bindings before `Lowering` starts, and `scope::analyze` takes no options |
| Function entry | 14 | `create_closure` picks `ThisMode::Lexical` or `Strict`, and `this_env_for_call` (`vm/dispatch_ic.rs`) reads it in every call. A third mode tested there would be a strictness branch at run time |
| Environments | 13, 17 | an object environment inside a function, and a variable environment that eval code extends. Facet 1 of `#11-event-handler-attribute-edge-cases` brings the first object environment, as core |
| The state of the mapped-`arguments` kind | 11 | whether the map points to live parameter slots or to cells, who writes it, who traces it |

**Which rule decides about this form.** Three standing texts, read alone, rejected any instruction with a legacy motive:
CLAUDE.md "Core vs compat split" ("core slot 化しない"), `.claude/skills/elidex-review/axes.md` lines 56, 57 and 58, and
`docs/plans/2026-07-vm-p4-design-invariants.md` lines 223–225. Ruling r2 is later and decides this case. After it each
of them must say: code of LegacySemantics is allowed under `vm/legacy/`, behind the feature and chosen at compile time;
a legacy branch in a core body, a `FrameKind` for legacy code and a run-time strictness test stay rejected. PR-R changed
the first two, PR-D the third (§6).

### D-2 How the internal reference crosses the right-hand side

It crosses exactly as it does on main. `emit_reference_for_store`
(`crates/script/elidex-js/src/compiler/expr_assign.rs`) emits `Op::ResolveGlobal` before the value is compiled; the
instruction pushes `GlobalReference::to_stack_value()` (`vm/global_env.rs`), a value no script can read. ResolveBinding
is the same algorithm in both modes (§9.4.2 only records the flag), so this instruction is shared.

**The seam** is the `StoreVia::Reference` arm of `compile_store_via`, which today always emits `Op::SetGlobalRef`.
For the first slice `Lowering` is asked there and may emit `Op::LegacySetGlobalRef` (NEW) instead:
`[reference value -- value]`, the same stack effect and operands (name constant, IC slot).

One fact is missing at the seam: that the store is the plain `=`. `compile_assignment` knows it
(`op == AssignOp::Assign`), but `AssignRef::store` passes `Store::Assign` for compound and logical forms too. The
per-PR plan threads that fact to the seam. It is temporary: the slice of row 6 removes it, because then every store of
the seam is lowered. The other emitters of the seam keep `Op::SetGlobalRef`: verified
2026-12-26 at `5859c86b2` via `git grep -n -P 'compile_store_via\(|compile_assign_ref\(|compile_identifier_store\('`
(expr_assign.rs `AssignRef::store`, stmt.rs `var` initializer, stmt_destructure.rs). A `for` head with a name does not
come to this seam: it goes through `compile_identifier_store` and emits `Op::SetGlobal` (stmt_loop.rs, which calls
`compile_assign_ref` for a member target only). An update does not come here either (`Op::IncGlobal`, `Op::DecGlobal`).

What the legacy body does, by reference kind (PutValue §6.2.5.6 with [[Strict]] false):

| Reference | Core `SetGlobalRef` | Legacy body | Shared core function |
|---|---|---|---|
| Unresolvable | ReferenceError (`set_global_binding`) | Set(global object, name, value, false), whatever the right side has made meanwhile: a property is created, a setter runs, a refused write is silent, a new `let` is not written | `VmInner::set_named::<false>` |
| Object record | §9.1.1.4.5: a declarative binding made meanwhile takes the write (main does not ask; corrected before PR-3, §6). Else: property gone → ReferenceError; refused write → TypeError | the same question to the declarative record. Else asks HasProperty again and goes on either way; Set with `throw` false; a setter's throw propagates | the corrected lookup, `set_named::<false>`, `ic_global_data`, `fill_get_prop_ic` |
| Declarative record | `const` → TypeError; uninitialized → ReferenceError | the same (a `const` is a strict binding, §9.1.1.1.5 step 2) | `DeclarativeBinding::set_mutable`, `binding_refused` |

The non-throwing `[[Set]]` is already core (`set_named<const THROW: bool>`, used by `vm/host/dom_bridge.rs`), and it
is silent for each refusal that the global object can give: a read-only property, own or inherited, an accessor
without a setter, a new name on a non-extensible object (`ordinary_set_with_throw`, read at `5859c86b2`). It is not
silent for every receiver; what is missing concerns row 7 of §5 only. So nothing new enters core for this slice except
visibility of the shared functions to `vm/legacy/`.

**Why existing read caches see a created global.** A miss is never remembered: `get_global_binding` fills a cache only
with what it found, so a site that failed asks again. A site that cached an inherited property is guarded by the layout
of the global object too. Inserting a new key into the global object's dictionary sets its layout number to 0
(`insert`, `vm/value/dictionary.rs`), and a global object that still has a shape gets another shape. So after a create
every cache on the global object misses once and looks again. §7 reports what that costs.

### D-3 How the policy reaches the compiler

- **Where it lives.** `VmInner::spec_level_policy` (`crates/script/elidex-js/src/vm/mod.rs`, under `feature =
  "engine"`), derived once in `vm/init.rs` from the `EngineMode`; without `compat-webapi` it is narrowed by
  `with_legacy_excluded()`. Two other writers of the mode: a worker's VM gets the spawning VM's (`vm/host/worker.rs`
  passes `ctx.vm.engine_mode`); a service worker's VM gets `EngineMode::BrowserCompat` in `sw_thread_main`
  (`vm/sw_thread.rs`). The first script of both enters by `Vm::eval`.
- **Who calls the compiler.** Three places, all with the VM in hand: `VmInner::eval` (`vm/interpreter.rs`),
  `importScripts` (`vm/host/worker_scope.rs`), `lazy_compile_handler` (`vm/host/event_handler_attrs.rs`, through
  `compile_function_expression`). Verified 2026-12-25 via `git grep -n -P
  '\bcompile_script\(|compile_function_expression\('` without test files.
- **The path.** `CompileOptions` (NEW) carries whether LegacySemantics is installed. (It also carries whether AnnexB is,
  for the HTML-like comments of ECMA-262 §B.1.1; those do not depend on strictness, so the rest of this plan is not about
  them.) One function on the VM, `VmInner::compile_options` (NEW), is the only code that reads the policy for the
  compiler; without the feature it
  answers "not installed". The options are a required argument of `compile_script`, `compile` and
  `compile_function_expression`, and no form without them stays. `VmInner::eval` and `importScripts` pass the answer of
  `compile_options`. Tests pass options explicitly (33 calls, §6).
- **The check.** A tracked check (per-PR plan) covers the whole crate outside tests, `engine.rs` and the public
  functions included (`compile_script`, `compile` and `Vm::run_script` are public). It fails if options are made
  anywhere but in `VmInner::compile_options` and in the gate below, so a new entry cannot choose for itself.
- **The gate for handler attributes.** `VmInner::lazy_compile_handler` compiles with options that say LegacySemantics is
  not installed, whatever the realm's policy is. This covers the whole handler, functions inside it too, so an
  undeclared assignment there stays a ReferenceError as on main. The reason is A4×A7 in §2: without the element's
  environments the write would go to the Window without a word. A handler of the Window has none of
  them (step 3.9.3); the gate covers it too, on purpose, so that one rule holds for every handler until facet 1. The gate
  is in this one function and nowhere else; every
  way to make a handler from an attribute reaches it (one call site, in `vm/host/event_handler_attrs.rs`). The PR of
  facet 1 of `#11-event-handler-attribute-edge-cases` removes it and carries the condition and the tests:
  `onclick="value = 'x'"` changes the element and makes no `window.value`, and a name that no environment has makes a
  global. Facet 1 is core work and no part of LegacySemantics: a bare name such as `form.submit()` fails in strict
  handlers today too.
- **More than one realm in a VM.** Today the policy is a fact of the VM. When one VM holds more than one realm (after
  B1), `VmInner::compile_options` reads the policy of the realm that is being compiled; it stays one function.
- **Cached or shared compiled code.** None. Each caller compiles and hands the `CompiledScript` by value to
  `run_script`. If a cache is added later, the options are part of its key (stated here so the invariant has a home).
- **Entries that do not exist.** Modules: `parse_module` has no caller outside tests; a module root is strict anyway
  (`#11-vm-module-opcode-connects`, `#11-vm-dynamic-import`).
  Timers with a string handler throw (`schedule_timer`, `vm/natives_timer.rs`). `Function(...)` throws
  (`native_function_constructor`, `vm/globals_fundamentals.rs`). There is no `eval` global (0 hits for `"eval"` under
  `vm/`; control: `"Function"` hits `globals_fundamentals.rs`). The last three have their slots in §5. When one is built
  it takes the options from the same function.

### D-4 The strictness determination

Each claim of the second opinion, checked in code:

| # | Claim | Code | Verdict and fix (PR-2) |
|---|---|---|---|
| 1 | The root is always strict | `scope::analyze`: `state.push_scope(root_kind, true, …)` | Confirmed. A Script root is strict only by its directive; a Module root stays strict. |
| 2 | The directive is judged by its value, not its raw text | `scope::has_use_strict` compares the interned (cooked) string, so `'use\x20strict'` counts | Confirmed. `Program` (`ast.rs`) holds no source text, so scope analysis cannot judge raw text. The parser, which holds the token, marks the Use Strict Directive on the body it parsed; `has_use_strict` is deleted. `("use strict")` is already not a directive (`ExprKind::Paren`). |
| 3 | Class heritage | `visit_class` pushes its scope with `true` before it visits `super_class`, the body and computed keys | Not a defect of the determination. It is a rule for readers: strictness is a fact of the scope of a site; `CompiledFunction::is_strict` is per function and cannot say it. |
| 4 | Inner name of a named function expression | `visit_function_expression` binds it as `BindingKind::Const`; `rejects_write` then emits a TypeError | The scope's strictness is right. Treating "immutable, not strict" as `const` is a difference (§5 row 20), kept as on main until its slice. |
| 5 | An arrow's own directive | arrow arm of `visit_expr`: `state.is_strict()` only; a block body's directive is not read, and the error of §15.3.1 and §15.9.1 for a directive with non-simple parameters is missing | Confirmed (both). Fixed, async arrows too. |
| 6 | Function with a directive and non-simple parameters | `visit_function` reports it (§15.2.1, §15.4.1, §15.5.1, §15.6.1, §15.8.1) | Present. Kept. |
| 7 | A function's directive covers its parameters | `visit_function` pushes the scope with the function's own strictness before `visit_params` | Correct. |
| 8 | Module, class body, handler attribute, worker script | Module root and class scope: strict. The handler body is a function body inside a wrapper script (`handler_script`), so its strictness is its own directive, as HTML §8.1.8.1 requires through OrdinaryFunctionCreate. A worker's classic script is a Script root. | Correct after fix 1. The wrapper never gets a directive of its own. |
| 9 | A function's own name belongs to its code | §11.2: the BindingIdentifier of a function declaration or expression is part of the function code, so `function eval() { "use strict" }` is an error in a non-strict script too. `add_binding` judges the name by the scope around the function | Hidden while R1 and the parser's own check are unconditional, and correct as long as they are. PR-2 pins it by test for a declaration and an expression; the syntax slice of row 9 must judge the name by the function. |

Readers of the determination on main, and what happens the day it becomes true:

| Reader | Today | Day it is true | How main's behaviour is kept |
|---|---|---|---|
| R1 `ScopeState::add_binding`: `eval` / `arguments` as a binding | error if the scope around the name is strict | would accept in non-strict code | Stops reading strictness: unconditional, like the parser's own checks, until the syntax slice (§5 row 9). |
| R2 `add_binding`: duplicate parameter | error if the scope is strict | would accept | Same as R1 (§5 row 18). |
| R3 `scope/visitor.rs` propagation (function, arrow, function-expression name scope) | carries `true` | carries the truth | — (this is the fix). |
| R4 `FunctionCompiler::is_strict` → `CompiledFunction::is_strict` → the header line of `disassemble` | prints `, strict` everywhere | the header of a non-strict function loses `, strict` | Instructions unchanged. No run-time reader: 0 hits for `is_strict` under `vm/` (control: `bytecode/disasm.rs` hits with the same `git grep -n -w`). |
| R5 `FunctionScope::is_strict` (`compiler/resolve.rs`) | written, never read | — | Deleted (dead). |
| R6 lexer and parser | do not read it; always strict | unchanged | Nothing to do. A syntax slice later gives them the same determination; marking the directive in the parser (fix 2) is the first half of that. |

After PR-2 the only reader that changes behaviour by strictness is `Lowering`, and it accepts nothing until PR-3. PR-2
changes what a script does in two places only, both because the specification says so, both with a test:

- row 2: `function f(a = 1) { 'use\x20strict' }` is an error on main and is accepted;
- row 5: `(a = 1) => { "use strict" }` is accepted on main and is an error.

Everything else behaves as on main (prediction; pinned by the fixtures of §6).

### D-5 Syntax is a separate axis

No PR of this umbrella relaxes syntax. A later slice accepts a legacy form (for example `delete name`) only if three
things hold: the determination says the code is not strict, the realm's policy admits LegacySemantics, and the feature
is built. So the lexer, the parser and the scope analysis get the realm's options as well as the determination (ruling
r1 item 3, kept by r2 item 4). Its per-PR plan lists the readers again, and the first such slice returns to the
structure review (D-1).

## §5. The differences between strict and non-strict code

**Who owns a difference.** Whatever changes meaning with strictness is LegacySemantics, wherever the specification
puts it. An Annex B addition that does not depend on strictness is AnnexB, unless the main text of the specification
asks it of a web browser in every mode (§B.3.4). So AnnexB needs neither the determination nor the lowering stage. The
rows of this table are LegacySemantics rows, or the part of a core feature that is not strict. One thing on main does
not follow the criterion: `substr` is installed under `EsSpecLevel::LegacySemantics` (`install_legacy_string_methods`),
although a built-in of Annex B does not depend on strictness; `#11-vm-legacy-builtins-in-compat` owns it.

Derived from Annex C (ECMA-262 §C, 17 items; rows 1–18) and from the other steps and early-error rules that
test IsStrict, [[Strict]] or a `strict` argument (rows 20–29). Looked up with `.claude/tools/webref` on 2026-12-26.
Below the table: Annex C against the rows, and the Annex B sections against the criterion.
"LS" = LegacySemantics. "Syntax" = the difference needs the lexer, the parser or a scope error to change. "Fails" = what
a page sees on main: **throws** (an error is recorded; an early error stops the whole script) or **silent** (the script
goes on with a wrong result). The numbers are names: 19 is not used.

| # | Difference | Spec place | Main today (code read) | Fails | Owner | Syntax | Slice or slot |
|---|---|---|---|---|---|---|---|
| 1 | `implements`, `interface`, `let`, `package`, `private`, `protected`, `public`, `static`, `yield` as identifiers | §12.7.2, §13.1.1 | reserved always (`Keyword::from_reserved`, `token.rs`) | throws | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 2 | Legacy octal and leading-zero decimal literals | §12.9.3.1 | lexer error (`lexer/literal.rs`) | throws | LS | yes | `#11-vm-legacy-octal-literals` (new) |
| 3 | Legacy octal and `\8` `\9` escapes in strings | §12.9.4.1 | lexer error (`lexer/literal.rs`) | throws | LS | yes | `#11-vm-legacy-octal-literals` (new) |
| 4 | Plain `=` to a name that nothing binds creates a global property | §6.2.5.6 steps 2.a–2.d | ReferenceError (`set_global_binding`, unresolvable arm) | throws | LS | no | **slice A (PR-3)** |
| 5 | Plain `=` to a global name of the object record: property removed meanwhile is created again; a refused write is silent | §9.1.1.2.5 steps 3–4 | ReferenceError / TypeError (`set_global_binding`, object arm) | throws | LS | no | **slice A (PR-3)** |
| 6 | The writes of rows 4–5 for every other store to a global name: compound, logical, update, `var` initializer, `for` head, destructuring target. A compound, logical or update form of a name that nothing binds is a ReferenceError in both modes, from the read (§6.2.5.5 step 2); for those forms only the removed property and the refused write differ | §6.2.5.6 steps 2, 6 | as rows 4–5: `Op::SetGlobalRef` (compound, logical, `var`), `Op::SetGlobal` (`for` head), `Op::IncGlobal` / `Op::DecGlobal` (update) | throws | LS | no | `#11-vm-legacy-global-name-other-stores` (new) |
| 7 | A refused write through a property reference is silent. This includes a write to a primitive base (`"s".x = 1`), and the update forms (`"s".x++`, `o.x++` on a property that refuses the write) | §6.2.5.6 steps 3.d–3.e; for the primitive base §10.1.9.2 step 2.b | TypeError on every path (list below the table) | throws | LS | no | `#11-vm-legacy-sloppy-refused-write` |
| 8 | `eval` / `arguments` as the target of an assignment or update | §8.6.4 (IdentifierReference, step 1), §13.15.1, §13.4.1, §14.7.5.1 (`for` heads), §13.15.5.1 (patterns) | parser error (`check_eval_arguments_target`); inside a pattern main accepts it, a defect for strict code (`parser/grammar_tests/defects.rs`) that `#11-vm-parser-early-error-completeness` owns | throws | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 9 | `eval` / `arguments` as a binding name, a function name or a catch parameter | §13.1.1 (a catch parameter too: it is a BindingIdentifier), §15.2.1, §15.5.1, §15.6.1, §15.8.1 | parser error (`check_reserved_binding`) and scope error (R1) | throws | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 10 | `arguments.callee`: a throwing accessor (strict) or the function (mapped) | §10.4.4.6 step 8, §10.4.4.7 step 21 | no `callee` property at all (`op_create_arguments`) | **silent** (`undefined`; a call of it throws) | LS for the mapped half | no | `#11-vm-legacy-mapped-arguments` (new); the missing strict accessor is a core defect, §9 |
| 11 | `arguments` shares its indexed values with the parameters | §10.2.11 steps 22.a–22.b, §10.4.4.7 | always unmapped (`ObjectKind::Arguments`) | **silent** | LS, object level (D-1) | no | `#11-vm-legacy-mapped-arguments` (new) |
| 12 | The `arguments` binding is mutable in non-strict functions | §10.2.11 steps 22.c–22.d | `BindingKind::Implicit`; a write is a parser error (row 8) | throws | LS | yes | `#11-vm-legacy-mapped-arguments` (new) |
| 13 | Non-strict eval declares into the variable environment that exists: the caller's (direct) or the global one (indirect) | §13.3.6.1 step 6.a.iv (strictCaller of a direct call), §19.2.1.1 steps 13–14 and 17–19, §19.2.1.4 steps 3, 17, 18 | no `eval` global | throws | core for the strict half, LS for the rest | no | core: `#11-vm-function-constructor-global`; LS: `#11-vm-legacy-sloppy-eval-declarations` (new). How they divide: §9 |
| 14 | `this`: undefined / null become the global, primitives are wrapped (also through `call` / `apply`) | §10.2.1.2 step 6, §10.2.3 steps 9–11 | `create_closure` (`vm/ops.rs`) chooses only `ThisMode::Lexical` or `Strict` | **silent** (`this` is undefined; a property of it throws) | LS | no | `#11-vm-legacy-this-coercion` (new) |
| 15 | `delete name` | §13.5.1.1, §13.5.1.2 steps 3, 5–7 | parser error (`parser/expr.rs`) | throws | LS | yes | `#11-vm-legacy-delete-identifier` (new) |
| 16 | A refused `delete` answers false | §13.5.1.2 step 4.f | TypeError always (`finish_delete`, and the array path of `op_delete_elem`, `vm/dispatch_objects.rs`) | throws | LS | no | `#11-vm-legacy-sloppy-refused-write` |
| 17 | `with` | §14.11.1, §14.11.2 steps 2–4 | parser error (`parser/control_flow.rs`) | throws | LS | yes | `#11-vm-legacy-with-statement` (new) |
| 18 | Duplicate parameter names, in a function declaration or expression with a simple parameter list. An arrow and a method refuse them in both modes (their parameters are UniqueFormalParameters). At run time the last one wins | §15.2.1, §15.5.1, §15.6.1, §15.8.1, §15.1.1; at run time §10.2.11 steps 6, 21.c.ii and 25 | scope error (R2) | throws | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 20 | A write to the own name of a function expression is silent | §9.1.1.1.5 step 5, §15.2.5, §15.5.4, §15.6.4, §15.8.3, step 5 of each (the binding is not a strict one) | TypeError (D-4 row 4) | throws | LS | no | `#11-vm-legacy-function-name-binding-write` (new) |
| 21 | Reading through an object record whose property vanished gives undefined | §9.1.1.2.6 step 3 | ReferenceError (`get_global_binding`); not reachable through the global object, because no script runs between the two lookups | not reachable | LS | no | `#11-vm-legacy-with-statement` (new) for `with`; `#11-event-handler-attribute-edge-cases`, facet 1, for the environments of a handler attribute (§2, A4×A7). Rows 4–6 also meet names of those environments, and the same facet receives them |
| 22 | A store to a declarative record that lost the binding recreates it | §9.1.1.1.5 step 1 | unreachable (needs row 13 and row 15: only `delete` of a name that an eval declared removes a binding) | not reachable | LS | no | `#11-vm-legacy-sloppy-eval-declarations` (new) |
| 23 | Non-strict functions get separate environments for parameters and top-level lexical names | §10.2.11 steps 19–20 and 31–32 | one environment; observable only with row 13 | not reachable | LS | no | `#11-vm-legacy-sloppy-eval-declarations` (new) |
| 24 | `Function(...)`: strictness from the body | §20.2.1.1.1 step 29, §10.2.3 step 7 | always throws (`native_function_constructor`) | throws | core / LS by the body | no | `#11-vm-function-constructor-global` |
| 25 | A timer's string handler is compiled as a classic script | WHATWG HTML §8.7 (timer initialization steps, step 10.8.5) | TypeError (`schedule_timer`) | throws | core / LS by the source | no | `#11-vm-timer-string-handler-dynamic-code` |
| 26 | Labelled function declarations; function declarations as the clause of an `if`. Only a FunctionDeclaration, no generator and no async function | §14.13.1, §B.3.1, §B.3.3 | parser error (`parse_sub_statement`, `parser/stmt.rs`) | throws | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |
| 27 | Block-level function declarations also bind in the enclosing function or script. Only a FunctionDeclaration, and only if a `var` of that name in its place would give no early error and the name is no parameter name | §B.3.2: §10.2.11 step 32.a (the condition is 32.a.i.2), §16.1.7 step 12, §19.2.1.4 step 13 | lexical in the block only | **silent** (`typeof f` is "undefined"; a call throws) | LS | no | `#11-vm-legacy-web-compat-forms` (new) |
| 28 | An initializer in a `for (var x = … in …)` head; a call as the target of `=`, a compound assignment, an update or a `for` head fails at run time and not early. A call stays an early error for a logical assignment and in a pattern | §B.3.5; §B.3.9 with §8.6.4 (CallExpression, step 1), §13.15.2 step 1.b, §13.4.2.1 step 2, §14.7.5.1, §14.7.5.7 step 8.g.ii.2 | parser error (`parser/control_flow.rs`; `is_valid_assign_target`) | throws | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |
| 29 | Two function declarations of one name (FunctionDeclaration only) in one block or one `switch` | §14.2.1, §14.12.1 (each: "IsStrict(this production) is false"), §14.2.3 steps 3.a.ii.1 and 3.b.iii | scope error (`ScopeState::add_binding`, `BindingKind::Function`) | throws | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |

Counts: 28 rows; 2 with a slice; 26 with a slot. Existing slots used: 4 (`#11-vm-legacy-sloppy-refused-write`,
`#11-vm-function-constructor-global`, `#11-vm-timer-string-handler-dynamic-code`,
`#11-event-handler-attribute-edge-cases`). New slot names proposed for rows: 10 (§9; the PM registers them; this plan
edits no ledger).

**Annex C against the rows.** The 17 items in the order of the annex. Sixteen have a row; the last is no difference to
build.

| Item | What it says | Row |
|---|---|---|
| C-1 | the nine reserved words | 1 |
| C-2 | legacy octal and leading-zero decimal number literals | 2 |
| C-3 | legacy octal and `\8` `\9` escapes | 3 |
| C-4 | assignment to an unresolvable reference; to a read-only property, a property without a setter, a new property of a non-extensible object | 4, 5, 6 (global names), 7 (property references) |
| C-5 | `eval` / `arguments` as the target of an assignment or an update | 8 |
| C-6 | `arguments.callee` | 10 |
| C-7 | `arguments` does not share values with the parameters | 11 |
| C-8 | the `arguments` binding is immutable | 12 |
| C-9 | `eval` / `arguments` as a BindingIdentifier | 9 |
| C-10 | eval code declares into its own environment | 13 (22 and 23 follow from it) |
| C-11 | `this` is not coerced | 14 |
| C-12 | `delete` of a plain name | 15 |
| C-13 | a refused `delete` throws | 16 |
| C-14 | `with` | 17 |
| C-15 | `eval` / `arguments` in a catch parameter | 9 |
| C-16 | duplicate parameter names, also through the constructors | 18, 24 |
| C-17 | `caller` and `arguments` of function instances | none ("Also not a difference", below) |

**The places outside Annex C.** The bodies of clauses 4 to 28 and Annex B were searched for IsStrict, [[Strict]],
ScriptIsStrict, a `strict` argument and "non-strict". Rows 20 to 29 come from there. Two places have no row: only a
strict call can be in tail position (§15.10.1), which core does not use, as main has no tail calls; and a reference to
a private name is always strict (§6.2.5.9).

**The Annex B sections against the criterion.**

| Section | What its text says about strictness | Owner |
|---|---|---|
| §B.1.1 HTML-like Comments | nothing; it depends on the goal symbol ("not allowed when parsing … using the goal symbol Module") | AnnexB: `#11-vm-annexb-html-like-comments` (new, §9) |
| §B.1.2 Regular Expressions Patterns | nothing; it depends on [UnicodeMode] | AnnexB; main asks the policy (`vm/regexp_compile.rs`) |
| §B.2 Additional Built-in Properties | nothing | AnnexB: `#11-vm-legacy-builtins-in-compat` |
| §B.3.1 Labelled Function Declarations | "in non-strict code"; the rule is §14.13.1 | LS, row 26 |
| §B.3.2 Block-Level Function Declarations … | not in its own text, which lists the steps it adds: §10.2.11 step 32.a (under the Else of step 31, "If strict is true"), §16.1.7 step 12.b and §19.2.1.4 step 13 ("strict is false"), §14.2.1 and §14.12.1 ("IsStrict … is false"). The two steps of §14.2.3 test nothing, but act only on the duplicate names that those two rules let through | LS, rows 27 and 29 |
| §B.3.3 FunctionDeclarations in IfStatement … | "only applies when parsing non-strict code" | LS, row 26 |
| §B.3.4 VariableStatements in Catch Blocks | nothing; its early error rule (§14.15.1) tests the host and the form of the parameter. Its second half changes direct eval, at §19.2.1.4 steps 3.d.i.2.a.i and 13.b.ii.4.a.i.i, which run only if strict is false | core, as main has it ("Also not a difference", below); the eval half is part of row 13 |
| §B.3.5 Initializers in ForIn Statement Heads | "only applies when parsing non-strict code" | LS, row 28 |
| §B.3.6 The [[IsHTMLDDA]] Internal Slot | nothing | AnnexB: `#11-document-all-htmlallcollection` |
| §B.3.7 Non-default behaviour in HostMakeJobCallback; §B.3.8 Non-default behaviour in HostEnsureCanAddPrivateElement | nothing; both let a web browser define a host hook | none: HTML defines the hooks |
| §B.3.9 Runtime Errors for Function Call Assignment Targets | "in non-strict code" | LS, row 28 |

§17.1 says it from the other side: in strict mode code "the extensions defined in B.3.1, B.3.2, B.3.3, and B.3.5 must
not be supported".

**Row 6 after #1378** (read at `5859c86b2`). An update of a global name converts as the specification says:
`update_global_binding` resolves the name, reads it, and runs `update_numeric` (one ToNumeric by `to_numeric` in
`vm/coerce_ops.rs`, then the step for a Number or a BigInt), with the reference held across the conversion. The
conversion does not depend on strictness, and nothing of it is left for LegacySemantics. What is left is the last step,
PutValue (§13.4.2.1 step 6 and the three productions like it): it is `set_global_binding`, which throws where non-strict
code must not. `Op::ToNumeric` is emitted only for the postfix update of a captured variable, which no row concerns. The
cached path of `ic_update_global` writes only a Number to an own writable property, so it is right in both modes.

**Row 7, the places on main** (read at `5859c86b2`):

| Form | Emitter | Instruction | Ends in |
|---|---|---|---|
| `o.x = v`, compound, logical, member target of a `for` head | `MemberRef::emit_set` (`compiler/expr_member.rs`) | `Op::SetProp` | `ic_set_prop`, then `set_property_val` = `set_named::<true>` |
| `o[k] = v`, compound, logical, member target of a `for` head | `MemberRef::emit_set` | `Op::SetElem` | `set_element` |
| `o.x++`, `--o.x` | `compile_update_expr` (`compiler/expr_ops.rs`) | `Op::IncProp`, `Op::DecProp` | `op_inc_dec_prop`, then `set_property_val` |
| `o[k]++`, `--o[k]` | `compile_update_expr` | `Op::IncElem`, `Op::DecElem` | `op_inc_dec_elem`, then `set_element` |

- `op_inc_dec_prop` writes to a primitive base too, so `"s".x++` is a TypeError on main, as strict code requires.
- A hit of the cache in `ic_set_prop` writes only an own writable data property, so it is right in both modes.
- A write to a `super` property or a private name has no store on main (`unsupported_member_target`). A refused write to
  a private name throws in both modes (§6.2.5.6 step 3.b).
- The non-throwing form in core is not complete for these receivers. `set_named::<false>` still throws for a primitive
  receiver (`write_data_to_receiver`), for an index or the `length` of a String object, and where the array and
  legacy-platform-object paths refuse; `set_element` has no such form. The slice needs `[[Set]]` in core to give back
  its Boolean. That is a modern operation (`Set` with `throw` false), so it may enter core under r2 3(d).

Not a difference, recorded so it is not mistaken for one: `==` is IsLooselyEqual (§7.2.13) in both modes
(§13.11.1); `var` hoisting to the function is the same in both modes; a script's top-level `this` is the global
object in both.

Also not a difference:

- **§B.3.4, a `var` in a catch block with the name of the catch parameter.** It is core, and the specification is the
  reason. §14.15.1 makes such a name an early error "unless CatchParameter is CatchParameter : BindingIdentifier and the
  host is a web browser or otherwise supports VariableStatements in Catch Blocks". elidex is a web browser. The rule
  tests no strictness, and §17.1 forbids §B.3.1, §B.3.2, §B.3.3 and §B.3.5 in strict mode code and does not list §B.3.4.
- **Own `caller` and `arguments` of functions (C-17).** An extension that §17.1 permits for some functions and requires
  for none, so nothing is to be built. An implementation may add them only to a function made by a FunctionDeclaration
  or a FunctionExpression, or by the Function constructor, that is not strict; never to a strict function, an arrow, a
  method, a generator, an async function, a class, a built-in or a bound function. The value of such a `caller` is never
  a strict function. Main has none (0 hits for `"caller"` under `vm/`; control: `"Function"` hits).

## §6. PR split and order

Lane order: unbind C1 (landed) → C2 → the PR for `#11-vm-global-store-rechecks-declarative-record` → **PR-1 → PR-2 →
PR-3** → D2b → R-JS-2 → R-JS-3 → the rest. The mechanism of the interface object installer (the plan "One mechanism for
Web IDL interface objects in the VM", its PRs 1 to 3) comes before R-JS-2. Three edges into PR-3: the global-store slot
(§9.1.1.4.5 steps 1–2 for a name found in the object record), PR-R, and the setters of the `[Replaceable]` attributes of
`Window` and of `opener` (R-6: without them a TypeError would become a silent wrong write) land before PR-3.
PR-D is docs and can land at any point.

| PR | Content | Size | Depends on | Leaves on main |
|---|---|---|---|---|
| PR-D | The corrections of the documents (§8) | small, docs | — | docs only |
| PR-R | CLAUDE.md's sentence and `axes.md` lines 56, 57 (it rejects a slot with a legacy motive) and 58 (D-1), apart from PR-D | small, docs and skill | — | docs and skill only |
| PR-1 | Two fixture dump tests, the table of instruction numbers, and the directive in the tests of strict behaviour (below): tests only | small | — | no behaviour change |
| PR-2 | The determination (D-4): root, directive marked by the parser, arrow; R1/R2 unconditional; R5 deleted | medium | PR-1 | no behaviour change but the two of D-4; headers of dumps |
| PR-3 | Slice A: `CompileOptions`, `Lowering`, `Op::LegacySetGlobalRef`, `vm/legacy/`; rows 4–5 switched on, handler attributes excepted | medium to large | PR-2, PR-R, the global-store slot, the `[Replaceable]` setters | plain `=` to a global name follows non-strict PutValue under BrowserCompat with the feature |

PR-2 and PR-3 each have a per-PR plan and `/elidex-plan-review`. Each later slice gets its own per-PR plan under this
umbrella. The first slice that uses a form of D-1 which is not designed yet (accepted syntax, the set of bindings,
function entry, environments, the state of the mapped-`arguments` kind), and the first object kind, go back through the
structure review. An early one after PR-3 is facet 1 of `#11-event-handler-attribute-edge-cases` (owner VM P4,
Re-eval-date 2027-02-28): core, with a plan and a plan-review of its own.

**The program rule: strict bytecode is compared before and after (PR-1).** The baseline is the bytecode of main when
PR-1 is made. Two checked-in fixtures, each a list of sources with, per source, the full `disassemble_script` text and
the raw bytes of every function:

- *strict corpus*: sources with a directive at the top, so all of their code is strict. The dump must be
  byte-identical after every PR of this program, in every build row and under every `EngineMode`. This is R-4 as a
  test. The corpus covers every seam a slice touches; a slice adds sources for its seam **before** its change, in a
  commit of its own, so the pin predates the code.
- *non-strict corpus*: the same constructs without a directive, and sources in which a directive makes only one function
  strict. The code of a class in it is strict (§11.2.2), so no slice changes that code. PR-2 may change header lines
  only. A slice may change exactly the sites it switches on, under the compat options only; the diff of this fixture is part of that PR's
  review, and with options that say "not installed" it must not change at all.

The build rows are those of the crate's feature profiles: the default row (neither feature), `app` (`engine`) and
`browser` (`engine` and `compat-webapi`). CI runs tests with all features only, which is the `browser` row and the one
that can hold a legacy instruction; the `feature-profiles` job runs clippy and rustdoc for the other rows, no test. So
each PR of this program runs the fixtures and the number table by hand in the default and the `app` row, and gives the
counts in its body.

PR-1 also pins the **numbers of the core instructions**. The prediction is that a variant after the last core variant
leaves them alone. The test holds a checked-in table of the name and the byte of every core variant, made from main,
and asks `Op::from_byte` for each byte of it, in every build row. PR-3 must leave the table as it is, and adds a
test that every legacy variant has a larger byte than the last core variant. A legacy variant put in the middle turns
the table test red in the `browser` row.

A core PR outside this program that changes what the compiler emits renews the two fixtures in that PR, and one that
adds or removes a core instruction (such as `#11-dead-opcode-removal`) renews the number table, with the diff in its
review. A PR of this program never renews the strict corpus or the table.

**Tests of strict behaviour keep testing strict code (PR-1).** Existing tests expect the strict result of a plain `=` to
a global name, and their scripts have no directive. PR-1 adds the directive to them in a commit of its own, before
anything changes; where a helper puts text before the source, the directive goes in front of that text. PR-3 adds a new
test with the non-strict result beside each. Found by reading, all in `vm/tests/`:

| File | Tests whose result PR-3 would change |
|---|---|
| `tests_core_eval.rs` | `eval_set_global_strict_mode_reference_error`; `a_name_that_nothing_binds_is_reported_as_read_or_written` (`nope = 1` and the deleted property; its `for` head is row 6) |
| `tests_global_reference.rs` | `a_name_that_the_right_side_creates_stays_unresolvable`, `a_name_that_the_right_side_deletes_is_not_written`, `an_accessor_that_the_right_side_creates_is_not_called`, `a_generator_keeps_the_reference_across_a_yield`, `a_lexical_name_that_the_right_side_declares_takes_the_write` (second half) |
| `tests_global_write_cache.rs` | `a_global_object_with_a_shape_is_written_in_place`, `a_read_only_global_refuses_cached_writes`, `a_global_becomes_an_accessor_and_data_again`, `a_deleted_global_is_not_written`, `a_write_to_an_inherited_name_makes_an_own_property`, `places_of_several_scripts_share_a_global` |
| `tests_global_object_record.rs` | `read_only_globals_refuse_writes`, `absent_and_inherited_names`, `worker_writes_shadow_the_prototype` |
| `tests_object_complement.rs` | `a_refused_write_names_the_property` (`Infinity = 1`; its other two are row 7) |

The other tests of `tests_global_reference.rs` and `tests_global_write_cache.rs` keep their result but would move to the
legacy instruction without a sign, so both files get the directive in every script. `tests_global_lexical.rs`,
`tests_script_evaluation.rs`, `tests_const_store.rs` and `tests_read_cache.rs` hold no plain `=` whose result changes.
PR-3's run of the whole suite shows what this list missed.

Red-first tests:

- **PR-2** (scope tests; each fails on main): a script without a directive has a non-strict root; `'use\x20strict'` and
  a directive with a line continuation are not directives; a directive after another string statement counts; an arrow's
  block-body directive makes it strict; an arrow and an async arrow with a directive and non-simple parameters are an
  error; a function with a directive inside a non-strict script is strict and its nested functions too; a class inside a
  non-strict function is strict in heritage and computed keys; a module root is strict; a handler body's directive makes
  the handler strict and nothing else does. Kept-behaviour pins (pass before and after): `(function (a, a) {})`, `var
  eval`, `function eval() { "use strict" }` as a declaration and as an expression, the own page still stopping. The
  scope tests go into a new file (`scope/tests.rs` has 924 lines).
  - *Dump headers.* Eleven expected headers of a `<script>` read `, strict` and lose it: ten in
    `tests_member_reference.rs`, one in `tests_catch_pattern.rs`. They are renewed.
  - *A known defect that ends.* The row `(...a) => { "use strict" }` of `parser/grammar_tests/defects.rs` is removed:
    `grammar_table` fails once the form is refused.
  - *Comments that become false*, corrected in PR-2: `scope/mod.rs:256` ("all code is strict", citing §10.2.1 and
    §14.1.2; the places are §11.2.2 and §15.2.1); `scope/visitor.rs:481` ("all code here is strict") and `:496`
    (§14.1.2; it is §15.2.1); `vm/dispatch_objects.rs:510`, `vm/global_env.rs:330` and `:451` (each says that core code
    is always strict; what is true is that core runs all code with the strict instructions); `parser/mod.rs:158` (names
    `has_use_strict`, which goes away); `scope/mod.rs:552` ("under all-strict code");
    `vm/tests/tests_function_expression_name.rs:183` ("all code here is strict"). The comments of the lexer and the
    parser that say "always strict" stay true.
- **PR-3**, the pairs of slice A (each is one test in both directions: non-strict under compat, and the isolations of
  pair 9):

| # | Pair | Expected, non-strict site under compat |
|---|---|---|
| 1 | name bound nowhere | own data property on the global object (writable, enumerable, configurable); the expression's value is the right side's |
| 2 | global property with a setter | setter runs once; what it throws propagates |
| 3 | top-level `let` / `const` / uninitialized | written / TypeError / ReferenceError, as in strict code |
| 4a | right side evaluated once, after the left side resolved; the name was found in the object record and the right side adds a `let` of that name | one evaluation; the `let` takes the write and the property keeps its value (§9.1.1.4.5 steps 1–2), as in strict code after the global-store slot. Also with the write cache of the site filled by earlier runs: a new lexical name clears the layout number (`forget_cached_global_properties`), so the fast path misses, and the slow path asks the declarative record before it fills the cache again |
| 4b | the name was unresolvable and the right side adds a `let` of that name | the `let` stays as it is and the global object gets a property (§6.2.5.6 steps 2.b–2.d); a second run of the site writes the `let` |
| 5 | right side deletes the global property | the write creates it again |
| 6 | the name was unresolvable and the right side makes an accessor / a read-only property of that name | the setter runs / silent |
| 7 | refused write: non-writable (`undefined = 1`), accessor without setter, new name on a non-extensible global (a VM without a page: a WindowProxy never becomes non-extensible, HTML §7.2.3.4) | silent; value is the right side's |
| 8 | IC: first run, hit, shape change, name created by the first run; a reader in another function that failed before; an inherited name that the write then shadows for a reader that cached it | the same result on every path; both readers see the new value |
| 9 | isolation: the same source with a directive; under `EngineMode::BrowserCore`; in the `app` row; in the default row | all behave as main (for a source without a directive this is VM-defined, §0) |
| 10 | regions and entries | on: a non-strict function in the script, `importScripts`, the first script of a worker and of a service worker. Off: a strict function or a class in it |
| 11 | handler attributes, one test for each way to make one: the HTML parser, `setAttribute`, `innerHTML`, a cloned element; and a function inside a handler | an undeclared assignment is a ReferenceError as on main, and no property appears on the Window |

  Acceptance: `undeclared-assignment-stops-script.html` reveals its text; the control page is unchanged; both
  fixtures as stated above. PR-3 also corrects the crate doc of `lib.rs`: "Design Policy: No Annex B" is not true
  beside `vm/legacy/`, and `with` and octal literals are LegacySemantics, not AnnexB.

Files near or above 1000 lines:

- `vm/dispatch.rs` (1041) is governed by `#11-d17b-dispatch-expr-file-growth`: the flat `match` is not split, but the
  file is reduced. The first PR that touches it (PR-3) moves arm bodies out in a commit of its own, so the file does not
  grow.
- `vm/mod.rs` (2793) gets declarations of modules only. No field is added, so
  `#11-vm-inner-substruct-decomposition` is not triggered.
- `compiler/function.rs` (958): PR-3's plan checks that `Lowering` lives in `compiler/legacy.rs` and the file stays
  below.

## §7. Speed

- Strict code: nothing to measure in the instruction stream, because it is identical (the strict corpus). Adding
  variants to `Op` can still move the compiler's layout of the dispatch `match` in the compat build, so PR-3 reports
  the lane's usual counter on its existing strict loops: instruction count against main, bound 1.02.
- Non-strict plain assignment: a loop that assigns to an existing global property on the IC-hit path, non-strict
  under compat against the same script with a directive: instruction count ratio, bound 1.02 (both reach the same
  cached slot through `ic_global_data`). The first write that creates the property is reported, not bounded. So is its
  cost for others: each created name clears the layout number, and every site that cached a name of the global object
  misses once (D-2). PR-3 reports a loop of such reads with one new name created per round.
- **The limit 1.02** is the bound that other plans use for retired instructions (`2026-12-intrinsic-entry-pr.md`). It
  has not been derived for this case. The per-PR plan of PR-3 shows whether it fits, before the ratio of the change is
  read, with two measurements on the same loops (`/usr/bin/time -l`, release builds, median of three runs or more):
  (a) main against main, two builds of the same source, which gives the noise; (b) main against main plus one
  instruction that the compiler never emits, which gives what the layout of the dispatch `match` alone costs.
  - Strict code has a ceiling: (b) is at most 1.02. Above it the arm's body moves out of line and (b) is measured again.
    Still above: the PM decides. The measurement does not set a new limit.
  - The non-strict loop: (a) is the measure, because both scripts run in one binary and layout does not enter. If (a) is
    above 1.02, the measurement is too noisy to use and is repeated in a better setting.

## §8. The docs PR (PR-D)

Items 1 to 9 were done, and the same corrections in chapter 13 and in the family's slice plan; the text below is the
record of what was wrong and what replaced it.

In `docs/design/ja/14-script-engines-webapi.md` §14.1 (and the parallel English file, same PR):

1. The comment on `LegacySemantics` in the `EsSpecLevel` block reads "sloppy mode == 型変換". `==` does not differ
   by mode (§13.11.1, IsLooselyEqual §7.2.13). Replace it with differences that exist: assignment to an undeclared
   name, `this` coercion, mapped `arguments`, `with`.
2. Add after the split criterion for dynamic code: the boundary is compile time — strictness is decided per source
   region; the lowering stage chooses the instructions per site; nothing reads strictness at run time; what
   LegacySemantics owns is absent without the feature; a difference is on only when its slice is complete. Until then,
   and in a mode without LegacySemantics, code without a directive runs with strict semantics. That is VM-defined and
   not what ECMA-262 §11.2.2 says.
3. The row "var hoisting（関数スコープ）… コアではletとして扱われる" of §14.1.1, in both languages: hoisting of `var` to the
   function scope is core ✓, because it is the same standard behaviour in strict mode code (decided by the user).
   The code does this already (`BindingKind::Var`, `ScopeState::var_scope`) and does not change. The words "var hoisting
   quirks" in the comment of the `EsSpecLevel` block get a form that says what they mean: the `var` declarations of an
   eval that is not strict (row 13) and function declarations in blocks (row 27).
   "ブロック内function hoisting" under LegacySemantics stays as it is: it is §B.3.2 (row 27).
4. The steps of PerformEval (§19.2.1.1) in the table rows on `eval()` and in the paragraph on dynamic code, in both
   languages: "If strictCaller is true, let strictEval be true" is step 13 and "Else, let strictEval be ScriptIsStrict
   of script" is step 14 (the document says 12 and 13), and step 1 reads "Assert: If direct is indirect-eval, then
   strictCaller is false". Compare every quotation and step number in these places with `webref body ecma262
   PerformEval`. The split itself does not change.

In other chapters, both languages, the same two mistakes ("var quirks", and Annex B taken for all of it):

5. `02-architecture-overview.md:50` and `03-roadmap.md:115` name a crate `elidex-js-compat` ("Annex B, var quirks").
   There is no such crate: LegacySemantics is a module and a feature of `elidex-js` (D-1).
6. `07-plugin-system.md:172` ("var quirks, sloppy eval") and `:199` (the comment "var hoisting, sloppy mode"): the words
   of items 1 and 3.

In the VM-P4 family (`docs/plans/2026-07-vm-p4-*.md`):

7. The step numbers of PerformEval (as in item 4) and of CreateDynamicFunction (OrdinaryFunctionCreate is step 29, not
   28): `design-invariants` lines 204–211 and 227, `open-decisions` line 141 and after, `slot-ledger` lines 263 and 319.
8. `design-invariants` lines 223–225: what D-1 says the rule is after r2.
9. Then the family's checker: `python3 .claude/tools/plan-memo-umbrella-check.py
   docs/plans/2026-07-vm-p4-es-language-completeness.md`, expected exit 0.

CLAUDE.md carried the first mistake too, in "Core vs compat split": "legacy semantics (sloppy mode (型変換 / this
auto-boxing) / …". PR-R changed that file and `axes.md` with the wording the user approved.

## §9. Slots (listed, not registered here)

New slots for rows. Re-eval-date 2027-03-31 for all, because the order is proposed after PR-3 with the counts of §10.
Every one waits for PR-3, which brings `CompileOptions` and `Lowering`; "why not now" gives what else is missing.

| Slot | Rows | Why not now | Trigger | Order |
|---|---|---|---|---|
| `#11-vm-legacy-identifier-forms` | 1, 8, 9, 18 | the form for accepted syntax and, for row 18, for bindings | a parse error of these forms on a measured site | — |
| `#11-vm-legacy-octal-literals` | 2, 3 | the form for accepted syntax | a parse error of these forms on a measured site | — |
| `#11-vm-legacy-global-name-other-stores` | 6 | PR-3 proves the seam with one store first | PR-3 has landed | the cheapest next slice |
| `#11-vm-legacy-mapped-arguments` | 10, 11, 12 | the state of the kind (D-1); for row 12 also the form for accepted syntax | occurrences in the scripts of the measured sites (silent) | after `#11-vm-arguments-index-own-properties` (2027-01-15) |
| `#11-vm-legacy-sloppy-eval-declarations` | 13, 22, 23 | no `eval` global; the form for environments | the core `eval` has landed | after `#11-vm-function-constructor-global`; row 22 also after `#11-vm-legacy-delete-identifier` |
| `#11-vm-legacy-this-coercion` | 14 | the form for function entry | occurrences in the scripts of the measured sites (silent) | — |
| `#11-vm-legacy-delete-identifier` | 15 | the form for accepted syntax | a parse error of this form on a measured site | — |
| `#11-vm-legacy-with-statement` | 17, 21 | the forms for syntax and environments | a parse error of this form on a measured site | can use the object environment of facet 1 of `#11-event-handler-attribute-edge-cases` |
| `#11-vm-legacy-function-name-binding-write` | 20 | rare; the binding is a `const` on main | a TypeError of this kind on a measured site | — |
| `#11-vm-legacy-web-compat-forms` | 26, 27, 28, 29 | the forms for syntax and bindings | a parse error of these forms, or occurrences of row 27 (silent) | — |

**Row 6 is several seams.** Compound and logical assignment, the `var` initializer and a pattern target share PR-3's
seam (`compile_store_via`, `Op::SetGlobalRef`): the slice drops the "plain `=`" fact there. A `for` head
(`Op::SetGlobal`) and an update (`Op::IncGlobal`, `Op::DecGlobal`) do not come to that seam and need a method of
`Lowering` each.

**How `eval` divides (row 13).** `#11-vm-function-constructor-global` owns the core half: the global `eval`, the direct
and the indirect path of PerformEval, and strict evaluation, whose `var`s stay in an environment of its own.
`#11-vm-legacy-sloppy-eval-declarations` owns only what a non-strict evaluation adds: its `var`s and functions go into
the variable environment that exists. `#11-eval-direct-vs-indirect-flag` was dropped and owns nothing.

**Existing slots that receive more than their text says** (append texts go to the PM with this plan):

- `#11-vm-legacy-sloppy-refused-write`: rows 7 and 16, so refused `delete` too, a primitive base, and the update forms.
  Slice A closes its "assignment to an undeclared name" line and the plain-`=` part of its global-name examples. Its
  `var crypto = …` examples are `var` initializers: row 6.
- `#11-event-handler-attribute-edge-cases`, facet 1: owner VM P4, Re-eval-date 2027-02-28; it removes the gate of D-3
  and receives rows 4–6 and 21 for the environments of a handler.
- `#11-vm-function-constructor-global`: the core half of `eval`, as above.
- `#11-document-all-htmlallcollection`: §B.3.6 does not depend on strictness, so its hook is AnnexB and not
  LegacySemantics.

**New slots that are not rows.** `#11-vm-annexb-html-like-comments` (owner VM P4): §B.1.1; no slot was found for it (the ledger, the
landings ledger and the VM-P4 family searched for "HTML-like", "B.1.1" and `<!--`: 0 hits; control: `__proto__` hits).
`#11-vm-arguments-callee-thrower`: two core defects found on the way. The `arguments` object of strict code has no
throwing `callee` accessor (§10.4.4.6 step 8), and `Function.prototype` has no throwing `caller` and `arguments`
accessors (§9.3.2 CreateIntrinsics, §10.2.4). Both need the same %ThrowTypeError%. Why
not now: this program changes nothing in strict code. Trigger: work on `#11-vm-arguments-index-own-properties`, which
touches the same object. Re-eval-date 2027-01-31. For the comments slot: the lexer has no policy yet; trigger, a parse
error at `<!--` or `-->` on a measured site, or the first slice that gives the lexer the options; Re-eval-date
2027-03-31.

## §10. Facts to measure, and what was not verified

- **Counts of what the sites hit**: not available. The only record is one site (three loads: three lines for the
  undeclared assignment, three for a missing interface object).
- **How the next slices are chosen.** A row that **throws** is counted by the `[JS Script Error]` lines of the measured
  sites and by the scripts that fail in the parser, with the form. A **silent** row (10, 11, 14, 27) leaves no line, so
  error counts say nothing about it: the parser counts how often its form occurs in non-strict code of the same sites'
  scripts. The order of the silent rows is proposed after PR-3 with these counts, beside the throwing ones.
- Not read: the body of `fill_get_prop_ic`; the string token's shape in the lexer (whether it already records that an
  escape occurred); what each match on `ObjectKind::Arguments` does (relevant to the mapped-`arguments` slice only).
- Not checked: whether the list of tests in §6 is complete (found by reading and by search, nothing was run); whether
  HTML-like comments have a slot outside the ledgers and the family searched.
- Predictions, not measurements: that PR-2 changes no instruction; that `Op` variants after the last core variant
  leave every core discriminant in place (shown by the table test of PR-1, §6); that the legacy
  body needs no new core function; the 1.02 bounds (shown by the two measurements of §7).
- Spec text: every section number, title and step number in this plan was looked up on 2026-12-26 with
  `.claude/tools/webref` (`heading` and `body`), the HTML steps included. The search for places that test strictness
  was by words; a rule that depends on strictness without one of those words would be missed.
