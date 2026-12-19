# C1 — World binding and bind-time refusal; delete `bind_epoch`

Per-PR plan of child **C1** of `docs/plans/2026-12-vm-unbind-held-object-state.md` ("the umbrella"; `U§n` below).
Slot `#11-unbind-clears-held-object-state`, Owner VM P4. Rev 1, 2026-12-19, code read at `d0305ccf`.
Status: draft for `/elidex-plan-review`; no code before it passes. Edge-dense by U§2, so this plan is mandatory.
Lands after **PR-0a** (PM Q3).

**Settled, not reopened here**: W2′ and the six conditions of ruling 12-13 r2 (PM 1858; U§3, "condition n" below);
D5 (the one-World rule goes into `HostDriver`); Q24 as answered by PM 1894 (§7).

Path shorthand: `vm/` = `crates/script/elidex-js/src/vm/`. Evidence labels: **[read]** in code at this tree;
**[grep]** command given; **[predicted]** needs cargo, **not yet run** (commands in §8).

## §0. Scope

**In**: `WorldBinding` / `claim_binding`; the binding's field; the bind entries; the `HostDriver` `# Panics` text; StaticRange
validity without `bind_epoch`; the 8 tests that bind a second World; a trip-wire; the comments C1 makes false; the
repo-file landing edits of U§7 L-1, L-4, L-5.

**Out**: every row-retention change (C2, C3, C4); any unbound outcome (U§1 I-unbound: C1 changes none); L3's removal
of the non-IDL `isValid()`; the bracket guard of `teardown_document` (PR-0a); anything in `release_document_state`
(NEW, PR-0a) — C1 adds nothing to it.

**Observable change**: one. `StaticRange.prototype.isValid()` (a VM-defined exposure of DOM §5.5 *valid*) stops turning
`false` merely because a shell bracket ended. Everything else page content can do is unchanged, since no production
path binds a second World (U§3 reachability block).

### Lens

| Principle | Which way it decides |
|---|---|
| ECS-native first | Entity bits have meaning only inside one World, so the World is the grain of the check; document, epoch and address are not. Against `bind_epoch` |
| Side-store → component rule | The binding is a fact about the holder (a per-VM handle to a World), not a per-entity fact: no component. The token is a fact about the World: a field of `EcsDom`, not a side table |
| Layering mandate | *valid* (§5.5) is a DOM algorithm → `elidex-dom-api`; brand check, unbound gate → `vm/host/` |
| Security by structure | Panic inside `claim_binding` over a `Result` the caller could ignore; a parameter of `HostData::bind` over "remember to claim first" |
| One issue, one way | One claim site (`HostData::bind`) over one per entry; `bind_epoch` deleted, not kept beside the binding |
| Phase design | The check is an early form of B1's invariant; B1 deletes it (L-1) |

## §1. Mechanism

### 1.1 Types (`elidex-ecs`) **[principle: Security by structure]**

New module `world_binding` (NEW file `world_binding.rs` in the crate's `dom` module directory; `dom/mod.rs` is at 949 lines and gets only
the `mod` line, one field and its initializer). `WorldBinding` is re-exported from the crate root.

```rust
/// Identity of one World. Private to elidex-ecs; no accessor leaves the crate.
#[derive(PartialEq, Eq)]
pub(super) struct WorldToken(NonZeroU64);
impl WorldToken { pub(super) fn mint() -> Self { /* process-wide AtomicU64, fetch_add(1, Relaxed) */ } }

/// The World a holder of entity handles belongs to. VM-defined: no spec defines Worlds.
#[must_use]
pub struct WorldBinding(Option<WorldToken>);
impl WorldBinding { pub const fn unbound() -> Self { Self(None) } }

impl EcsDom {                       // private field: world_token: WorldToken, set in EcsDom::new()
    /// # Panics — in release builds too, if `binding` already belongs to another World.
    #[track_caller]
    pub fn claim_binding(&self, binding: &mut WorldBinding);
}
```

| `binding` before | `claim_binding` does | `binding` after |
|---|---|---|
| unset | sets it to this World | this World |
| this World | nothing | unchanged |
| another World | `panic!("EcsDom::claim_binding: this binding belongs to another World")` | unchanged |

How misuse is made hard:

- **No `Result`.** The refusal is raised in `elidex-ecs`; a caller gets no accept branch to write (condition 2).
- **No getter, no `PartialEq`, no value-printing `Debug`** on `WorldBinding`: it cannot be compared, logged or copied into
  a wrapper, key or row (condition 1). `WorldToken` is not `Clone`/`Copy` either; `claim_binding` writes the one copy by hand.
- **No `Default`, `Clone`, `Copy`.** With `Default`, `mem::take(&mut binding)` would be a reset that never names the type, so
  a search for construction sites would miss it. A reset must therefore spell `WorldBinding::unbound()`, which the trip-wire
  counts (§5). This is stricter than U§3 condition 1 ("default = unset"), same intent.
- **Neutral words.** `elidex-ecs` says "the holder of the binding", never the Vm; the one-World-per-Vm rule is stated in
  `HostDriver` and `Vm::bind`. Docs label the rule **[VM-defined]** and do not cite DOM §5.5 for it.

`Relaxed` suffices: only uniqueness of the counter is used, nothing is published through it. Workers mint on their own
threads, hence an atomic. `mint` `expect`s a non-zero value, so counter exhaustion panics instead of reusing 0.

### 1.2 What World identity is made of (condition 4)

The token is a field of `EcsDom` beside the hecs `World` it names. `EcsDom` is not `Clone` and its one struct literal is in
`EcsDom::new` **[read]**, so one token ↔ one `EcsDom` value.

| What happens behind the pointer | Next bind |
|---|---|
| the `EcsDom` moves (the pipeline moves, a `Box` is moved) | accepted: the token moved with it. An address comparison would refuse this; `vm/host_data/mod.rs:84-87` already rejects one for that reason |
| `mem::swap` / `replace` of the whole `EcsDom` | refused: the pointer now leads to another token |
| `EcsDom` dropped, a new one at the same address | refused: new token |
| an entity is despawned and its index reused | accepted; not C1's case. The hecs generation differs, `contains` rejects the old handle |
| **the hecs `World` is replaced under the same `EcsDom`** | **accepted — a hole**, below |

**The hole.** `EcsDom::world_mut()` is `pub` and returns `&mut hecs::World` (`crates/core/elidex-ecs/src/dom/mod.rs:442`).
Through it, safe code can swap or assign the inner World and leave the token behind. `World::clear()` has the same effect:
in hecs 0.11.4 it empties the entity metadata, so ids **and generations** restart (`entities.rs:427-432`) and old bits can name
new entities; `spawn_at` writes a chosen generation (`:368`). None is used today (§5 check 5 = 0 lines over `crates`, all four
forms hit by its control). C1 forbids them by the trip-wire rather than by type: 1507 `world_mut()` occurrences
(`git grep -h -o -P 'world_mut\(\)' -- crates | wc -l`, verified 2026-12-19) depend on the accessor. Recommendation and
alternatives in §11 O-1; condition 4 is therefore held by type for the `EcsDom` and by wire for the inner World.

**Re-measuring on C1's diff.** U§3's swap search is repeated at the final head, over all of `crates/shell`,
`elidex-script-session`, `elidex-ecs` and `elidex-js`, and the PR body carries the output:

```
git grep -n -P 'mem::(swap|replace|take)\([^)]*\bdom\b' -- crates/shell crates/script/elidex-script-session \
  crates/core/elidex-ecs crates/script/elidex-js                # today 0; C1 adds exactly its own swap test (§8 T6)
git grep -n -P 'mem::(swap|replace|take)\(' -- crates | wc -l   # control: 86
git grep -n -P '(\.dom|\*dom)\s*=(?!=)' -- crates               # today 0
```

### 1.3 The binding's field (condition 3)

**On `Vm` itself**, not `VmInner`, not `HostData`:

```rust
pub struct Vm {
    pub(crate) inner: VmInner,
    #[cfg(feature = "engine")]
    world_binding: elidex_ecs::WorldBinding,   // private; no setter, no reset
}
```

- **Out of reach of `&mut HostData`**: `*vm.host_data().unwrap() = HostData::new()` compiles today (`vm/vm_api.rs:146`)
  and leaves this field alone.
- **Out of reach of natives too**: `NativeContext` holds `&mut VmInner` **[read]**. A field on `VmInner` would be writable
  from every native. This decides `Vm` over `VmInner`. **[principle: Security by structure]**
- It has no GC content, so nothing in `vm/gc/` sees it. The only `Vm { … }` literal is `vm/init.rs:196`.
- Borrows: `&mut self.world_binding` and `self.inner.host_data.as_deref_mut()` are disjoint fields.
- Dropped with the `Vm`: the only way to undo it.

### 1.4 Bind entries (condition 2)

Places that store a `*mut EcsDom` beyond a call, over `crates` — `git grep -n -P '\b(session_ptr|dom_ptr): \*mut' -- crates`
gives two structs (plus two test locals in `bind.rs:526-527`):

| Store | Reached from | C1 |
|---|---|---|
| `HostData` (`bind.rs:113-115`) | `Vm::bind` (`vm/vm_api.rs:204`, call `:226`); `Vm::bind_worker` (`:396`, call `:407`); the in-file test `bind.rs:535` | claims, inside `HostData::bind` |
| `elidex-wasm-runtime` `HostState` (`crates/script/elidex-wasm-runtime/src/host/state.rs:50`) | in production only an exported call that passes the bound Vm's own pointers (`vm/host/wasm/exported_func.rs:306-312`) | covered; the stored pointer is nulled when the call returns. No second claim |

Above `Vm::bind` / `Vm::bind_worker`: `ElidexJsEngine` (`crates/script/elidex-js/src/engine.rs:405`; its `with_bound` `:445` and
`teardown_document` `:425` go through it), `vm/worker_thread.rs:193`, `vm/sw_thread.rs:205`, `vm/test_helpers.rs:54`, and two
benches that build one World per new Vm. None can skip the claim.

**`HostData::bind` takes the binding and stops being public**:

```rust
pub(in crate::vm) unsafe fn bind(&mut self, binding: &mut WorldBinding, session: …, dom: …, document: Entity) {
    /* existing asserts: not bound, non-null, (debug) disjoint */
    unsafe { &*dom }.claim_binding(binding);     // the only call site
    /* pointer writes */
}
```

Both halves are needed. With the parameter, no caller can store a World reference without presenting a binding; without
`pub`, no code outside `vm` can present a throw-away one. The claim comes after the null assert, because it dereferences
`dom`, and before the writes. The `# Safety` text now on `HostData::bind` moves to `Vm::bind`, the public entry, which today only links to it
(`vm/vm_api.rs:200`).

**State after a refused bind.** `is_bound()` is false; binding, `HostData` and the second `EcsDom` are untouched (no window
entity is created, no dispatcher installed — both come after `hd.bind` in `Vm::bind`). In `with_bound` the `UnbindGuard` is built
after `self.bind` (`engine.rs:445-446`), so the unwind runs no `unbind`. The engine's `Drop` impl (`engine.rs:799`) then sees an unbound Vm and
takes its normal path. A later bind to the original World succeeds. A `Vm` with no `HostData` still returns early: no reference is
stored, so there is nothing to claim.

### 1.5 `HostDriver` contract (D5) **[VM-defined]**

`crates/script/elidex-script-session/src/engine.rs`, docs of `bind` (`:186`):

> `# Panics` — Panics, in release builds too, if this engine was bound before to a different `EcsDom` World. An engine
> belongs to the first World it is bound to, for its whole life; `teardown_document` does not change that. A new document in
> another World needs a new engine. Moving the `EcsDom` in memory between batches is fine.

`with_bound` and `teardown_document` get "`# Panics` — as `bind`". PR-0a rewrites the surrounding `teardown_document` docs
first; C1 adds its lines to that text.

## §2. Coupled invariants

Axes: **B** binding (I-world), **S** StaticRange validity, **H** host-state replacement, **R** document release (PR-0a),
**U** unbound outcomes (I-unbound), **D** dispatcher install, **G** GC-held registrations.

- **B × S** — without `bind_epoch`, entity bits in a StaticRange are trustworthy only because a second World is refused. The deletion
  must not land before the claim: same PR, later commit (§10). Test T9.
- **B × H** — host state may be replaced through `Vm::host_data()`; the binding survives. Test T3.
- **B × R** — release does not unset the binding. After a release the same World may be bound again. Tests T2, C1b.
- **B × U** — a refused bind leaves the Vm in the ordinary unbound state, so every unbound outcome applies. Test T8.
- **B × D** — the claim precedes the dispatcher install, so a refused World never gets a `MutationBridge`. Test T8.
- **B × G** — a closed Worker keeps its wrapper registration across brackets (`WrapperKind::ClosedWorker`); refusal is what keeps
  it from resolving in another World. Test T7.
- **S × U** — `isValid()` while unbound stays `false` (the unbound gate stays before the predicate). Existing behavior, pinned in T9.
- **S × R** — after release and a rebind to the same World, a held StaticRange is judged by the four conditions and liveness only.
- **S × H** — replacing `HostData` used to reset the epoch to 0 and could make a stale capture compare equal; with no epoch the case is gone.
- **Independent pairs** (checked, no shared state): S×D, S×G, H×R, H×U, H×D, H×G, R×U, R×D, R×G, U×D, U×G, D×G.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §5.5 Interface StaticRange | *valid*, condition 1 | start and end are in the same node tree | `static_range_is_valid` (NEW) in `elidex_dom_api::range` | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | *valid*, conditions 2 and 3 | each offset is between 0 and its node's length, inclusive | same function, via `node_length` | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | *valid*, condition 4 | start is before or equal to end | same function, via `compare_points` | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | constructor steps 1–2 | DocumentType / Attr container; store the boundary points | unchanged, except that no epoch is captured (`vm/host/static_range_proto.rs:234-243`) | ✗ (Attr half: `#11-dom-api-attr-entity-model-unification`) | yes |
| WHATWG DOM §5.2 Boundary points | position of a boundary point | before / equal / after; applies to two points in the same tree, so condition 1 is tested first | `compare_points`, reused | ✓ | yes |
| WHATWG DOM §4.2 Node tree | length of a node | step 2 CharacterData → data length in code units; step 3 other → number of children. Step 1 (DocumentType / Attr → 0) cannot be a StaticRange container: the constructor rejects both | `node_length`, reused | ✓ | yes |
| WHATWG DOM §1.1 Trees | root | parent null → itself, else the parent's root | `EcsDom::find_tree_root`, reused | ✓ | yes |
| WHATWG DOM §5.5 (no step: VM-defined) | — | a container was despawned → not valid | same function, `EcsDom::contains` | ✓ | no |
| WHATWG DOM §5.5 (no step: VM-defined) | — | Vm unbound → `false` | `native_static_range_is_valid`, unchanged | ✓ | no |

**Breadth**: K = 1 spec (dom), M = 9 rows. **Split decision**: ok → single PR.

Looked up with `.claude/tools/webref` on 2026-12-19: `heading dom 5.5` = Interface StaticRange, `heading dom 5.2` = Boundary points,
`heading dom 4.2` = Node tree, `dfn dom length` (for Node) → §4.2, `dfn dom root` → §1.1, `body dom staticrange-valid`.
The World refusal has no spec row on purpose: no spec defines Worlds or a bind.

### §3.1 User-input audit

Page script controls containers and offsets of a StaticRange (checked: brand, `unsigned long` conversion, then the four conditions at
read time). Page script cannot reach the refusal: every production bind passes the `EcsDom` owned by the struct that owns the
engine (U§3).

## §4. StaticRange

**What replaces `bind_epoch`: nothing in the predicate.** The epoch stood for "the World may have changed". C1 makes that
impossible, so validity is the four §5.5 conditions plus liveness. The field, the capture, the receiver tuple member and the
comparison are deleted.

**Where the predicate goes.** The four conditions are a DOM algorithm, so they leave `vm/host/`: **[principle: Layering mandate]**

```rust
// elidex_dom_api::range (NEW file static_range.rs beside boundary.rs, re-exported by range/mod.rs)
/// DOM §5.5 "valid". Engine-defined addition: a despawned container makes it not valid.
pub fn static_range_is_valid(start: (Entity, usize), end: (Entity, usize), dom: &EcsDom) -> bool
```

Order: both `contains` → same `find_tree_root` → both offsets ≤ `node_length` → `compare_points(start, end) <= 0`. It uses the
crate-private `compare_points` directly, so `build_static_range` (one caller, `static_range_proto.rs:390`) goes too. The native
keeps the brand check, the unbound gate and the marshalling.

**Comment fix in the same function.** The comment at `static_range_proto.rs:365` ff. says detached containers return `false`. Only
*unrelated* roots do; a live detached subtree with in-range offsets shares a root and is valid under §5.5. That is the case PM 1323 recorded.
The new doc says so and a unit test fixes it. The code already behaves this way **[read]**.

**Split with L3's `#11-range-interface-prototype-chain`** (facets PM 1315, PM 1323): C1 provides the engine-independent
function and the comment fix. L3 removes the non-IDL `isValid()` from JS and then tests validity through that function; its Validity facet
keeps only that removal. No edge either way: if L3 lands first, C1 moves the predicate with no JS caller and T9 is written
against the function. RC-1 also edits this file (the constructor's doctype check); the hunks differ, whoever is second rebases.

## §5. Trip-wire

New `world-binding-trip-wire.sh` (NEW) beside the six existing `*-trip-wire.sh` scripts in `.claude/tools`, plus one line in `REQUIRED_WIRES`
(`scripts/trip-wires.sh:85`). It then runs in `mise run trip-wires` and in the ungated CI job; no new mechanism.
Comment lines are stripped as `native-ctor-guard-trip-wire.sh` does.

| # | Fixes | Expression (`git grep -n -P`) and population | Expected |
|---|---|---|---|
| 1 | claim callers | `\bclaim_binding\b` over `crates`, minus `crates/core/elidex-ecs` | exactly 1 line, in `vm/host_data/engine_feature/bind.rs` |
| 2 | construction = possible reset | `\bWorldBinding\s*::` over `crates`, minus `crates/core/elidex-ecs` | exactly 2: `vm/init.rs`, and the in-file test of `bind.rs` |
| 3 | who touches the field | `\bworld_binding\b` over `crates/script` | exactly 4: `vm/mod.rs` (declaration), `vm/init.rs`, `vm/vm_api.rs` × 2 (the two binds) |
| 4 | the type's surface | in the new ecs module: `derive\(.*\b(Default\|Clone\|Copy)\b`, `impl\b.*\bfor WorldBinding`, `pub fn\|pub const fn` | no such derive in the module; no trait impl; exactly `unbound` and `claim_binding` |
| 5 | inner World replaced (§1.2) | `mem::(swap\|replace\|take)\([^;]*\bworld(_mut\(\))?\|\*[^;=]*\bworld_mut\(\)\s*=(?!=)\|\bworld(_mut\(\))?\s*\.\s*(clear\|spawn_at\|spawn_column_batch_at)\s*\(` over `crates` | 0 |

**It can fail**: each pattern is defined once and first run on a scratch file holding the forms it must catch (the `objid_control` shape of
wire #5 in `native-ctor-guard-trip-wire.sh`); a miss makes the wire red. Checks 1–3 also need their expected line to be present, so a
moved path cannot read as clean. Run today by hand: check 5 = 0 lines in `crates`, and its control hits all four bad forms (swap, assignment,
`clear`, `spawn_at`) and not `let w = dom.world_mut();`. Checks 1–4 name symbols that do not exist yet (0 occurrences), so they get their
first real run in the implementation.

**Limits, stated in the header**: line-based, so a call split across lines before its argument is missed; a renamed import (`use … as`)
hides check 2, so check 2 also rejects `WorldBinding as`. The wire supports the types; it does not replace them.

## §6. Layering and file sizes

| Responsibility | Layer |
|---|---|
| World identity, refusal | `elidex-ecs` (does not know the Vm) |
| one World per engine, as contract | `elidex-script-session` `HostDriver` |
| holding the binding, presenting it at bind | `elidex-js` `Vm` / `HostData::bind` |
| StaticRange *valid* | `elidex-dom-api` `range` |
| StaticRange brand check, unbound gate | `vm/host/static_range_proto.rs` |

| File (lines, `wc -l`) | C1's change | Split first? |
|---|---|---|
| `vm/mod.rs` 2755 | one field on `Vm`; three comments | No. The seam is `VmInner`'s decomposition, a slot of its own; C1 does not touch `VmInner`. This is the re-evaluation PM 1865 Q18 allowed here: `#11-vm-inner-substruct-decomposition` keeps Re-eval 2027-01-31 |
| `vm/object_kind.rs` 1601 | delete one variant field, two comments | No: flat case table (CLAUDE.md exemption) |
| `vm/gc/collect.rs` 1442 | one comment | No: comment only |
| `crates/core/elidex-ecs/src/dom/mod.rs` 949 | about 4 lines | No: the new code has its own module |
| `vm/vm_api.rs` 776, `vm/host_data/mod.rs` 692, `bind.rs` 573, `static_range_proto.rs` 402, `init.rs` 868, `lifecycle.rs` 635 | — | under 1000 |
| tests: `tests_storage.rs` 641, `tests_worker_parent.rs` 517, shell `tests.rs` 786 | — | under 1000; new tests get their own file |

## §7. The 8 tests that bind a second World

The list is the driver's Step 0 measurement (U§4); the bodies were read here. Classes as in U§5 C1.

| Test (under `vm/tests/`) | Class | What happens | Property afterwards held by |
|---|---|---|---|
| `tests_dom_collection/cross_layer.rs:185` `live_collection_post_unbind_silent` | S | deleted | second World: T1. Unbound half: `collection_methods_after_unbind_return_safe_defaults` (exists) |
| `tests_mutation_observer/lifecycle.rs:25` `mutation_observer_methods_after_unbind_do_not_panic` | W | same `dom`; the observed root is despawned (`destroy_entity`) between the brackets | itself |
| `tests_shadow_dom/events.rs:388` `shadow_root_accessor_throws_after_unbind_and_rebind` | W | same `dom`; ShadowRoot entity despawned, then an element is created to reuse the index. The test first asserts same index and different bits, then that the accessor throws | itself. "Same bits, non-shadow node" cannot arise in one World: S, held by T1 |
| `tests_shadow_dom/events.rs:437` `require_node_arg_rejects_shadow_root_with_destroyed_entity` | W | same `dom`; despawn. Now tests what its name says | itself |
| `tests_storage.rs:492` `storage_session_cleared_on_unbind` | X (PM 1894) | rebuilt on the same World, assertion unchanged (`null`). Comment: "Asserts a known defect, `#11-session-storage-cleared-per-turn`: in one document the value must survive. That slot's PR flips this expectation to `v`." | the pin, until that slot's PR |
| `tests_storage.rs:555` `storage_get_item_post_unbind_returns_null` | W | same World; the loose `object`/`string` assertion stays; the comment loses "fresh" and the per-bracket reason | itself |
| `tests_worker_parent.rs:246` `closed_worker_handler_survives_batch_and_rejects_detached_entity` | W | the helper passes `session` / `dom` / `doc` to its closure; the Worker entity is despawned in the same `dom` before the rebind | itself |
| `tests_worker_parent.rs:261` `closed_worker_handlers_survive_only_their_own_world` | F | becomes T7 | T7 |

That each W rewrite still reaches the branch it names is **[predicted]**. Each must be seen failing once when its rejection is removed locally
(for `:388` and `:437` the liveness / component check, for `:246` the `contains` check in `require_receiver`).

## §8. Tests

New file `tests_world_binding.rs` (NEW) in `vm/tests/`, unless noted. "Red today" = the form in which the current code fails it.
Panics are asserted with `expected = "belongs to another World"`, so the neighbouring asserts cannot satisfy them.

| # | Test | Red today |
|---|---|---|
| T1 | `should_panic`: bind World A, unbind, bind World B | "did not panic" |
| T2 | `should_panic`: the same with `teardown_document` in between | "did not panic" |
| T3 | `should_panic`: the same after `*vm.host_data().unwrap() = HostData::new()` | "did not panic" |
| T4 | `should_panic`: `bind_worker` twice with different Worlds | "did not panic" |
| T5 | `should_panic`: `ElidexJsEngine::with_bound` with a second World (with the engine's existing tests) | "did not panic" |
| T6 | `should_panic`: `mem::swap(&mut a, &mut b)` between brackets, then bind at the old address | "did not panic" |
| T7 | `should_panic`: T1 with a retained closed Worker (setup of `:261` kept) | "did not panic" |
| T8 | `catch_unwind` on T1's second bind, then: `is_bound()` false; World B has no window entity and no dispatcher; binding A again works and a global set earlier is still there | the second bind returns `Ok` |
| T9 | shell: `sr.isValid()` is `true` in one `eval_script` and still `true` in the next one, and inside a handler run by a later `dispatch_event` | second read is `false` (U§4 u3b, measured by the driver) |
| T10 | `elidex-dom-api` unit tests of `static_range_is_valid`: each condition false alone; detached live subtree valid; unrelated roots not valid; despawned container not valid; despawned container whose index is reused not valid | does not compile (new API) |
| T11 | `elidex-ecs` unit tests of the three rows of §1.1's table, and two `EcsDom::new()` never sharing a binding | does not compile (new API) |

Positive controls, green before and after, so T1–T8 cannot pass by refusing everything:

- **C1a** same World, two brackets: accepted, a global is kept.
- **C1b** same World with `teardown_document` in between: accepted.
- **C1c** the `EcsDom` is moved to another address (into a `Box`) between brackets: accepted.
- **C1d** two Vms bound to the same World one after the other: accepted (the rule is per holder).

**Commands — not yet run** (no cargo slot for this plan):

```
cargo test -p elidex-ecs --all-features world_binding
cargo test -p elidex-dom-api --all-features static_range
cargo test -p elidex-js --all-features            # incl. the 8 tests and T1–T8
cargo test -p elidex-js --all-features --release world_binding   # the refusal is not a debug_assert
cargo test -p elidex-shell --all-features static_range
bash scripts/trip-wires.sh
```

T1–T9 use existing API only, so they are first run against the unchanged code and the red output goes into the PR body. If any test
beyond the 8 panics at the refusal, that is a finding about U§4's list: stop and report, do not adapt the test.

## §9. `bind_epoch` sites and the comment sweep

**`bind_epoch`** — `git grep -n -w bind_epoch -- crates`; acceptance = 0 lines.

| Site | Becomes |
|---|---|
| `bind.rs:3`, `:126`, `:133-134`; `vm/host_data/mod.rs:101-107`, `:582` | deleted |
| `static_range_proto.rs:131`, `:149`, `:171`, `:236`, `:242`, `:359`; `vm/object_kind.rs:1078`, `:1083` | deleted |
| `vm/host/media_query.rs:125-127`, `:422-423`; `vm/mod.rs:1315`; `vm/object_kind.rs:353`; `vm/tests/tests_match_media.rs:785-827` | point kept, name gone: "the document `Entity` is the per-document identity; a bracket ending is not a document change" |

**Discriminator sites** — `git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates | wc -l` = 14, of which 12 are C1's
(PM 1865 Q19). All 12 are rewritten and lose the slot id; after C1 the search returns C3's 2 (`crates/api/elidex-api-observers`,
`intersection/mod.rs:241` and `lifecycle.rs:292`). None is kept: the reason each gives (a Vm rebound to another `EcsDom`) no longer exists.

| Sites | New text, in outline |
|---|---|
| `vm/lifecycle.rs:377`, `:391` (block `:362-410`) | These singletons, their listeners and expandos live as long as the realm. A navigation builds a new Vm; binding another World is refused (`WorldBinding`), so no identity has to be reset here. The three "SUPERSEDED" notes go |
| `vm/host_data/mod.rs:90` (block `:77-99`) | The "Single-world invariant" is enforced at `HostData::bind` by `WorldBinding`, not a caller contract. Keep: an address check would reject a moved `EcsDom` |
| `vm/mod.rs:729`, `:753`; `vm/host/screen.rs:61`; `vm/host/visual_viewport.rs:80`, `:227`; `vm/host/window.rs:707` | One sentence: survives brackets because the document continues; a new document in another World has a new Vm. Points at the taxonomy in `lifecycle.rs` |
| `vm/gc/collect.rs:456`; `vm/host/media_query.rs:135` | Same, for the GC-liveness reason the text already gives |
| `vm/tests/tests_visual_viewport.rs:453` | Same, as the test's reason |

**Sweep by claim.** Searched over `crates` for the concept (a Vm rebound to another DOM; aliasing after a rebind; the one-World rule as a
promise), classified by reading. The expression is kept here so the implementer reruns it on the final head:

```
git grep -n -P '(?i)(cross-DOM|cross-`?EcsDom|cross-world|world[_-]id\b|(different|another|previous|prior|new|fresh|rebound|other) `?(EcsDom|DOM|world)\b|rebind|re-bind|rebound|SAME `?EcsDom|single-world|overlapping (internal )?entity|share[sd]? entity[- ]index)' -- crates
```

- **(A) rewritten by C1** — the claim becomes false or is now enforced. Beyond the tables above: `vm/lifecycle.rs:123-125` ("can alias
  reused entity bits until … B1"), `:221-222`, `:316-318` ("only ever rebinds the SAME `EcsDom`" → enforced); `vm/host_data/mod.rs:115-118`,
  `:241-243`, `:380-382`, `:487-488`; `bind.rs:490`; `vm/host/media_query.rs:153-158`, `:179-190`; `vm/gc/keepalive.rs:28-35`, `:240`,
  `:265-271`; `vm/mod.rs:313`; `vm/object_kind.rs:922-924`; `vm/host/css_style_declaration.rs:200`; `vm/host/cssom_sheet.rs:279-281`;
  `vm/wrapper_intern.rs:19-36`; `static_range_proto.rs` header and `:349-371`; tests `tests_match_media.rs:841-845`,
  `tests_match_media_keepalive.rs:217-220`, `tests_mutation_observer/lifecycle.rs:91-95`, `:160-165`, `tests_named_node_map.rs:782-784`, `:816`, `:834`.
- **(B) the reason on a clear another child or slot moves** — not rewritten site by site (§11 O-2): C2 `vm/lifecycle.rs:102-121`, `:141-146`, `vm/host/canvas/mod.rs:238`;
  C3 `vm/lifecycle.rs:158-168`, `:278-296`, `vm/mod.rs:1592`, `vm/object_kind.rs:1002`, `crates/api/elidex-api-observers/src/intersection/tests_core.rs:135`; PR-0b `vm/lifecycle.rs:173-176`, `:197-202`, `:452-471`,
  `vm/mod.rs:1860`, `:2258`; the transient slot-change queue (u11, which C3 pins empty) `vm/lifecycle.rs:328-346`. C1 puts one paragraph at the head of `Vm::unbind`: no bind reaches another World (`WorldBinding`), so a reason below that
  names another DOM no longer holds; each clear stays until its owner, named there by slot, moves it.
- **(C) unaffected** — `vm/host/window.rs:408`, `vm/host/html_iframe_proto.rs:38`, `tests_window_iframe_props.rs:7` (the trigger of
  `#11-windowproxy-browsing-context`).

The words "must be cleared on unbind" stay where they are (CLAUDE.md exception (a) greps for them; U§7 L-3). C1 does not edit CLAUDE.md:
exception (a) stays true, and B1 owns its revision.

## §10. Commits and landing

One PR, each commit green by itself:

1. `elidex-ecs`: token, `WorldBinding`, `claim_binding`, T11.
2. `elidex-js` + `HostDriver` docs: the field, the claim in `HostData::bind`, T1–T8 and controls, the 8 tests. They cannot be separated:
   the 8 panic as soon as the claim exists.
3. `elidex-dom-api` + `elidex-js`: `static_range_is_valid`, `bind_epoch` deleted, T9, T10.
4. The trip-wire and its registration.
5. The comment sweep of §9.
6. The repo-file landing edits below.

No standalone prereq split (§6). `mise run ci` before push.

**Repo files, commit 6** (line numbers at `d0305ccf`; if PR-0b edited the PR-0 plan first, C1 rebases on it):

- `docs/plans/2026-06-agent-scoped-ecsdom-world.md` — §8 `bind_epoch` bullet (`:681`): "Discharged by C1 (`#11-unbind-clears-held-object-state`):
  `bind_epoch` is deleted; StaticRange validity is §5.5 plus liveness. **B1 deletes `WorldBinding` / `claim_binding`** and their trip-wire — the early
  check of §1.2's invariant — once the World is fixed at construction." §1.2 (`:91-104`) and `:462`: one pointer each to that bullet.
- `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` — §1.2 N4 (`:96-103`): the World-swap half is held by C1's refusal, the per-path half by the pins.
  D3-2 P10 (`:450-454`): bind A → unbind → bind B now panics at bind B, so the new reach no longer exists. D3-5 (`:469-489`): C1's refusal is not the rejected detect-and-clear;
  the pins stay. §9 (`:884-886`): the rejection covers detect-and-*clear* only; "no value for identity" is replaced by a pointer to `WorldBinding`. Routing rows (`:131-133`, `:358`, `:872`, `:903`): u2, u4, u5, u6, u10 → the umbrella.

**Ledger text for the PM** (applied by pmo at C1's landing):

- `#11-unbind-clears-held-object-state`: "C1 landed (PR #…, `<sha>`): one Vm ↔ one World, checked at bind (`WorldBinding`); `bind_epoch` deleted. Remaining: C2, C3 (deps met), C4 (after RC-1a and the edges of `dependency-order.md`)."
- `#11-wrapper-cache-cross-dom-discriminator`: "C1 landed: a Vm cannot be rebound to another `EcsDom`, so the slot's premise is gone on the batch path. 12 of the 14 sites (verified 2026-12-19) rewritten; 2 remain with C3 (`intersection/mod.rs:241`, `lifecycle.rs:292`). Re-read the scope now (PM 1835 Q9); close when C3 lands, if nothing else is left."
- `#11-cross-batch-wrapper-identity`: "Trigger fired (L-7 (a)): after C1 only same-World rebinds exist; re-evaluate the placement 'structural repair is B1'."
- `#11-range-interface-prototype-chain`, Validity facet: "C1 moved DOM §5.5 *valid* to `elidex_dom_api::range::static_range_is_valid` (NEW) and corrected the detached-container comment. Left for L3: remove the non-IDL `isValid()` and test through that function."
- `#11-session-storage-cleared-per-turn`: "`tests_storage.rs` `storage_session_cleared_on_unbind` is now a same-World pin of this defect; the slot's PR flips its expectation (PM 1894)."
- `#11-vm-inner-substruct-decomposition`: "Re-evaluated in C1's plan (PM 1865 Q18): C1 adds its field to `Vm`, not `VmInner`; not a trigger. Re-eval 2027-01-31." The row still shows 2026-12-15; U§7 L-10 (h) asks for the same date.
- `#11-dom-api-attr-entity-model-unification`: "Precondition C1 of the 'keep the `Attr` row' half is met."
- `dependency-order.md`: mark the node C1 landed; its out-edges (→ C2, C3, C4, the `Attr` half) are satisfied on C1's side.

No new slot. **C4's order**: nothing in C1 depends on it.

## §11. Open

Each has a recommendation; none changes a settled point.

- **O-1. The inner-World hole (§1.2): wire, or type?** (a) Trip-wire check 5. (b) Replace `world_mut()` by a guard type without `clear`, `swap`, `spawn_at`: closes it by type, touches the most-used accessor of the engine.
  (c) Keep the token inside the hecs World as an entity's component: swap and `clear` are then caught, but it adds an entity to every World and any despawn of it becomes a false refusal.
  Security by structure prefers (b); One issue, one way and the scope of C1 prefer not to carry an engine-wide API change in this PR. **Recommendation: (a) now**, with the residual named on the umbrella row. Condition 5 allows a structural test beside types; the reviewer
  should judge whether it suffices for condition 4, since that condition is the ruling's. (b) would be its own slot — the PM decides whether to register one.
- **O-2. Group (B) comments: one paragraph, or rewrite each now?** Rewriting now gives every comment a true reason at once, but C2, C3 and PR-0b delete or rewrite the same lines with the clears, and for some the true reason is "no reason; wait for the child". **Recommendation: the paragraph.**
  Against it: for a time, some comments are only true read together with it.
- **O-3. `static_range_is_valid` includes liveness.** §5.5 has no such condition; every caller needs it, and the other helpers give meaningless answers for a despawned entity. **Recommendation: inside the function, documented as engine-defined.** L3 may move it when it removes `isValid()`.

## §12. Corrections owed to the umbrella

The umbrella is frozen; these go into its next revision.

1. **U§3 condition 4** does not mention `EcsDom::world_mut()`: the inner hecs World can be swapped, assigned or `clear`ed without the token noticing (§1.2).
2. **U§3 condition 1** says "default = unset". A public `Default` allows `mem::take` as a reset; C1 has a named constructor and no `Default`.
3. **U§3 condition 3 / U§5b** place the field "for example on the `Vm`'s inner state" and tie the `vm/mod.rs` row to it. It is on `Vm` (§1.3).
4. **U§3 condition 5** asks for one construction site of `WorldBinding`. There are two, the second in `bind.rs`'s in-file test of `HostData::bind` (§5 check 2).
5. **U§4 / U§5, `events.rs:388`**: "despawn and recycle" cannot reproduce "bits name a non-shadow node" in one World, because the generation differs. That half is S (§7).
6. **U§5 C1, U§5a, U§8 Q24**: settling `tests_storage.rs:492` with L3 is superseded by PM 1894.
7. **U§5 C1 comment sweep**: the "at least" list is short; §9 (A) is the list.

## §13. Verified and not verified

- **Read in code here**: the bind entries and their order; `with_bound`'s guard order; `Vm` / `NativeContext` reach; `world_mut()`; hecs `clear` and `spawn_at`; the bodies of the 8 tests; `static_range_proto.rs`; the trip-wire runner and its control precedent.
- **Run here**: every search quoted with a count; check 5 with its control; the webref lookups.
- **Not run**: anything needing cargo — that T1–T9 are red today in the stated form, that the W rewrites reach their branch, and that exactly these 8 tests bind a second World (the driver's Step 0 figure, taken as given).
