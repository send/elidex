# LegacySemantics — how code that is not strict gets its meaning (umbrella)

**Status**: draft, pre-implementation, not ratified. Lane: VM P4. The architect's structure review passed the structure
with four conditions, which this text meets. Next: PM, then `/elidex-plan-review`. Edge-dense (§2: seven coupled axes), so the work is this umbrella plus one per-PR plan for each
PR of §6, each reviewed before code (CLAUDE.md "Edge-dense work").

**Binding input**: the architect's ruling `2026-12-25-legacy-semantics-boundary-and-start.md`, section r2 (PM 3531) and
its correction, the structure review `2026-12-vm-legacy-semantics.md-9d76960e5.md`, and the cause confirmed on a real page (PM 3542). This plan does not reopen r2; §1 restates it as the program's rules.

Paths without a crate are relative to `crates/script/elidex-js/src/`. Code was read at
`22952b3ee`; what this plan cites from files that changed after that was read again at `5859c86b2` (main, with #1378).
A statement that names no commit holds at both. Nothing was built or run; every statement about what a change will do
is a prediction and is marked so where it matters.

## §0. Context

Core runs every script as strict mode code. `scope::analyze` (`crates/script/elidex-js/src/scope/mod.rs`) makes the
root scope with `is_strict = true` for scripts and modules alike, and the lexer and the parser reject every form that
only strict code forbids. Most classic scripts on real pages carry no Use Strict Directive, so the first
`name = value` on a name that nothing declares throws a ReferenceError and the script stops there. The own page
`undeclared-assignment-stops-script.html` (PM folder, `handoff/ci-tools/g3/own-pages/`) shows it; its control page
with `var` passes. One real page was recorded with the same error (three loads, three lines). Counts for the other
sites of the 100-site gate do not exist yet (§10).

**Position.** The supreme goal is not touched: this is language semantics inside the VM, with no entity state and no
ScriptSession operation. The program serves exit criterion (b), the 100-site gate: while this hole is open a page
stops at its first such statement and the defects behind it stay unseen. What the program must protect is the
core/compat split: core stays an engine for strict code, and what non-strict code needs is absent from a build
without `compat-webapi`.

## §1. Scope and the rules of the program

In: the strictness determination (core); the lowering stage and the form of what LegacySemantics owns; the first
slice; the complete list of differences with a receiver for each; the docs correction.

Out: every difference of §5 without a slice (each has a slot); the AnnexB plugin; relaxing any syntax.

Rules (r2, restated; each is checked per PR, §6):

- **R-1** The choice is made at compile time, per source region. No instruction, inline-cache path or frame reads
  strictness at run time.
- **R-2** The determination is core and says only what the source is. It comes first.
- **R-3** What LegacySemantics owns does not exist in a build without `compat-webapi`, and is emitted only by the
  lowering stage, only when `installs_es(EsSpecLevel::LegacySemantics)` is true for the realm that compiles.
- **R-4** The instruction list of strict code does not change by one byte, in any build, under any policy.
- **R-5** Core functions are shared, not copied. No branch for legacy behaviour enters the body of a core instruction.
- **R-6** A difference is switched on only when its slice passes all its pairs. A difference without a slice behaves
  as on main and has a row with a slot (§5). No text says "supports non-strict scripts" until the rows are 0.
- **R-7** Rejected and not revisited: a generic escape instruction, a new `FrameKind`, a run-time hook table, a
  run-time strictness branch, source rewriting.

## §2. Coupled invariants

Axes: **A1** determination (what the source is) · **A2** lowering choice (what is emitted at a site) · **A3** policy
and build (mode, feature) · **A4** the reference held across the right-hand side · **A5** inline caches · **A6**
syntax acceptance (lexer, parser, scope errors) · **A7** entries (script, handler attribute, worker script, dynamic
code).

| Pair | Intersection, in one line |
|---|---|
| A1×A2 | The lowering reads the strictness of the **scope of the site**, never the function's flag: a class inside a non-strict function is strict (§4 D-4, row 3). |
| A1×A6 | Once A1 is true, the scope errors that read it would relax. They stop reading it and stay unconditional until a syntax slice (D-4, readers R1/R2). |
| A1×A7 | Every entry is a Script-goal parse today; the handler attribute's function is strict only by its own body's directive. A module root stays strict. |
| A2×A3 | The lowering is active only if the feature is compiled in **and** the realm's policy installs LegacySemantics; otherwise a non-strict site gets today's instructions. |
| A2×A4 | The reference is produced by the unchanged core `Op::ResolveGlobal`; only the instruction that consumes it differs (D-2). |
| A2×A5 | The legacy instruction owns an IC slot of the same kind and count as the core one at that site, and reaches the caches through the core helpers (D-2). |
| A2×A6 | No slice of this umbrella relaxes syntax, so a site that is lowered is always one the strict parser already accepts. |
| A3×A7 | The policy is a fact of the VM that compiles. One function turns it into compile options; no entry calls the compiler without it (D-3). |
| A3×A5 | Compiled code is never shared between realms (no cache today, D-3), so an IC never sees code compiled under another policy. |
| A4×A5 | The fast path of the store must give the result of the slow path for all three reference kinds, including after the right-hand side removed or added the binding. |
| A1×A3 | The determination is the same in every build and mode. Only A2 depends on A3. |
| A4×A7 | The meeting point with the scope chain of event handler attributes. HTML §8.1.8.1 (get the current value of the event handler, step 3.9) puts object environments of the document, the form owner and the element between an element's handler function and the global environment. Main makes none of them (`lazy_compile_handler`). Once they exist, a free name in such a body can be bound by an object environment that is not the global one, and neither `Op::ResolveGlobal` nor `Op::SetGlobalRef` reaches it. Receiver: `#11-event-handler-attribute-edge-cases`, facet 1; its plan covers the write to such an environment from a body that is not strict (§5 rows 4–6 and 21). |
| A6×A7 | Dynamic code entries do not exist yet (no `eval` global, `Function` throws, string timers throw); each has a slot (§5). |

## §3. Spec coverage map

Program-wide, at algorithm altitude. Step × branch rows with their sites belong to the per-PR plans.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §11.2.1 Directive Prologues and the Use Strict Directive | — | exact code points, no EscapeSequence or LineContinuation | parser marks the directive; `scope::has_use_strict` deleted (PR-2) | ✓ | yes |
| ECMA-262 §11.2.2 Strict Mode Code | — | global / module / class / function code (eval and dynamic function: no entry yet) | `scope::analyze` root, `scope/visitor.rs` function, arrow, class (PR-2) | ✗ (eval, Function constructor: slots) | yes |
| ECMA-262 §15.2.1 Static Semantics: Early Errors | — | directive with non-simple parameters | `visit_function` (kept) | ✓ | yes |
| ECMA-262 §15.3.1 Static Semantics: Early Errors | — | arrow: directive with non-simple parameters | arrow arm of `visit_expr` (PR-2, missing today) | ✓ | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | 1.a–1.f (plain `=`) | left side first, value once | `compile_assignment` (unchanged order) | ✓ | yes |
| ECMA-262 §9.4.2 ResolveBinding ( name [ , envRecord ] ) | 3–4 | [[Strict]] recorded in the reference | `Op::ResolveGlobal` (unchanged; the flag lives in the choice of the consuming instruction) | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2, 6 | unresolvable: 2.a strict / 2.b–2.d non-strict; environment reference | `Op::SetGlobalRef` (core, unchanged) / `Op::LegacySetGlobalRef` (NEW, PR-3) | ✗ (step 3, property references: slot) | yes |
| ECMA-262 §9.1.1.4.5 SetMutableBinding ( name, value, strict ) | 1–4 | declarative record first, then object record | shared: `VmInner::set_global_binding` arms (core) and the legacy body | ✓ | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2–4 | stillExists false: throw (strict) / go on (non-strict); Set with `throw` = strict | legacy body (NEW, PR-3) over `VmInner::set_named` | ✓ | yes |
| ECMA-262 §9.1.1.1.5 SetMutableBinding ( name, value, strict ) | 2–5 | strict binding (`const`): TypeError in both; uninitialized: ReferenceError in both | shared `DeclarativeBinding::set_mutable` | ✗ (step 1, missing binding: needs sloppy eval, slot) | yes |
| ECMA-262 §7.3.4 Set ( obj, propertyKey, value, throw ) | 1–3 | `throw` false: a refused write is silent, an abrupt setter still propagates | `VmInner::set_named::<false>` (exists) | ✓ | yes |
| ECMA-262 §C The Strict Mode of ECMAScript | all 17 items | each has a row in §5 | — (list, not a touch) | ✓ | — |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value of the event handler, step 3.9 | OrdinaryFunctionCreate: strictness from the body | `lazy_compile_handler` passes the policy (PR-3) | ✓ | yes |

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

- **Instructions.** `Op` (`crates/script/elidex-js/src/bytecode/opcode.rs`) gains variants under
  `#[cfg(feature = "compat-webapi")]`, placed after every core variant so that no core discriminant moves (R-4).
  `Op::from_byte` accepts up to the last variant of the build. Each legacy variant has its arm in
  `Op::operand_size` and `Op::reads_this_environment` under the same `cfg`; its stack effect is in its comment, as for
  every core variant (there is no table of stack effects). At `5859c86b2` the last core variant is `Op::ToNumeric`.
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
- **Object-level behaviour (later slices, e.g. mapped `arguments`).** The same fence: an `ObjectKind` variant under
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
  **Conditions**, which the plan of the mapped-`arguments` slice meets:
  - an arm only passes on to a function of `vm/legacy/`; it decides nothing itself;
  - the fast path of the inline cache gets no new branch: the kind stays out of the caches by the means that keeps
    the other exotic kinds out (`ObjectKind::has_virtual_names`, which `ic_get_prop` asks already);
  - the plan lists every place that chooses by kind, and each internal method has a test, because a forgotten arm is a
    silent error;
  - the slice returns to structure review.
  Moving every exotic kind behind one internal-method dispatch is not a prerequisite. It would be a core refactor
  without a legacy motive.

### D-2 How the internal reference crosses the right-hand side

It crosses exactly as it does on main. `emit_reference_for_store` (`crates/script/elidex-js/src/compiler/expr_assign.rs`)
emits `Op::ResolveGlobal` before the value is compiled; the instruction pushes `GlobalReference::to_stack_value()`
(`vm/global_env.rs`), a value no script can read. ResolveBinding is the same algorithm in both modes (§9.4.2 only
records the flag), so this instruction is shared.

**The seam** is the `StoreVia::Reference` arm of `compile_store_via`, which today always emits `Op::SetGlobalRef`.
For the first slice `Lowering` is asked there and may emit `Op::LegacySetGlobalRef` (NEW) instead:
`[reference value -- value]`, the same stack effect and operands (name constant, IC slot).

One fact is missing at the seam: that the store is the plain `=`. `compile_assignment` knows it
(`op == AssignOp::Assign`), but `AssignRef::store` passes `Store::Assign` for compound and logical forms too. The
per-PR plan threads that fact to the seam. The other emitters of the seam keep `Op::SetGlobalRef`: verified
2026-12-26 at `5859c86b2` via `git grep -n -P 'compile_store_via\(|compile_assign_ref\(|compile_identifier_store\('`
(expr_assign.rs `AssignRef::store`, stmt.rs `var` initializer, stmt_destructure.rs). A `for` head with a name does not
come to this seam: it goes through `compile_identifier_store` and emits `Op::SetGlobal` (stmt_loop.rs, which calls
`compile_assign_ref` for a member target only). An update does not come here either (`Op::IncGlobal`, `Op::DecGlobal`).

What the legacy body does, by reference kind (PutValue §6.2.5.6 with [[Strict]] false):

| Reference | Core `SetGlobalRef` today | Legacy body | Shared core function |
|---|---|---|---|
| Unresolvable | ReferenceError (`set_global_binding`) | Set(global object, name, value, false): creates the property | `VmInner::set_named::<false>` |
| Object record | property gone → ReferenceError; refused write → TypeError | asks HasProperty again, goes on either way; Set with `throw` false; a setter's throw propagates | `resolve_global_binding`, `set_named::<false>`, `ic_global_data`, `fill_get_prop_ic` |
| Declarative record | `const` → TypeError; uninitialized → ReferenceError | the same (a `const` is a strict binding, §9.1.1.1.5 step 2) | `DeclarativeBinding::set_mutable`, `binding_refused` |

The non-throwing `[[Set]]` is already core (`set_named<const THROW: bool>`, used by `vm/host/dom_bridge.rs`), and it
is silent for each refusal that the global object can give: a read-only property, own or inherited, an accessor
without a setter, a new name on a non-extensible object (`ordinary_set_with_throw`, read at `5859c86b2`). It is not
silent for every receiver; what is missing concerns row 7 of §5 only. So nothing new enters core for this slice except
visibility of the shared functions to `vm/legacy/`.

### D-3 How the policy reaches the compiler

- **Where it lives.** `VmInner::spec_level_policy` (`crates/script/elidex-js/src/vm/mod.rs`, under `feature =
  "engine"`), derived once in `vm/init.rs` from the `EngineMode`; without `compat-webapi` it is narrowed by
  `with_legacy_excluded()`. A worker's VM gets the spawning VM's mode (`vm/host/worker.rs` passes
  `ctx.vm.engine_mode`).
- **Who calls the compiler.** Three places, all with the VM in hand: `VmInner::eval` (`vm/interpreter.rs`),
  `importScripts` (`vm/host/worker_scope.rs`), `lazy_compile_handler` (`vm/host/event_handler_attrs.rs`, through
  `compile_function_expression`). Verified 2026-12-25 via `git grep -n -P '\bcompile_script\(|compile_function_expression\('`
  without test files.
- **The path.** `CompileOptions` (NEW) carries one fact, whether LegacySemantics is installed. One function on the
  VM, `VmInner::compile_options` (NEW), is the only code that reads the policy for the compiler. The three callers
  pass its result. `compile_script(source)` keeps its signature and means "default options": today's instruction
  list for any source; tests and dumps use it. A tracked check (per-PR plan) fails if code under `vm/` outside tests
  calls the compiler without options, so a new entry cannot forget the policy.
- **More than one realm in a VM.** Today the policy is a fact of the VM. When one VM holds more than one realm (after
  B1), `VmInner::compile_options` reads the policy of the realm that is being compiled; it stays one function.
- **Cached or shared compiled code.** None. Each caller compiles and hands the `CompiledScript` by value to
  `run_script`. If a cache is added later, the options are part of its key (stated here so the invariant has a home).
- **Entries that do not exist.** Modules: `parse_module` has no caller outside tests; a module root is strict anyway.
  Timers with a string handler throw (`schedule_timer`, `vm/natives_timer.rs`). `Function(...)` throws
  (`native_function_constructor`, `vm/globals_fundamentals.rs`). There is no `eval` global (0 hits for `"eval"` under
  `vm/`; control: `"Function"` hits `globals_fundamentals.rs`). Each has a slot in §5; when one is built it takes the
  options from the same function.

### D-4 The strictness determination

Each claim of the second opinion, checked in code:

| # | Claim | Code | Verdict and fix (PR-2) |
|---|---|---|---|
| 1 | The root is always strict | `scope::analyze`: `state.push_scope(root_kind, true, …)` | Confirmed. A Script root is strict only by its directive; a Module root stays strict. |
| 2 | The directive is judged by its value, not its raw text | `scope::has_use_strict` compares the interned (cooked) string, so `'use\x20strict'` counts | Confirmed. `Program` (`ast.rs`) holds no source text, so scope analysis cannot judge raw text. The parser, which holds the token, marks the Use Strict Directive on the body it parsed; `has_use_strict` is deleted. `("use strict")` is already not a directive (`ExprKind::Paren`). |
| 3 | Class heritage | `visit_class` pushes its scope with `true` before it visits `super_class`, the body and computed keys | Not a defect of the determination. It is a rule for readers: strictness is a fact of the scope of a site; `CompiledFunction::is_strict` is per function and cannot say it. |
| 4 | Inner name of a named function expression | `visit_function_expression` binds it as `BindingKind::Const`; `rejects_write` then emits a TypeError | The scope's strictness is right. Treating "immutable, not strict" as `const` is a difference (§5 row 20), kept as on main until its slice. |
| 5 | An arrow's own directive | arrow arm of `visit_expr`: `state.is_strict()` only; a block body's directive is not read, and §15.3.1's error for a directive with non-simple parameters is missing | Confirmed (both). Fixed. |
| 6 | Function with a directive and non-simple parameters | `visit_function` reports it | Present. Kept. |
| 7 | A function's directive covers its parameters | `visit_function` pushes the scope with the function's own strictness before `visit_params` | Correct. |
| 8 | Module, class body, handler attribute, worker script | Module root and class scope: strict. The handler body is a function body inside a wrapper script (`handler_script`), so its strictness is its own directive, as HTML §8.1.8.1 requires through OrdinaryFunctionCreate. A worker's classic script is a Script root. | Correct after fix 1. The wrapper never gets a directive of its own. |

Readers of the determination on main, and what happens the day it becomes true:

| Reader | Today | Day it is true | How main's behaviour is kept |
|---|---|---|---|
| R1 `ScopeState::add_binding`: `eval` / `arguments` as a binding | error if `is_strict()` | would accept in non-strict code | Stops reading strictness: unconditional, like the parser's own checks, until the syntax slice (§5 row 9). |
| R2 `add_binding`: duplicate parameter | error if the scope is strict | would accept | Same as R1 (§5 row 18). |
| R3 `scope/visitor.rs` propagation (function, arrow, function-expression name scope) | carries `true` | carries the truth | — (this is the fix). |
| R4 `FunctionCompiler::is_strict` → `CompiledFunction::is_strict` → the header line of `disassemble` | prints `, strict` everywhere | the header of a non-strict function loses `, strict` | Instructions unchanged. No run-time reader: 0 hits for `is_strict` under `vm/` (control: `bytecode/disasm.rs` hits with the same `git grep -n -w`). |
| R5 `FunctionScope::is_strict` (`compiler/resolve.rs`) | written, never read | — | Deleted (dead). |
| R6 lexer and parser | do not read it; always strict | unchanged | Nothing to do. A syntax slice later gives them the same determination; marking the directive in the parser (fix 2) is the first half of that. |

After PR-2 the only reader that changes behaviour by strictness is `Lowering`, and it accepts nothing until PR-3.
So PR-2 leaves every script behaving as on main (prediction; pinned by the fixtures of §6).

### D-5 Syntax is a separate axis

No PR of this umbrella relaxes syntax. A later slice that needs a form (for example `delete name`) gives the lexer
and the parser the determination for that form, and its per-PR plan lists the readers again.

## §5. The differences between strict and non-strict code

**Who owns a difference.** Whatever changes meaning with strictness is LegacySemantics, wherever the specification
puts it. An Annex B addition that does not depend on strictness is AnnexB. So AnnexB needs neither the determination
nor the lowering stage. The rows of this table are LegacySemantics rows, or the part of a core feature that is not
strict.

Derived from Annex C (ECMA-262 §C, all 17 items; rows 1–19) and from the other steps and early-error rules that
test IsStrict, [[Strict]] or a `strict` argument (rows 20–29). Looked up with `.claude/tools/webref` on 2026-12-26.
Below the table: Annex C against the rows, and the Annex B sections against the criterion.
"LS" = LegacySemantics. "Syntax" = the difference needs the lexer, the parser or a scope error to change.

| # | Difference | Spec place | Main today (code read) | Owner | Syntax | Slice or slot |
|---|---|---|---|---|---|---|
| 1 | `implements`, `interface`, `let`, `package`, `private`, `protected`, `public`, `static`, `yield` as identifiers | §12.7.2, §13.1.1 | reserved always (`Keyword::from_reserved`, `token.rs`) | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 2 | Legacy octal and leading-zero decimal literals | §12.9.3.1 | lexer error (`lexer/literal.rs`) | LS | yes | `#11-vm-legacy-octal-literals` (new) |
| 3 | Legacy octal and `\8` `\9` escapes in strings | §12.9.4.1 | lexer error (`lexer/literal.rs`) | LS | yes | `#11-vm-legacy-octal-literals` (new) |
| 4 | Plain `=` to a name that nothing binds creates a global property | §6.2.5.6 steps 2.a–2.d | ReferenceError (`set_global_binding`, unresolvable arm) | LS | no | **slice A (PR-3)** |
| 5 | Plain `=` to a global name of the object record: property removed meanwhile is created again; a refused write is silent | §9.1.1.2.5 steps 3–4 | ReferenceError / TypeError (`set_global_binding`, object arm) | LS | no | **slice A (PR-3)** |
| 6 | The writes of rows 4–5 for every other store to a global name: compound, logical, update, `var` initializer, `for` head, destructuring target. A compound, logical or update form of a name that nothing binds is a ReferenceError in both modes, from the read (§6.2.5.5 step 2); for those forms only the removed property and the refused write differ | §6.2.5.6 steps 2, 6 | as rows 4–5: `Op::SetGlobalRef` (compound, logical, `var`), `Op::SetGlobal` (`for` head), `Op::IncGlobal` / `Op::DecGlobal` (update) | LS | no | `#11-vm-legacy-global-name-other-stores` (new) |
| 7 | A refused write through a property reference is silent. This includes a write to a primitive base (`"s".x = 1`), and the update forms (`"s".x++`, `o.x++` on a property that refuses the write) | §6.2.5.6 steps 3.d–3.e; for the primitive base §10.1.9.2 step 2.b | TypeError on every path (list below the table) | LS | no | `#11-vm-legacy-sloppy-refused-write` |
| 8 | `eval` / `arguments` as the target of an assignment or update | §8.6.4 (IdentifierReference, step 1), §13.15.1, §13.4.1 | parser error (`check_eval_arguments_target`) | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 9 | `eval` / `arguments` as a binding name, a function name or a catch parameter | §13.1.1 (a catch parameter too: it is a BindingIdentifier), §15.2.1, §15.5.1, §15.6.1, §15.8.1 | parser error (`check_reserved_binding`) and scope error (R1) | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 10 | `arguments.callee`: a throwing accessor (strict) or the function (mapped) | §10.4.4.6 step 8, §10.4.4.7 step 21 | no `callee` property at all (`op_create_arguments`) | LS for the mapped half | no | `#11-vm-legacy-mapped-arguments` (new); the missing strict accessor is a core defect, §9 |
| 11 | `arguments` shares its indexed values with the parameters | §10.2.11 steps 22.a–22.b, §10.4.4.7 | always unmapped (`ObjectKind::Arguments`) | LS, object level (D-1) | no | `#11-vm-legacy-mapped-arguments` (new) |
| 12 | The `arguments` binding is mutable in non-strict functions | §10.2.11 steps 22.c–22.d | `BindingKind::Implicit`; a write is a parser error (row 8) | LS | yes | `#11-vm-legacy-mapped-arguments` (new) |
| 13 | Non-strict eval declares into the variable environment that exists: the caller's (direct) or the global one (indirect) | §19.2.1.1 steps 13–14 and 17–19, §19.2.1.4 steps 3, 17, 18 | no `eval` global | core for the strict half, LS for the rest | no | core: `#11-eval-direct-vs-indirect-flag`; LS: `#11-vm-legacy-sloppy-eval-declarations` (new) |
| 14 | `this`: undefined / null become the global, primitives are wrapped (also through `call` / `apply`) | §10.2.1.2 step 6, §10.2.3 steps 9–11 | `create_closure` (`vm/ops.rs`) chooses only `ThisMode::Lexical` or `Strict` | LS | no | `#11-vm-legacy-this-coercion` (new) |
| 15 | `delete name` | §13.5.1.1, §13.5.1.2 steps 3, 5–7 | parser error (`parser/expr.rs`) | LS | yes | `#11-vm-legacy-delete-identifier` (new) |
| 16 | A refused `delete` answers false | §13.5.1.2 step 4.f | TypeError always (`finish_delete`, and the array path of `op_delete_elem`, `vm/dispatch_objects.rs`) | LS | no | `#11-vm-legacy-sloppy-refused-write` |
| 17 | `with` | §14.11.1, §14.11.2 steps 2–4 | parser error (`parser/control_flow.rs`) | LS | yes | `#11-vm-legacy-with-statement` (new) |
| 18 | Duplicate parameter names, in a function with a simple parameter list | §15.2.1, §15.5.1, §15.6.1, §15.8.1, §15.1.1 | scope error (R2) | LS | yes | `#11-vm-legacy-identifier-forms` (new) |
| 19 | Own `caller` / `arguments` of non-strict functions (the spec only forbids them for strict ones) | §17.1, §10.2.4 | none exist (0 hits for `"caller"` under `vm/`) | LS, optional | no | `#11-vm-legacy-function-caller-property` (new) |
| 20 | A write to the own name of a function expression is silent | §9.1.1.1.5 step 5, §15.2.5 step 5 (the binding is not a strict one) | TypeError (D-4 row 4) | LS | no | `#11-vm-legacy-function-name-binding-write` (new) |
| 21 | Reading through an object record whose property vanished gives undefined | §9.1.1.2.6 step 3 | ReferenceError (`get_global_binding`); not reachable through the global object, because no script runs between the two lookups | LS | no | `#11-vm-legacy-with-statement` (new) for `with`; `#11-event-handler-attribute-edge-cases`, facet 1, for the environments of a handler attribute (§2, A4×A7). Rows 4–6 also meet names of those environments, and the same facet receives them |
| 22 | A store to a declarative record that lost the binding recreates it | §9.1.1.1.5 step 1 | unreachable (needs row 13) | LS | no | `#11-vm-legacy-sloppy-eval-declarations` (new) |
| 23 | Non-strict functions get separate environments for parameters and top-level lexical names | §10.2.11 steps 19–20 and 31–32 | one environment; observable only with row 13 | LS | no | `#11-vm-legacy-sloppy-eval-declarations` (new) |
| 24 | `Function(...)`: strictness from the body | §20.2.1.1.1 step 29, §10.2.3 step 7 | always throws (`native_function_constructor`) | core / LS by the body | no | `#11-vm-function-constructor-global` |
| 25 | A timer's string handler is compiled as a classic script | WHATWG HTML §8.7 (timer initialization steps, step 10.8.5) | TypeError (`schedule_timer`) | core / LS by the source | no | `#11-vm-timer-string-handler-dynamic-code` |
| 26 | Labelled function declarations; function declarations as the clause of an `if` | §14.13.1, §B.3.1, §B.3.3 | parser error (`parse_sub_statement`, `parser/stmt.rs`) | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |
| 27 | Block-level function declarations also bind in the enclosing function or script | §B.3.2: §10.2.11 step 32.a, §16.1.7 step 12, §19.2.1.4 step 13 | lexical in the block only | LS | no | `#11-vm-legacy-web-compat-forms` (new) |
| 28 | An initializer in a `for (var x = … in …)` head; a call as an assignment target failing at run time | §B.3.5; §B.3.9 with §8.6.4 (CallExpression, step 1), §13.15.2 step 1.b, §13.4.2.1 step 2 | parser error (`parser/control_flow.rs`; `is_valid_assign_target`) | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |
| 29 | Two function declarations of one name in one block or one `switch` | §14.2.1, §14.12.1 (each: "IsStrict(this production) is false"), §14.2.3 steps 3.a.ii.1 and 3.b.iii | scope error (`ScopeState::add_binding`, `BindingKind::Function`) | LS | yes | `#11-vm-legacy-web-compat-forms` (new) |

Counts: 29 rows; 2 with a slice; 27 with a slot. Slots reused: 4 (`#11-vm-legacy-sloppy-refused-write`,
`#11-vm-function-constructor-global`, `#11-vm-timer-string-handler-dynamic-code`, `#11-eval-direct-vs-indirect-flag`).
New slot names proposed: 11 (the PM registers them; this plan edits no ledger).

**Annex C against the rows.** The 17 items in the order of the annex. Each has a row; none needed a new one.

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
| C-17 | `caller` and `arguments` of function instances | 19 |

**The places outside Annex C.** The bodies of clauses 4 to 28 and Annex B were searched for IsStrict, [[Strict]],
ScriptIsStrict, a `strict` argument and "non-strict". Rows 20 to 29 come from there. Two places have no row: only a
strict call can be in tail position (§15.10.1), which core does not use, as main has no tail calls; and a reference to
a private name is always strict (§6.2.5.9).

**The Annex B sections against the criterion.**

| Section | What its text says about strictness | Owner |
|---|---|---|
| §B.1.1 HTML-like Comments | nothing; it depends on the goal symbol ("not allowed when parsing … using the goal symbol Module") | AnnexB |
| §B.1.2 Regular Expressions Patterns | nothing; it depends on [UnicodeMode] | AnnexB |
| §B.2 Additional Built-in Properties | nothing | AnnexB |
| §B.3.1 Labelled Function Declarations | "in non-strict code"; the rule is §14.13.1 | LS, row 26 |
| §B.3.2 Block-Level Function Declarations … | not in its own text, which lists the steps it adds: §10.2.11 step 32.a (under the Else of step 31, "If strict is true"), §16.1.7 step 12.b and §19.2.1.4 step 13 ("strict is false"), §14.2.1 and §14.12.1 ("IsStrict … is false"). The two steps of §14.2.3 test nothing, but act only on the duplicate names that those two rules let through | LS, rows 27 and 29 |
| §B.3.3 FunctionDeclarations in IfStatement … | "only applies when parsing non-strict code" | LS, row 26 |
| §B.3.4 VariableStatements in Catch Blocks | nothing; its early error rule (§14.15.1) tests the host and the form of the parameter. Its second half changes direct eval, at §19.2.1.4 steps 3.d.i.2.a.i and 13.b.ii.4.a.i.i, which run only if strict is false | AnnexB; the eval half is part of row 13 |
| §B.3.5 Initializers in ForIn Statement Heads | "only applies when parsing non-strict code" | LS, row 28 |
| §B.3.6 The [[IsHTMLDDA]] Internal Slot | nothing | AnnexB |
| §B.3.9 Runtime Errors for Function Call Assignment Targets | "in non-strict code" | LS, row 28 |

§17.1 says it from the other side: in strict mode code "the extensions defined in B.3.1, B.3.2, B.3.3, and B.3.5 must
not be supported".

**Row 6 after #1378** (read at `5859c86b2`). An update of a global name converts as the specification says:
`update_global_binding` resolves the name, reads it, and runs `update_numeric` (one ToNumeric by `to_numeric` in
`vm/coerce_ops.rs`, then the step for a Number or a BigInt), with the reference held across the conversion. The
conversion does not depend on strictness, and nothing of it is left for LegacySemantics. What is left is the last step,
PutValue (§13.4.2.1 step 6 and the three productions like it): it is `set_global_binding`, which
throws where non-strict code must not. `Op::ToNumeric` is emitted only for the postfix update of a captured variable, which no row concerns. The cached path of
`ic_update_global` writes only a Number to an own writable property, so it is right in both modes.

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

Also not a difference: §B.3.4, a `var` in a catch block with the name of the catch parameter. It is an Annex B addition
that does not depend on strictness, so it is AnnexB.

## §6. PR split and order

Lane order (settled): unbind C1 → C2 → **PR-1 → PR-2 → PR-3** → D2b → R-JS-2 → R-JS-3 → the rest. PR-D is docs and
can land at any point.

| PR | Content | Size | Depends on | Leaves on main |
|---|---|---|---|---|
| PR-D | The §14.1 correction (§8) | small, docs | — | docs only |
| PR-1 | Two fixture dump tests and the table of instruction numbers, generated from main's compiler: tests only | small | — | no behaviour change |
| PR-2 | The determination (D-4): root, directive marked by the parser, arrow; R1/R2 unconditional; R5 deleted | medium | PR-1 | no behaviour change (headers of dumps only) |
| PR-3 | Slice A: `CompileOptions`, `Lowering`, `Op::LegacySetGlobalRef`, `vm/legacy/`; rows 4–5 switched on | medium to large | PR-2 | plain `=` to a global name follows non-strict PutValue under BrowserCompat with the feature |

PR-2 and PR-3 each have a per-PR plan and `/elidex-plan-review`. Later slices are chosen by what the sites hit (§10)
and each gets its own per-PR plan under this umbrella; a slice that adds a form of D-1 not used before (an object
kind, a syntax change) goes back through the structure review.

**The program rule: strict bytecode is compared before and after (PR-1).** The baseline is the bytecode of main as it
is now, with #1378 (`Op::ToNumeric`, and the update of a captured variable that uses it). Two checked-in
fixtures, each a list of sources with, per source, the full `disassemble_script` text and the raw bytes of every function:

- *strict corpus*: sources that are strict by the spec (a directive at the top, or inside a class). The dump must be
  byte-identical after every PR of this program, in both feature rows and under every `EngineMode`. This is R-4 as a
  test. The corpus covers every seam a slice touches; a slice adds sources for its seam **before** its change, in a
  commit of its own, so the pin predates the code.
- *non-strict corpus*: the same constructs without a directive. PR-2 may change header lines only. A slice may change
  exactly the sites it switches on, under the compat options only; the diff of this fixture is part of that PR's
  review, and with default options it must not change at all.

A core PR outside this program that changes what the compiler emits renews both fixtures in that PR, with the diff in
its review. A PR of this program never renews the strict corpus.

PR-1 also pins the **numbers of the core instructions**. The prediction is that a variant after the last core variant
leaves them alone. The test holds a checked-in table of the name and the byte of every core variant, made from main,
and asks `Op::from_byte` for each byte of it, in both feature rows. PR-3 must leave the table as it is, and adds a
test that every legacy variant has a larger byte than the last core variant. A legacy variant put in the middle turns
the table test red in the row with `compat-webapi`.

Red-first tests:

- **PR-2** (scope tests; each fails on main): a script without a directive has a non-strict root; `'use\x20strict'`
  and a directive with a line continuation are not directives; a directive after another string statement counts;
  an arrow's block-body directive makes it strict; an arrow with a directive and non-simple parameters is an error;
  a function with a directive inside a non-strict script is strict and its nested functions too; a class inside a
  non-strict function is strict in heritage and computed keys; a module root is strict; a handler body's directive
  makes the handler strict and nothing else does. Kept-behaviour pins (pass before and after):
  `(function (a, a) {})`, `var eval`, the own page still stopping.
- **PR-3**, the pairs of slice A (each is one test in both directions: non-strict under compat, and the three
  isolations below):

| # | Pair | Expected, non-strict site under compat |
|---|---|---|
| 1 | name bound nowhere | own data property on the global object (writable, enumerable, configurable); the expression's value is the right side's |
| 2 | global property with a setter | setter runs once; what it throws propagates |
| 3 | top-level `let` / `const` / uninitialized | written / TypeError / ReferenceError, as in strict code |
| 4 | right side evaluated once, after the left side resolved | one evaluation; a declarative binding added by the right side does not move the write (as `tests_global_reference.rs` shows for strict code) |
| 5 | right side deletes the global property | the write creates it again |
| 6 | refused write: non-writable (`undefined = 1`), accessor without setter, new name on a non-extensible global | silent; value is the right side's |
| 7 | IC: first run, hit, shape change, name created by the first run | the same result on every path |
| 8 | isolation | the same source with a directive, the same source under `EngineMode::BrowserCore`, and the build without `compat-webapi` all behave as main |
| 9 | regions and entries | a non-strict function in the script (on); a strict function or a class in it (off); `importScripts`; a handler attribute body |

  Acceptance: `undeclared-assignment-stops-script.html` reveals its text; the control page is unchanged; both
  fixtures as stated above.

1000-line files PR-3 touches: `vm/dispatch.rs` (1041 lines at `5859c86b2`; one flat `match` of instruction arms —
predicted to be the "flat case table" exception; the per-PR plan gives the verdict). `vm/mod.rs` (2793 lines) is not touched: the
policy field exists.

## §7. Speed

- Strict code: nothing to measure in the instruction stream, because it is identical (the strict corpus). Adding
  variants to `Op` can still move the compiler's layout of the dispatch `match` in the compat build, so PR-3 reports
  the lane's usual counter on its existing strict loops: instruction count against main, bound 1.02.
- Non-strict plain assignment: a loop that assigns to an existing global property on the IC-hit path, non-strict
  under compat against the same script with a directive: instruction count ratio, bound 1.02 (both reach the same
  cached slot through `ic_global_data`). The first write that creates the property is reported, not bounded.
- **The limit 1.02** is the bound that other plans use for retired instructions (`2026-12-intrinsic-entry-pr.md`). It
  has not been derived for this case. The per-PR plan of PR-3 shows whether it fits, before the ratio of the change is
  read, with two measurements on the same loops (`/usr/bin/time -l`, release builds, median of three runs or more):
  (a) main against main, two builds of the same source, which gives the noise; (b) main against main plus one
  instruction that the compiler never emits, which gives what the layout of the dispatch `match` alone costs. If (a)
  or (b) is above 1.02, the plan states a limit from these numbers and the PM accepts it first. For the non-strict
  loop, (a) is the measure: both scripts run in one binary, so layout does not enter.

## §8. The docs PR (PR-D)

In `docs/design/ja/14-script-engines-webapi.md` §14.1 (and the parallel English file, same PR):

1. The comment on `LegacySemantics` in the `EsSpecLevel` block reads "sloppy mode == 型変換". `==` does not differ
   by mode (§13.11.1, IsLooselyEqual §7.2.13). Replace it with differences that exist: assignment to an undeclared
   name, `this` coercion, mapped `arguments`, `with`.
2. Add after the split criterion for dynamic code: the boundary is compile time — strictness is decided per source
   region; the lowering stage chooses the instructions per site; nothing reads strictness at run time; what
   LegacySemantics owns is absent without `compat-webapi`; a difference is on only when its slice is complete.
3. The row "var hoisting（関数スコープ）… コアではletとして扱われる" of §14.1.1, in both languages: hoisting of `var` to the
   function scope is core ✓, because it is the same standard behaviour in strict mode code (decided by the user, PM 3669).
   The code does this already (`BindingKind::Var`, `ScopeState::var_scope`) and does not change. The words "var hoisting
   quirks" in the comment of the `EsSpecLevel` block get a form that says what they mean: the `var` declarations of an eval
   that is not strict (row 13) and function declarations in blocks (row 27).
   "ブロック内function hoisting" under LegacySemantics stays as it is: it is §B.3.2, which the criterion of §5 gives to
   LegacySemantics (row 27).
4. The steps of PerformEval (§19.2.1.1) in the table rows on `eval()` and in the paragraph on dynamic code, in both
   languages: "If strictCaller is true, let strictEval be true" is step 13 and "Else, let strictEval be ScriptIsStrict
   of script" is step 14 (the document says 12 and 13), and step 1 reads "Assert: If direct is indirect-eval, then
   strictCaller is false". Compare every quotation and step number in these places with `webref body ecma262
   PerformEval` (PM 3660 and its answer of 2026-12-26). The split itself does not change.

CLAUDE.md carries the first mistake in "Core vs compat split": "legacy semantics (sloppy mode (型変換 / this
auto-boxing) / …". This plan does not change that file; the PM takes the wording to the user (PM 3531).

## §9. Slots (listed, not registered here)

New names, with the rows of §5 each receives: `#11-vm-legacy-identifier-forms` (1, 8, 9, 18) ·
`#11-vm-legacy-octal-literals` (2, 3) · `#11-vm-legacy-global-name-other-stores` (6) ·
`#11-vm-legacy-mapped-arguments` (10, 11, 12) · `#11-vm-legacy-sloppy-eval-declarations` (13, 22, 23) ·
`#11-vm-legacy-this-coercion` (14) · `#11-vm-legacy-delete-identifier` (15) · `#11-vm-legacy-with-statement` (17, 21)
· `#11-vm-legacy-function-caller-property` (19) · `#11-vm-legacy-function-name-binding-write` (20) ·
`#11-vm-legacy-web-compat-forms` (26, 27, 28, 29).

`#11-vm-legacy-sloppy-refused-write` keeps rows 7 and 16; slice A closes its "assignment to an undeclared name"
line (added 2026-12-25) and the plain-`=` part of its global-name examples. Its `var crypto = …` examples are `var`
initializers: row 6, not slice A. Row 6 uses the same seam and the same instruction, so it is the cheapest next
slice; whether it follows at once is decided with the counts of §10.

A core defect found on the way, not a difference: the `arguments` object of strict code has no throwing `callee`
accessor (§10.4.4.6 step 8). Proposed slot: `#11-vm-arguments-callee-thrower` (core, VM P4).
The search for row 19 shows a second one of the same kind: §9.3.2 CreateIntrinsics gives `Function.prototype` throwing
`caller` and `arguments` accessors (§10.2.4), and main has no `caller` there (0 hits for `"caller"` under `vm/`;
control: `"Function"` hits). Both need the same %ThrowTypeError%, so the same slot can receive it.

## §10. Facts to measure, and what was not verified

- **Counts of what the sites hit**: not available. The only record is one site (three loads: three lines for the
  undeclared assignment, three for a missing interface object). The next slice is chosen from the `[JS Script Error]`
  lines of the remaining sites, and from how many scripts fail in the parser and on which form.
- Not read: the body of `fill_get_prop_ic`; how a worker's first script enters (assumed `eval`); the string token's shape in the lexer (whether it already records that an escape
  occurred); every site that matches on `ObjectKind::Arguments` (eight files under `vm/` by `git grep`, relevant to the
  mapped-`arguments` slice only).
- Predictions, not measurements: that PR-2 changes no instruction; that `Op` variants after the last core variant
  leave every core discriminant in place (shown by the table test of PR-1, §6); that the legacy
  body needs no new core function; the 1.02 bounds (shown by the two measurements of §7).
- Spec text: every section number, title and step number in this plan was looked up on 2026-12-26 with
  `.claude/tools/webref` (`heading` and `body`), the HTML steps included. The search for places that test strictness
  was by words; a rule that depends on strictness without one of those words would be missed.
