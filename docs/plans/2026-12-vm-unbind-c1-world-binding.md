# C1 — World binding and bind-time refusal; delete `bind_epoch`

Per-PR plan of child **C1** of `docs/plans/2026-12-vm-unbind-held-object-state.md` ("the umbrella", Rev 2.5; `U§n` below).
Slot `#11-unbind-clears-held-object-state`, Owner VM P4. **Rev 9**, 2026-12-25: Rev 8 with its measured facts repeated on `origin/main` `f2e59927b`; the design is unchanged (§14). Line numbers not re-measured in Rev 9 are those of `3504ad0a`: find the place by the symbol named beside them.
Status: Rev 7 narrowed C1 to the check at bind, and Rev 8 states what that check guarantees and what it does not (§14): the check at the mutation dispatcher is out (PM 2012), the roots PR is out (PM 1982), and closing the public entries goes to the ownership stage (§1.5, PM 2020). Edge-dense by U§2, so this plan is mandatory.
Lands after **PR-0a** (PM Q3; done by VM P4, PM 3590). **BX-1** has landed (#1196, §0a). Review of the implementation PR: one Codex
review, and the PM reads the diff (PM 3590, in place of PM 1910's three gates).

"**The ownership stage**" below is the program that makes one value create and hold World, engine and session (PM 2015, decided by the user; ruling `2026-12-20-cross-world-reach-through-vm.md` r2; Owner VM P4, its own plan). It comes before C3 and C4; C2 does not wait for it (user, 2026-12-26, PM 3657). No edge to C1.

**Settled, not reopened here**: W2′ and the six conditions of ruling 12-13 r2 (PM 1858; U§3, "condition n" below); the token as a
component inside the hecs World (PM 1904); D5 (the one-World rule goes into `HostDriver`); Q24 as answered by PM 1894 (§7).

Path shorthand: `vm/` = `crates/script/elidex-js/src/vm/`; `ecs/` = `crates/core/elidex-ecs/src/`. Evidence labels: **[read]** in code
at this tree; **[grep]** command given; **[predicted]** needs cargo, **not yet run** (commands in §8).

## §0. Scope

**In**: the World's token, `WorldBinding`, `claim_binding`; the binding's field; the bind entries; the `HostDriver` `# Panics` text; StaticRange
validity without `bind_epoch`; the 8 tests that bind a second World; a trip-wire; the comments C1 makes false; the
repo-file landing edits of U§7 L-1, L-4, L-5.

**Out**: any check in the mutation dispatcher (§1.4); the public ways into a Vm's heap and `HostData` (§1.5); every row-retention change (C2, C3, C4); any unbound outcome (U§1 I-unbound: C1 changes none); L3's removal
of the non-IDL `isValid()`; the bracket guard of `teardown_document` (PR-0a); anything in `release_document_state`
(NEW, PR-0a) — C1 adds nothing to it.

**Observable change**: one. `StaticRange.prototype.isValid()` (a VM-defined exposure of DOM §5.5 *valid*) stops turning
`false` merely because a shell bracket ended. Everything else page content can do is unchanged, since no production
path binds a second World (U§3 reachability block).

### Lens

| Principle | Which way it decides |
|---|---|
| ECS-native first | Entity bits have meaning only inside one World, so the World is the grain of the check; document, epoch and address are not. Against `bind_epoch` |
| Side-store → component rule | A binding is a fact about a holder of entity handles, not a per-entity fact: no component. The token is a fact about the World, so it lives in the World: a component on one dedicated entity |
| Layering mandate | *valid* (§5.5) is a DOM algorithm → `elidex-dom-api`; brand check, unbound gate → `vm/host/` |
| Security by structure | The token inside the World, over a wire on the accessor that lends it; panic inside `claim_binding` over a `Result` the caller could ignore; a parameter of `HostData::bind` over "remember to claim first"; one owner over one comparison per pair of parts, so no second check is added here (§1.4); a type-resolved lint over a regular expression (§5) |
| One issue, one way | One claim site (`HostData::bind`) over one per entry; `bind_epoch` deleted, not kept beside the binding |
| Phase design | The check is an early form of B1's invariant; B1 deletes it (L-1) |

## §0a. C1's base contains BX-1

BX-1 (Owner L3, `docs/plans/2026-12-render-constructs-bx1-document-root.md`) landed as #1196 (`0feb566aa`). It deletes `EcsDom::root_entities` and the three `find_roots`; style, layout, paint and the hit test start from
`document_root()`, the entity that carries a marker only `create_document_root` writes. The two enumerations that would have returned the token's entity (§1.3) are then gone, and C1 changes no root enumeration.
Three tests share the proof that no pass visits the token's entity, each for its own part:

| Test | Sees |
|---|---|
| BX-1 R5 | with a marked root, style, generated content, layout, paint and the hit test skip "an entity with one private component", which is what the token's entity is. A parentless scan put back under any name fails here |
| BX-1 R8 | the same passes do nothing when no entity has the marker |
| T11 (C1) | the real token's entity has the shape R5 assumes (no `NodeKind`, no parent), and no `EcsDom` lookup returns it. It runs no pass, so it would not notice a scan |


**Merge condition**: `git grep -n -P 'fn (root_entities|find_roots)\b' -- 'crates/*.rs'` = 0 at C1's base: met at `f2e59927b` (control: `fn document_root\b` = 1).

## §1. Mechanism

### 1.1 Types (`elidex-ecs`) **[principle: Security by structure]**

New module `world_binding` (NEW file `world_binding.rs` in the crate's `dom` module directory; `dom/mod.rs` is at 964 lines and gets only
the `mod` line, one field and two lines in `new`). `WorldBinding` is re-exported from the crate root.

```rust
/// Identity of one World: a component on that World's one dedicated entity. Private to this module.
#[derive(PartialEq, Eq)]
struct WorldToken(NonZeroU64);      // minted from a process-wide AtomicU64 that never wraps

/// Spawns the dedicated entity. Called once, by `EcsDom::new`.
pub(super) fn spawn_world_identity(world: &mut World) -> Entity { world.spawn((WorldToken::mint(),)) }

/// The World a holder of entity handles belongs to. VM-defined: no spec defines Worlds.
#[must_use]
pub struct WorldBinding(Option<WorldToken>);
impl WorldBinding { pub const fn unbound() -> Self { Self(None) } }

impl EcsDom {                       // private field: world_identity: Entity, the dedicated entity's handle
    /// # Panics — in release builds too, if `binding` already belongs to another World,
    /// or if this World has lost its identity (its hecs World was cleared or replaced).
    #[track_caller]
    pub fn claim_binding(&self, binding: &mut WorldBinding);
}
```

| Token at `world_identity` | `binding` before | `claim_binding` does | `binding` after |
|---|---|---|---|
| present | unset | sets it to this World | this World |
| present | this World | nothing | unchanged |
| present | another World | `panic!("EcsDom::claim_binding: this binding belongs to another World")` | unchanged |
| **missing** | any, unset included | `panic!("EcsDom::claim_binding: this World has no identity")`; the token is not made again | unchanged |

**The four invariants of PM 1904:**

1. *Neither a DOM node nor a root; no DOM enumeration returns it.* The entity carries `WorldToken` only: no `NodeKind`, no `TreeRelation`, not BX-1's marker. Roots: §0a. Every
   other enumeration: §1.3.
2. *A missing or different value is refused, never recreated.* Table above. A despawn of the entity therefore fails closed; nothing in production despawns it.
3. *Only `EcsDom::new` writes it.* The component type is private to the module, whose one writer has one caller (§5 check 4).
4. *The claim keeps its shape*: no `Result`, no getter.

How misuse is made hard:

- **No `Result`.** The refusal is raised in `elidex-ecs`; a caller gets no accept branch to write (condition 2).
- **No getter, no `PartialEq`, no value-printing `Debug`** on `WorldBinding`: it cannot be compared, logged or copied into
  a wrapper, key or row (condition 1). `WorldToken` is not `Clone`/`Copy` either; `claim_binding` writes the one copy by hand.
- **No `Default`, `Clone`, `Copy`.** With `Default`, `mem::take(&mut binding)` would be a reset that never names the type, so
  a search for construction sites would miss it. A reset must therefore spell `WorldBinding::unbound()`, which the trip-wire
  counts (§5).
- **Neutral words.** `elidex-ecs` says "the holder of the binding", never the Vm; the one-World-per-Vm rule is stated in
  `HostDriver` and `Vm::bind`. Docs label the rule **[VM-defined]** and do not cite DOM §5.5 for it.

`Relaxed` suffices: only uniqueness of the counter is used, nothing is published through it. Workers mint on their own
threads, hence an atomic. **The counter never wraps**: it holds the last value issued, starts at 0, and moves by `fetch_update` (or its current std name) with `checked_add(1)`. At
`u64::MAX` the update fails, the counter stays and `mint` panics, on every later call too, so no value is issued twice even if a panic is caught. (`fetch_add` would
wrap before the panic and issue 1 again.) `mint` takes the counter as a parameter, so a test can start at the boundary (T11).

### 1.2 What World identity is made of (condition 4)

The World is the entity space in which held bits resolve, so the token is stored in that space and moves with it. `EcsDom` is not `Clone` and its
one struct literal is in `EcsDom::new` **[read]**, which spawns the dedicated entity first. The entity's handle is therefore the same bits (id 0,
generation 1) in every `EcsDom`; only the token tells Worlds apart.

| What happens behind the pointer, between brackets | Next bind |
|---|---|
| the `EcsDom` moves (the pipeline moves, a `Box` is moved) | accepted. An address comparison would refuse this; `vm/host_data/mod.rs:84-87` already rejects one for that reason |
| the whole `EcsDom` is swapped or replaced, or dropped and a new one put at the same address | refused: another token |
| the inner Worlds of two `EcsDom`s are swapped, through `world_mut()` (`ecs/dom/mod.rs:442`) or `edit_slot_topology_fixture` (`ecs/dom/slot/evidence.rs:262`) | refused: another token |
| the inner World is replaced by `World::new()`, or `clear`ed (ids and generations restart, hecs 0.11.4 `entities.rs:427-432`) | refused: no token, also after new entities have been spawned |
| the dedicated entity is despawned | refused: no token |
| a DOM entity is despawned and its index reused | accepted; not C1's case. The generation differs, `contains` rejects the old handle |

**Inside a bracket** `*hd.dom() = EcsDom::new()` (or the same through `bound_dom_mut()`) changes the World while bound. The next bind refuses; until
then held bits resolve in the new World. C1 does not close this, and neither does the ownership stage, which goes on lending `&mut EcsDom`; the check at the next bind is what catches it. The searches below show no use.

**What the types do not cover**: hecs calls that write a chosen entity handle, or move an entity's components out without naming their types. Every
`pub fn` of `World` and `CommandBuffer` in 0.11.4 was checked; four are in the class: `World::take`, `World::spawn_at`,
`World::spawn_column_batch_at`, `World::set_freelist`. Not in it: `remove` / `exchange` (the caller must name the private type), `reserve_entity` (fresh
handles), the `serialize` modules (they call the two `spawn_*_at`, behind features the workspace does not enable).

- `take` is the only way to move a token, and two steps are enough to forge an identity: `take` in World A, then `insert(handle, taken)` or
  `spawn_at(handle, taken)` in World B **on the same handle** (or `spawn(taken)` as the first spawn after B was cleared or replaced). Every such route
  starts with `take`, so **forbidding `take` is enough**. World A itself is refused afterwards, its entity being gone.
- The other three choose a generation, so old bits can live again in the same World. That is entity identity, not World identity (condition 4), but it
  breaks the same assumption of held handles, so they are forbidden too (§5, lint).

**Re-measuring on C1's diff**, at the final head; the PR body carries the output. C1's own hits are only in `tests_world_binding.rs` (NEW) and in the
tests of the `world_binding` module.

```
git grep -n -P 'mem::(swap|replace|take)\([^;]*\bdom' -- crates                                      # today 0
git grep -n -P 'mem::(swap|replace|take)\(' -- crates | wc -l                                        # control: 86
git grep -n -P '(\.dom|\*dom)\s*=(?!=)' -- crates                                                    # today 0
git grep -n -P '\*[^;=]*\b(dom|bound_dom_mut|dom_mut)\(\)[^;=]*[^;=!<>]=(?!=)' -- crates             # today 0; hits `*hd.dom() = EcsDom::new();`
```

### 1.3 Every enumeration of a World (invariant 1)

Population: every crate, GC included, not filtered by a component. Each expression ran multi-line over comment-stripped source:

```
git ls-files 'crates/*.rs' | xargs perl -0777 -ne 's{//[^\n]*}{}g; while(/EXPR/g){print "$ARGV: $&\n"}'
```

| EXPR | Hits | With the dedicated entity |
|---|---|---|
| `\.\s*(query\|query_mut\|view\|view_mut)\s*::\s*<` | 86 (also the control) | 85 name a non-optional component it lacks **[read]** |
| the same with no `&` in the type | 1: `entities` in shell's `render_constructs_cells/mod.rs`, a test helper | its callers (`bx3.rs`, `bx4.rs`, `bx5.rs`) compare two sets taken from one World, and the entity is in both **[read]** |
| `\bworld(_mut)?\s*(\(\s*\))?\s*\.\s*iter(_mut)?\s*\(` | 4 | `invalidate_world_projections` (`ecs/dom/slot/evidence.rs:35`) changes nothing on it **[read]**; two test helpers (`elidex-dom-api` `child_node/tests/mutations.rs:473`, `elidex-html-parser` `tests_template_owner.rs:17`) filter by a node predicate; `component_types` (layout's `output_census.rs`) compares before and after, and the entity is the same in both |
| `\bworld(_mut)?\s*(\(\s*\))?\s*\.\s*(len\|is_empty)\s*\(` | 34 | 7 are production loop bounds (`tree/mod.rs:52`, `mutation.rs:318`, `navigation.rs:167`, `select/mod.rs:201`, `:350`, `animation/frame.rs:25`, and `remaining` in elidex-dom-api's `element/tree.rs`), each one larger; 27 are tests comparing before and after, none absolute |
| `\.\s*(archetypes\|archetypes_generation\|find_entity_from_id\|freelist)\s*\(` | 0 | — |

**GC**: `git grep -n -P '\.query::<|world(\(\))?\.iter\(' -- crates/script/elidex-js/src/vm/gc` = 0 (control: the same over `crates/script/elidex-js/src` = 8).
It reaches the World through three `observing_observer_ids` calls (`vm/gc/keepalive.rs:348`, `:385`, `:395`), each on one `*ObservedBy` component. The
dedicated entity holds no `ObjectId`.

**Ids shift by one.** `git grep -n -P 'Entity::from_bits\(\s*\d|\.id\(\)\s*==\s*\d' -- crates` = 0 (control: `Entity::from_bits\(` has hits), so no test
is expected to depend on an absolute id **[predicted]**.

### 1.4 What is guaranteed, and where the binding lives (condition 3)

**Guarantee.** A `Vm` that was bound to one World is refused at every later bind to another, before any pointer is stored. It goes one way, Vm → World, and covers nothing else:

- Not World → Vm: two Vms may be bound to one World (T11 allows two bindings).
- Not where a held value came from: contents moved from one Vm to another by hand (below) pass the check, because each Vm is still bound to its own World.
- Not what happens inside a bracket: a World replaced through the lent `&mut EcsDom` is seen at the next bind.

**One binding, on `Vm`:**

```rust
pub struct Vm { pub(crate) inner: VmInner, #[cfg(feature = "engine")] world_binding: elidex_ecs::WorldBinding }
```

It is not reachable through `&mut HostData`, and not through `&mut VmInner`, which every native holds through `NativeContext` **[read]**. So neither a replacement of host state nor a native undoes it. It has no setter.
`&mut self.world_binding` and `self.inner.host_data.as_deref_mut()` are disjoint fields. It holds no `ObjectId`, so `vm/gc/` has nothing to trace. It is made in the one `Vm { … }` literal (`vm/init.rs:196`).

**Where the value is read: a property, not a count** (PM 1956). *The World's value is read only where a World is handed to a Vm.* It is not read where a held entity is resolved; no handle, key, row or component carries it; no reader branches on it.
Today that is one place, `HostData::bind`, the one store of a World reference that a caller fills (first search of §1.5).

**One question, not all of them.** World, engine, session and the dispatcher that a bind puts into the World are four parts, and "do these two belong together?" is a question for each pair. The check answers one: does this engine belong to this World?
It does not see a second engine on the same World, a session of another World (`session.flush(dom)` runs before the bind), or a dispatcher moved from one `EcsDom` to another. Answering each with a check of its own needs one check per pair, and the next part
adds more. These are closed by structure instead **[principle: Security by structure; One issue, one way]** (ruling r2, PM 2012, PM 2015):

| Not seen by the check | Closed by |
|---|---|
| another engine, session or World put together from outside | the ownership stage: the parts are made together and have no public way apart |
| the dispatcher of one World, whose live ranges, NodeIterator states and reaction queue are shared with its Vm, installed in another | a PR of its own before C4: that state moves into the World, field by field. What names a Vm's objects (a NodeIterator's filter, a custom element's constructor) stays in the Vm |
| a World replaced through a lent `&mut EcsDom` | this check, at the next bind. The ownership stage keeps it for that |

All of them need Rust code written in this workspace; none can be caused by page content (U§3 reachability block). Rev 5 and 6 had a second check in `ConsumerDispatcher::dispatch`; what they measured about the state a Vm places in a World is in §1.4 of `e01fff5b`, for the plan of that PR.
That plan also takes over both halves of T13 in §8 of `e01fff5b`: the negative cases (a change in B moves no Range, NodeIterator or reaction queue of A) and the positive ones (C1d: in one World a removal still moves the Range's boundary point, also after `despawn_subtree` and after a
`DOMParser` parse). The negative half alone would pass if the correction stopped working altogether. The old panic is not required there: a way that the new structure closes is shown by visibility, one that stays by the state afterwards.

**Outside the guarantee until the ownership stage**: code outside the crate that moves the contents of a heap or a `HostData` from one Vm to another (§1.5). **Outside it for good**: code inside `elidex-js` that does so by hand (PM 1931), and an `Entity` passed as an argument
to a public call, which the caller names for the World that is bound now.

### 1.5 Bind entries (condition 2)

Places that store a `*mut EcsDom` beyond a call, over `crates` — `git grep -n -P '\b(session_ptr|dom_ptr): \*mut' -- crates`
gives two structs (plus two test locals in `bind.rs:526-527`):

| Store | Reached from | C1 |
|---|---|---|
| `HostData` (`bind.rs:113-115`) | `Vm::bind` (`vm/vm_api.rs:204`, call `:226`); `Vm::bind_worker` (`:396`, call `:407`); the in-file test `bind.rs:535` | claims, inside `HostData::bind` |
| `elidex-wasm-runtime` `HostState` (`crates/script/elidex-wasm-runtime/src/host/state.rs:50`) | in production only an exported call that passes the bound Vm's own pointers (`vm/host/wasm/exported_func.rs:306-312`) | covered; the stored pointer is nulled when the call returns. No second claim |

Above `Vm::bind` / `Vm::bind_worker`: `ElidexJsEngine` (`crates/script/elidex-js/src/engine.rs:405`; its `with_bound` `:445` and
`teardown_document` `:425` go through it), `vm/worker_thread.rs:193`, `vm/sw_thread.rs:205`, `vm/test_helpers.rs:54`, and two
benches that build one World per new Vm.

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

**What the claim covers**: the `Vm` that holds the binding. `SessionCore` also holds entities (`IdentityMap`, `pending`, `cssom_sheets`) and enters at the
same bind as its own pointer, so a session reused with another World is **outside the claim**. In production one struct owns session, dom and engine (U§3); the ownership stage makes that the only way.

**The public ways into a heap or a `HostData` go to the ownership stage** (PM 2020; was D8 here). Outside code can today move contents between Vms: `install_host_data` and `host_data()` together, a swap through two `get_object_mut`, and `alloc_object` with chosen bits.
C1 planned to close them by visibility, with helper types for the two benches. The ownership stage decides what is public at all: it puts one owner in front of the `Vm`, so the same methods, benches and doctests would be decided a second time there.
Closing them once, there, is the shorter way **[principle: One issue, one way]**. Its plan takes over, from §1.5 and T12 of `e01fff5b`: the table of items and their users, and the eight `compile_fail` cases. With them goes the split of `tests_file_api.rs`, which only the changed
argument of `install_host_data` needed.

What this leaves open, if C1 lands first: until the ownership stage, the three ways above exist as they do today. Outside `elidex-js/src` only the two benches call any of these methods (search in §1.5 of `e01fff5b`), and never across two Vms.

**State after a refused bind.** `is_bound()` is false; the binding, `HostData` and the second `EcsDom` are untouched (no window
entity is created, no dispatcher installed — both come after `hd.bind` in `Vm::bind`). In `with_bound` the `UnbindGuard` is built
after `self.bind` (`engine.rs:445-446`), so the unwind runs no `unbind`. The engine's `Drop` impl (`engine.rs:799`) then sees an unbound Vm and
takes its normal path. A later bind to the original World succeeds. A `Vm` with no `HostData` still returns early: no reference is
stored, so there is nothing to claim.

### 1.6 `HostDriver` contract (D5) **[VM-defined]**

`crates/script/elidex-script-session/src/engine.rs`, docs of `bind` (`:186`):

> `# Panics` — Panics, in release builds too, if this engine was bound before to a different `EcsDom` World. An engine
> belongs to the first World it is bound to, for its whole life; `teardown_document` does not change that. A new document in
> another World needs a new engine. Moving the `EcsDom` in memory between batches is fine.

`with_bound` and `teardown_document` get "`# Panics` — as `bind`". PR-0a rewrites the surrounding `teardown_document` docs
first; C1 adds its lines to that text.

## §2. Coupled invariants

Axes: **B** binding (I-world), **S** StaticRange validity, **H** host-state replacement, **R** document release (PR-0a),
**U** unbound outcomes (I-unbound), **D** dispatcher install, **G** GC-held registrations.

- **B × S** — without `bind_epoch`, the entity bits a Vm itself stored in a StaticRange keep their meaning from bracket to bracket only because a second World is refused. The deletion
  must not land before the claim: same PR, later commit (§10). Test T9.
- **B × H** — host state replaced in place leaves the binding set (T3).
- **B × R** — release does not unset the binding. After a release the same World may be bound again. Tests T2, C1b.
- **B × U** — a refused bind leaves the Vm in the ordinary unbound state, so every unbound outcome applies. Test T8.
- **B × D** — the claim precedes the dispatcher install, so a refused World never gets a dispatcher (T8). An installed one is not checked (§1.4).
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

**What replaces `bind_epoch`: nothing in the predicate.** The epoch stood for "the World may have changed since the last bracket". C1 refuses
that bind, so for a range that the Vm itself captured, validity is the four §5.5 conditions plus liveness. The field, the capture, the receiver tuple member and the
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
keeps only that removal. No edge either way: if L3 lands first, C1 moves the predicate with no JS caller, and T9 and T9u do not apply (§8). RC-1 also edits this file (the constructor's doctype check); the hunks differ, whoever is second rebases.

## §5. Trip-wire

New `world-binding-trip-wire.sh` (NEW) beside the eight existing `*-trip-wire.sh` scripts in `.claude/tools`, plus one line in `REQUIRED_WIRES`
(`scripts/trip-wires.sh:85`). It then runs in `mise run trip-wires` and in the ungated CI job; no new mechanism.
Comment lines are stripped as `native-ctor-guard-trip-wire.sh` does.

| # | Fixes | Expression (`git grep -n -P`) and population | Expected |
|---|---|---|---|
| 1 | claim callers | `\bclaim_binding\b` over `crates`, minus `crates/core/elidex-ecs` | exactly 1 line, in `vm/host_data/engine_feature/bind.rs` |
| 2 | construction = possible reset | `\bWorldBinding\s*::` over `crates`, minus `crates/core/elidex-ecs` | exactly 2: `vm/init.rs`, and the in-file test of `bind.rs` |
| 3 | who touches the field | `\bworld_binding\b` over `crates/script` | exactly 4: `vm/mod.rs` (declaration), `vm/init.rs`, `vm/vm_api.rs` × 2 (the two binds) |
| 4 | the types' surface and the token's one writer | in the new ecs module: `derive\(.*\b(Default\|Clone\|Copy)\b`, `impl\b.*\bfor World(Binding\|Token)`, `pub fn\|pub const fn`; over `crates/core/elidex-ecs/src`: `\bspawn_world_identity\b` | no such derive, no trait impl; exactly `unbound` and `claim_binding`; exactly 2 lines (definition, `EcsDom::new`) |
| 5 | the lint below is not switched off | `\bdisallowed_methods\b`, over `crates` and `Cargo.toml`; `\b(allow\|expect)\s*\(.*\b(warnings\|clippy::(all\|style))\b`, over `crates` | exactly the 4 lines of its control test and the 2 on main (`Cargo.toml`'s `deny`, the `allow` in elidex-net's `connector.rs`); none (today 0) |

**The hecs calls are forbidden by clippy, not by a search** (gate F3). The workspace's `clippy.toml` (added by #1201 for outgoing connections; the lint is `deny` in `Cargo.toml`) gets four more entries:

```toml
  # each with reason = "writes or moves entity handles past the World's identity; #11-ecs-component-write-capability"
  "hecs::World::take", "hecs::World::spawn_at", "hecs::World::spawn_column_batch_at", "hecs::World::set_freelist",
```

`take` is also a method of `Option` and `Iterator`, so a search has to guess from the text. Rev 2's expression missed `src.take(e)` with `.unwrap()` on the next line, `src.take(get_entity()).unwrap()`, and
`W::take(src, e)` after `use hecs::World as W`. The lint resolves the method's type, so receiver names, aliases, qualified paths and line breaks make no difference. CI already runs clippy with `--workspace --all-targets
--all-features -- -D warnings` (`ci.yml:90`), so it covers tests and needs no new job. **[principle: One issue, one way]**

*It can fail, and stays able to*: a test in `elidex-ecs` calls each of the four on a scratch World, each under its own `#[expect(clippy::disallowed_methods)]`. If a path in `clippy.toml` stops resolving, that
expectation is unfulfilled, which `-D warnings` turns into an error. The test uses the spellings above (an alias, a qualified path, a line break). **[predicted]**: that clippy resolves these four paths. If one does not, stop and report.

The `RUST_ONLY` row for `clippy.toml` in `scripts/test_ci_paths_complement.py` is already there (#1201).

**The lint guards against accidents, not against someone who writes an `allow` on purpose** (PM 1931). What it and check 5 do not reach:

- *Suppression*: an `allow` of a whole group turns the lint off without naming it; the second expression of check 5 sees that on one line. An attribute split over lines, one built by a macro, and `-A` on a command line are not seen.
- *Feature combinations*: tests and benches are linted with all features on. CI also lints each member's `lib` and `bin` with its default features and its declared profiles; the local CI adds the workspace default. Code behind
  `not(feature = …)` in a test or bench, or behind a combination outside these, is not linted. Example: `#[cfg(all(test, not(feature = "fixtures")))]` in `elidex-ecs`.
- *Doc-tests*: clippy does not see them.
- *Other crates*: a wrapper or macro defined in a dependency that calls one of the four, and code outside this workspace. This last limit holds for checks 1–5 too.

**The wire can fail**: each pattern is defined once and first run on a scratch file of good and bad forms (the `objid_control` shape of wire #5 in `native-ctor-guard-trip-wire.sh`); a miss makes the wire red. Checks 1–3
and 5 also need their expected lines to be present, so a moved path cannot read as clean. They name symbols that do not exist yet and get their first real run in the implementation.

**Limits, stated in the header**: the checks read one line at a time, and a renamed import (`use … as`) hides check 2, so check 2 also rejects `WorldBinding as`. An identifier assembled by a macro is not seen. The wire supports the
types; it does not replace them.

## §6. Layering and file sizes

| Responsibility | Layer |
|---|---|
| World identity, refusal | `elidex-ecs` (does not know the Vm) |
| one World per engine, as contract | `elidex-script-session` `HostDriver` |
| holding the binding, presenting it at bind | `elidex-js` `Vm`, `HostData::bind` |
| StaticRange *valid* | `elidex-dom-api` `range` |
| StaticRange brand check, unbound gate | `vm/host/static_range_proto.rs` |

| File (lines, `wc -l`) | C1's change | Split first? |
|---|---|---|
| `vm/mod.rs` 2755 | one field on `Vm`; three comments | No. The seam is `VmInner`'s decomposition, a slot of its own; C1 does not touch `VmInner`. This is the re-evaluation PM 1865 Q18 allowed here: `#11-vm-inner-substruct-decomposition` keeps Re-eval 2027-01-31 |
| `vm/object_kind.rs` 1601 | delete one variant field, two comments | No: flat case table (CLAUDE.md exemption) |
| `vm/gc/collect.rs` 1442 | one comment | No: comment only |
| `crates/core/elidex-ecs/src/dom/mod.rs` 949 | about 5 lines | No: the new code has its own module |
| `vm/vm_api.rs` 776, `vm/host_data/mod.rs` 692, `bind.rs` 573, `static_range_proto.rs` 402, `init.rs` 868, `lifecycle.rs` 635 | — | under 1000 |
| tests: `tests_storage.rs` 641, `tests_worker_parent.rs` 517, shell `tests.rs` 786 | — | under 1000; new tests get their own file |

## §7. The 8 tests that bind a second World

The list is the driver's Step 0 measurement (U§4); the bodies were read here. Classes as in U§5 C1.

| Test (under `vm/tests/`) | Class | What happens | Property afterwards held by |
|---|---|---|---|
| `tests_dom_collection/cross_layer.rs:185` `live_collection_post_unbind_silent` | S | deleted | second World: T1. Unbound half: `collection_methods_after_unbind_return_safe_defaults` (exists) |
| `tests_mutation_observer/lifecycle.rs:25` `mutation_observer_methods_after_unbind_do_not_panic` | W | same `dom`, two observed nodes; `root` is despawned (`destroy_entity`) between the brackets. After the rebind a record for the live node is delivered (callback count 1); then `disconnect()` and `takeRecords()`, then a second record: the count stays 1. Today's `typeof` assertions stay, but nothing can make them fail alone | itself |
| `tests_shadow_dom/events.rs:388` `shadow_root_accessor_throws_after_unbind_and_rebind` | W | same `dom`; ShadowRoot entity despawned, then an element is created to reuse the index. The test first asserts same index and different bits, then that the accessor throws | itself. "Same bits, non-shadow node" cannot arise in one World: S, held by T1 |
| `tests_shadow_dom/events.rs:437` `require_node_arg_rejects_shadow_root_with_destroyed_entity` | W | same `dom`; despawn. Now tests what its name says | itself |
| `tests_storage.rs:492` `storage_session_cleared_on_unbind` | X (PM 1894) | rebuilt on the same World, assertion unchanged (`null`). Comment: "Asserts a known defect, `#11-session-storage-cleared-per-turn`: in one document the value must survive. That slot's PR flips this expectation to `v`." | the pin, until that slot's PR |
| `tests_storage.rs:555` `storage_get_item_post_unbind_returns_null` | W | same World; after the rebind the held `savedLs` writes a new key and reads it back exactly. The loose `object`/`string` assertion goes; the old key is still read, for "does not throw". Renamed `a_retained_storage_reads_and_writes_in_the_next_bracket`. The comment loses "fresh" and the per-bracket reason | itself |
| `tests_worker_parent.rs:246` `closed_worker_handler_survives_batch_and_rejects_detached_entity` | W | the helper passes `session` / `dom` / `doc` to its closure; the Worker entity is despawned in the same `dom` before the rebind | itself |
| `tests_worker_parent.rs:261` `closed_worker_handlers_survive_only_their_own_world` | F | becomes T7 | T7 |

Six more came to main after that measurement; the first full run of `elidex-js` with the claim found them (2026-12-25, at `67bee34c2`: 7 failed, these six and T9u). All are W:

| Test (under `vm/tests/`) | What happens | Property afterwards held by |
|---|---|---|
| `tests_cssom_sheet/generations.rs` `retained_declaration_cannot_read_a_different_document` | same `dom`, a new session per bracket. Renamed `retained_declaration_cannot_read_the_sheets_of_a_later_session`. Must be seen failing once with the `cssom_identity` retain of `HostData::bind` removed | itself; second World: T1 |
| `tests_indexeddb_get_all.rs` `a_held_key_range_keeps_its_bounds` | both brackets on one `Page` (NEW, `tests_indexeddb_common.rs`) | itself |
| `tests_indexeddb_open_step.rs` `x33_a_waiting_deletion_happens_at_unbind`, `x33_a_waiting_deletion_of_the_transactions_own_database`, `x33_a_waiting_open_is_dropped_at_unbind` | as above; `unbind_with_waiting` returns the `Page` | themselves |
| `tests_promise_rejection_event.rs` `a_queued_report_stays_with_its_document` | after `teardown_document` the same World is bound again; the queued reports are gone | itself |

That each W rewrite still reaches its branch is **[predicted]**. Each must be seen failing once with that branch removed locally. Each that despawns
`assert!`s the result of `destroy_entity`, which can refuse (`ecs/dom/tree/teardown.rs:63`).

| W test | Branch to remove |
|---|---|
| `lifecycle.rs:25` | `retain_observations` behind `MutationObserverRegistry::disconnect` (`elidex-api-observers`, `mutation/mod.rs`) |
| `events.rs:388` | `is_shadow_root_entity` in `require_shadow_root_receiver` (`vm/host/shadow_root_proto.rs:170`) |
| `events.rs:437` | the `node_kind` match in `vm/host/node_proto.rs` ("Brand by `NodeKind`" block). `primary_host_entity` passes first and nothing calls `contains`, so the message is the not-a-Node one, not "detached" |
| `tests_storage.rs:555` | none to remove: make `require_receiver` (`vm/host/storage.rs:397`) reject a wrapper that is not the cached instance |
| `tests_worker_parent.rs:246` | `contains` in the shared `require_receiver` (`vm/host/event_target.rs:299`), which `w.onmessage` reaches through `vm/host/event_handler_attrs.rs`. Without it `node_kind` is `None` and the message is "Illegal invocation", no longer "detached". `vm/host/worker.rs` only installs the attribute |

## §8. Tests

New file `tests_world_binding.rs` (NEW) in `vm/tests/`, unless noted. "Red today" = the form in which the current code fails it.
Panics are asserted with `expected = "belongs to another World"` ("has no identity" where the row says so), so the neighbouring asserts cannot satisfy them.

| # | Test | Red today |
|---|---|---|
| T1 | `should_panic`: bind World A, unbind, bind World B | "did not panic" |
| T2 | `should_panic`: bind A, `teardown_document()` (it ends with its own unbind), bind B | "did not panic" |
| T3 | `should_panic`: T1 with `*vm.host_data().unwrap() = HostData::new()` after the unbind | "did not panic" |
| T4 | `should_panic`: `bind_worker` A, `unbind`, `bind_worker` B (without the `unbind` the "already bound" assert answers first) | "did not panic" |
| T5 | `should_panic`: `ElidexJsEngine::with_bound` with a second World (with the engine's existing tests) | "did not panic" |
| T6 | `should_panic`: `mem::swap(&mut dom_a, &mut dom_b)` between brackets, then bind at the old address | "did not panic" |
| T6w | `should_panic` × 4: the inner World is changed between brackets, then the same `EcsDom` is bound. (a) swap of two `world_mut()`; (b) `*dom.world_mut() = World::new()`; (c) `clear()`; (d) as (c), then spawn until the old document's bits are alive again. (a) "belongs to another World", (b)–(d) "has no identity" | "did not panic" |
| T7 | `should_panic`: T1 with a retained closed Worker (setup of `:261` kept) | "did not panic" |
| T8 | `catch_unwind` on T1's second bind, then: `is_bound()` false; `dom_b.window_entity()` and `dom_b.take_mutation_dispatcher()` are `None`; binding A again works and a global set earlier is still there | the second bind returns `Ok` |
| T9 | shell: `sr.isValid()` is `true` in one `eval_script` and still `true` in the next one, and inside a handler run by a later `dispatch_event` | second read is `false` (U§4 u3b, measured by the driver) |
| T9u | on the `Vm`, since both shell calls above run inside a bracket: `sr` kept in a global; right after `unbind` `sr.isValid()` is `false`, and after a rebind to the same World `true`. Removing the unbound gate turns the first half red | the last read is `false` |
| T10 | `elidex-dom-api` unit tests of `static_range_is_valid`: each condition false alone; detached live subtree valid; unrelated roots not valid; despawned container not valid; despawned container whose index is reused not valid | does not compile (new API) |
| T11 | `elidex-ecs` unit tests: the four rows of §1.1's table; a counter at its last value panics on two successive mints and issues nothing; two `EcsDom::new()` never share a binding; two bindings claim one World; dedicated entity despawned → refused, and still refused after its id is reused; the entity is in none of `document_root()`, `window_entity()`, `worker_scope_entity()`, `query_by_tag()`, and has no `NodeKind` and no parent | does not compile (new API) |

Positive controls, green before and after, so T1–T8 cannot pass by refusing everything:

- **C1a** same World, two brackets: accepted, a global is kept.
- **C1b** same World with `teardown_document` in between: accepted.
- **C1c** the `EcsDom` is moved to another address (into a `Box`) between brackets: accepted.

No control binds two Vms to one World: B1 says that state never exists, and it leaves two Window entities. That the rule is per holder is T11's.

**Commands — not yet run** (no cargo slot for this plan):

```
cargo test -p elidex-ecs --all-features world_binding
cargo test -p elidex-dom-api --all-features static_range
cargo test -p elidex-js --all-features            # incl. the 8 tests and T1–T8
cargo test -p elidex-js --all-features --release world_binding   # the refusal is not a debug_assert
cargo test -p elidex-shell --all-features static_range
cargo clippy --workspace --all-targets --all-features -- -D warnings  # the lint of §5 and its control
bash scripts/trip-wires.sh
```

**If L3 removes `isValid()` from JS first**, T9 and T9u do not apply: the function alone has neither a bracket nor an epoch, so nothing in the old code makes them red. T10 then covers validity.

T1–T8, and T9 and T9u where they apply, use existing API only, so they are first run against the unchanged code and the red output goes into the PR body. If any test
beyond the 8 panics at the refusal, that is a finding about U§4's list: stop and report, do not adapt the test.

## §9. `bind_epoch` sites and the comment sweep

**`bind_epoch`** — acceptance: 0 lines of `git grep -n -i -P 'bind[ _-]epoch|epoch filter' -- crates` (today 30). `-w bind_epoch` misses the prose forms.

| Site | Becomes |
|---|---|
| `bind.rs:3`, `:122-126`, `:129-134`; `vm/host_data/mod.rs:101-107`, `:582` | deleted |
| `static_range_proto.rs:131`, `:149`, `:171`, `:234-236`, `:242`, `:354-359`, `:365`; `vm/object_kind.rs:1078`, `:1083` | deleted |
| `vm/host/media_query.rs:125-127`, `:422-425`; `vm/mod.rs:1315`; `vm/object_kind.rs:353`; `vm/tests/tests_match_media.rs:785-827` | point kept, name gone: "the document `Entity` is the per-document identity; a bracket ending is not a document change" |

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
- **(B) the reason on a clear another child or slot moves** — not rewritten site by site (§11 O-1): C2 `vm/lifecycle.rs:102-121`, `:141-146`, `vm/host/canvas/mod.rs:238`;
  C3 `vm/lifecycle.rs:158-168`, `:278-296`, `vm/mod.rs:1592`, `vm/object_kind.rs:1002`, `crates/api/elidex-api-observers/src/intersection/tests_core.rs:135`; PR-0b `vm/lifecycle.rs:173-176`, `:197-202`, `:452-471`,
  `vm/mod.rs:1860`, `:2258`; the transient slot-change queue (u11, which C3 pins empty) `vm/lifecycle.rs:328-346`. C1 puts one paragraph at the head of `Vm::unbind`: no bind reaches another World (`WorldBinding`), so a reason below that
  names another DOM no longer holds; each clear stays until its owner, named there by slot, moves it. The paragraph names the child for each clear. The comments in the other files of this group cannot be read together with it,
  so each of those gets one sentence in place: the old reason no longer holds, and which child removes it.
- **(C) unaffected** — `vm/host/window.rs:408`, `vm/host/html_iframe_proto.rs:38`, `tests_window_iframe_props.rs:7` (the trigger of
  `#11-windowproxy-browsing-context`).

The words "must be cleared on unbind" stay where they are (CLAUDE.md exception (a) greps for them; U§7 L-3). C1 does not edit CLAUDE.md:
exception (a) stays true, and B1 owns its revision.

## §10. Commits and landing

One PR on a base that contains BX-1 (§0a), each commit green by itself:

1. `elidex-ecs`: the token and its entity, `WorldBinding`, `claim_binding`, T11; the four `clippy.toml` entries and their control.
2. `elidex-js` + `HostDriver` docs: the field, the claim in `HostData::bind`, T1–T8 and controls, the 8 tests. The claim and the 8 cannot be separated:
   the 8 panic as soon as the claim exists.
3. `elidex-dom-api` + `elidex-js`: `static_range_is_valid`, `bind_epoch` deleted, T10, and T9 and T9u where they apply (§8).
4. The trip-wire and its registration.
5. The comment sweep of §9.
6. The repo-file landing edits below.

`mise run ci` before push.

**Repo files, commit 6** (line numbers at `d0305ccf`; if PR-0b edited the PR-0 plan first, C1 rebases on it):

- `docs/plans/2026-06-agent-scoped-ecsdom-world.md` — §8 `bind_epoch` bullet (`:681`): "Discharged by C1 (`#11-unbind-clears-held-object-state`):
  `bind_epoch` is deleted; StaticRange validity is §5.5 plus liveness. **B1 deletes `WorldBinding` / `claim_binding`** and their trip-wire — the early
  check of §1.2's invariant — once the World is fixed at construction." §1.2 (`:91-104`) and `:462`: one pointer each to that bullet.
- `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` — §1.2 N4 (`:96-103`): the World-swap half is held by C1's refusal, the per-path half by the pins.
  D3-2 P10 (`:450-454`): bind A → unbind → bind B now panics at bind B, so the new reach no longer exists. D3-5 (`:469-489`): C1's refusal is not the rejected detect-and-clear;
  the pins stay. §9 (`:884-886`): the rejection covers detect-and-*clear* only; "no value for identity" is replaced by a pointer to `WorldBinding`. Routing rows (`:131-133`, `:358`, `:872`, `:903`): u2, u4, u5, u6, u10 → the umbrella.

**Ledger text for the PM** (applied by pmo at C1's landing):

- `#11-unbind-clears-held-object-state`: "C1 landed (PR #…, `<sha>`): a Vm is refused at a bind to a second World (`WorldBinding`; one way, Vm → World); `bind_epoch` deleted. Remaining: C2, C3 (after the ownership stage), C4 (after that, the PR that moves the dispatcher's state into the World, RC-1a and the edges of `dependency-order.md`)."
- `#11-wrapper-cache-cross-dom-discriminator`: "C1 landed: a Vm cannot be rebound to another `EcsDom`, so the slot's premise is gone on the batch path. 12 of the 14 sites (verified 2026-12-19) rewritten; 2 remain with C3 (`intersection/mod.rs:241`, `lifecycle.rs:292`). Re-read the scope now (PM 1835 Q9); close when C3 lands, if nothing else is left."
- `#11-cross-batch-wrapper-identity`: "Trigger fired (L-7 (a)): after C1 only same-World rebinds exist; re-evaluate the placement 'structural repair is B1'."
- `#11-range-interface-prototype-chain`, Validity facet: "C1 moved DOM §5.5 *valid* to `elidex_dom_api::range::static_range_is_valid` (NEW) and corrected the detached-container comment. Left for L3: remove the non-IDL `isValid()` and test through that function."
- `#11-session-storage-cleared-per-turn`: "`tests_storage.rs` `storage_session_cleared_on_unbind` is now a same-World pin of this defect; the slot's PR flips its expectation (PM 1894)."
- `#11-vm-inner-substruct-decomposition`: "Re-evaluated in C1's plan (PM 1865 Q18): C1 adds its field to `Vm`, not `VmInner`; not a trigger. Re-eval 2027-01-31." The row still shows 2026-12-15; U§7 L-10 (h) asks for the same date.
- `#11-dom-api-attr-entity-model-unification`: "Precondition C1 of the 'keep the `Attr` row' half is met."
- `#11-ecs-component-write-capability`: "C1 pins hecs `World::take`, `World::spawn_at`, `World::spawn_column_batch_at` and `World::set_freelist` at zero uses by `disallowed-methods` in `clippy.toml` (limits: C1's plan §5); the capability that replaces `EcsDom::world_mut()` exposes none of them and then retires those entries."
- `dependency-order.md`: mark the node C1 landed; its out-edges (→ C2, C3, C4, the `Attr` half) are satisfied on C1's side. The edges from the ownership stage and from the dispatcher-state PR are the PM's to add.

No new slot. **C4's order**: nothing in C1 depends on it.

## §11. Settled here

- **O-1**: one paragraph at the head of `Vm::unbind`, naming the child for each clear, plus one sentence at each comment of group (B) in another file (§9).
- **O-2**: `static_range_is_valid` includes liveness, documented as engine-defined. Without it, a despawned entity used for both boundary points at offset 0 would pass the root, length and order conditions.

## §12. Corrections owed to the umbrella

Rev 1's seven corrections and PM 1904 are in the umbrella since its Rev 2.5 (`3dc7f39e`). For its next revision:

These are edited in C1's own PR:

1. **U§3, condition 4, "Here"**, **U§5 C1** and the C1 line of the routing list: the four hecs calls are held at zero by clippy's `disallowed-methods` with a control test, not by the trip-wire; with the limits of §5.
2. **U§3, condition 1**: "only the bind entry reads it" stays. Added after it: it refuses an engine at a second World, and says nothing about the other pairs or about where a held value came from (§1.4).
3. **U§5 C1 "Roots"** and §7's routing of the same: BX-1 lands first and C1 changes no root enumeration; the standalone PR (D9) is withdrawn.

These belong to the umbrella's next revision, with the ownership stage's plan, not to C1's PR:

4. A new child before C2, C3 and C4: the ownership stage.
5. A new child before C4: the state the dispatcher shares moves into the World, field by field; only `elidex-ecs`'s mutation chokepoints make a `MutationEvent`, and only `EcsDom` calls the dispatcher.
6. **U§5 C1**, "Two routes around the binding": a third route, contents moved through public `&mut HostData`, `&mut Object` and `Object`, is closed by the ownership stage (§1.5).

Conditions 2, 3, 5 and 6 stay as the umbrella has them.

## §13. Verified and not verified

- **Read in code here**: the bind entries and their order; `with_bound`'s guard order; `Vm` / `NativeContext` reach; the `world.iter()` and `world.len()` hits; the component lists of the typed queries;
  hecs 0.11.4 `spawn`, `spawn_at`, `spawn_column_batch_at`, `insert`, `take`, `clear`, `set_freelist`; the bodies of the 8 tests; `static_range_proto.rs`; the trip-wire runner and its control precedent.
- **Read as a plan, not as code**: BX-1 (`9d4ce3f7`; R5 and R8 again at `9752b0c3`). If it lands in another shape, §0a and T11 are checked again.
- **Run here**: every search quoted with a count; the webref lookups (Rev 1).
- **Not run**: anything needing cargo — that the red tests of §8 are red today in the stated form and green after, that the W rewrites reach their branch, that clippy resolves the four hecs paths in this workspace (§5; the reviewer saw it on an isolated build), that no test depends on an absolute entity id (§1.3),
  and that exactly these 8 tests bind a second World (the driver's Step 0 figure; six later ones were found by the run, §7).

## §14. Answers to the gates

**Rev 9 against `f2e59927b`** (PM 3588, PM 3590; no new plan review, the PM reads this diff)

| Fact | Where | Change |
|---|---|---|
| BX-1 landed | Status, §0a | the merge condition is met |
| `clippy.toml` exists (#1201) | §5, §8, §10 | four entries are added to it; no new file, no new `RUST_ONLY` row; check 5 expects main's 2 lines too |
| World enumerations grew | §1.3 | the counts, and why the new ones are not affected |
| review of the implementation PR | Status | one Codex review and the PM's reading |

`bind_epoch` (30 lines), the two pointer stores, the 8 tests of §7 and the searches of §4 with an expected 0 are as Rev 8 has them.

**Rev 8 against `0f4ec5c0`** (PM 2025)

| Finding | Where | Answer |
|---|---|---|
| IMP 1: the guarantee and the ledger text claim more than the check does | §1.4, §2 B × S, §4, §10, §12 item 2 | one way, Vm → World; what it does not cover is listed |
| MIN 1: T11 credited with what R5 and R8 observe | §0a | each test's part stated |
| MIN 2: T13's positive cases not handed over | §1.4 | the PR before C4 takes both halves |
| MIN 3: T9 if L3 removes `isValid()` first | §4, §8, §10 | T9 and T9u do not apply in that case, everywhere |

**Rev 7** (PM 1982, PM 2012, PM 2015)

| Decision | Where | Change |
|---|---|---|
| the check stays at bind only; none at the dispatcher (PM 2012) | §1.4, §2, §5 checks 1–3, §6, §8, §12 | the claim in `ConsumerDispatcher`, T13 and C1d are out. The gate's example (IMP 1 on `d7c26bff`) is answered by the PR that moves the state, before C4 |
| BX-1 lands before C1 and deletes the root enumerations (PM 1982) | §0a, §1.3, T11, §10 | the standalone PR (D9) is withdrawn |
| one value will own World, engine and session (PM 2015, PM 2020) | §1.4, §1.5, §6, §8, §10 | closing the public entries, T12, the benches' helpers and the split of `tests_file_api.rs` move there. IMP 1 and IMP 2 on `398b30fc` and F1 on `d6077872` are then answered there, not here |

**Rev 6** (PM 1956, the architect's two conditions)

| Condition | Where | Answer |
|---|---|---|
| the rule as a property, not a count | §1.4, §12 item 3 | stated by its two halves; a search shows one place in each today |
| what a Vm places in a World; only the dispatcher can move alone | §1.4 | table and script; no other shared value found, so the design is unchanged |

The tables below describe the revision they name. Their section, test and item numbers are that revision's.

**Rev 5 against `d7c26bff`** (PM 1948)

| Finding | Where | Answer |
|---|---|---|
| IMP 1: the dispatcher of one World installed in another | §1.4, T13, C1d, §5 checks 1–3, §12 items 3–5 | the dispatcher keeps its World and refuses at its entry |
| MIN 1: `Vm::call` had no test of its own | T12 (h) | added |

**Rev 4 against `398b30fc`** (PM 1931)

| Finding | Where | Answer |
|---|---|---|
| IMP 1: `kind` of two objects swapped from outside | §1.4, §1.5, T12 (c), (e) | no public `&mut Object`, no public `alloc_object`; moves by hand inside the crate are stated as outside the guarantee |
| IMP 2: two `HostData` of one World swapped | §1.4, §1.5, T12 (d) | a `HostData` never leaves its Vm; the second binding is withdrawn |
| IMP 3: `clippy.toml` turns the `tools` suite red | §5, §10 | the `RUST_ONLY` row, same commit |
| IMP 4: the lint can be bypassed | §5 | group `allow`s counted by check 5; the rest stated as limits |
| MIN 5: more umbrella places | §12 | condition 4, U§5 C1 and the routing list; conditions 1, 3, 5 need none, with one binding again |

**Rev 3 against `d6077872`** (F2's two bindings were replaced in Rev 4)

| Finding | Where | Answer |
|---|---|---|
| F1 IMP: a public native reaches `&mut HostData` | §1.5, T12 | three accessors `pub(crate)`, with compile-fail controls |
| F2 IMP: moving `inner`, and unseen spellings | §1.4, §1.5 | check 7 removed; see Rev 4 above |
| F3 IMP: check 6 misses ordinary `take` calls | §5 | clippy `disallowed-methods` with a standing control; checks 5 and 6 of Rev 2 removed |
| F4 MIN: the counter wraps | §1.1, T11 | never wraps; tested at the boundary |
| F5 MIN: "close" is not a merge condition | §0a | start and merge conditions separated; the control that BX-1 makes false is not carried over |
| F6 MIN: a 1,761-line test file | §6, §10 | split first, as its own PR |
| F7 MIN: T9 never runs unbound | T9u | added; both are out if L3 lands first |
| F8 MIN: wrong branch for the Worker control | §7 | the shared `require_receiver` |
