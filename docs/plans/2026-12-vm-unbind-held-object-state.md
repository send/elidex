# VM P4 — held-object content across same-document bind brackets (umbrella plan)

**Rev 2** (2026-12-13, draft; Rev 1 `bab122bc` got the architect's structural review REVISE —
`handoff/architect/reviews/2026-12-vm-unbind-held-object-state.md-bab122bc.md`, R-1 / R-2 — and the PM's answers,
PM 1831). Base merged to `2271f123` (#1018) and `1c9054d9`; `file:line` cites are at `4e4fe923` unless marked, and the
files they cite did not change in the merge except `structured_clone*.rs` (not cited). Slot
`#11-unbind-clears-held-object-state` (Owner VM P4 = JS/VM, Re-eval-date 2026-12-31, PM 1788). Authority for scope,
invariants and order: architect ruling `2026-12-12-held-object-state-across-same-document-brackets.md` r1 (adopted, PM
1788; below "the ruling"), with the prior ruling `2026-12-11-unbind-clear-scope.md` r2 (PM 1719; "r2") and, for §3
only, `2026-12-13-world-token-vs-world-id-retraction.md` r1 ("ruling 12-13"; **user gate + second opinion pending**,
§3). All live in the PM's handoff tree (`handoff/architect/rulings/`), not in this repository. Cell X24(ii) of the PM's
`dependency-order.md` is this slot. Revision log: §9.

**Next gate**: path + head to the PM → one architect re-review of Rev 2 (PM Q5) → `/elidex-plan-review` after PASS
and the PM's go. **C1 is additionally gated on the user** (§3). Edge-dense (§2): every child below gets its own plan-review before implementation; C4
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
- **I-unbound**: reads **that need a DOM lookup** keep today's safe defaults while unbound
  (`collection_methods_after_unbind_return_safe_defaults`, `vm/tests/tests_dom_collection.rs:633`); reads served
  from VM-side state alone (e.g. `Touch.identifier`) return the held value (PM Q2, §8). "Unbound" and "rebound to
  the same document" are distinct states.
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
- Security by structure: I-world by a bind-time refusal of another World (§3, W2′), not by the "a live `Vm` only
  rebinds the same `EcsDom`" comment (`LC:221-:222`, `:316-:318`).
- Ideal over pragmatic: fix every in-scope table, not the NodeList alone; no "interim until B1".
- One issue, one way: one World-change detector (§3) replaces `bind_epoch` (§4 u3b); one clear site — PR-0a's
  `release_document_state` — and one moving rule shared with PR-0b (§3a).
- TODO 先送り禁止: every out-of-scope row names a receiver (§4, §7).

All lines pick the same direction. Inside §3 the lens picks W2′ over W2 and W3 (§3); the remaining gate on §3 is the
user's, not a principle split.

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
| I-world × I-dispatch | A World change (with or without teardown, W2′) is refused, so the dispatcher is never re-paired against another World's registry rows. |
| I-gc × I-unbound | Unbound GC must not drop rows of reachable objects (prune is by key mark, not by bound state) — today's unbound-GC behaviour for observer bindings (`LC:271-:277`) is the precedent. |
| I-gc × I-dispatch | Pruning a Range row also unregisters it from the dispatcher-shared registry (`gc/prune.rs:413-:432`); with a spanning install, prune and dispatch share the registry across brackets (C4 states the lock order). |
| I-unbound × I-dispatch | While unbound no script runs, but non-script World mutations (if any — Q4) must still reach kept Range / NodeIterator rows. |

Edges outside the five axes, named so nothing is silent: `HostData::window_entity` survives `teardown_document`
today (`LC:91-:92`; not reset in `teardown_document`). Under W2′ (§3) no `Vm` binds another World after teardown, so
the surviving `window_entity` is only ever read against the same World — the edge closes without a reset (Rev 1
needed one for W2). The transient queues u10c / u11 are empty at the end of an eval bracket **[measured, Step 0]**
(§4).

## §3. World-change mechanism (I-world)

Today I-world is held by clearing at every bracket end plus `bind_epoch` (`vm/host_data/engine_feature/bind.rs:126`),
and documented by comment (`LC:221-:222`, `:316-:318`). There is no value naming a World: `EcsDom`'s address moves with the
pipeline and `Entity` bits overlap across Worlds (PR-0 plan §9, `:884-:886`) **[read]**.

Candidates:

- **W0 — test pins only** (PR-0 D3-5 style, `...pr0...md:469-:489`). Rejected: pins cover named production paths, not
  the `Vm` API, and the rows this umbrella keeps hold entities, so a missed path resolves the wrong node (ruling
  12-13, lens "Security by structure").
- **W1 — World token + scrub at bind.** A mismatch clears the in-scope tables and binds. Rejected: it supports a
  `Vm` across two Worlds, the state B1 §1.2 says never exists; it is the detect-and-accept form PR-0 §9 rejected; it
  makes bind a second clear site (ruling 12-13).
- **W2 — World token, refuse at bind, reset at teardown (Rev 1's choice).** `HostData::bind` records the token at the
  first bind and refuses a different one until `teardown_document` resets it.
- **W2′ — World token, refuse at bind, never reset (Rev 2's recommendation).** Same check; the token is written once,
  at the first bind, and nothing resets it. A test that needs a second World builds a new `Vm`.
- **W3 — type**: `ElidexJsEngine::new(&EcsDom)` / `Vm::new(..)` capture the token at construction.

**Why W2's reset does not fit B1.** B1 §1.2 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:91-:104`) states "the
live `Vm` never swaps its World for a different one" with no teardown exception; under B1 a same-agent navigation
keeps the World (and the `Vm`), a cross-agent one allocates a new `Vm`. The reset exists only so that, after
`teardown_document`, the same `Vm` can be bound to another World. Production never does that (the six shell
`teardown_document` calls each precede a pipeline replacement, PR-0 D3 P1–P4) — only the VM test harness does
(measured in Step 0 (c), §4.1). And the reset leaves I-world open on exactly that path: `teardown_document` clears the
tables, but wrappers on the JS heap keep their entity bits and the realm global survives (`LC:382-:407`; PR-0
`:471`), so after reset + bind of World B those wrappers resolve in B. W2 refuses the teardown-free swap and lets the
teardown swap through while the check makes it look covered. W2′ refuses both.

**Why not W3 now.** `bind` takes the `EcsDom` pointer on every call (`bind.rs:80`), so even a construction-captured
token must still be compared at bind; W3 removes only the "no token before the first bind" state, and adds a
construction-time intermediate form (every `Vm::new` / `ElidexJsEngine::new` call, worker VMs included) that B1
replaces again when the agent constructs World and `Vm` together. W2′ is the same guarantee with one deletion for B1.

Lens (one line per CLAUDE.md principle; W2 / W2′ / W3):

- Supreme goal / rung order: spec is silent on Worlds; rung (2) — B1's invariant — decides: W2′ and W3 encode it; W2
  encodes "until teardown" → **W2′ or W3**.
- ECS-native first (exception (a), world_id retraction): all three refuse and none carries the token in a key,
  wrapper, component or row; W2 adds a second writer of the token (the reset), which weakens ruling 12-13
  condition 3 → **W2′ or W3**.
- Core/compat consistency: no compat surface → neutral.
- Plugin-first: no extension point → neutral.
- ScriptSession boundary: no mutation path added → neutral.
- Concurrency by ownership: single writer of the token — W2′ (one write) and W3 (one write at construction); W2 has
  two → **W2′ or W3**.
- Security by structure: W2 leaves the teardown-then-other-World path with heap wrappers resolving in the new World;
  W2′ and W3 close it by a release-build refusal → **W2′ or W3**.
- Ideal over pragmatic: B1's final form is "by construction" → W3 is closest in form, but still needs the bind-time
  compare (above) and is replaced by B1; W2′ holds the same guarantee with no intermediate constructor shape. The
  number of tests to migrate is not a constraint (architect R-1) → **W2′** (W3 not rejected on cost; it adds no
  guarantee).
- One issue, one way: one detector, one write; W2's reset is a second path into the same state → **W2′**.
- TODO 先送り禁止: B1 deletes the check (receiver: B1 §8 line, L-1) → neutral.

**Recommendation: W2′** **[principle: ECS-native first (B1 invariant); Security by structure; One issue, one way]**.
No line picks W2; W3 vs W2′ splits only on form, not guarantee, and W2′ is chosen without a cost argument.

**The token is not the retracted world_id — conditions (ruling 12-13, all four, held by structure):**

1. Compared at one place only (`HostData::bind`). No wrapper, cache key, component or table row holds it; no entity
   resolution reads it.
2. No accept branch: a different World panics (release builds too); there is no scrub-and-continue.
3. Held by structure, not comment: `elidex-ecs` exposes **no getter** for the token. It exposes an opaque
   `WorldBinding` (default = unset; no public constructor of a set value, no reset, no accessor) and one method,
   `EcsDom::claim_binding(&self, &mut WorldBinding)` (NEW), which sets an unset binding and panics on a set one that
   differs. The token value therefore never leaves `elidex-ecs`; `HostData` stores a `WorldBinding`, not a token. A
   trip-wire test pins `claim_binding` to exactly one non-test call site (`HostData::bind`). C1 decides the spelling.
4. Deleted by B1 when the `Vm` is bound to its agent's World by construction (B1 §8 line, L-1). Written as "an
   early check of B1's invariant", not "interim until B1".

**User gate on C1.** The reading in 1–4 is ruling `rulings/2026-12-13-world-token-vs-world-id-retraction.md` r1, which
carries a **user gate** (overturn suspicion of CLAUDE.md exception (a) "world_id discriminator は撤回済", user-approved
text, PM 1720) and a **second opinion** (`second-opinion/2026-12-13-world-token-vs-world-id-retraction.md@r1`, answer
pending). **C1 does not take effect — no C1 implementation, no C1 plan-review — until the user approves that gate.**
C2–C4 keep rows across brackets only because C1 holds I-world; if the user does not approve, the umbrella goes back to
the architect (no other mechanism in §3 is admissible for entity-holding rows).

Token shape (C1 decides the spelling): minted from a process-wide atomic counter in `EcsDom::new`
(`crates/core/elidex-ecs/src/dom/mod.rs:189`); `EcsDom` is not `Clone` (`:77`), so two Worlds cannot share a token.

## §3a. Contract with PR-0 (X35)

PR-0 = `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` (PR-0a guard, PR-0b the 17 `ObjectId` stores).
The two programs solve one problem in two places; this section fixes who owns what. **[principle: One issue, one way]**

- **K1 — one clear site at document release: PR-0a's `Vm::release_document_state` (NEW, PR-0a)** (PR-0 D6, `:526-:541`; not in
  `crates` at `2a94dfc0` — `git grep -n release_document_state -- crates` = 0, control: the same expression hits the
  PR-0 plan 27 times). Every table this umbrella moves off `Vm::unbind` (C2: u4, u2c; C3: u6a, u6b, u10b; C4: u2a, u2b,
  u2d) moves **into `release_document_state`**, reached by P1–P4 through the guarded `teardown_document` and by P5–P7
  through the `Drop` backstop (PR-0 D3-1). No child adds a clear at bind or anywhere else. C1 adds nothing to
  `release_document_state` (W2′ has no reset).
- **K2 — one rule for moving a table off the bracket end**: PR-0's rule "`Vm::unbind` is not the end of the document"
  (PR-0 §1.3 goal 4, D1 judgment table) is the only rule; this umbrella's §4 census applies it to the entity-holding
  rows PR-0 left to receivers (PR-0 §1.3 out-of-scope, `:131-:133`). Children add their rows to the same taxonomy
  class (`LC:411`, heading word "Wrapper-lifetime taxonomy" kept, PM 1720) — no new class.
- **K3 — the structure that keeps N4 after both land is C1's bind-time refusal**, owned by VM P4 (this umbrella)
  until B1 deletes it. It covers every path including the `Vm` API and the harness; it refuses a World swap with or
  without teardown (W2′).
- **K4 — PR-0b's pins stay, as verification, not as a second mechanism.** The per-path pins (PR-0 D3-5, §6 D-4, S3)
  check "a new document gets a new VM" (old realm globals invisible) — a property C1 does not check (C1 would accept a
  same-World rebind for a new document). They remain, together with PM 12-12's rule "a PR that adds a
  document-switching path adds its pin". Owner: PR-0's lane (CI/tools → driver of PR-0b) for the pins; VM P4 for the
  check.
- **K5 — order**: PR-0a → C1 (PM Q3). C2 / C3 do not wait for PR-0b (different tables, same rule); both rewrite
  `Vm::unbind` and the taxonomy comment, so whichever lands second rebases the comment (landing order is the PM's).
- **K6 — corrections to the PR-0 plan, listed as landing obligations (not made here; L-5 in §7)**: §9's rejection of
  "detect at `Vm::bind`" and D3-5's "not re-taken" are narrowed to the detect-and-*accept* form; D3-2's P10 note and
  §1.2 N4 gain the C1 refusal. All conditional on the user gate above.

## §4. Census — every table `Vm::unbind` clears (the first job)

"Backs content" = a JS-reachable object's spec-observable state lives in the row.

**Step 0 (Rev 2).** Measured with a scratch test module (not committed) that drives the production bracket shape on
one engine and one `EcsDom`: `HostDriver::with_bound` + `ScriptEngine::eval` (= `PipelineResult::eval_script`,
`crates/shell/elidex-shell/src/lib.rs:323`) and `script_dispatch_event` in a bracket (= `dispatch_event`,
`:309`); bracket 1 stores the object on `globalThis`, bracket 2 reads it. Run: `rustc 1.99.1 (58cf8f9c3
2026-10-13)`, `cargo test -p elidex-js --all-features step0_probe`, 14 probes, exit 0, on the merged head
(`2a94dfc0`) plus the scratch module. Values quoted are `b1 → b2`. "**[measured]**" below means this run unless it
names L1.

**Not measured, and why:** the driver stopped all cargo for this lane during Step 0 (disk at 8 GB, no cargo slot from
the PM), before (i) the instrumented full-suite run for Step 0 (c) (which VM tests bind a second `EcsDom`, with or
without teardown — the R-1 (a) list) and (ii) the re-run of the u10b probe that records the root *inside* bracket 1.
The scratch test module and the instrumentation diff (a `WorldToken`-like counter in `EcsDom::new` and a log line in
`HostData::bind` on a token change, split by "teardown since the last bind") are kept in the designer's scratchpad for
the next run; they are not in the tree. Those cells stay **[read]** / unmeasured and are named in §5 Step 0.

| id | Table(s) — clear site | Key → value | Backs content? | Refs entities? | Observable today in the next bracket | Decision |
|---|---|---|---|---|---|---|
| u1 | mutation dispatcher; transient MO registrations — `LC:37`, `:48` | hook on `EcsDom`; registrations on entities | no (registration; transient entries are delivery-cycle-ephemeral, `LC:38-:47`) | yes | none for held objects | out; dispatcher lifetime is C4's question (I-dispatch) |
| u2a | `live_range_registry`, `range_instances` — `LC:49`, `:55`; `bind` re-pairs a fresh registry (`vm/vm_api.rs:281`) | `RangeId` → `Range` (boundary `Entity`s); `RangeId` → `ObjectId` | yes (Range boundary points) | yes | `startContainer === body, endOffset, collapsed` = `true,1,false` → **throws** `InvalidStateError` "the Range has been detached"; `setStart` in a third bracket throws the same **[measured]** | **in → C4** (X13 boundary) |
| u2b | `node_iterator_states_shared`, `node_iterator_instances` — `LC:50-:53`, `:57` | `u64` → `NodeIteratorState`; `u64` → `ObjectId` | yes (root, reference, pointerBeforeReference) | yes | `referenceNode,pointerBefore,root` = `BODY,false,true` → **throws** TypeError "the iterator has been detached"; `nextNode()` throws the same **[measured]** | **in → C4** |
| u2c | `tree_walker_states`, `tree_walker_instances` — `LC:54`, `:56` | `u64` → `TreeWalkerState`; `u64` → `ObjectId` | yes (root, currentNode) | yes | `currentNode,root` = `I,true` → **throws** TypeError "the walker has been detached"; `parentNode()` throws the same **[measured]** | **in → C2** (no pre-remove steps, DOM §6.2; field doc `vm/host_data/mod.rs:383-:389`) |
| u2d | `selection_state`, `selection_instance`, `selectionchange_pending` — `LC:62-:64` | `Option<SelectionState>` (holds `RangeId`s); `Option<ObjectId>`; flag | yes (the document's unique selection) | via u2a | `rangeCount` `1` → `0`; `getSelection() === s` → `false`; held `s.rangeCount` → `0` **[measured]** | **in → C4** |
| u3a | host pointers, global `entity_bits` — `LC:71`, `:100` | raw pointers | no (restored at bind) | — | none | out (the bracket itself) |
| u3b | `bind_epoch` bump — `bind.rs:126` | `u32` compared by StaticRange | yes (StaticRange "valid", exposed as VM-defined `isValid()`, `vm/host/static_range_proto.rs:88-:89`) | — | `isValid()` `true` → `false` (`startContainer` identity kept) **[measured]** | **in → C1**: replaced by the W2′ check; `bind_epoch` deleted |
| u4 | `live_collection_states` — `LC:111` | `ObjectId` → `LiveCollection` (`Entity`, `Vec<Entity>`) | yes (static NodeList, live NodeList / HTMLCollection) | yes | `querySelectorAll`, `children`, `childNodes`, `getElementsByTagName`, `table.rows`, `select.options` lengths `2,2,2,2,1,1` → `0,0,0,0,0,0`; `qsa.item(0)` → `null` **[measured]** (static NodeList also L1). Unbound read of a held `select.options` today: `0,null` **[measured]** — only because the row is gone; `html_options_collection.rs:101` has no bound gate of its own, so C2 must add one when the row survives | **in → C2** |
| u5 | `wrapper_store` secondaries — `LC:149-:156` | `WrapperKey` → `ObjectId` | identity cache — **except the 2D context kinds** (below) | yes | element wrapper: identity and content kept (`el === body.firstChild` true; primary kind). `classList`, `validity`: content kept, identity lost (`cl === el.classList` false, `v === inp.validity` false); `dataset` / `style` / `Attr` content kept **[measured]**. **Canvas 2D context: content lost** — held `g.fillStyle` and `g.fillRect()` throw TypeError "Illegal invocation" in bracket 2 (the receiver must match the current `Canvas2dContext` registration, `vm/wrapper_intern.rs:94-:99`) **[measured]**; `OffscreenCanvas2dContext` has the same receiver rule **[read]** | identity kinds: out → `#11-cross-batch-wrapper-identity`. **2D context kinds: in-scope by the ruling's property test → C2 (Q6)** |
| u6a | `touch_states`, `touch_list_states` — `LC:170-:171` | `ObjectId` → `TouchState` (target `ObjectId`); `ObjectId` → `TouchListState` | yes (Touch attributes, TouchList items) | yes (target wraps an entity) | `identifier,clientX,target===body,list.length` = `7,3,true,1` → `0,0,false,0`; read while unbound → `0,0,0` **[measured]** (after C3: held values, also while unbound for VM-only fields — Q2) | **in → C3** |
| u6b | `data_transfer_states` — `LC:169` | `ObjectId` → `DataTransferState` (`drag_image_entity`) | yes (drag data store) | yes | script-constructed `DataTransfer`: `getData,types.length,items.length,dropEffect` = `x,1,1,copy` → `'',0,0,none` **[measured]**; UA drag store unmeasured (needs a UA drag) | **in → C3**, per drag-data-store mode (HTML §6.11.2) |
| u7 | IDB transaction abort + 7 state maps — `LC:183-:196` | `ObjectId` → state | yes | no | — | out → PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`, `...pr0...md:347`) |
| u8 | `cache_handle_states` — `LC:203` | `ObjectId` → names | yes | no | — | out → PR-0b (`...pr0...md:348`) |
| u9 | SW worker-side dispatch state — `LC:208-:212` | event / client snapshots | per-dispatch transient | no | — | out → PR-0 u9 (`...pr0...md:349`) |
| u10a | MO pending records — `LC:298` | per-observer record queue (`Entity`s) | yes (`takeRecords()`) | yes | at the end of an eval bracket whose last statement mutates, and of a `dispatch_event` bracket whose listener mutates: `has_pending_records()` = `false` before unbind; next bracket `takeRecords().length` = 0 with the callback having run **[measured]** — the bracket's own checkpoint drains it | **out**, with a pin (C3 adds the two cases as tests that assert empty at bracket end) |
| u10b | IO explicit root — `LC:299` (`crates/api/elidex-api-observers/src/intersection/mod.rs:248`) | `RegisteredObserver.init.root: Option<Entity>` | yes (IO §2.2 `root`; elidex installs no `root` getter — `vm/host/intersection_observer.rs` has none) | yes | after `new IntersectionObserver(cb, {root: body})`: root absent in the next bracket and after unbind **[measured]**; root present inside bracket 1 not measured (cargo stopped) — the code sets it at construction **[read]** | **in → C3** |
| u10c | CE reaction queue — `LC:325` | transient queue | no | yes | queue length 0 at the end of an eval bracket that upgraded and connected custom elements (reactions ran: `connectedCallback` count 2) **[measured]** | out (transient; C3 pins empty at bracket end) |
| u11 | slot-change signals, notify-MO microtask + flag — `LC:347-:354` | transient queue | no | yes | `pending_slot_change_signals` 0, notify flag false, microtask queue 0 at the end of the same bracket **[measured]** | out (transient; C3 pins empty at bracket end) |
| u12 | Storage instance cache `LC:357`; `session_storage` / `fallback_local_storage` `LC:458-:459` | origin / session data | yes (sessionStorage) | no | sessionStorage emptied per bracket | out → `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`) |
| u13 | `crypto` singleton slot — `LC:364` | payload-free | no | no | none | out (taxonomy class 1, `LC:411-:427`) |
| u14 | wasm 7 — `LC:483-:489` | `ObjectId` → payload | yes | no | — | out → PR-0b (`...pr0...md:354`) |
| u15 | `CryptoKey` 2 — `LC:498-:499` | `ObjectId` → key | yes | no | — | out → PR-0b (`...pr0...md:355`) |

In scope: u2a–u2d, u3b, u4, u6a, u6b, u10b, and the 2D context kinds of u5 (Q6). Out: u10a, u10c, u11 (measured
empty at bracket end; pinned by C3). Pins that encode today's per-bracket loss and that children flip:
`vm/tests/tests_selection.rs:867` (`add_range_unregistered_range_after_rebind_throws_invalid_state`, same `dom` — C4
flips it). `vm/tests/tests_shadow_dom/events.rs:388` binds a **second** `EcsDom` (`next_dom`, `:410`) after a plain
`unbind` — under W2′ it panics at bind; C1 migrates it to a new `Vm` **[read]**. The full list is Step 0 (c), not yet
measured.

**(b) out-of-bracket World mutation (input to C4)**: `session.flush(&mut dom)` applies buffered mutations outside any
bracket (`crates/shell/elidex-shell/src/lib.rs:619`, `:625`; `pipeline.rs:155`), with no dispatcher installed **[read]**.
VM-native `innerHTML` does not use that buffer: applied inside the bracket (`firstChild` = `I`, 2 children), and the
following unbracketed `session.flush` returned 0 records **[measured]**. Producers that do buffer
(`elidex-dom-api` `element/markup.rs:56`, `:117` call `record_mutation`) were not traced to a production caller **[read]**.
So the "no out-of-bracket World mutation" proof is not available from the code shape; C4 takes the dispatcher-lifetime
route (architect note 3).

## §5. Children (terminal slices)

Order: **Step 0 (rest) → PR-0a → C1 (user gate) → {C2, C3} → RC-1a → C4**. Each child's first commit is a red test on
the production path (two `PipelineResult` brackets on one pipeline — `eval_script` then `eval_script`, and
`eval_script` then `dispatch_event` / `drain_timers`, `crates/shell/elidex-shell/src/lib.rs:323`, `:309`, `:348`),
then the fix in the same PR. Plan-review per child before implementation. Every clear a child moves goes into
PR-0a's `release_document_state` (§3a K1).

- **Step 0 (no PR).** Done in Rev 2 except: (c) the list of VM tests that bind a second `EcsDom`, split into
  "without teardown" and "after teardown" (both panic under W2′; the list is what C1 migrates to a new `Vm`), and the
  u10b in-bracket root. Both need one cargo run (the instrumented full `elidex-js` suite + the probe) when the PM
  grants a cargo slot; the result goes into C1's plan, not a Rev 3 of this umbrella (the decision in §3 does not
  depend on the count — architect R-1: "移す test の数は設計の制約にしない").
- **C1 — World binding + bind-time refusal (W2′); delete `bind_epoch`.** **Gated on the user (§3).** Tables: u3b.
  Adds the opaque `WorldBinding` + `EcsDom::claim_binding` in `elidex-ecs` (no token getter), a `WorldBinding` field in
  `HostData`, the call in `HostData::bind`; **no reset anywhere**. StaticRange validity uses the bound-World invariant
  + `dom.contains`. Red tests: `StaticRange` validity across two shell brackets (today `true` → `false`, §4 u3b);
  `#[should_panic]` VM tests for a different World without teardown **and** after `teardown_document`; a trip-wire
  test that `claim_binding` has one non-test caller. Migrates the Step 0 (c) tests to a new `Vm`. Deps: PR-0a lands
  first (PM Q3), user approval. Acceptance: `git grep -n bind_epoch -- crates` = 0; no reset of the binding exists.
- **C2 — collections, TreeWalker, 2D context secondaries.** Tables: u4, u2c, and (Q6) the `Canvas2dContext` /
  `OffscreenCanvas2dContext` secondaries of u5 — clears move from `Vm::unbind` to `release_document_state`. Red test:
  L1's A/B scripts on `eval_script` × 2, the six collection kinds of §4 u4, a TreeWalker across `eval_script` →
  `dispatch_event`, a held 2D context. Keeps `collection_methods_after_unbind_return_safe_defaults` green (I-unbound)
  and audits every reader of the kept tables; `vm/host/html_options_collection.rs:101` gets its own bound gate (§4
  u4). Deps: C1.
- **C3 — event-borne and observer state.** Tables: u6a, u6b, u10b. Touch attributes persist (Touch Events §3),
  VM-only reads return the held value while unbound (PM Q2); DataTransfer per drag-data-store mode — a
  script-constructed `DataTransfer` keeps its store, a UA drag's store follows HTML §6.11.2, not bracket end; IO root
  fixed at construction (IO §2.2). Adds the empty-at-bracket-end pins for u10a / u10c / u11 (§4). Deps: C1.
  Independent of C2 and of PR-0b (PM Q3).
- **C4 — Range, NodeIterator, Selection (own per-PR plan memo).** Tables: u2a, u2b, u2d. **Deps: C1, Step 0, and
  RC-1a landed (PM Q4)** — the Range contents program (`docs/plans/2026-11-range-contents-program.md`) RC-1a defines
  `LiveRangeRef` (registry `Arc` + `RangeId`) and today `bind` rebuilds the registry each bracket
  (`vm/vm_api.rs:280-:283`); C4's plan assumes how a `LiveRangeRef` is obtained after RC-1a and changes only the
  registry's lifetime. I-dispatch: the out-of-bracket proof is not available (§4 (b)), so C4's plan starts from
  "dispatcher lifetime = the span the `Vm` is bound to its World" (architect note 3) and decides how the unbracketed
  `session.flush` mutations reach kept rows. The dispatcher carries seven consumers (`vm/vm_api.rs:298-:300`
  comment); C4's plan names, as dispatcher surfaces it must keep: the RC slices it touches (X13), **#1015**
  (`#11-mutation-transient-registration-fidelity`, landed — the transient MutationObserver registrations of u1) and
  **X41** (`#11-normalize-mutation-records`, normalize's records ride the same dispatcher). Owner stays VM P4
  (ruling 5).

**B1 hand-off**: B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) deletes `WorldBinding` and its check once a
`Vm` is bound to its agent's World by construction (ruling 6, ruling 12-13 condition 4), and its §8 "`bind_epoch`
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

Deferrals, each with its receiver: u5 identity kinds → `#11-cross-batch-wrapper-identity`; u7 / u8 / u14 / u15 →
PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`); u9 → PR-0 plan u9 (`...pr0...md:349`); u12 →
`#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`); `isValid()` removal →
`#11-range-interface-prototype-chain` (`vm/host/static_range_proto.rs:89`); Range/NodeIterator/Selection → C4 (this
umbrella); Step 0 (c) and the u10b in-bracket root → C1's plan (§5); `WorldBinding` deletion → B1 (§5).

Landing obligations (**listed, not made**; the PM / pmo applies, children make the repo-file ones in their PR):

- L-1 (C1's PR): B1 plan §8 `bind_epoch` bullet (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:681`) → discharged
  by C1; add one line to B1's §8 list: "delete `WorldBinding` / `claim_binding` (the early check of §1.2's invariant)".
- L-2 (C2's PR): `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md:342` — annotate the
  "same-DOM-safe to keep clearing" premise as superseded by this slot (ruling).
- L-3 (each child): `LC:411-:434` Wrapper-lifetime taxonomy class 3 text (it names touch caches as per-turn) and the
  unbind comments rewritten as the rows move. **The exact words "must be cleared on unbind" must survive**: CLAUDE.md
  exception (a) points at them with `git grep -n 'must be cleared on unbind' -- crates/script/elidex-js`. Today they
  are at `LC:159` (touch / DataTransfer — C3 moves those rows) and `LC:175` (IDB / wasm — PR-0b rewrites it). The PR
  that would remove the last occurrence moves the phrase to the comment on the `wrapper_store` retain (`LC:147-:156`),
  the entity-keyed per-VM identity clear that stays on `Vm::unbind` until `#11-cross-batch-wrapper-identity` and is
  the clear exception (a) is about; acceptance: the grep above returns ≥ 1 line, on that comment. The alternative
  (edit CLAUDE.md) is a user gate — Q7.
- L-4 (PM): ledger row of `#11-unbind-clears-held-object-state` → this umbrella; PR-0 plan u2/u4/u6/u10 "受け手あり"
  rows point here; `dependency-order.md` X24(ii) cell names the children and the edges PR-0a → C1, RC-1a → C4
  (architect adds them at PASS).
- L-5 (C1's PR, after the user gate; §3a K6) — corrections to `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md`:
  - §9 (`:884-:886`), "`Vm::bind` で前と違う文書かを検出して…": keep the rejection for detect-and-*clear* (W1); narrow
    the reason "検出を足すと撤回した機構を別の名前で作る" to the accept branch (ruling 12-13); replace "文書の同一性を
    表す値が無い" with a pointer to C1's `WorldBinding` (one value at the World grain, compared only at bind).
  - D3-5 (`:469-:489`), "§9 が棄却した「bind で検出する」案は取り直さない": add that C1's refusal is not that案 and
    holds the World-swap half of N4 structurally; the pins stay as verification of "new document = new VM" (§3a K4).
  - D3-2 P10 note (`:450-:454`): after C1 the sequence bind A → unbind → bind B panics at bind B, with or without
    teardown, so the "operation newly reaches B" case no longer exists.
  - §1.2 N4 (`:96-:103`): "PR-0b はそれを test の pin で構造として保つ" → the World-swap half is held by C1's check,
    the per-path half by the pins.
  If PR-0b has not landed when C1 lands, the PR-0b driver applies the same text in PR-0b instead (PM routes).

## §8. Open questions for the PM — and answers recorded

Answered (PM 1831; architect review of `bab122bc`):

- **Q1 (World mechanism)** → architect ruling 12-13: W2 family (refuse), not W1; the token is distinct from world_id
  under four conditions (§3). Rev 2 adds W2′ and recommends it (R-1). **Open**: the ruling's user gate and second
  opinion; C1 does not take effect until the user approves (§3).
- **Q2 (I-unbound reading)** → PM: invariant (iii) does **not** extend to reads that need no DOM lookup (e.g.
  `Touch.identifier`); such reads return the held value while unbound. Written into I-unbound (§1) and C3.
- **Q3 (order vs PR-0a)** → PM: edge PR-0a → C1; C2 and C3 do not wait for PR-0b. Written into §3a K5 and §5. Note:
  under W2′ C1 no longer edits `teardown_document`; the edge still carries the "one clear site exists" premise that
  C2–C4 build on (architect: "技術の辺"), so it stays.
- **Q4 (C4 and X13)** → PM: edge RC-1a → C4. L3: `LiveRangeRef` depends on bind's `live_range_registry` and touches
  the same files and state, so C4's per-PR plan assumes how `LiveRangeRef` is obtained after RC-1a lands. Written into
  §5 C4.
- **Q5 (Step 0)** → PM: Rev 2 carries Step 0's measured results, then one architect re-review, then plan-review.
  Done except the two items the cargo stop left (§4, §5 Step 0).

New for the PM:

- **Q6 (scope: 2D context secondaries).** Step 0 found that a held `CanvasRenderingContext2D` stops working after a
  bracket (TypeError "Illegal invocation", §4 u5) because the receiver check reads the `wrapper_store` secondary the
  unbind retain drops. By the ruling's property test ("backs the content of a JS-reachable object") it is in scope;
  Rev 1 routed all of u5 to `#11-cross-batch-wrapper-identity`. *Proposed*: C2 moves the two context kinds (and only
  them) out of the unbind retain; identity-only kinds stay with `#11-cross-batch-wrapper-identity`. Needs the PM's
  scope confirmation (and the architect's at re-review).
- **Q7 (CLAUDE.md pointer).** Keep the exact words "must be cleared on unbind" on the `wrapper_store` retain comment
  (L-3), or raise a CLAUDE.md edit of exception (a)'s grep pointer to the user? *Proposed*: keep the words (no user
  gate needed; the retain is the clear the pointer is about).
- **Q8 (cargo slot).** One `elidex-js` run (instrumented full suite + probe) for Step 0 (c) and the u10b cell, before
  C1's plan-review. Needs a slot and disk.

Forwarded to plan-review (architect note 6, not decided here): whether the release-build panic at bind is the right
fail-closed form (Security / Concurrency axes); §6 section numbers.

## §9. Revision log

| Rev | Item | Where fixed |
|---|---|---|
| 2 | Architect R-1 (W2′ missing; W2's reset leaves a later bind to another World) | §3: W2′ added and recommended; W2/W2′/W3 lens; why W2's reset does not fit B1; §2 `window_entity` edge closed; §5 C1 (no reset, both `should_panic` cases) |
| 2 | Ruling 12-13 condition 3 (restrict where the value can be read) | §3 condition 3: opaque `WorldBinding`, no getter, one caller pinned by a trip-wire |
| 2 | Ruling 12-13 user gate + second opinion | Header, §3 "User gate on C1", §5 C1, §8 Q1 |
| 2 | Architect R-2 (PR-0 interface as a contract) | §3a K1–K6; §7 L-5 (PR-0 §9 / D3-5 / D3-2 / N4 corrections, listed not made) |
| 2 | PM Q2 | §1 I-unbound, §4 u6a, §5 C3, §8 |
| 2 | PM Q3 | §3a K5, §5 order, §8 |
| 2 | PM Q4 (RC-1a → C4, L3's `LiveRangeRef` dependency) | §5 order and C4, §8 |
| 2 | PM Q5 / architect note 1 (Step 0 first) | §4 measured cells and "not measured, and why"; §5 Step 0; §8 Q8 |
| 2 | Architect note 2 (#1015, X41 as dispatcher surfaces) | §5 C4 |
| 2 | Architect note 3 (I-dispatch direction) | §4 (b) measured/read; §5 C4 |
| 2 | Architect note 4 ("must be cleared on unbind" pointer) | §7 L-3, §8 Q7 |
| 2 | Architect note 5 (Q2 boundary) | §8 Q2 |
| 2 | Architect note 6 (release assert, §6 numbers) | §8 "Forwarded to plan-review" |
| 2 | Step 0 finding: 2D context kinds lose content | §4 u5, §5 C2, §8 Q6 |
| 2 | Base merge (#1018, #1019) | Header |
