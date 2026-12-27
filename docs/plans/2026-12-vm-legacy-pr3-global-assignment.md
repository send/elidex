# LegacySemantics PR-3 — compile options, the lowering stage, and plain `=` to a global name

Per-PR plan under `docs/plans/2026-12-vm-legacy-semantics.md` ("the umbrella"). The umbrella decides what is built; this
plan decides how. "The feature" is `cfg(all(feature = "engine", feature = "compat-webapi"))` (umbrella §1, R-3).
Paths without a crate are under `crates/script/elidex-js/src/`. Line counts and searches: 2026-12-27, at `ee6f0aea9`.
The build rows are `default` (no feature), `app` (`engine`) and `browser` (`engine` and `compat-webapi`).

## §0. Summary

- Every compile takes a `CompileOptions` (NEW), which says whether the realm has LegacySemantics installed. Only the VM
  can make one, from its policy. Handler attributes always get "not installed".
- `Lowering` (NEW, `compiler/legacy.rs`) is asked at one seam. For a plain `=` to a global name in non-strict code it
  emits `Op::LegacySetGlobalRef` (NEW) where core emits `Op::SetGlobalRef`. Everything else is emitted as on main.
- `vm/legacy/` (NEW) holds the body: PutValue with [[Strict]] false, over the core functions.
- Result for a page: `x = 1` to a name that nothing binds makes a property of the global object, and a refused write is
  silent (umbrella §5, rows 4 and 5). Handler attributes, strict code and every other store stay as on main.

## §1. Scope

In: umbrella §5 rows 4 and 5, and the path that carries the policy to the compiler. Out: §6 below. The statement on the
supreme goal, ECS and layering is the umbrella's §0 "Position"; nothing here adds entity state, and `vm/host/` changes
only in the options that its two calls of the compiler pass.

**Landed first**: the setters of the `[Replaceable]` attributes on `Window.prototype` and of `opener`, in a PR of their
own (#1473, 716a39e9f, the `[Replaceable]` part of `#11-window-platform-object-rigor-engine-wide`). Without
them `length = 0` or `parent = x`, a TypeError on main, would leave the old value with no error after this PR, though Web
IDL §3.7.6 makes the assigned value the property's. That is the silent wrong write that R-6 forbids.

## §2. Coupled invariants

| | Invariant |
|---|---|
| **I1** site | What is lowered depends on the scope of the site, `analysis.scopes[fc.current_scope_idx].is_strict`, never on the function's flag. |
| **I2** options | LegacySemantics is on only if the feature is built and the realm's policy installs it. No compile happens without options. |
| **I3** reference | The left side is resolved once, before the right side. The write goes through that reference and looks at the state that the right side left. |
| **I4** caches | The hit path gives the result of the slow path. A write never records a place that is absent, inherited or an accessor. |
| **I5** entries | Every script entry of a realm uses the realm's options; handler attributes use "not installed". |
| **I6** fixed bytes | Strict code, and all code compiled with "not installed", keeps its bytes. |
| **I7** plain `=` | Only the plain `=` is switched on. The other stores of the same seam keep the core instruction. |

| Pair | Intersection |
|---|---|
| I1×I2 | Both must hold, and `Lowering` tests them in one expression. A strict site declines under every policy. |
| I1×I3 | No intersection: ResolveBinding finds the same binding in both modes (§9.4.2 step 3 only records the flag). |
| I1×I4 | A strict and a non-strict site for one name have separate cache slots, so neither uses what the other recorded. |
| I1×I5 | An entry with "installed" still holds strict regions (a directive in one function, a class); they decline. |
| I1×I6 | The strict fixture is compiled under both options and compared with one file. |
| I1×I7 | A plain `=` in a class heritage is strict though the function around it is not; the scope decides (§4.3). |
| I2×I3 | No intersection: the reference is made by `Op::ResolveGlobal` in every build; the options pick its consumer. |
| I2×I4 | Compiled code is not shared between realms, so a slot never meets code compiled under another policy. |
| I2×I5 | One function turns the policy into options. The handler gate is the one other maker (§4.1). |
| I2×I6 | In `default` and `app` the options hold no fact and `Lowering` is empty, so nothing can change. |
| I2×I7 | No intersection: the fact "plain `=`" is known in every build and read only under the feature. |
| I3×I4 | The right side may delete, redefine or shadow the name. A deletion or a new lexical name changes the layout of the global object, so the fast path misses. After a redefinition in place it misses because it asks for a writable data property at each hit (§4.6). |
| I3×I5 | A `let` that appears during the right side comes from another script: `importScripts` in a worker (pairs 4a, 4b). |
| I3×I6 | No intersection: the order of instructions is the same at a switched site; one byte differs. |
| I3×I7 | A compound form reads through the name before its write. Its differences are row 6, so it stays core. |
| I4×I5 | A name made by one script is seen by code of another that failed or cached before (pair 8). |
| I4×I6 | The slot is allocated before `Lowering` is asked, so slot numbers do not depend on the answer. |
| I4×I7 | No intersection: a cache slot belongs to one instruction. |
| I5×I6 | Handler code under every policy equals main's, by I6 for "not installed". |
| I5×I7 | A plain `=` in a handler declines because of the options, not because of the form. |
| I6×I7 | The fixture of switched entries shows a change at plain `=` sites only (§4.8). |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §11.2.2 Strict Mode Code | — | global code, function code, all parts of a class | read at the seam from `Scope::is_strict`; computed by `scope::analyze`, unchanged | ✗ (eval, Function constructor: no entry yet) | yes |
| ECMA-262 §13.15.2 Runtime Semantics: Evaluation | 1.a, 1.c–1.f | plain `=` with a target that is no pattern | `compile_assignment`: order unchanged, marks the store as plain | ✗ (1.c NamedEvaluation: slot, §6) | yes |
| ECMA-262 §9.4.2 ResolveBinding ( name [ , envRecord ] ) | 3–4 | strict is recorded | `Op::ResolveGlobal`, unchanged; the choice of the consumer is the flag | ✓ | yes |
| ECMA-262 §6.2.5.6 PutValue ( refRecord, value ) | 2, 4–6 | 2.a strict; 2.b–2.d non-strict; 6 environment reference | `Op::SetGlobalRef` for strict; `Op::LegacySetGlobalRef` (NEW) for non-strict | ✗ (step 3, property references: slot, §6) | yes |
| ECMA-262 §9.1.1.4.5 SetMutableBinding ( name, value, strict ) | 1–4 | the declarative record has the name now / it does not | legacy body, `Object` reference, the question core asks too | ✓ | yes |
| ECMA-262 §9.1.1.2.5 SetMutableBinding ( name, value, strict ) | 2–5 | stillExists false and not strict: go on; Set with `throw` false | legacy body over `VmInner::set_named` | ✓ | yes |
| ECMA-262 §9.1.1.1.5 SetMutableBinding ( name, value, strict ) | 2–6 | uninitialized; mutable; immutable (a `const` is a strict binding) | shared `set_declarative_value` | ✗ (step 1, missing binding: needs eval code) | yes |
| ECMA-262 §7.3.4 Set ( obj, propertyKey, value, throw ) | 1–3 | `throw` false: a refusal is dropped, an abrupt [[Set]] goes on | `VmInner::set_named` with `THROW` false, unchanged | ✓ | yes |
| ECMA-262 §10.1.9.2 OrdinarySetWithOwnDescriptor ( obj, propertyKey, value, receiver, ownDesc ) | 1–7 | absent; own or inherited data; not writable; setter; no setter | `ordinary_set_with_throw`, unchanged | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | get the current value of the event handler, step 3.9 | the scope chain of an element's handler is not built | `lazy_compile_handler` compiles with "not installed" | ✗ (scope of step 3.9: slot, §6) | yes |

**Breadth**: K=2 specs, M=10 entries → single PR (`webref coverage-map`: "ok").

### §3.1 User-input touch audit

- The name and the value of `Op::LegacySetGlobalRef` (NEW) come from script. The reference under the value is made by
  `Op::ResolveGlobal` only, and no script can read or make one.
- The write goes through `VmInner::set_named`, which runs `check_window_write` first, so that check is not passed by.
- New reach for a script: it can make a property of its own global object by a bare name. It can do that today with
  `globalThis.x = 1`.

## §4. Decisions

### §4.1 `CompileOptions`: where it lives and who can make one

| Option | Lens |
|---|---|
| **A** The type lives in the VM, in a file of its own, with a private field; its makers are in the same file | Security by structure: the compiler refuses every other maker. **Chosen.** |
| B The type lives in `compiler/`, with a crate-visible constructor, and a script under `scripts/trip-wires.sh` looks for calls | A convention with a detector, needed only if A were impossible. Rejected. |
| C `compile_script` takes `&VmInner` | One maker, but the compiler then reads the VM, and the handler gate needs a flag beside it. Rejected. |

`vm/compile_options.rs` (NEW), compiled in every row and re-exported for the crate:

```rust
/// What the realm that compiles a script has installed for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CompileOptions {
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    legacy_semantics: bool,
    /// Keeps the literal private where there is no other field.
    _private: (),
}
```

- `VmInner::compile_options` (NEW), in the same file: under the feature it reads
  `spec_level_policy.installs_es(EsSpecLevel::LegacySemantics)`. In `default` and `app` the field does not exist, so
  "installed" cannot be written there; `clippy::unused_self` is allowed for those rows by `cfg_attr`, as on
  `compile_regexp` (`vm/regexp_compile.rs`).
- `CompileOptions::for_event_handler` (NEW), `pub(in crate::vm)` like the type of its argument and under `engine`, takes a `HandlerGate` (NEW) and answers "not installed".
  The gate is `pub(in crate::vm) struct HandlerGate(());` in `vm/host/event_handler_attrs.rs`. Its field is private, so only that
  file can make one, and `lazy_compile_handler` is the one place that does. Facet 1 of
  `#11-event-handler-attribute-edge-cases` deletes both.
- `CompileOptions::installs_legacy_semantics` (NEW), under the feature. Its only caller is the constructor of `Lowering`.
- For tests, under `cfg(test)`: `CompileOptions::not_installed` (NEW) in every row and `CompileOptions::installed` (NEW)
  under the feature. There is no `Default`.

**The tracked check** of the umbrella (D-3) is this visibility. Every build of the crate checks it, and the
`feature-profiles` job does so in all three rows. No script is needed. What it does not see is a second maker written
into one of the two files themselves.

**Signatures.** The options are the last argument of `compile`, `compile_script` and `compile_function_expression`, and
no form without them stays. The first two are `pub` today and become `pub(crate)`, because a public function cannot take
a crate-private type and nobody outside uses them. Verified 2026-12-27 via `git grep -n 'elidex_js::' -- crates`,
without the crate itself: the paths used are `ElidexJsEngine`, `vm::Vm`, `vm::consumer_dispatcher`, `vm::host_data`,
`vm::sw_thread`, `vm::test_helpers` and `vm::value`. The shell reaches the compiler through `ElidexJsEngine` and
`Vm::eval`, the benches through `Vm::eval`, and the wasm runtime not at all. So "what does a caller without a VM pass"
arises only in this crate's tests.

**Callers**, verified 2026-12-27 via `git grep -n -P 'compile_script\(|compile_function_expression\('` and
`git grep -n -P '\bcompile\('` under `src/`:

| Caller | Passes |
|---|---|
| `VmInner::eval` (`vm/interpreter.rs`) | `self.compile_options()` |
| `native_import_scripts` (`vm/host/worker_scope.rs`) | `ctx.vm.compile_options()` |
| `lazy_compile_handler` (`vm/host/event_handler_attrs.rs`) | the gate |
| `compile_script` and `compile_function_expression`, through `compile_script_if` | their argument |
| 36 calls of `compile_script` and 9 of `compile` in tests | `CompileOptions::not_installed()`: what these tests pin today |

The umbrella's 33 test calls were counted at an earlier base. `Vm::run_script` stays public; it takes a `CompiledScript`,
and after this PR only this crate can compile one.

### §4.2 `Lowering`

`compiler/legacy.rs` (NEW). `Lowering` is `Copy` and holds one fact, `installed: bool`, under the feature; without the
feature it has no field and no size. `compile` builds it from the options after scope analysis, before the first
instruction.

- **Held by** `FunctionCompiler`, in a field `lowering` (NEW) that `FunctionCompiler::new` takes as its fourth argument,
  so a function cannot be built without one. `new` becomes `pub(super)`, because the type is private to the compiler.
- **Nested functions** take the parent's. `compile_nested_function` and `compile_arrow_function` already get the parent
  (`_parent_fc`, unused today). `compile_static_block` and `compile_field_initializer` do not; each gets the `Lowering`
  from its caller, which has the parent. These four and `compile` hold the 5 production calls of `FunctionCompiler::new`;
  19 more are in tests and get a test-only `Lowering` that declines (verified
  2026-12-27 via `git grep -n 'FunctionCompiler::new('`).
- **The method of this slice**:

```rust
#[must_use]
#[derive(PartialEq, Eq)]
pub(super) enum Lowered {
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    Emitted,
    Declined,
}

/// `[reference value -- value]`: the write of a plain `=` to a global name in code that is not strict.
pub(super) fn store_global_name(
    self, fc: &mut FunctionCompiler, analysis: &ScopeAnalysis, name: u32, ic: u32, form: WriteForm,
) -> Lowered
```

- **When it emits**: `installed`, and `form` is `WriteForm::PlainAssignment`, and
  `analysis.scopes[fc.current_scope_idx].is_strict` is false. These are the three conditions of the umbrella's D-1 in one
  expression.
- **The seam** (`compile_store_via`) allocates the cache slot and adds the source position as today, then asks. On
  `Lowered::Declined` it emits `Op::SetGlobalRef`. So a switched site differs from main in one byte.
- **Rows without the feature**: a second `impl` block. Its constructor takes the options and its method answers `Declined`,
  both with underscored arguments, the method with one `allow(clippy::unused_self)`. `Emitted` does not exist there, so no variant is dead. The seam compares with `Declined`
  and compiles in every row.

Rejected: a method that returns the instruction for core to emit. Core would then emit a legacy instruction, which D-1
gives to `Lowering` alone.

`compiler/function.rs` has 958 lines (`wc -l`, 2026-12-27). It gets the field and the argument, about ten lines, and
stays under 1000.

### §4.3 The strictness of the site

At each place where strict code is compiled into or inside a function that is not strict, the scope current at the seam
is the strict one:

| Place | Compiled by | `current_scope_idx` at the store | Strict because |
|---|---|---|---|
| Class heritage, `class A extends (x = B) {}` | the enclosing function | the scope of the class (`in_scope` in `compile_class`) | the visitor makes the class scope strict |
| Computed key of a method or a field, `[x = 1]() {}` | the enclosing function | the scope of the class | the same |
| Field initializer | a function of its own (`compile_field_initializer`) | its root, or an inner scope | the root is inside the class scope |
| Static block | a function of its own (`compile_static_block`) | its root, or an inner scope | the same |
| Parameter default | the function itself (`compile_param_prologue`) | the function's root scope | the root has the function's strictness. A directive beside a default is an early error, so the function is strict only by what surrounds it |
| Arrow with a directive in its block body | a function of its own | its root, or an inner scope | `function_strictness` |

In the first two rows the header of the disassembly shows the enclosing function without `, strict`, although the site
is strict. No code and no test takes the strictness of a site from `FunctionCompiler::is_strict`,
`CompiledFunction::is_strict` or that header. The tests of this table read the instruction at the site.

### §4.4 The plain `=` at the seam

| Option | Lens |
|---|---|
| **A** A field of `StoreVia::Reference`, of a type `WriteForm` (NEW) with `PlainAssignment` and `Other` | The fact sits where the seam reads it, and only a held reference has it. When row 6 deletes the type, the compiler names each use. **Chosen.** |
| B A new variant of `Store` | `Store` answers which binding operation it is; each `match` on it would treat two variants alike. Rejected. |
| C An argument of `AssignRef::store` and `compile_store_via` | Every emitter passes a fact that only one has. Rejected. |

`emit_reference_for_store` sets `WriteForm::Other`. `compile_assignment`, for `AssignOp::Assign`, calls
`AssignRef::plain_assignment` (NEW) on the place before `store`; it changes the field of a held reference
and nothing else. So one place in the compiler says `PlainAssignment`.

| Emitter of the seam | Form |
|---|---|
| `compile_assignment`, `=` | `PlainAssignment` |
| `compile_assignment`, compound; `emit_logical_assign_tail` | `Other` |
| `var` initializer (`compiler/stmt.rs`) | `Other` |
| target in a pattern (`HeldTarget`, `compiler/stmt_destructure.rs`), also when the pattern is the left side of a `=` | `Other` |

`#11-vm-legacy-global-name-other-stores` deletes `WriteForm`, the field, `plain_assignment` and the test in `Lowering`.

Forms that need a look:

- `(x) = 1`: `compile_assign_ref` peels the parentheses, so it is the same store.
- `a = b = 1`: the inner `=` is an expression of its own. Both are plain; the outer one stores the right side's value.
- `x = function () {}`: the store is plain. The function gets no name from `x`: §13.15.2 step 1.c.ii is not done on main,
  in strict code either (slot in §6).
- `x = yield v`, `x = await v`: the reference lies on the operand stack, which a suspended frame keeps. Unchanged.
- `[y = (x = 1)] = []`: the inner `=` goes through `compile_assignment` and is plain. The element's own default
  (`y = …`) does not, and is `Other`.
- `for (x = 0; …; x = x + 1)`: both parts are expressions, so both are plain.

### §4.5 `Op::LegacySetGlobalRef`

- **Position**: after `Op::ToNumeric` (151), under the `cfg` of the feature, so its byte is 152. Operands and stack
  effect are those of `Op::SetGlobalRef`: name constant, cache slot, `[reference value -- value]`.
- **`Op::from_byte`**: the bound becomes `Self::LAST` (NEW), a private constant: `LegacySetGlobalRef` under the feature
  and `Self::LAST_CORE` (NEW, `ToNumeric`, named in every row) without it. A compile-time assertion under the feature puts
  the byte of `LegacySetGlobalRef` at `LAST_CORE` + 1. There is no gap, so the argument of the safety comment holds.
- **`operand_size`**: 8. **`reads_this_environment`**: `No`. Both matches are exhaustive, so a missing arm does not
  compile.
- **Everything else that looks at `Op`**, verified 2026-12-27 via
  `git grep -n -P 'match (self|op)\b|operand_size|from_byte'` under `bytecode/`, `compiler/` and `vm/`:

| Place | Effect |
|---|---|
| dispatch loop (`vm/dispatch.rs`) | exhaustive, no wildcard: one new arm |
| disassembler (`bytecode/disasm.rs`) | chooses by operand size and prints name, constant and slot as for `SetGlobalRef`. No change |
| `FunctionCompiler::push_op` | asks `reads_this_environment`. No change |
| jump patching, `Op::Wide`, exception regions | choose by jump instructions. No change |
| verifier, table of stack effects | do not exist |
| garbage collector | walks `ic_slots` of each function, not instructions (`invalidate_ics`, `vm/gc/sweep.rs`). No change |
| test walkers (`from_byte` with `operand_size`) | follow; `roundtrip` in `opcode.rs` loops to `Self::LAST` |

- **Cache slot**: the kind of `Op::SetGlobalRef` (`PropertyIC`, one slot). No code lists cache sites by instruction; two
  comments do (§4.11).
- **The number table** (`bytecode/opcode_numbers.rs`): `CORE` is untouched. The test
  `no_core_instruction_follows_the_table` expects no instruction above it, which is false in `browser` after this PR. It
  becomes `only_legacy_instructions_follow_the_table` (NEW): the bytes after `CORE` are the rows of `LEGACY` (NEW; one
  row under the feature, empty without it), in order, and no byte after them decodes. That is also the umbrella's test
  that a legacy instruction has a larger byte than the last core one.

### §4.6 `vm/legacy/`

`vm/legacy/mod.rs` (NEW) says what may live there and declares `vm/legacy/global_store.rs` (NEW). `vm/mod.rs` declares
the module under the feature.

Two pieces of core are taken out of their functions first, so that the body copies neither. Both are moves without a new
branch, and both are `pub(super)`:

- `VmInner::write_cached_global` (NEW, `vm/dispatch_ic.rs`): the fast path of `ic_set_global_ref`; it answers whether it
  wrote.
- `VmInner::cache_own_global_data` (NEW, `vm/global_env.rs`): "if the property found is an own data property, record its
  place", from the `Object` arm of `set_global_binding`.

The body is `VmInner::legacy_set_global_ref` (NEW): it takes the function id and the `GlobalStore` of §4.7 and returns
`Result<(), VmError>`. It asks `write_cached_global` first. If that did not write, it takes the name and goes by the
reference:

| Reference | State after the right side | Step | Result | Core function |
|---|---|---|---|---|
| Declarative | initialized, mutable | §9.1.1.1.5 step 4 | written | `write_cached_global` |
| Declarative | uninitialized | step 3 | ReferenceError | `set_declarative_value` |
| Declarative | `const` | steps 2, 5 | TypeError | `set_declarative_value` |
| Object | the declarative record has the name now | §9.1.1.4.5 step 2 | as the three rows above | `set_declarative_value` |
| Object | own, writable data | §9.1.1.2.5 step 4 | written; the place is recorded | `cache_own_global_data`, `set_named` |
| Object | own, data, not writable | §10.1.9.2 step 2.a | silent | `set_named` |
| Object | own or inherited accessor with a setter | §10.1.9.2 step 6 | the setter runs once; its throw goes on | `set_named` |
| Object | own or inherited accessor without a setter | §10.1.9.2 step 5 | silent | `set_named` |
| Object | inherited, writable data | §10.1.9.2 step 2.d | own property made | `set_named` |
| Object | inherited data, not writable | §10.1.9.2 step 2.a | silent | `set_named` |
| Object | gone | §9.1.1.2.5 steps 3, 4 | made again | `set_named` |
| Object | gone, global object not extensible | §9.1.1.2.5 step 4 | silent | `set_named` |
| Unresolvable | any: absent, data, accessor, a new `let` | §6.2.5.6 steps 2.b–2.d | Set on the global object, by the rows for own, inherited and gone. The declarative record is not asked | `set_named` |

- `set_named` with `THROW` false is one call at the end for all rows that reach it. The second HasProperty (§9.1.1.2.5
  step 2) is `locate_in_object_record`, and its answer serves only the cache.
- **Visibility**: `locate_in_object_record` and `set_declarative_value` go from private to `pub(super)`. `set_named` and
  `GlobalReference` are visible already. `ic_global_data` stays private, behind `write_cached_global`.
- **Garbage collection**: reference and value stay on the operand stack, a root, until the setter has returned. The
  global object is a root. The body holds no other object. No proxy can be called: the VM has no Proxy objects.
- **What the expression leaves**: the right side's value, also after a silent refusal and after a setter that returned
  something else (§13.15.2 step 1.f).
- **The cache**: recorded before the write, as in core, and only for an own data property. That includes one that is not
  writable, also as in core. The hit path asks for a writable one at every hit (`writable_data_at`), so a refused write
  takes the slow path each time. An absent, inherited or accessor property is not recorded. A name that this write makes
  is recorded by the next run of the site.
- **Why a hit is right** (I3×I4): the argument in the comment of `ic_set_global_ref` does not depend on strictness. A new
  lexical name takes the layout number away, and no write records the property after that. On a hit the property is own,
  data and writable, and there both modes write it.

### §4.7 `vm/dispatch.rs`

1041 lines (`wc -l`, 2026-12-27). `#11-d17b-dispatch-expr-file-growth` asks that the file does not grow. The arm that
moves is the one that gets a twin, `Op::SetGlobalRef` (18 lines). Its stack handling goes to `vm/dispatch_helpers.rs`
(354 lines) in a commit without a change of behaviour:

- `GlobalStore` (NEW): name index, cache slot, reference, value.
- `VmInner::read_global_store` (NEW): reads both operands, looks at the value, and reads the reference under it. Its error
  is a broken invariant and leaves the loop by `?`, as today.
- `VmInner::set_global_ref` (NEW): `ic_set_global_ref`, then the value replaces the two slots.

The arm is then six lines, and the arm of the legacy instruction has the same shape plus its `cfg`:

```rust
Op::SetGlobalRef => {
    let store = self.read_global_store()?;
    if let Err(e) = self.set_global_ref(func_id, store) {
        self.throw_error(e, entry_frame_depth)?;
    }
}
```

Expected: 1041 − 13 + 7 = 1035 (one import goes too). The helpers are `#[inline]`; §5.4 measures the strict loops over
the move as well.

### §4.8 Fixtures

| Option | Lens |
|---|---|
| **A** `strict.txt` and `non_strict.txt` as they are, plus a file with only the entries that "installed" changes | The diff shows the switched sites and nothing else; an entry that changes without being listed fails. **Chosen.** |
| B A second whole copy of `non_strict.txt` (6781 lines) | The reader compares two files to see what the PR switches. Rejected. |
| C Compare after replacing the legacy instruction by the core one | Pins no site: one that is switched by mistake passes. Rejected alone; used beside A. |

| Test | Options | Expected | Rows |
|---|---|---|---|
| `strict_bytecode_is_as_pinned` | not installed | `strict.txt` | all |
| `strict_bytecode_does_not_depend_on_the_options` (NEW) | installed | `strict.txt` | `browser` |
| `non_strict_bytecode_is_as_pinned` | not installed | `non_strict.txt` | all |
| `legacy_semantics_changes_the_pinned_sites_only` (NEW) | installed | each entry equals `non_strict.txt`, or it is in `non_strict_legacy.txt` (NEW) and equals that. A changed entry has the same number of bytes, and they differ only as 20 → 152 | `browser` |

`ELIDEX_RENEW_BYTECODE_PINS=1` writes the third file too, under the feature. This program never renews an entry of
`strict.txt`; the commit that adds sources adds entries and changes none.

**Sources added before the change**, in a commit of their own (the lists of `compiler/bytecode_pins/sources.rs`, read
2026-12-27, have none of them):

| Name | Source |
|---|---|
| `assign-paren` | `(x) = 1;` |
| `assign-function` | `x = function () {};` |
| `pattern-default-assign` | `[y = (x = 1)] = [];` |
| `param-default-assign` | `function f(a = (x = 1)) {}` |
| `class-in-function` | `function f() { class A extends (x = B) { [x = 1]() {} [x = 2] = (x = 3); static { x = 4; } } x = 5; }` |
| `nested/strict-arrow` | `() => { "use strict"; x = 1; }; x = 2;` |
| `nested/param-default` | `function f() { "use strict"; function g(a = (x = 1)) {} } x = 2;` |

In `class-in-function` only the last store may change under "installed"; in the two `nested/` sources only `x = 2`.

### §4.9 The realm and its entries

| Entry | Path to the compiler | Options | Test |
|---|---|---|---|
| Page script, inline or external | shell pipeline → `ElidexJsEngine::eval` → `Vm::eval`; both arrive as text in one loop | the realm's | shell test (§5.3) |
| Script of a frame | the frame's own pipeline, the same path | the realm's | the row above |
| `importScripts`, dedicated and service worker | `native_import_scripts` | the realm's | pair 10 |
| First script of a dedicated worker | `Vm::eval` in `vm/worker_thread.rs`; the mode is the spawning VM's | the realm's | pair 10, also with a `BrowserCore` parent |
| First script of a service worker | `Vm::eval` in `run_service_worker`; `sw_thread_main` passes `EngineMode::BrowserCompat` | the realm's | pair 10, also with `BrowserCore` through `run_service_worker` |
| Shared worker | does not exist: only client types name it (verified 2026-12-27 via `git grep -n -w SharedWorker -- crates`) | — | — |
| `eval_script` in the shell, `Vm::eval` in tests | `Vm::eval` | the realm's | every pair |
| Handler attribute, and functions inside it | `lazy_compile_handler` | the gate | pair 11 |
| `javascript:` URL | blocked (`BLOCKED_NAV_SCHEMES`, `crates/shell/elidex-shell/src/app/navigation.rs`) | — | — |
| `eval`, `Function`, a string timer, a module | umbrella D-3, "Entries that do not exist" | — | — |

No entry was found that the umbrella's list misses.

### §4.10 What changes for a page

Under `EngineMode::BrowserCompat` with the feature, for a plain `=` to a global name in code that is not strict and not
in a handler attribute:

| Case | Main | After |
|---|---|---|
| Nothing binds the name | ReferenceError; the script stops | a property of the global object: writable, enumerable, configurable |
| Nothing bound it, and the right side makes a data property | ReferenceError | written |
| Nothing bound it, and the right side makes an accessor / a read-only property | ReferenceError | the setter runs / silent |
| Nothing bound it, and the right side brings a `let` | ReferenceError | the global object gets a property; the `let` keeps its value |
| The right side deletes the property | ReferenceError | the property is made again |
| Read-only property (`undefined = 1`), own or inherited | TypeError | silent |
| Accessor without a setter | TypeError | silent |
| New name, global object not extensible | ReferenceError | silent |
| Writable property; property with a setter; a setter that throws | written; runs; propagates | the same |
| `let` / uninitialized / `const` | written / ReferenceError / TypeError | the same |

The accessors of a Window's global object without a setter are then `window`, `document`, `top`, `closed`, `frameElement`,
`localStorage` and `sessionStorage`. Each is `readonly` in the HTML IDL without `[Replaceable]`, so a non-strict write to
it is silent by the specification too. L checks each of the seven names.

**Names that the specification binds and the VM lacks.** The VM sees a name that nothing binds, so the first row applies
and a plain property appears. The defect is the missing member, not the write: `self.onerror = f` does the same on main,
and no realm can tell such a name from any other. For a `[Replaceable]` attribute the property is even the right result.
What stays wrong is an attribute with a setter of its own: a handler is stored and never called, `status` does not turn
its value into a string. A `readonly` attribute takes the value where the specification ignores it.

The assignable ones, from every IDL file of webref (357 specifications), asked with `in` in a VM of each kind on
2026-12-27 at `7ad6db726`:

| Realm | Missing, with a setter of its own | Owner |
|---|---|---|
| Window | 28 of `GlobalEventHandlers` (`oncommand`, `oncopy`, `oncut`, `onpaste`, four `onwebkit…`, the animation, touch, selection, overscroll and snap handlers, `onpointerrawupdate`, `onbeforexrselect`, `onfencedtreeclick`, `oninstallresult`) and 3 of `WindowEventHandlers` (`ongamepadconnected`, `ongamepaddisconnected`, `onportalactivate`) | `#11-event-handler-attrs-mixin-coverage` |
| Window | `status` | `#11-window-html-attributes-missing` |
| Window | `onorientationchange`, `ondeviceorientation`, `ondeviceorientationabsolute`, `ondevicemotion`, `onappinstalled`, `onbeforeinstallprompt`, `browser` | the feature itself, which elidex does not have |
| Service worker | `onrejectionhandled`, `onunhandledrejection`, `onerror`, `onlanguagechange`, `onoffline`, `ononline`, `onmessageerror` | `#11-sw-rejection-handler-attributes` |
| Service worker | the handlers of push, notifications, sync, periodic sync, background fetch, cookie store, content index and payments; `browser` | the feature itself |
| Dedicated worker | `onrtctransform` | the feature itself |

| Realm | Missing and `[Replaceable]`: the result is right |
|---|---|
| Window | `origin`, `navigation`, `locationbar`, `menubar`, `personalbar`, `scrollbars`, `statusbar`, `toolbar`, `clientInformation`, `external`, `event`, `screenX`, `screenLeft`, `screenY`, `screenTop`, `outerWidth`, `outerHeight`, `viewport`, `scheduler` |
| Workers | `origin`, `scheduler` |

Without the error, a `catch` around the assignment does not run and nothing is reported on the Window.

**What stays as on main** in the same code: `x += 1`, `x ||= 1`, `x++`, `var x = 1`, `for (x of …)`, `[x] = …` and
`o.p = 1`. Where non-strict code should go on silently or make a property, they still throw. That is honest because the
failure is loud: the script stops with the error it gives today, and no value is wrong. Each has a slot (§6). No text
says that non-strict scripts are supported (R-6).

### §4.11 Texts that become false

Found 2026-12-27 by searching `crates/script`, `docs/architecture` and `docs/design` for `No Annex B`, `strict mode`,
`all code`, `always strict`, `SetGlobalRef` and `LegacySemantics`:

| Text | Change |
|---|---|
| `lib.rs`: title, "strict mode baseline", "Design Policy: No Annex B" | the parser takes strict syntax; `with`, octal literals and functions in blocks belong to LegacySemantics, the rest of the list to AnnexB; the lowering of LegacySemantics is in `compiler/legacy.rs` and its instruction bodies are in `vm/legacy/` |
| `lexer/mod.rs`, `parser/mod.rs`: "Always strict mode. No Annex B (see crate-level docs)" | "strict-mode syntax only", since the heading it points to changes |
| `Cargo.toml`: `description`; the comment on `compat-webapi` | an engine, not only a parser; the feature also builds LegacySemantics |
| `bytecode/opcode.rs`: `ResolveGlobal` ("for `SetGlobalRef` only"); `SetGlobalRef` | both consumers; `SetGlobalRef` is PutValue with [[Strict]] true |
| `vm/global_env.rs`, `DeclarativeBinding::set_mutable`: "in strict code, where step 5 always throws" | in both kinds of code: a `const` is a strict binding, so step 2 makes step 5 throw |
| `vm/ic.rs` (`PropertyIC`), `bytecode/compiled.rs` (`ic_slots`): lists of instructions | add the new one |
| `compiler/bytecode_pins/mod.rs`: two files; renewal | three files and the options |
| `compiler/mod.rs`, `compiler/expr_assign.rs` (`StoreVia`, `compile_store_via`) | the argument; who is asked |
| `vm/host/event_handler_attrs.rs`: `lazy_compile_handler` | the gate and what removes it |
| `docs/architecture/script.md`, elidex-js | one line: where LegacySemantics lives |

These stay true and are left: "Core runs all code with the strict instructions" (`vm/dispatch_objects.rs` at `delete`,
`scope/visitor.rs` at a function's own name, and tests of property writes), because it speaks of core and of stores that
this PR does not switch; "(strict code)" in the comment of `set_global_binding`; "elidex is always strict" in the parser
and `token.rs`, which speak of syntax. Chapter 14 of the design docs describes this form already.

`vm/mod.rs` (2795 lines, `wc -l`, 2026-12-27) gets two module declarations and one re-export, and nothing else. No split goes
with them: declarations move no seam of that file, and no field is added, so `#11-vm-inner-substruct-decomposition` is
not triggered (umbrella §6).

## §5. Tests

### §5.1 The pairs

New file `vm/tests/tests_legacy_global_assignment.rs` (NEW), "L" below. "Main" is the base, without a directive. Each
**red** row fails on the base with the error named.

| # | Source, in non-strict code | Main | After | File |
|---|---|---|---|---|
| 1 | `x = 1`; its value; the attributes of `x` | **red**, ReferenceError | 1; writable, enumerable, configurable | L |
| 2 | a setter; one that throws; one that returns another value | passes | runs once; propagates; the value is the right side's | L |
| 3 | top-level `let`, `const`, uninitialized | passes | written, TypeError, ReferenceError | L |
| 4a | found in the object record; `importScripts` on the right adds a `let`; at the first run, and after runs that filled the cache | passes | one evaluation; the `let` is written, the property keeps its value | L |
| 4b | unresolvable; `importScripts` on the right adds a `let`; then a second run | **red**, ReferenceError | the property is made, the `let` keeps its value; the second run writes the `let` | L |
| 5 | `x = (delete globalThis.x, 2)` | **red**, ReferenceError | own property 2 | L |
| 6 | unresolvable; the right side defines a setter / a read-only property | **red**, ReferenceError | runs / silent | L |
| 7 | `undefined = 1`; accessor without setter, own and inherited; the seven names of §4.10; new name after `Object.preventExtensions(globalThis)` in a VM without a page | **red**, TypeError or ReferenceError | silent; the value is the right side's | L |
| 8a | one site run three times on a new name; then after a change of layout, a redefinition as accessor and as read-only, and a deletion | **red** at the first run | each step gives the slow path's result | L |
| 8b | a reader in another function that failed before; a reader that cached the inherited name | the first is **red**, ReferenceError; the second passes | both see the new value | L |
| 9 | isolations, §5.2 | passes | as main | L |
| 10 on | a non-strict function; `importScripts`; first script of a worker, of a service worker | **red**, ReferenceError | property made | L, the worker rows too (`tests_worker.rs` has 959 lines); `tests_service_worker.rs` |
| 10 off | each place of §4.3 inside a non-strict function | passes | ReferenceError | L |
| 11 | handler from the parser, `setAttribute`, `innerHTML`, a clone; a function inside a handler; a Window handler on `<body>` | passes | ReferenceError reported; no property on the Window | `tests_event_handler_legacy_gate.rs` (NEW) |

Further checks in L: `(x) = 1`, `a = b = 1`, `x = yield`, `x = await`; and `x += 1`, `x ||= 1`, `x++`, `for (x of [1])`,
`[x] = [1]` and `var undefined = 1` keep main's errors.

**Mutations that must turn a test red**, each run once and listed in the PR body:

| Mutation | Red |
|---|---|
| `Lowering` reads `fc.is_strict` instead of the scope | 10 off (heritage, computed keys) |
| `Lowering` ignores the options | 9, 11 |
| the gate passes the realm's options | 11 |
| `plain_assignment` is called for compound forms too | `legacy_semantics_changes_the_pinned_sites_only` |
| `set_named` with `THROW` true | 7 |
| the declarative record is not asked for an `Object` reference | 4a |
| the declarative record is asked for an unresolvable reference | 4b |

**Twins.** The umbrella's §6 lists the tests whose strict result a non-strict script does not share. Each gets a twin
without the directive beside it, under the feature: two in `tests_core_eval.rs`, five in `tests_global_reference.rs`,
six in `tests_global_write_cache.rs`, three in `tests_global_object_record.rs`, and one in `tests_object_complement.rs`.
`tests_object_complement.rs` has 973 lines (`wc -l`, 2026-12-27); its twin is one short test, and the file stays under
1000. A test outside that list whose result changes is reported in the PR body with the reason.

### §5.2 Isolation, by build row

One source, `x = 1` to a name that nothing binds, is a ReferenceError in each case:

| Case | Row | Who runs it |
|---|---|---|
| directive, `EngineMode::BrowserCompat` | `browser` | CI |
| no directive, `EngineMode::BrowserCore` and `EngineMode::App` | `browser` | CI |
| no directive, `Vm::new()` | `app` | by hand: `cargo test -p elidex-js --features engine` |
| no directive, `Vm::new()` | `default` | by hand: `cargo test -p elidex-js` |

The last two are one test function whose expectation depends on the feature. The implementer runs both rows on the final
head, with the fixtures and the number table in them, and gives the counts in the PR body. CI runs clippy and rustdoc for
these rows (`feature-profiles`) and no test.

### §5.3 The acceptance page

- **In CI**: `crates/shell/elidex-shell/src/tests/undeclared_assignment.rs` (NEW), the page of
  `undeclared-assignment-stops-script.html`: an undeclared assignment of an object, then a timer that calls its function,
  which sets a class. It uses `build_pipeline_interactive`, `drain_timers` and `re_render`. It reads the class and the
  text in the DOM, and compares the display list with that of the page written with the class, without the class, and with
  the class and no text. A second test has `var` and passes on main too. The delay is 0, so the test does not wait.
- **Before the merge**: the pipeline test above, red on main and green at the head. **After the landing**: the two pages
  are looked at by eye in the next run of the virtual machine with a new elidex build (receiver: PM). No window is opened
  on this machine.

### §5.4 Speed

The implementer measures; the bounds are the umbrella's §7. Each figure is retired instructions from `/usr/bin/time -l`,
release build with both features, median of three runs, the builds alternating, with `rustc --version` in the same log.
The runner is the lane's file runner (a small program that gives a file to `Vm::eval`), kept outside the tree and built
from the same source at each revision.

| Loop | Source |
|---|---|
| S1 | the lane's strict loops, each with a directive in front. Without one, a loop that writes a global by plain `=` would measure the new instruction |
| S2 | `'use strict'; globalThis.g = 0; for (let i = 0; i < 5e7; i++) g = i;` |
| N2 | S2 without the directive |
| R1 | a generated file of 10 000 statements `n0 = 0; n1 = 1; …`, each a new name |
| R2 | R1 with a call after each statement of a function that reads ten other global names |

Order:

1. (a) Two builds of main against each other on S1 and S2: the noise.
2. (b) Main against main plus one instruction that is never emitted, on S1 and S2. Bound 1.02. Above it the body of the
   arm goes out of line and (b) is measured again; still above, the PM decides.
   Result: 1.023 on S2 and 1.027 on the S1 loop that writes a global, and the same with the body out of line. The decision
   rests on step 3, which measures the change itself: S1 0.976 to 1.001, S2 0.980.
3. The change against main on S1 and S2: bound 1.02. This includes the move of §4.7. Above it, commit 2 alone is measured
   against main, which tells the move from the instruction; the part that is above goes out of line or back, and the step
   is repeated. Still above, the PM decides.
4. N2 against S2 in the binary of the change: bound 1.02, readable only if (a) is not above it.
5. R1 and R2 against the same files with `globalThis.n0 = 0` and so on: reported, not bounded.

### §5.5 Commits

One PR. The options without a reader, or the instruction without the options, would be dead code on main.

| # | Commit | Behaviour |
|---|---|---|
| 1 | Sources for the seam; their entries in both fixtures | none |
| 2 | `Op::SetGlobalRef` out of `vm/dispatch.rs`; `write_cached_global` and `cache_own_global_data` taken out | none; fixtures equal |
| 3 | `CompileOptions` through every caller; the gate; `compile` and `compile_script` crate-private | none; fixtures equal |
| 4 | The tests of §5.1 to §5.3. The message lists each red one with its failure | none; the branch is red here |
| 5 | `Lowering`, `WriteForm`, the instruction, `vm/legacy/`, the third fixture, the number test | rows 4 and 5 |
| 6 | Texts of §4.11 | none |

In commit 3 nothing reads the field yet, so it carries `allow(dead_code)`, which commit 5 removes.
`CompileOptions::installed` comes with its first users, in commit 4, and `installs_legacy_semantics` with `Lowering`, its
only caller, in commit 5. Before the push: the
checks of CLAUDE.md "Push 前" for `elidex-js` and `elidex-shell`, and `wc -l` of `vm/dispatch.rs` and
`compiler/function.rs` in the PR body.

## §6. Not in this PR

| What | Slot |
|---|---|
| Compound, logical, update, `var`, `for` head and pattern stores to a global name (row 6) | `#11-vm-legacy-global-name-other-stores` |
| A refused write through a property reference (row 7) | `#11-vm-legacy-sloppy-refused-write` |
| The scope chain of handler attributes, and with it the gate | `#11-event-handler-attribute-edge-cases`, facet 1 |
| A function on the right side gets the name of the target | `#11-vm-named-evaluation-and-method-names` |
| The other arms of `vm/dispatch.rs` | `#11-d17b-dispatch-expr-file-growth` |
| Attributes of a global that the VM lacks (§4.10) | the owners named there |
| Every other row of the umbrella's §5 | its slot there |

## §7. Not verified

- Nothing was compiled or run. The signatures, the lints named in §4.1 and §4.2, the line counts after the change and the
  byte 152 are predictions; the number table, the clippy rows and `wc -l` show them.
- The column "Main" of §5.1 and §4.10 is read from the code. The run of commit 4 shows it.
- Whether the umbrella's list of tests to twin is complete, and whether a test of another crate has a script with an
  undeclared assignment that expects an error. The workspace run of CI shows it.
- What the move of §4.7 costs strict code; §5.4 step 3 shows it.
- Section numbers, titles and steps were looked up on 2026-12-27 with `.claude/tools/webref` (`heading`, `body`).
