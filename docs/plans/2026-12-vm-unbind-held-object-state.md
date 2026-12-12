# VM P4 — held-object content across same-document bind brackets (umbrella plan)

**Rev 1** (2026-12-13, draft; not yet through the architect's structural review or `/elidex-plan-review`). Base
`4e4fe923` (origin/main); every `file:line` is at that revision unless it names another. Slot
`#11-unbind-clears-held-object-state` (Owner VM P4 = JS/VM, Re-eval-date 2026-12-31, PM 1788). Authority for scope,
invariants and order: architect ruling `2026-12-12-held-object-state-across-same-document-brackets.md` r1 (adopted, PM
1788; below "the ruling"), with the prior ruling `2026-12-11-unbind-clear-scope.md` r2 (PM 1719; "r2"). Both live in
the PM's handoff tree (`handoff/architect/rulings/`), not in this repository. Cell X24(ii) of the PM's
`dependency-order.md` v52/v53 is this slot.

**Next gate**: path + head to the PM → architect structural review (`/drive` §2, PM 1355) → `/elidex-plan-review`
after PASS and the PM's go. Edge-dense (§2): every child below gets its own plan-review before implementation; C4
additionally gets its own per-PR plan memo (§5).

**Family placement.** Outside the VM-P4 family (`docs/plans/2026-07-vm-p4-*.md` glob does not match); links nothing
in it.

Paths are relative to `crates/script/elidex-js/src/` unless they start with `crates/` or `docs/`. `LC` =
`vm/lifecycle.rs`. The `u`-ids reuse the census ids of `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md`
§4 (`:341-:355`, cited there at an older base) so the two plans name the same rows; lines are re-read here at
`4e4fe923`. Each decision ends with its rung: **[spec]** / **[principle: <name>]** / **[measured]** / **[read]**
(read in code, not run) / **[VM-defined]**.

## §1. Problem and scope

**Defect.** `Vm::unbind` (`LC:15`) runs at the end of every bind bracket. The shell opens a separate bracket per
turn on the same document and the same VM (`git grep -c 'with_bound(' --` `crates/shell/elidex-shell/src/lib.rs` = 13,
`crates/shell/elidex-shell/src/pipeline.rs` = 3 at `4e4fe923`; the ruling read 7 of them in `lib.rs:315-:426` at
`defa0ba5`), and the guard's `Drop` always reaches `Vm::unbind` (`engine.rs:430-:448`). `unbind` clears tables that
back the content of objects JS still holds, so a held object reads differently in the next bracket of the same
document: L1 measured a `querySelectorAll` NodeList going from length 1 to 0 across two `PipelineResult::eval_script`
calls with no DOM edit (L1 note `handoff/codex-lanes/l1/nodelist-same-document-unbind.md`, base `62c6ed2d`)
**[measured, by L1]**. DOM §4.2.6 / §4.2.10.1 say the static list keeps representing its nodes **[spec]**.

**Scope (ruling decision 3)**: by property, not by object — "the tables `Vm::unbind` clears per bracket that back the
content of JS-reachable objects". §4 is the census that decides each table; §5 the children.

**Invariants (ruling decision 4)** — names used below:

- **I-hold**: a held object's content does not change at bracket end while the same document continues.
- **I-world**: entity references from an old World are never resolved in a new World; held by type or a bind-time
  check, not a comment promise.
- **I-unbound**: reads while unbound keep today's safe defaults (`collection_methods_after_unbind_return_safe_defaults`,
  `vm/tests/tests_dom_collection.rs:633`); "unbound" and "rebound to the same document" are distinct states.
- **I-gc** (existing, kept): a table row lives no longer than its key object (GC prune, `vm/gc/prune.rs:188`,
  `:413-:460`).
- **I-dispatch** (existing, for Range / NodeIterator only): every World mutation that can move a live boundary or an
  iterator's reference reaches the state (DOM §5.6 live range pre-remove steps; DOM §6.1).

**Out of scope**: wrapper identity (re-getting returns the same wrapper) — `#11-cross-batch-wrapper-identity`; the 17
`ObjectId` tables PR-0b moves (§4 u7/u8/u14/u15); cross-agent / B1 World structure.

**Lens** (one line per CLAUDE.md principle; which option each picks for "where do the in-scope clears go"):

- Supreme goal / rung order: spec says held content persists → move the clears off the bracket end, now (ruling 6).
- ECS-native first (exception (a), #939 text): the clear guards World change, not bracket end; per-table judgment →
  per-table census (§4), clears at World change only.
- Core/compat consistency: no compat surface involved; `StaticRange.isValid()` is a VM-defined exposure, not core
  (§4 u3b).
- Plugin-first: no extension point is added (neutral).
- ScriptSession boundary: no new mutation path; Range/NodeIterator boundary updates stay in the dispatcher (C4).
- Concurrency by ownership: single writer unchanged; I-dispatch decides whether the dispatcher's install spans
  brackets (C4).
- Security by structure: I-world by a bind-time check on a World token (§3), not by the "a live `Vm` only rebinds the
  same `EcsDom`" comment (`LC:221-:222`, `:316-:318`).
- Ideal over pragmatic: fix every in-scope table, not the NodeList alone; no "interim until B1".
- One issue, one way: one World-change detector (§3) replaces `bind_epoch` (§4 u3b); one clear site (document release).
- TODO 先送り禁止: every out-of-scope row names a receiver (§4, §7).

All lines pick the same direction; the only split is inside §3 (W1 vs W2), routed as Q1.

## §2. Coupled invariants (edge-dense enumeration)

Five axes (I-hold, I-world, I-gc, I-unbound, I-dispatch) → ≥3 intersect, so this is Edge-dense work (CLAUDE.md)
**[principle: Edge-dense work]**. Each pair in one line:

| Pair | Intersection (what must hold where both apply) |
|---|---|
| I-hold × I-world | Rows survive a bracket only because the next bind is checked to be the same World (§3); a different World is refused before any row is read. |
| I-hold × I-gc | Surviving rows are still pruned by key mark; a held object keeps its row, a collected one loses it in the same sweep (no new keepalive edge: `live_collection_states` holds no `ObjectId`, `vm/mod.rs:2210-:2215`). |
| I-hold × I-unbound | Rows survive while unbound, so every reader that dereferences the World must gate on bound state itself (today `with_collection` does, `vm/host/dom_collection.rs:420-:433`; C2/C3 audit every reader of each kept table). |
| I-hold × I-dispatch | A surviving Range / NodeIterator row must see World mutations between brackets; today the dispatcher is installed per bracket (`vm/vm_api.rs:281`, `:325`; removed at `LC:37`) and `bind` replaces the registry (`vm/vm_api.rs:281`). Kept rows therefore need a dispatcher whose install spans the World's life, or a proof that no World mutation happens out of bracket (C4, Q4). |
| I-world × I-gc | GC may run while unbound or after a refused bind; prune is keyed by `ObjectId` only and never resolves entities, so it is World-agnostic (`gc/prune.rs:188`). |
| I-world × I-unbound | An unbound read never resolves entities (I-unbound), so it cannot alias; the World check sits at bind, the only place a World is introduced. |
| I-world × I-dispatch | A World change without teardown is refused, so the dispatcher is never re-paired against another World's registry rows. |
| I-gc × I-unbound | Unbound GC must not drop rows of reachable objects (prune is by key mark, not by bound state) — today's unbound-GC behaviour for observer bindings (`LC:271-:277`) is the precedent. |
| I-gc × I-dispatch | Pruning a Range row also unregisters it from the dispatcher-shared registry (`gc/prune.rs:413-:432`); with a spanning install, prune and dispatch share the registry across brackets (C4 states the lock order). |
| I-unbound × I-dispatch | While unbound no script runs, but non-script World mutations (if any — Q4) must still reach kept Range / NodeIterator rows. |

Edges outside the five axes, named so nothing is silent: `HostData::window_entity` survives `teardown_document`
today (`LC:91-:92`; not reset in `teardown_document`), so a post-teardown bind of another World must reset it with the World token (C1); the
transient queues u10c / u11 are assumed empty at bracket end (measured in Step 0, §5).

## §3. World-change mechanism (I-world)

Today I-world is held by clearing at every bracket end plus `bind_epoch` (`vm/host_data/engine_feature/bind.rs:126`),
and documented by comment (`LC:221-:222`, `:316-:318`). There is no value naming a World: `EcsDom`'s address moves with the
pipeline and `Entity` bits overlap across Worlds (PR-0 plan §9, `:884-:886`) **[read]**.

Candidates:

- **W0 — test pins only** (PR-0 D3-5 style, `...pr0...md:469-:489`). Rejected for this slot: the ruling requires type
  or bind-time check, and pins cover named production paths, not the `Vm` API.
- **W1 — World token + scrub at bind.** `EcsDom` carries a process-unique `WorldToken`; `HostData` remembers the
  last bound token; a mismatch clears the in-scope tables before binding. Holds I-world; keeps a second clear site
  (bind) beside document release and supports a state (one `Vm` across two Worlds) B1 §1.2 says never exists.
- **W2 — World token + refuse at bind (chosen).** Same token; `HostData::bind` (`bind.rs:80`) records it at the first
  bind and `assert!`s (release builds too) that every later bind carries the same token until `teardown_document`
  resets it. The in-scope rows are cleared only at document release (and pruned by GC). This encodes B1's invariant
  "a live `Vm` never swaps its World" now; B1 deletes the check when construction guarantees it.
- **W3 — type**: `ElidexJsEngine::new(&EcsDom)` captures the token at construction. Stronger (no first-bind state)
  but forbids the teardown-then-rebind harness flow and changes the one production constructor
  (`crates/shell/elidex-shell/src/pipeline.rs:226`); deferred to B1, which restructures ownership anyway.

**Choice: W2** **[principle: Security by structure; One issue, one way; Ideal over pragmatic]**. Lens split vs W1:
W1 is more tolerant of an unknown production path that rebinds a different World (it would scrub, W2 would panic).
PR-0b pins N4 (no such path, `...pr0...md:96`) on every listed path, and fail-closed is the safer failure → W2;
Q1 asks the PM to confirm. The token is **not** the retracted world_id: world_id was a read-time discriminator carried
in wrapper/cache keys (B1 plan §0, §1.1); here no key, wrapper or component carries the token, and it is compared
once, at bind. This answers PR-0 §9's objection ("no value names the World") by introducing exactly one such value
at the World grain; Q1 asks the architect to confirm the reading.

Token shape (C1 decides the spelling): a `Copy + Eq` newtype in `elidex-ecs` with no public constructor, minted from
a process-wide atomic counter in `EcsDom::new` (`crates/core/elidex-ecs/src/dom/mod.rs:189`); `EcsDom` is not
`Clone` (`pub struct EcsDom` at `:77` has no derive), so two Worlds cannot share a token.

## §4. Census — every table `Vm::unbind` clears (the first job)

"Backs content" = a JS-reachable object's spec-observable state lives in the row. "Observable today" is from reading
the reader code unless marked measured. My own scratch measurement (a VM-level bind → unbind → bind of the same
`EcsDom` probing every row) was **blocked by a PreToolUse hook** on the command form and was not re-run (driver
instruction: do not reshape a blocked command) — every "unmeasured" below is filled by Step 0 (§5).

| id | Table(s) — clear site | Key → value | Backs content? | Refs entities? | Observable today in the next bracket | Decision |
|---|---|---|---|---|---|---|
| u1 | mutation dispatcher; transient MO registrations — `LC:37`, `:48` | hook on `EcsDom`; registrations on entities | no (registration; transient entries are delivery-cycle-ephemeral, `LC:38-:47`) | yes | none for held objects | out; dispatcher lifetime is C4's question (I-dispatch) |
| u2a | `live_range_registry`, `range_instances` — `LC:49`, `:55`; `bind` re-pairs a fresh registry (`vm/vm_api.rs:281`) | `RangeId` → `Range` (boundary `Entity`s); `RangeId` → `ObjectId` | yes (Range boundary points) | yes | held Range accessors throw InvalidStateError ("detached", `vm/host/range_proto.rs:345`, `:376`) **[read]**, unmeasured | **in → C4** (X13 boundary) |
| u2b | `node_iterator_states_shared`, `node_iterator_instances` — `LC:50-:53`, `:57` | `u64` → `NodeIteratorState`; `u64` → `ObjectId` | yes (root, reference, pointerBeforeReference) | yes | held iterator getters throw TypeError "detached" (`vm/host/node_iterator_proto.rs:234-:237`) **[read]** | **in → C4** |
| u2c | `tree_walker_states`, `tree_walker_instances` — `LC:54`, `:56` | `u64` → `TreeWalkerState`; `u64` → `ObjectId` | yes (root, currentNode) | yes | `root` / `currentNode` throw (`vm/host/tree_walker_proto.rs:199`, `:254`) **[read]** | **in → C2** (no pre-remove steps, DOM §6.2; field doc `vm/host_data/mod.rs:383-:389`) |
| u2d | `selection_state`, `selection_instance`, `selectionchange_pending` — `LC:62-:64` | `Option<SelectionState>` (holds `RangeId`s); `Option<ObjectId>`; flag | yes (the document's unique selection) | via u2a | `getSelection()` lazily re-creates an empty state and a new wrapper (`vm/host/dom_selection_proto.rs:260`, `:371`) → rangeCount 0, identity differs **[read]** | **in → C4** |
| u3a | host pointers, global `entity_bits` — `LC:71`, `:100` | raw pointers | no (restored at bind) | — | none | out (the bracket itself) |
| u3b | `bind_epoch` bump — `bind.rs:126` | `u32` compared by StaticRange | yes (StaticRange "valid", exposed as VM-defined `isValid()`, `vm/host/static_range_proto.rs:88-:89`) | — | `isValid()` returns false in every later bracket (`static_range_proto.rs:359`) **[read]** | **in → C1**: replaced by the W2 check; `bind_epoch` deleted |
| u4 | `live_collection_states` — `LC:111` | `ObjectId` → `LiveCollection` (`Entity`, `Vec<Entity>`) | yes (static NodeList, live NodeList / HTMLCollection) | yes | length 0 / item null **[measured, L1, static NodeList]**; live collections unmeasured | **in → C2** |
| u5 | `wrapper_store` secondaries — `LC:149-:156` | `WrapperKey` → `ObjectId` | identity cache; content per kind unmeasured | yes | re-get returns a new wrapper | out → `#11-cross-batch-wrapper-identity` (Step 0 confirms no kind keeps content only here) |
| u6a | `touch_states`, `touch_list_states` — `LC:170-:171` | `ObjectId` → `TouchState` (target `ObjectId`); `ObjectId` → `TouchListState` | yes (Touch attributes, TouchList items) | yes (target wraps an entity) | held Touch reads `EMPTY_TOUCH_STATE` (`vm/host/events_modern/touch.rs:189`) **[read]** | **in → C3** |
| u6b | `data_transfer_states` — `LC:169` | `ObjectId` → `DataTransferState` (`drag_image_entity`) | yes (drag data store) | yes | reads `EMPTY_DT_STATE` (`vm/host/events_modern/data_transfer/mod.rs:224`) **[read]** | **in → C3**, per drag-data-store mode (HTML §6.11.2) |
| u7 | IDB transaction abort + 7 state maps — `LC:183-:196` | `ObjectId` → state | yes | no | — | out → PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`, `...pr0...md:347`) |
| u8 | `cache_handle_states` — `LC:203` | `ObjectId` → names | yes | no | — | out → PR-0b (`...pr0...md:348`) |
| u9 | SW worker-side dispatch state — `LC:208-:212` | event / client snapshots | per-dispatch transient | no | — | out → PR-0 u9 (`...pr0...md:349`) |
| u10a | MO pending records — `LC:298` | per-observer record queue (`Entity`s) | yes (`takeRecords()`) | yes | non-empty only if a mutation is queued after the bracket's last checkpoint; unmeasured | Step 0 → C3 if reachable, else out with a pin |
| u10b | IO explicit root — `LC:299` (`crates/api/elidex-api-observers/src/intersection/mod.rs:248`) | `RegisteredObserver.init.root: Option<Entity>` | yes (IO §2.2 `root`; elidex installs no `root` getter — `vm/host/intersection_observer.rs` has none) | yes | later observations use the implicit root **[read]**, unmeasured | **in → C3** |
| u10c | CE reaction queue — `LC:325` | transient queue | no | yes | none if empty at bracket end | out (transient; Step 0 asserts empty) |
| u11 | slot-change signals, notify-MO microtask + flag — `LC:347-:354` | transient queue | no | yes | none if empty at bracket end | out (transient; Step 0 asserts empty) |
| u12 | Storage instance cache `LC:357`; `session_storage` / `fallback_local_storage` `LC:458-:459` | origin / session data | yes (sessionStorage) | no | sessionStorage emptied per bracket | out → `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`) |
| u13 | `crypto` singleton slot — `LC:364` | payload-free | no | no | none | out (taxonomy class 1, `LC:411-:427`) |
| u14 | wasm 7 — `LC:483-:489` | `ObjectId` → payload | yes | no | — | out → PR-0b (`...pr0...md:354`) |
| u15 | `CryptoKey` 2 — `LC:498-:499` | `ObjectId` → key | yes | no | — | out → PR-0b (`...pr0...md:355`) |

In scope: u2a–u2d, u3b, u4, u6a, u6b, u10b; u10a pending Step 0. Pins that encode today's per-bracket loss and that
children flip (Step 0 lists the full set): `vm/tests/tests_selection.rs:867`
(`add_range_unregistered_range_after_rebind_throws_invalid_state`), `vm/tests/tests_shadow_dom/events.rs:388`.

## §5. Children (terminal slices)

Order: **Step 0 → C1 → {C2, C3} → C4**. Each child's first commit is a red test on the production path (two
`PipelineResult` brackets on one pipeline — `eval_script` then `eval_script`, and `eval_script` then
`dispatch_event` / `drain_timers`, `crates/shell/elidex-shell/src/lib.rs:315`, `:328`, `:353`), then the fix in the
same PR. Plan-review per child before implementation.

- **Step 0 (no PR; result goes into Rev 2 of this memo).** Scratch probe (not committed) at the VM and shell levels
  filling every "unmeasured" cell of §4; also measures (a) whether u10a / u10c / u11 can be non-empty at bracket end
  on the production paths, (b) whether any production path mutates the World outside a bracket (parser streaming,
  user input — Q4), (c) which VM tests bind a second `EcsDom` without teardown (the list C1 migrates).
- **C1 — World token + bind-time refusal (W2); delete `bind_epoch`.** Tables: u3b. Adds the token to `EcsDom`,
  `bound_world` to `HostData`, the assert in `HostData::bind`, the reset (token + `window_entity`) in
  `teardown_document`; StaticRange validity uses the bound-World invariant + `dom.contains`. Red test:
  `StaticRange` validity across two shell brackets; `#[should_panic]` VM test for a different World without
  teardown. Migrates the Step 0 (c) tests (teardown first). Deps: PR-0a lands first (same `teardown_document` body —
  Q3). Acceptance: no path binds a second World without teardown (assert); `git grep -n bind_epoch -- crates` = 0
  outside docs.
- **C2 — collections and TreeWalker.** Tables: u4, u2c — clears move from `Vm::unbind` to document release. Red test:
  L1's A/B scripts on `eval_script` × 2, plus a live `children` HTMLCollection and a TreeWalker across
  `eval_script` → `dispatch_event`. Keeps `collection_methods_after_unbind_return_safe_defaults` green (I-unbound) and
  audits every reader of the two tables (`vm/host/html_options_collection.rs:101` reads without its own bound gate —
  C2 checks it). Deps: C1.
- **C3 — event-borne and observer state.** Tables: u6a, u6b, u10b (+u10a if Step 0 finds it reachable). Touch
  attributes persist (Touch Events §3); DataTransfer per drag-data-store mode — a script-constructed `DataTransfer`
  keeps its store, a UA drag's store follows HTML §6.11.2, not bracket end; IO root fixed at construction (IO §2.2).
  Deps: C1. Independent of C2.
- **C4 — Range, NodeIterator, Selection (own per-PR plan memo).** Tables: u2a, u2b, u2d. Needs the I-dispatch
  decision: keep the `ConsumerDispatcher` installed from first bind to document release and stop re-pairing the
  registry at `bind` (`vm/vm_api.rs:281`), versus proving no out-of-bracket World mutation (Step 0 (b)). The
  dispatcher carries seven consumers (`vm/vm_api.rs:298-:300` comment), so the install span is a DOM/ECS-visible
  change. **X13 boundary**: the Range contents program (`docs/plans/2026-11-range-contents-program.md`, RC-1a
  `LiveRangeRef`) owns Range state representation; C4 changes only the *lifetime* of `live_range_registry` rows and
  the dispatcher install, and its plan names each RC slice it touches. Owner stays VM P4 (ruling 5). Deps: C1,
  Step 0, and an ordering statement against RC-1a (Q4).

**B1 hand-off**: B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) deletes the W2 token check and the
teardown reset once a `Vm` is bound to its agent's World by construction (ruling 6), and its §8 "`bind_epoch`
disposition" bullet (`:681`) is discharged by C1. Document-release clears of u2/u4/u6/u10b move to B1's grain rule
(component or per-VM side-store) with the rest of exception (a).

## §6. Spec coverage map

Numbers from `webref heading dom 4.2.6` / `4.2.10` / `5.5` / `5.6` / `6.1` / `6.2` / `4.3.1`,
`dfn dom valid` (for=StaticRange → §5.5), `dfn dom "live range"` (§5.6), `dfn selection-api selection` (§2),
`dfn intersection-observer root` (§2.2), `dfn touch-events target` (§3), `dfn html "drag data store"` (§6.11.2),
`heading html 6.11.3`. L1's §4.2.6 / §4.2.10.1 re-verified.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.6 Mixin ParentNode | querySelectorAll (static result) | held list read in a later bracket of the same document | `live_collection_states` clear moves (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item / indexed getter | rebound to the same World → nodes represented | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item | unbound → safe default (VM-defined) | `with_collection` fallback (C2 keeps) | ✓ | no |
| WHATWG DOM §4.2.10.2 Interface HTMLCollection | length / item / namedItem | live collection held across brackets | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | valid | same World across brackets → the four conditions only | `isValid` (VM-defined) without `bind_epoch` (C1) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | valid | different World → bind refused before any read | `HostData::bind` assert (C1) | ✓ | no |
| WHATWG DOM §6.2 Interface TreeWalker | root / currentNode | walker held across brackets | `tree_walker_states` (C2) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range boundary points | Range held across brackets | `live_range_registry` (C4) | ✗ (C4's plan enumerates) | yes |
| WHATWG DOM §5.6 Interface Range | live range pre-remove steps | World mutation between brackets | dispatcher install span (C4) | ✗ (C4) | no |
| WHATWG DOM §6.1 Interface NodeIterator | reference / pre-remove steps | iterator held across brackets | `node_iterator_states_shared` (C4) | ✗ (C4) | yes |
| Selection API §2 Definition | one selection per document | selection set in one bracket, read in the next | `selection_state` (C4) | ✗ (C4) | yes |
| Touch Events §3 Touch Interface | target / identifier attributes | Touch held across brackets | `touch_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.2 The drag data store | drag data store mode | script-constructed vs UA drag | `data_transfer_states` (C3) | ✗ (C3 enumerates modes) | yes |
| Intersection Observer §2.2 The IntersectionObserver interface | root | explicit root kept after bracket end | `clear_root_entities` call removed (C3) | ✓ | yes |
| WHATWG DOM §4.3.1 Interface MutationObserver | record queue / takeRecords | records queued at bracket end | `clear_pending_records` (Step 0 → C3 or out) | ✗ (Step 0) | no |

**Breadth**: K=5, M=15. Umbrella split already (§5); each ✗ row is enumerated in the named child's plan.

## §7. Receivers and landing obligations

Deferrals, each with its receiver: u5 → `#11-cross-batch-wrapper-identity`; u7 / u8 / u14 / u15 → PR-0b
(`#11-wasm-objects-lose-storage-across-bind-brackets`); u9 → PR-0 plan u9 (`...pr0...md:349`); u12 →
`#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`); `isValid()` removal →
`#11-range-interface-prototype-chain` (`vm/host/static_range_proto.rs:89`); Range/NodeIterator/Selection → C4 (this
umbrella); every "unmeasured" cell → Step 0 (this umbrella, Rev 2); W3 / token deletion → B1 (§5).

Landing obligations (**listed, not made**; the PM / pmo applies, children make the repo-file ones in their PR):

- L-1 (C1's PR): B1 plan §8 `bind_epoch` bullet (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:681`) → discharged
  by C1; add the W2-check deletion to B1's §8 list.
- L-2 (C2's PR): `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md:342` — annotate the
  "same-DOM-safe to keep clearing" premise as superseded by this slot (ruling).
- L-3 (each child): `LC:411-:434` Wrapper-lifetime taxonomy class 3 text (it names touch caches as per-turn) and the
  `LC:159` "must be cleared on unbind" comment — rewritten as the rows move.
- L-4 (PM): ledger row of `#11-unbind-clears-held-object-state` → this umbrella; PR-0 plan u2/u4/u6/u10 "受け手あり"
  rows point here; `dependency-order.md` X24(ii) cell names the children.

## §8. Open questions for the PM

- **Q1 (World mechanism).** W2 (refuse a different World at bind) or W1 (scrub at bind)? And does the architect read
  a bind-time World token as distinct from the retracted world_id? *Proposed*: W2; yes, distinct (no key carries it;
  compared once at bind; B1 deletes it).
- **Q2 (I-unbound reading).** Does I-unbound cover reads served only from VM-side state (e.g. `Touch.identifier`), or
  only reads that dereference the World? *Proposed*: only World-dereferencing reads keep today's defaults; VM-only
  reads return the held value.
- **Q3 (order vs PR-0a).** C1 edits `teardown_document`, which PR-0a restructures. *Proposed*: C1 after PR-0a;
  C2 / C3 do not wait for PR-0b.
- **Q4 (C4 and X13).** C4 changes the dispatcher's install span (seven consumers) and Range row lifetime. *Proposed*:
  C4 stays VM P4's, gets its own per-PR plan after Step 0 (b), and is ordered after RC-1a lands unless L3 agrees to
  parallel; the PM asks L3 for that edge.
- **Q5 (Step 0 measurement).** My probe was blocked by a hook on its command form. *Proposed*: the next designer
  revision runs Step 0 with the log redirected to a file (the form the hook accepts) and fills §4 in Rev 2.
