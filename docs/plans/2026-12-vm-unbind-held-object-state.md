# VM P4 — held-object content across same-document bind brackets (umbrella plan)

**Rev 2.7** (2026-12-25): the engine-independent functions C2 adds are in the layering table of §5b (§9).
**Rev 2.6** (2026-12-25): what C2's plan (`2026-12-vm-unbind-c2-kept-rows.md`) found missing here, two readers and one pin (§9).
**Rev 2.5** (2026-12-19). Rev 2.4 `d0305ccf` got a single re-check (C4 region CRIT 0 / IMP 1 / MIN 4, rest
MIN 1). Rev 2.5 folds its findings, the architect's ruling
`2026-12-19-always-live-dispatcher-waits-for-render-constructs.md` r2 (adopted, PM 1900: **C4 waits for BX-3 and
BX-4**), PM 1894 (Q23–Q25), PM 1904 (the World token is a
component inside the hecs World), the corrections from C1's plan, and the driver's decisions D7 and D9. A delta check
of the result (CRIT 0 / IMP 1 / MIN 6) is folded too. The earlier rounds are in §9. Base: `origin/main`
`3504ad0a`, merged into the branch. Of the `crates` files main changed since `30ef1bfa` (`git diff --stat 30ef1bfa
HEAD -- crates`: 11 files) this memo cites lines in one, `vm/host/mutation_observer.rs`, and the cited lines did not
move; every other `file:line` cite stands as read at `30ef1bfa` or later. A cite pinned to a named sha says so.
Slot `#11-unbind-clears-held-object-state` (Owner VM P4 = JS/VM, Re-eval-date **2027-01-31**, trigger: PR-0a landed
and Q1 approved — PM 1843 Q12; Q1 was approved in PM 1858, so what remains is PR-0a's landing; registered PM 1788).
Authority for scope, invariants and order: architect ruling
`2026-12-12-held-object-state-across-same-document-brackets.md` r1 (adopted, PM 1788; below "the ruling"), with the
prior ruling `2026-12-11-unbind-clear-scope.md` r2 (PM 1719) and, for §3 only,
`2026-12-13-world-token-vs-world-id-retraction.md` r2 ("ruling 12-13"; **approved by the user, PM 1858**; six
conditions, §3). All live in the PM's handoff tree (`handoff/architect/rulings/`), not in this repository. Cell
X24(ii) of the PM's `dependency-order.md` (v67) is this slot. Revision log: §9.

**Next gate**: path + head to the PM → the driver picks the re-review scope from §9's structural / design marks →
the PM's go. Edge-dense (§2): every child C1–C4 gets its **own per-PR plan memo**, plan-reviewed before its
implementation (§5a lists what each memo must settle).

**Family placement.** Outside the VM-P4 family (`docs/plans/2026-07-vm-p4-*.md` glob does not match); links nothing
in it.

Paths are relative to `crates/script/elidex-js/src/` unless they start with `crates/` or `docs/`. `LC` =
`vm/lifecycle.rs`. The `u`-ids reuse the census ids of `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md`
§4 (`:341-:355`, cited there at an older base) so the two plans name the same rows; lines are re-read here at
the merged tree. Each decision ends with its rung: **[spec]** / **[principle: <name>]** / **[measured]** / **[read]**
(read in code, not run) / **[VM-defined]**.

Names of other programs, by slot id (the PM's `dependency-order.md` row in parentheses): PR-0 = the document-lifetime
PR of the WebCrypto in-parallel program `#11-webcrypto-ops-not-in-parallel` (X35); PR-0a = its guard,
`#11-teardown-document-bind-without-unbind-guard`; PR-0b = its store move,
`#11-wasm-objects-lose-storage-across-bind-brackets`; the Range contents program
`docs/plans/2026-11-range-contents-program.md` = slots `#11-range-full-impl` et al. (X13), whose slice RC-1a is
planned in `docs/plans/2026-12-range-rc1a-containment-live-range-ref.md` (branch `range-rc1-plan`, `c44ba7a9`, not
landed); `#11-normalize-mutation-records` (X41, Owner DOM-Codex); **BX-0 … BX-5** = the slices of
`#11-render-constructs-in-dom-tree` (X33), `docs/plans/2026-12-render-constructs-out-of-dom-tree.md` §5 — BX-3 (Owner
Layout) takes generated content out of the DOM tree, BX-4 (Owner L1) takes table fixup out of it. Note: X13's own program has a slice also named
"C1" (`RC-2a → C1 → RC-4`); in this memo C1 always means this umbrella's child.

## §1. Problem and scope

**Defect.** `Vm::unbind` (`LC:15`) runs at the end of every bind bracket. The shell opens a separate bracket per
turn on the same document and the same VM (`git grep -c 'with_bound(' --` `crates/shell/elidex-shell/src/lib.rs` = 13,
`crates/shell/elidex-shell/src/pipeline.rs` = 3 at the merged tree; the ruling read 7 of them in `lib.rs:315-:426` at
`defa0ba5`), and the guard's `Drop` always reaches `Vm::unbind` (`engine.rs:430-:448`). `unbind` clears tables that
back the content of objects JS still holds, so a held object reads differently in the next bracket of the same
document: L1 measured a `querySelectorAll` NodeList going from length 1 to 0 across two `PipelineResult::eval_script`
calls with no DOM edit (L1 note `handoff/codex-lanes/l1/nodelist-same-document-unbind.md`, base `62c6ed2d`)
**[measured, by L1]**. DOM §4.2.6 makes `querySelectorAll` return a **static** NodeList; DOM §4.2.10 says a *live
collection* operates on the actual underlying data, "not a snapshot", so a *static collection* is that snapshot and
keeps representing the same nodes **[spec]**. The live kinds (`children`, `childNodes`,
`getElementsByTagName`, `table.rows`, `select.options`) are *live collections* (§4.2.10: a view of the subtree at the
collection's root, matching its filter), so they must represent the matching nodes of that tree **[spec]**. Two parts
of this are not spec: "for as long as the object exists" is the GC's (I-gc), and "the root is resolved in the same
World across brackets" is the VM's bind model, which C1 guarantees (§3) **[VM-defined]**.

**Scope (ruling decision 3)**: by property, not by object — "the tables `Vm::unbind` clears per bracket that back the
content of JS-reachable objects". §4 is the census that decides each table; §5 the children.

**Invariants (ruling decision 4)** — names used below:

- **I-hold**: a held object's content does not change at bracket end while the same document continues.
- **I-world**: entity references from an old World are never resolved in a new World; held by type or a bind-time
  check, not a comment promise.
- **I-unbound** **[VM-defined]** (no spec models a VM without a document, and no script runs unbound in production;
  the rung is the VM's own contract). A reader of a kept table that resolves an entity, reads the DOM or may
  allocate a wrapper decides "unbound" by `host_if_bound()`, never by whether its row exists, and then gives
  **today's outcome for its kind: no child changes an unbound outcome**, with the one exception the PM decided
  (Q2) — on C3's kinds, reads served from VM-side state alone (`Touch.identifier`; `Touch.target`, an `ObjectId`
  with no DOM lookup; a `TouchList`'s items; a script-constructed `DataTransfer`'s store) return the held value.
  Today's outcomes, as a description and not as pins (driver decision D1, narrowed by PM 1872 (c)): collections
  return safe defaults (`collection_methods_after_unbind_return_safe_defaults`,
  `vm/tests/tests_dom_collection.rs:633`); TreeWalker and NodeIterator readers throw their "detached" TypeError;
  2D context receivers throw TypeError "Illegal invocation"; Range readers throw the "detached"
  `InvalidStateError`; Selection readers throw `InvalidStateError`; `StaticRange.isValid()` is `false`. The final
  unbound outcome of entity-bodied receivers, and the receiver check itself, belong to
  `#11-vm-host-receiver-brand-check-unification` (Owner L3; PM 1872 (b)), so the children's unbound tests fix only
  "no panic, no state change" — not the exception type, not the default. "Unbound" and "rebound to the same
  document" are distinct states.
- **Released** **[VM-defined]** — a third state: after `release_document_state` a held object's row is gone
  while its wrapper is still on the heap. Production runs no script on that `Vm` afterwards (§3); the harness
  does (teardown, then a rebind to the same `dom`, `vm/tests/tests_custom_elements_lifetime.rs:186-:189`). **One
  outcome for all children: the reader's row lookup is the check, and a missing row throws** — never a panic (no
  `expect` on a kept table's row in a reader), never a silent default, and no child picks its own. The precedent
  is PR-0b's D4 (`...pr0...md:490-:509`: the brand check looks at the entry, a released wrapper throws TypeError,
  "panic も黙った既定値も返さない") **[principle: One issue, one way]**. For a gated reader the unbound gate comes
  first; a VM-only reader (C3) has only the row lookup. The exception type is D4's TypeError, except where a
  ruled text already fixes a kind's missing-row error (Range: `InvalidStateError`, PM 1838's U, §5 C4 (6)); tests
  fix "throws, no panic", not the type. Collections, `Touch`, `TouchList` and `DataTransfer` return a silent
  default for a missing row today, so a released read of them changes from a default to a throw. Confirmed by PM
  1894 (Q23). State that is not keyed by a held object (`selection_state`, the IO explicit root, the queues) has no
  receiver to check: released, it is in its initial state.
- **I-gc** (existing, kept): a table row lives no longer than its key object (GC prune, `vm/gc/prune.rs:188`,
  `:413-:460`).
- **I-dispatch** (existing, for Range / NodeIterator): every DOM mutation that moves a live range boundary or a
  NodeIterator's reference reaches the state, whoever makes it — and only DOM mutations do. What rendering writes
  for its boxes is not a DOM mutation, although today it goes through the same chokepoints (§5 C4 Landing). The
  sources are all of them, not only removal:
  *insert* and *remove* (DOM §4.2.3; remove runs the *live range pre-remove steps*, §5.6, and the *NodeIterator
  pre-remove steps*, §6.1), *replace data* (§4.10), *split a Text node* (§4.11) and `normalize()` (§4.4) each update
  live ranges **[spec]**. DOM §4.2.3 *move* is a further source in the spec — steps 9–10 run the same two pre-remove
  steps, and step 18, when child is non-null, increases the offsets of live ranges in newParent **[spec]** — but it
  is not implemented: elidex has no `moveBefore` (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`; the only
  move entry is a `#[cfg(test)]` slot-step fixture, `:238-:242`), so it is not a source today **[read]**. Its
  receiver is `#11-dom-atomic-move` (Owner L3), which owns each subscriber's handling of a move, live ranges and
  NodeIterators included. One gap is older than this umbrella: the chokepoints fire nothing for a node whose parent
  is a shadow root (§5 C4 (3) item 1; its live range half is `#11-shadow-tree-live-range-tracking`;
  its custom element half, and a NodeIterator's on removal, are `#11-ce-reactions-shadow-root-direct-child`). I-dispatch is
  about the mutation dispatcher only; MutationObserver records travel on another channel (§5 C4).

**Out of scope**: wrapper identity (re-getting returns the same wrapper) — `#11-cross-batch-wrapper-identity`; the 17
`ObjectId` tables PR-0b moves (§4 u7/u8/u14/u15); cross-agent / B1 World structure; **a held `Attr` across brackets**
(PM 1863) — `#11-dom-api-attr-entity-model-unification` (Owner L3; §5 C2 says why, and what C2's PR leaves at the
site); **MutationObserver records of attribute changes made by code that does not go through the record-producing
seam** (the dialog close; correction to PM 1843) — `#11-method-driven-attribute-records` (Owner L3; §5 C4).

**Lens** (one line per CLAUDE.md principle; which option each picks for "where do the in-scope clears go"):

- Supreme goal / rung order: spec says held content persists → move the clears off the bracket end, now (ruling 6).
- ECS-native first (exception (a), #939 text): the clear guards World change, not bracket end; per-table judgment →
  per-table census (§4), clears at World change only. An `Attr`'s state belongs on the `Attr` entity (the
  unification slot), so this umbrella does not stretch the per-VM `Attr` side map across brackets (PM 1863).
- Core/compat consistency: no compat surface involved; `StaticRange.isValid()` is a VM-defined exposure, not core
  (§4 u3b).
- Plugin-first: no extension point is added (neutral).
- ScriptSession boundary: no new mutation path; Range / NodeIterator boundary updates stay in the dispatcher, and
  custom element reactions get one producer there in place of two (C4, D4).
- Layering mandate: an algorithm a child adds or moves (StaticRange *valid*) is placed by the child's plan against
  the engine-independent crates (§5b), not written fresh in `vm/host/`; C3 adds no drag data store algorithm or
  state (UA drag → `#11-ua-drag-and-drop-processing-model`).
- Concurrency by ownership: single writer unchanged; the dispatcher is installed once and lives as long as the
  `Vm` is bound to its World (C4).
- Security by structure: I-world by a bind-time refusal of another World (§3, W2′), not by the "a live `Vm` only
  rebinds the same `EcsDom`" comment (`LC:221-:222`, `:316-:318`).
- Ideal over pragmatic: fix every in-scope table, not the NodeList alone; no "interim until B1".
- One issue, one way: one World-change detector (§3) replaces `bind_epoch` (§4 u3b); one clear site — PR-0a's
  `release_document_state` — and one moving rule shared with PR-0b (§3a); the 2D context keeps its one receiver
  check (§5 C2); one outcome for a released object (§1); one producer of custom element reactions (§5 C4); rendering's
  writes are kept from the DOM consumers by the render-constructs program alone, not by a second, temporary filter
  here (§5 C4 Landing); no further `Attr` detach path is added beside the two models that exist.
- TODO 先送り禁止: every out-of-scope row names a receiver (§4, §7).

All lines pick the same direction. Inside §3 the lens picks W2′ over W2 and W3; the user approved that reading
(ruling 12-13 r2, PM 1858).

## §2. Coupled invariants (edge-dense enumeration)

Five axes (I-hold, I-world, I-gc, I-unbound, I-dispatch) → ≥3 intersect, so this is Edge-dense work (CLAUDE.md)
**[principle: Edge-dense work]**. Each pair in one line:

| Pair | Intersection (what must hold where both apply) |
|---|---|
| I-hold × I-world | Rows survive a bracket only because the next bind is checked to be the same World (§3); a different World is refused before any row is read. |
| I-hold × I-gc | Surviving rows are still pruned by key mark; a held object keeps its row, a collected one loses it in the same sweep. u4 adds no keepalive edge (`live_collection_states` values hold no `ObjectId`, `vm/mod.rs:2208-:2213`). The other kept tables do hold `ObjectId` values — `range_instances`, `node_iterator_instances`, `tree_walker_instances`, `selection_instance`; a TreeWalker's and a NodeIterator's `filter_object_id` (`vm/gc/trace.rs:1060`, `:1072`); the `Touch` target; a `TouchList`'s items (`Vec<ObjectId>`, `vm/host/events_modern/mod.rs:289`, marked at `trace.rs:1024`); a `DataTransfer`'s `items_wrapper`, `files_wrapper`, each File item's `file_id` and its `file_entries` (`trace.rs:968-:990`). This list is a floor: each child's plan derives the `ObjectId` values of each kept table and states, per value, whether it is a strong edge, weak, or pruned with its key (§5a). Two kinds are **not** keyed by a held object. (1) The `wrapper_store` secondaries have no trace arm: they are marked in the root loop by `WrapperKind::mark_agent` (`vm/gc/roots.rs:349` ff) and swept by `retain()` (`vm/gc/prune.rs:249`); both 2D context kinds are `WeakViaOwnerEntity` (`vm/wrapper_intern.rs:339`) — marked while the canvas's primary wrapper is cached — so their key is an entity, and a kept registration in practice lives to document release (the primary wrapper is a strong root; bounded by the number of canvases). (2) `selection_state` has no key object (one per document) and lives to `release_document_state`; **the Range it names does have one**: the active `RangeId`'s registry entry is unregistered when the Range *wrapper* is unmarked (`prune.rs:413-:432`), and the only edge that keeps that wrapper is in the `ObjectKind::Selection` trace arm (`trace.rs:1095-:1101`), which runs only while the Selection wrapper is itself marked — and that wrapper is not a root (`prune.rs:478-:481`). What must hold: the active `RangeId`'s registry entry lives as long as `selection_state` names it. That is `#11-selection-range-unregistered-by-gc` (Owner L3; edge → C4, §5 C4 (4)). |
| I-hold × I-unbound | Rows survive while unbound, so every reader of a kept table that resolves an entity, reads the DOM or may allocate a wrapper must gate on `host_if_bound()` itself, not on row presence (§1 I-unbound). Today row absence stands in for "unbound": the TreeWalker step methods read the row (`vm/host/tree_walker_proto.rs:318`), set the filter's active flag (`:328`) and then call `host().dom()` (`:347`), whose `assert!` (`vm/host_data/engine_feature/bind.rs:158`) would panic in release builds once the row survives — so the gate goes before the active-flag write; the NodeIterator step is the same shape (`vm/host/node_iterator_proto.rs:259-:269`); `vm/host/html_options_collection.rs:101` likewise; the TreeWalker and NodeIterator `root` / `currentNode` / `referenceNode` getters return `create_element_wrapper(e)`, which asserts bound on a primary-cache miss (`vm/host/elements.rs:92-:128`). Already gated: `with_collection` (`vm/host/dom_collection.rs:420-:433`), the TreeWalker `currentNode` setter (`tree_walker_proto.rs:271`), `read_range` (`vm/host/range_proto.rs:344`), the Selection readers (`vm/host/dom_selection_proto.rs:361`, `:393`), the 2D receiver check (`vm/host/canvas/mod.rs:241`). C2 / C3 / C4 audit every reader of each kept table (§5a). |
| I-hold × I-dispatch | A surviving Range / NodeIterator row must see every DOM mutation of §1 I-dispatch, whoever makes it and whenever, and nothing else: a render pass that moves a boundary breaks I-hold on a frame with no DOM change. Today the dispatcher exists only inside a bracket (installed at `vm/vm_api.rs:325`, removed at `LC:37`) and `bind` pairs a fresh registry (`vm/vm_api.rs:280-:283`). C4 makes the dispatcher live as long as the `Vm` is bound to its World; that one change also puts the five other consumers and the custom element reactions on out-of-bracket mutations (§5 C4 (2)). It therefore waits until the render pass writes nothing the consumers hear: {BX-3, BX-4} → C4. |
| I-world × I-gc | GC may run while unbound or after a refused bind; prune is keyed by `ObjectId` only and never resolves entities, so it is World-agnostic (`gc/prune.rs:188`). |
| I-world × I-unbound | An unbound read never resolves entities (I-unbound), so it cannot alias; the World check sits at bind, the only place a World is introduced. |
| I-world × I-dispatch | A World change (with or without teardown, W2′) is refused, so a dispatcher installed in one World is never paired with registry rows of another. A dispatcher that outlives its `Vm` holds `Arc`s and ECS components only (§5 C4 (1)). |
| I-gc × I-unbound | Unbound GC must not drop rows of reachable objects (prune is by key mark, not by bound state) — today's unbound-GC behaviour for observer bindings (`LC:271-:277`) is the precedent. |
| I-gc × I-dispatch | Pruning a Range row unregisters it from the registry the dispatcher shares (`gc/prune.rs:413-:432`); a NodeIterator row is removed under the shared mutex (`:453-:469`). With a dispatcher that spans brackets both run against state a DOM mutation can touch at any time; GC and dispatch are on the one renderer thread and each consumer takes its lock in a disjoint scope (`vm/consumer_dispatcher.rs:21-:26`), and C4's plan states the lock order with prune once. A registered Range that has no wrapper yet (the selection's own range before `getRangeAt(0)`, `trace.rs:1085-:1093`) is not reached by prune; C4's plan says what unregisters it. |
| I-unbound × I-dispatch | No script runs unbound, but DOM mutations happen while the `Vm` is unbound (§5 C4 (2), writers). They must reach kept rows: the dispatcher stays installed while unbound, and its consumers hold no host pointer **[read]**. The render pass runs unbound too, and after BX-3 and BX-4 it makes no DOM mutation. |

Edges outside the five axes, named so nothing is silent: `HostData::window_entity` survives `teardown_document`
today (`LC:91-:92`; not reset in `teardown_document`). Under W2′ (§3) no `Vm` binds another World after teardown, so
the surviving `window_entity` is only ever read against the same World — the edge closes without a reset. The
transient queues u10a and u11 are empty at the end of an eval bracket **[measured, Step 0]** (§4); u10c is too, but
stops being transient between brackets once C4 lands (§5 C4 (3)).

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
- **W2 — World token, refuse at bind, reset at teardown.** `HostData::bind` records the token at the first bind and
  refuses a different one until `teardown_document` resets it. Rejected (below).
- **W2′ — World token, refuse at bind, never reset (chosen; ruling 12-13 r2, approved PM 1858).** Same check; the
  token is written once, at the first bind, and nothing resets it. A test that needs a second World builds a new
  `Vm`.
- **W3 — type**: `ElidexJsEngine::new(&EcsDom)` / `Vm::new(..)` capture the token at construction.

**Why W2's reset does not fit B1.** B1 §1.2 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:91-:104`) states "the
live `Vm` never swaps its World for a different one" with no teardown exception; under B1 a same-agent navigation
keeps the World (and the `Vm`), a cross-agent one allocates a new `Vm`. The reset exists only so that, after
`teardown_document`, the same `Vm` can be bound to another World. Production never does that: the shell has 4
production `teardown_document()` calls (`crates/shell/elidex-shell/src/app/navigation.rs:321`,
`content/navigation.rs:225`, `content/message_dispatch.rs:102`, `content/iframe/lifecycle.rs:152`; PR-0 D3 P1–P4)
and 2 test calls (`content/iframe/lifecycle.rs:808`, `:810`, the idempotence pin), and each production call precedes
a pipeline replacement, the iframe entry's drop, or the content thread's exit. Nor does a test: of the 8 elidex-js
tests that bind a second World, none does it after a teardown, and elidex-shell has none **[measured, Step 0
second run, §4]**.
And the reset leaves I-world open on exactly that path: `teardown_document` clears the tables, but wrappers on the JS
heap keep their entity bits and the realm global survives (`LC:382-:407`; PR-0 `:471`), so after reset + bind of
World B those wrappers resolve in B. W2 refuses the teardown-free swap and lets the teardown swap through while the
check makes it look covered. W2′ refuses both.

**Why not W3 now.** `bind` takes the `EcsDom` pointer on every call (`bind.rs:80`), so even a construction-captured
token must still be compared at bind; W3 removes only the "no token before the first bind" state, and adds a
construction-time intermediate form (every `Vm::new` / `ElidexJsEngine::new` call, worker VMs included) that B1
replaces again when the agent constructs World and `Vm` together. W2′ is the same guarantee with one deletion for B1.

Lens (one line per CLAUDE.md principle; W2 / W2′ / W3):

- Supreme goal / rung order: spec is silent on Worlds; rung (2) — B1's invariant — decides: W2′ and W3 encode it; W2
  encodes "until teardown" → **W2′ or W3**.
- ECS-native first (exception (a), world_id retraction): all three refuse and none marks a held handle with the
  token (no key, wrapper, row or per-node component; the World's own copy is condition 4's); W2's reset undoes the binding without destroying the `Vm`, which ruling 12-13
  condition 3 excludes → **W2′ or W3**.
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

**Decision: W2′** **[principle: ECS-native first (B1 invariant); Security by structure; One issue, one way]** —
ruling 12-13 r2, approved by the user on 2026-12-13 (PM 1858). No line picks W2; W3 vs W2′ splits only on form, not
guarantee, and W2′ is chosen without a cost argument.

**The token is not the retracted world_id — the six conditions of ruling 12-13 r2, and how this umbrella holds
each.** The approved effect: a check at the bind entry that refuses binding a second World to the same `Vm`, in
place until B1 fixes the World at construction.

1. **The value is not carried.** No wrapper, cache key, component or table row holds it, and no entity resolution
   reads it; only the bind entry reads it. (The distinction is not the number of comparisons: it is that the value
   does not travel with a handle and that no reader branches on it.) The check refuses an engine at a second World; it
   says nothing about other pairs, nor about where a held value came from (C1's plan §1.4). The World's own copy is the one exception by
   nature: it is the fact itself, a component on one dedicated entity inside the World (condition 4), not a mark on a
   held handle. *Here*: `elidex-ecs` exposes **no getter**. It
   exposes an opaque `WorldBinding` (a named constructor for the unset state and no `Default`, since `mem::take`
   would otherwise be a reset; no public constructor of a set value, no reset, no accessor)
   and one method, `EcsDom::claim_binding(&self, &mut WorldBinding)` (NEW), which sets an unset binding and panics
   on a set one that differs. The token value never leaves `elidex-ecs`.
2. **No accept branch.** A different World is refused; there is no scrub-and-continue (W1). The refusal holds in
   release builds, at every bind entry — direct use of the `Vm` included — and before a reference to the World is
   stored. *Here*: a panic (the precedent is `bind`'s own release `assert!`s on double bind and null pointers,
   `bind.rs:86-:96`), raised before the pointer writes (`bind.rs:113-:115`), so a refused bind leaves the `Vm`
   unbound, not half-bound. The bind entries today: `HostData::bind` (`bind.rs:80`, `pub`), called by `Vm::bind`
   (`vm/vm_api.rs:204`, call at `:226`) and `Vm::bind_worker` (`:396`, call at `:407`). The panic is unreachable
   from page content (evidence below). `HostData::bind` called directly is a route around a binding kept outside
   `HostData`; C1 closes it (§5 C1).
3. **The binding lasts the `Vm`'s life.** Only destroying the `Vm` undoes it; neither a teardown nor a replacement
   of the host state does. *Here*: no reset exists (W2′), and **the binding is not reachable through
   `&mut HostData` and has no setter**. Corrected premise (measured by the driver on 2026-12-19 at `30ef1bfa`,
   `handoff/vm-p4/unbind-plan-review/r2-ruling-open-points.md`; the two functions re-read here):
   `Vm::install_host_data` does not replace host state — it `assert!`s that no `HostData` is installed and panics
   otherwise, release builds too (`vm/vm_api.rs:137-:143`). The hole that remains is `Vm::host_data()`
   (`vm/vm_api.rs:146`), `pub`, returning `Option<&mut HostData>`: `*vm.host_data().unwrap() = HostData::new()`
   compiles (the driver found 0 such writes in `crates/script` and `crates/shell`), and it would wipe a binding
   kept in a `HostData` field. So the binding lives outside `HostData`: C1's plan puts it on `Vm` itself, not on
   `VmInner`, which every native can write through `NativeContext`.
4. **The value moves with the World and is never reused.** No two Worlds in a process hold the same value; if the
   World itself is swapped between brackets, the next bind refuses. *Here* (PM 1904; the ruling's clarification of
   2026-12-19): the token is minted from a process-wide atomic counter in `EcsDom::new`
   (`crates/core/elidex-ecs/src/dom/mod.rs:189`) and stored **inside the hecs World**, as a component on one dedicated
   entity whose handle the `EcsDom` keeps. A field of the `EcsDom` would not do: `EcsDom::world_mut()` (`:442`) is
   `pub`, so the inner World can be swapped or `clear`ed while the field stays. Four invariants: the dedicated entity
   is neither a DOM node nor a root, and no DOM enumeration returns it (held by a positive definition of
   what a root is, in `elidex-ecs`, never by naming an entity to leave out; §5 C1 "Roots"); a missing or different value is refused and never
   recreated; only `EcsDom::new` writes it, and the component type is private to `elidex-ecs`; `claim_binding` keeps
   the shape of 1. The hecs calls that write a chosen entity handle, or move an entity's
   components out, stay outside the types: `World::spawn_at`, `World::spawn_column_batch_at`,
   `World::set_freelist` and `World::take`. None is used, and clippy's `disallowed-methods` holds all four at zero, with a
   control test (not the trip-wire; limits: C1's plan §5) (the final form, a narrower `world_mut()`, belongs to
   `#11-ecs-component-write-capability`). `EcsDom` is not `Clone` (`:77`). Measured (same note): no path swaps the World between brackets — the shell's
   `PipelineResult` owns `dom` and `runtime` together, and the replacements replace the whole pipeline (block
   below). Re-run here: `git grep -n -P 'mem::(swap|replace|take)\([^)]*\bdom\b' -- crates/shell
   crates/script/elidex-script-session crates/core/elidex-ecs` = 0 lines (control: the same expression without the
   `dom` part = 20 hits). Not covered by the grep: a swap through a differently named `&mut EcsDom`. `pub dom` means
   the type does not forbid a swap; this condition is what makes the next bind refuse it.
5. **1–4 are held by structure, not by comment**: where the value can be read is restricted by type or visibility,
   and a structural test fixes the count. A public getter in `elidex-ecs` that anyone can store could not hold 1.
   *Here*: the opaque type of 1; the placement of 3; a trip-wire test that pins the non-test callers of
   `claim_binding` to the bind entries C1's plan names, and the non-test construction sites of `WorldBinding` to one
   (a second would be a reset that type-checks, §5 C1). `HostData::bind`'s visibility (`pub` today) is part of
   this: C1's plan settles it together with the set of bind entries (§5a).
6. **B1 owns the deletion.** When the World is fixed at construction, the value and the check are deleted (one line
   in B1 §8, L-1). It is written as "an early check of B1's invariant", not "interim until B1". The value unlocks
   neither a switch to another World nor the component migration (the release of exception (a)): the tables this
   umbrella keeps stay per-VM state.

Acceptance form (ruling 12-13 r2): binding a second World to the same `Vm` is refused with or without a teardown in
between; a rebind to the same World keeps the held state, unless the document was released in between (§1
Released).

The refusal and its doc comments are **[VM-defined]**: no spec defines Worlds or a bind. C1's docstrings on
`WorldBinding`, `claim_binding` and the StaticRange validity path say so and do not cite DOM §5.5 for the refusal
(§6).

**Reachability of the release panic (conditions 2 and 4), command evidence at the merged tree (`30ef1bfa`).** Page
content cannot make a `Vm` bind a second World, because every production bind passes the `EcsDom` owned by the same
struct that owns the engine, that `EcsDom` is never replaced in place, and navigation replaces the whole pipeline:

```
$ git grep -n -P 'pub dom: EcsDom|pub runtime: ElidexJsEngine' -- crates/shell/elidex-shell/src/lib.rs
crates/shell/elidex-shell/src/lib.rs:207:    pub dom: EcsDom,
crates/shell/elidex-shell/src/lib.rs:213:    pub runtime: ElidexJsEngine,
$ git grep -c -P 'ScriptContext::new\(&mut self\.session, &mut self\.dom' -- crates/shell
crates/shell/elidex-shell/src/lib.rs:14
$ git grep -n -P '(\.pipeline|\*pipeline)\s*=(?!=)' -- crates     # control: field and deref forms both hit
crates/shell/elidex-shell/src/app/events.rs:113:            // `teardown_document()` and then `interactive.pipeline = new_pipeline`,
crates/shell/elidex-shell/src/app/navigation.rs:343:                interactive.pipeline = new_pipeline;
crates/shell/elidex-shell/src/content/iframe/thread.rs:306:            *pipeline = new_pipeline;
crates/shell/elidex-shell/src/content/navigation.rs:295:            state.pipeline = new_pipeline;
$ git grep -n -P '(\.dom|\*dom)\s*=(?!=)' -- crates               # same shape: no in-place replacement of a dom
(0 lines)
$ git grep -n -w bind_worker -- crates/script/elidex-js/src/vm/worker_thread.rs crates/script/elidex-js/src/vm/sw_thread.rs
crates/script/elidex-js/src/vm/worker_thread.rs:193:        vm.bind_worker(
crates/script/elidex-js/src/vm/sw_thread.rs:205:        vm.bind_worker(
$ git grep -n -A3 'dispatch_unload_events(' -- crates/shell      # every caller passes one pipeline's triple
crates/shell/elidex-shell/src/content/iframe/lifecycle.rs:137:  …(&mut ip.pipeline.runtime, &mut ip.pipeline.session, &mut ip.pipeline.dom, …
crates/shell/elidex-shell/src/content/message_dispatch.rs:88:   …(&mut state.pipeline.runtime, …session, …dom, …   (also :121, :363, :497, same triple)
crates/shell/elidex-shell/src/pipeline.rs:508:pub(crate) fn dispatch_unload_events(runtime, session, dom, …
$ git grep -n -P '\b(dispatch_event_bracketed|flush_with_ce_reactions|prepare_script_runtime)\(' -- crates/shell
  pipeline.rs:121 / :149 / :174 definitions (their brackets: `with_bound` at :133, :165, :352); callers only inside
  pipeline.rs (:368, :372, :451-:452, :475, :493-:494, :522, :525, :534-:535 — forwarding their own triple;
  :589, :677, :775, :877 — `prepare_script_runtime` for the pipeline under construction)
```

(The `-A3` output is abridged to one line per call; the four omitted lines per call are the same three
`pipeline.*` arguments.) The worker and SW loops bind once, to a `dom` local declared before the `vm` (comments above
each call). So the only callers that can reach the refusal are the `Vm` API in tests — 8 tests **[measured, §4]** — which C1
migrates.

**Status of the gate.** Ruling 12-13 carried a user gate (overturn suspicion of CLAUDE.md exception (a) "world_id
discriminator は撤回済", user-approved text, PM 1720). The user approved r2 on 2026-12-13 (PM 1858), so C1 no longer
waits on it. C2–C4 keep rows across brackets only because C1 holds I-world. C1's plan closes conditions 3 and 4
against its own diff and decides the spelling of `WorldBinding` / `claim_binding` (§5a).

## §3a. Contract with PR-0 (`#11-webcrypto-ops-not-in-parallel`, X35)

PR-0 = `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` (PR-0a guard
`#11-teardown-document-bind-without-unbind-guard`, PR-0b the 16 `ObjectId` stores
`#11-wasm-objects-lose-storage-across-bind-brackets`). The two programs solve one problem in two places; this section
fixes who owns what. **[principle: One issue, one way]**

- **K1 — one clear site at document release: PR-0a's `Vm::release_document_state` (NEW, PR-0a)** (PR-0 D6, `:526-:541`; not in
  `crates` at the merged tree — `git grep -n release_document_state -- crates` = 0, control: the same expression hits the
  PR-0 plan 27 times). Every table this umbrella moves off `Vm::unbind` (C2: u4, u2c, the u5 kinds C2 keeps; C3: u6a,
  u6b, u10b; C4: u2a, u2b, u2d, and the removal of the mutation dispatcher) moves **into `release_document_state`**, reached by P1–P4 through the guarded
  `teardown_document` and by P5–P7 through the `Drop` backstop (PR-0 D3-1). No child adds a clear at bind or anywhere
  else. C1 adds nothing to `release_document_state` (W2′ has no reset).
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
  §1.2 N4 gain the C1 refusal. The ruling they rest on is approved (PM 1858).

## §4. Census — every table `Vm::unbind` clears (the first job)

"Backs content" = a JS-reachable object's spec-observable state (or an algorithm's result on it) lives in the row.

**Step 0, first run (Rev 2).** Measured with a scratch test module (not committed) that drives the production
bracket shape on one engine and one `EcsDom`: `HostDriver::with_bound` + `ScriptEngine::eval` (=
`PipelineResult::eval_script`, `crates/shell/elidex-shell/src/lib.rs:323`) and `script_dispatch_event` in a bracket
(= `dispatch_event`, `:309`); bracket 1 stores the object on `globalThis`, bracket 2 reads it. Run: `rustc 1.99.1
(58cf8f9c3 2026-10-13)`, `cargo test -p elidex-js --all-features step0_probe`, 14 probes, exit 0, on `2a94dfc0`
plus the scratch module. Values quoted are `b1 → b2`. "**[measured]**" below means this run unless it names L1 or
the second run.

**Step 0, second run (2026-12-19; PM 1835 Q8's cargo slot).** `30ef1bfa` + the instrumentation diff (a counter in
`EcsDom::new`, a log line in `HostData::bind` on a change, split by "teardown since the last bind") + the probe
module, `rustc 1.99.1`. Step 0 is complete with it.

- **u10b**: an explicit root `body` is present inside bracket 1 and absent in the next bracket and after unbind — so
  unbind is what drops it (`cargo test -p elidex-js --all-features --lib -- step0_probe_u10b --nocapture`).
- **(c)**: `cargo test -p elidex-js -p elidex-shell --all-features --no-fail-fast` (elidex-js 6973 passed,
  elidex-shell 527 passed). **8 tests bind one `Vm` to a second `EcsDom`, all without a teardown in between; 0 do so
  after a teardown; none is in elidex-shell.** The 8 are listed below with their classes.
- Coverage limits: every bind goes through `HostData::bind`, where the probe sits, and the 8 hits are its control;
  "0 after teardown" has no separate positive control; crates other than these two and ignored doc-tests were not
  run.
- Files, in the PM's handoff tree: `handoff/vm-p4/unbind-step0/results-1219.md`, `rebind-1219.txt`, `run-1219.log`,
  `tests_step0_probe.rs`, `step0-instrumentation.diff`.

| id | Table(s) — clear site | Key → value | Backs content? | Refs entities? | Observable today in the next bracket | Decision |
|---|---|---|---|---|---|---|
| u1 | mutation dispatcher — `LC:37`; transient MO registrations — `LC:48` | hook on `EcsDom`; registrations on entities | no (registration; transient entries are delivery-cycle-ephemeral, `LC:38-:47`) | yes | none for held objects | out. Two different things share the row: the dispatcher's removal leaves the bracket end with C4 (§5 C4 (1)); the transient registrations belong to the MutationObserver record channel, not to the dispatcher (they are added when a removal record is committed, `vm/host/mutation_observer.rs:561`), and stay cleared per bracket (§5 C4 (2)) |
| u2a | `live_range_registry`, `range_instances` — `LC:49`, `:55`; `bind` re-pairs a fresh registry (`vm/vm_api.rs:281`) | `RangeId` → `Range` (boundary `Entity`s); `RangeId` → `ObjectId` | yes (Range boundary points) | yes | `startContainer === body, endOffset, collapsed` = `true,1,false` → **throws** `InvalidStateError` "the Range has been detached"; `setStart` in a third bracket throws the same **[measured]** | **in → C4** (kept row, §5 C4 (4); RC-1a faces, (6)) |
| u2b | `node_iterator_states_shared`, `node_iterator_instances` — `LC:50-:53`, `:57` | `u64` → `NodeIteratorState`; `u64` → `ObjectId` | yes (root, reference, pointerBeforeReference) | yes | `referenceNode,pointerBefore,root` = `BODY,false,true` → **throws** TypeError "the iterator has been detached"; `nextNode()` throws the same **[measured]** | **in → C4** (kept row, §5 C4 (4)) |
| u2c | `tree_walker_states`, `tree_walker_instances` — `LC:54`, `:56` | `u64` → `TreeWalkerState`; `u64` → `ObjectId` | yes (root, currentNode) | yes | `currentNode,root` = `I,true` → **throws** TypeError "the walker has been detached"; `parentNode()` throws the same **[measured]**. The step methods use the row's absence as the unbound gate (§2) | **in → C2** (no pre-remove steps, DOM §6.2; field doc `vm/host_data/mod.rs:383-:389`) |
| u2d | `selection_state`, `selection_instance`, `selectionchange_pending` — `LC:62-:64` | `Option<SelectionState>` (holds `RangeId`s); `Option<ObjectId>`; flag | yes (the document's unique selection) | via u2a | `rangeCount` `1` → `0`; `getSelection() === s` → `false`; held `s.rangeCount` → `0` **[measured]** (the probe held `s`; with no reference held, a GC is a second cause of the same loss — `#11-selection-range-unregistered-by-gc`) | **in → C4** (§5 C4 (4)). `selectionchange_pending` is a pending-event flag, not content: kept, its event fires in a later bracket instead of being dropped |
| u3a | host pointers, global `entity_bits` — `LC:71`, `:100` | raw pointers | no (restored at bind) | — | none | out (the bracket itself) |
| u3b | `bind_epoch` bump — `bind.rs:126` | `u32` compared by StaticRange | yes (StaticRange "valid", exposed as VM-defined `isValid()`, `vm/host/static_range_proto.rs:88-:89`) | — | `isValid()` `true` → `false` (`startContainer` identity kept) **[measured]** | **in → C1**: replaced by the W2′ check; `bind_epoch` deleted |
| u4 | `live_collection_states` — `LC:111` | `ObjectId` → `LiveCollection` (`Entity`, `Vec<Entity>`) | yes (static NodeList, live NodeList / HTMLCollection) | yes | `querySelectorAll`, `children`, `childNodes`, `getElementsByTagName`, `table.rows`, `select.options` lengths `2,2,2,2,1,1` → `0,0,0,0,0,0`; `qsa.item(0)` → `null` **[measured]** (static NodeList also L1). Unbound read of a held `select.options` today: `0,null` **[measured]** — only because the row is gone; `html_options_collection.rs:101` has no bound gate of its own, so C2 must add one when the row survives | **in → C2** |
| u5 | `wrapper_store` secondaries — `LC:149-:156` | `WrapperKey` → `ObjectId` | **by property** (below) | yes | element wrapper: identity and content kept (`el === body.firstChild` true; primary kind). `classList`, `validity`: content kept, identity lost (`cl === el.classList` false, `v === inp.validity` false); `dataset` / `style` getters: content kept **[measured]**. **Canvas 2D context: content lost** — held `g.fillStyle` and `g.fillRect()` throw TypeError "Illegal invocation" in bracket 2 (the receiver must match the current `Canvas2dContext` registration, `vm/wrapper_intern.rs:94-:99`, check at `vm/host/canvas/mod.rs:239-:243`) **[measured]**; `OffscreenCanvas2dContext` has the same receiver rule **[read]**. **`Attr`: getter content kept [measured]**; its registration is also read by two algorithms — the freeze of a JS-held `Attr` at removal (`vm/host/element_attrs.rs:212-:243`) and "oldAttr is attr" in `setAttributeNode` / `setNamedItem` (`element_attrs.rs:595-:601`, `vm/host/named_node_map.rs:386`) — so with the row dropped, a held `Attr` removed in a later bracket is not frozen and re-setting it emits a record **[read]** | the line is a property, not a list of kinds (architect note 1): a secondary whose **registration is read by an algorithm that decides a held object's content or behaviour** is kept → **C2**: the 2D context kinds (receiver validity; PM 1865 Q15, PM 1872). C2's plan ran every `WrapperKind` secondary through the property (its §1.2): the 2D kinds are the only ones added; the CSSOM kinds main has gained since are kept already. **`Attr` meets the property and is out all the same (PM 1863)** → `#11-dom-api-attr-entity-model-unification` (Owner L3); C2 keeps dropping the `Attr` row at unbind (below, §5 C2). Identity-only secondaries (re-get returns the same wrapper) → `#11-cross-batch-wrapper-identity` |
| u6a | `touch_states`, `touch_list_states` — `LC:170-:171` | `ObjectId` → `TouchState` (target `ObjectId`); `ObjectId` → `TouchListState` | yes (Touch attributes, TouchList items) | yes (target wraps an entity) | `identifier,clientX,target===body,list.length` = `7,3,true,1` → `0,0,false,0`; read while unbound → `0,0,0` **[measured]** (after C3: held values, also while unbound for VM-only fields — `identifier`, `clientX`, `target` (an `ObjectId`, no DOM lookup) — Q2) | **in → C3** |
| u6b | `data_transfer_states` — `LC:169` | `ObjectId` → `DataTransferState` (`drag_image_entity`) | yes (drag data store) | yes | script-constructed `DataTransfer`: `getData,types.length,items.length,dropEffect` = `x,1,1,copy` → `'',0,0,none` **[measured]**; no UA drag exists to measure — elidex has no UA drag-and-drop producer (`git grep -n -w -P 'dragstart|dragend|dragover' -- crates ':!*test*'` = 0 lines; control: the same expression without the test exclusion hits `vm/tests/tests_events_modern.rs:224`, `:882`) **[read]** | **in → C3, script-constructed store only**: a script-constructed `DataTransfer` owns its store in read/write mode (HTML §6.11.3 `DataTransfer()` step 2) and keeps it. **Out → `#11-ua-drag-and-drop-processing-model`** (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10): a UA drag's store, its modes and the association break of *fire a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer today; that slot receives them |
| u7 | IDB transaction abort + 6 state maps — `LC:183-:196` | `ObjectId` → state | yes | no | — | out → done by PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`, `...pr0...md` D6) |
| u8 | `cache_handle_states` — `LC:203` | `ObjectId` → names | yes | no | — | out → done by PR-0b (`...pr0...md` D6) |
| u9 | SW worker-side dispatch state — `LC:208-:212` | event / client snapshots | per-dispatch transient | no | — | out → PR-0 u9 (`...pr0...md:349`) |
| u10a | MO pending records — `LC:298` | per-observer record queue (`Entity`s) | yes (`takeRecords()`) | yes | at the end of an eval bracket whose last statement mutates, and of a `dispatch_event` bracket whose listener mutates: `has_pending_records()` = `false` before unbind; next bracket `takeRecords().length` = 0 with the callback having run **[measured]** — the bracket's own checkpoint drains it | **out**, with a pin (C3 adds the two cases as tests that assert empty at bracket end) |
| u10b | IO explicit root — `LC:299` (`crates/api/elidex-api-observers/src/intersection/mod.rs:248`) | `RegisteredObserver.init.root: Option<Entity>` | yes (IO §2.2 *intersection root* — the internal root only: elidex installs no `root` getter, `vm/host/intersection_observer.rs` has none; the missing getter is a facet, owner VM P4, of `#11-intersection-observer-algorithm-conformance`, PM 1865 Q16) | yes | after `new IntersectionObserver(cb, {root: body})`: root present inside bracket 1, absent in the next bracket and after unbind **[measured, second run]** — unbind is what drops it | **in → C3** |
| u10c | CE reaction queue — `LC:325` | transient queue | no | yes | queue length 0 at the end of an eval bracket that upgraded and connected custom elements (reactions ran: `connectedCallback` count 2) **[measured]** | out until C4 (transient; C3 pins empty at bracket end). With C4, reactions are also enqueued between brackets, so C4 re-judges this clear (§5 C4 (3)) |
| u11 | slot-change signals, notify-MO microtask + flag — `LC:347-:354` | transient queue | no | yes | `pending_slot_change_signals` 0, notify flag false, microtask queue 0 at the end of the same bracket **[measured]** | out (transient; C3 pins empty at bracket end) |
| u12 | Storage instance cache `LC:357`; `session_storage` / `fallback_local_storage` `LC:449-:450` | origin / session data | yes (sessionStorage) | no | sessionStorage emptied per bracket | out → the data: `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`); the instance cache (`a === localStorage` across turns): `#11-storage-holder-document-lifetime` (both Owner L3) |
| u13 | `crypto` singleton slot — `LC:364` | payload-free | no | no | none | out (taxonomy class 1, `LC:411-:423`) |
| u14 | wasm 7 — `LC:474-:480` | `ObjectId` → payload | yes | no | — | out → done by PR-0b (`...pr0...md` D6) |
| u15 | `CryptoKey` 2 — `LC:489-:490` | `ObjectId` → key | yes | no | — | out → done by PR-0b (`...pr0...md` D6) |

**Why u5 is cut by property (architect note 1).** `Vm::unbind`'s retain drops entity-keyed secondaries so that a
rebind to another World does not return a stale wrapper (`LC:147-:156` comment). Once C1 refuses a World swap, that
reason is gone for **every** secondary, not only the 2D context kinds. So no list of kinds can carry the keep / drop
line; the line is the property above, and its precedent is the same retain, which already keeps `ServiceWorkerRegistration`
/ `ServiceWorker` because they are document-lifetime state (`reg === getRegistration()` must hold across a per-turn
unbind; released at `teardown_document`, `LC:127-:138`). What still drops (identity-only kinds) drops because
identity is `#11-cross-batch-wrapper-identity`'s question, whose "structural repair is B1" placement is re-evaluated
after C1 lands (§7 L-7).

**Why `Attr` is out although it meets the property (PM 1863).** The registration is only the key; an `Attr`'s
content — its value and whether it is still attached — is the per-VM side map `attr_states` (`vm/mod.rs:496`),
which every removal and replace site has to update by hand, and it sits beside a second model of the same thing in
`elidex-ecs` (`AttrData` / `AttrEntityCache`, `crates/core/elidex-ecs/src/components.rs:678`, `:692`). Keeping the
row across brackets would stretch that hand-synchronisation over more writers, and three plan-review rounds each
found another writer that does not do it. The repair is the unification of the two models, which is an open slot
with its own owner, not a longer-lived row here.

In scope: u2a–u2d, u3b, u4, u6a, u6b, u10b, and the u5 secondaries that meet the property, `Attr` excepted (the 2D
context kinds; C2's plan settles the full list). u6b covers the script-constructed store only (UA drag →
`#11-ua-drag-and-drop-processing-model`). Out: u10a, u10c, u11 (measured empty at the end of eval and
`dispatch_event` brackets; pinned by C3, which also covers the microtask-only bracket, §5 C3; u10c is re-judged by
C4).

**Same-document pins** — existing tests on one `dom` that encode today's per-bracket loss or today's unbound
outcome **[read]**. This list is the ones the review rounds found; it is **not** a full enumeration — each child's
per-PR plan enumerates the pins of its own tables (§5a) and routes each one (flip / stays / delete):

| Test | Asserts today | Child | After the child |
|---|---|---|---|
| `vm/tests/tests_selection.rs:867` `add_range_unregistered_range_after_rebind_throws_invalid_state` | a Range kept across `unbind` is detached after rebind | C4 | flips (C4 rewrites it to the kept-Range case) |
| `vm/tests/tests_range.rs:396` `retained_range_after_unbind_throws_not_panics`; `:366` `clone_range_after_unbind_throws_not_panics` | while unbound, a read / `cloneRange` on a held Range throws (asserts only that it is an error) | C4 | stay: the unbound outcome does not change (§5 C4 (5)) |
| `vm/tests/tests_traversal.rs:416` `tree_walker_current_node_setter_throws_when_detached` | while unbound, the `currentNode` setter on a held walker throws | C2 | stays (the setter already gates, §2) |
| `vm/tests/tests_events_modern_touch.rs:362` `touch_post_unbind_reads_inert_defaults` | while unbound, a held `Touch` reads `0` / `target === null` | C3 | flips: VM-only reads return the held value while unbound (Q2) |
| `vm/tests/tests_events_modern.rs:757` `data_transfer_post_unbind_reads_inert_defaults` | while unbound, a script-constructed store reads empty (`dropEffect` / `effectAllowed` `none`, 0 types, 0 items, `getData` `''`) | C3 | flips: the store is held (u6b) |
| `vm/tests/tests_events_modern.rs:804` `data_transfer_post_unbind_set_data_reinserts_state` | `setData` while unbound, then `getData`, round-trips | C3 | stays green (no longer through the lazy re-insert; C3 re-words its comment and its name, §5 C3) |
| `vm/tests/tests_events_modern.rs:831` `data_transfer_post_unbind_set_drag_image_tolerates_missing_host` | `setDragImage(el)` while unbound throws TypeError | C3 | stays (element argument = DOM lookup → today's outcome, I-unbound) |
| `vm/tests/tests_named_node_map.rs:788` `attr_wrapper_cache_cleared_on_unbind` | `Attr`, `ClassList`, `Dataset` secondaries count 0 after `unbind` | C2 | stays: all three still drop (`Attr` is out of C2, PM 1863; `ClassList` / `Dataset` are identity-only, u5) |
| `vm/tests/tests_html_select_proto.rs` `options_collection_methods_no_op_when_state_cleared` | with the table cleared by hand while bound, the options methods are silent | C2 | changes: bound without a row is the released state and throws (PM 1894); it becomes a real `unbind` with the same expectations |
| `vm/tests/tests_shadow_dom/assigned_slot.rs:57` `assigned_slot_rejects_canvas_context_on_same_entity` | after `unbind` and a rebind to the same `dom`, held 2D and offscreen contexts reject `save()` — the `rejectExpired()` term of the `expired` expression, asserted before and after `reacquire()` (`:126-:129`) | C2 | the `rejectExpired()` term inverts in both assertions (the held contexts work again, PM 1865 Q15). Unchanged: `readRetained()`, `rejectOffCtx()`, `rejectCrossContext()`, `checkUnbound()` and `reacquire()`'s `.canvas` checks; C2 adds `canvas.getContext('2d') === context` to the reacquire step |

**Tests that bind a second `EcsDom`** — the complete list **[measured, second run]**; every one panics under W2′ and
is migrated by C1. Classes are defined in §5 C1; the class given here is this umbrella's reading of the test body
**[read]**, which C1's plan confirms:

| Test | Property it holds | Class |
|---|---|---|
| `vm/tests/tests_dom_collection/cross_layer.rs:185` `live_collection_post_unbind_silent` | a held collection does not read another World's nodes | S (the unbound half is already `collection_methods_after_unbind_return_safe_defaults`) |
| `vm/tests/tests_mutation_observer/lifecycle.rs:25` `mutation_observer_methods_after_unbind_do_not_panic` | methods of a held observer after an unbind / rebind do not panic | W (same World; the observed root despawned) |
| `vm/tests/tests_shadow_dom/events.rs:388` `shadow_root_accessor_throws_after_unbind_and_rebind` | a held ShadowRoot whose entity bits name a non-shadow node is rejected | W for a despawned entity whose index is reused; S for "same bits, another node", which one World cannot produce (the generation differs) |
| `vm/tests/tests_shadow_dom/events.rs:437` `require_node_arg_rejects_shadow_root_with_destroyed_entity` | a held ShadowRoot whose entity is gone is rejected as an argument | W (despawn) |
| `vm/tests/tests_storage.rs:492` `storage_session_cleared_on_unbind` | sessionStorage is empty after unbind — the defect of `#11-session-storage-cleared-per-turn` (Owner L3) | X → a pin named for that slot (§5 C1) |
| `vm/tests/tests_storage.rs:555` `storage_get_item_post_unbind_returns_null` | a held `localStorage` reference after an unbind / rebind does not throw | W (same World; its comment, which relies on the per-bracket clear, is re-worded) |
| `vm/tests/tests_worker_parent.rs:246` `closed_worker_handler_survives_batch_and_rejects_detached_entity` | a closed Worker's handler survives a batch; with its entity gone the read throws "detached" | W (despawn; the batch half already runs on one `dom` in the helper) |
| `vm/tests/tests_worker_parent.rs:261` `closed_worker_handlers_survive_only_their_own_world` | another World's entity with the same bits does not reach the retained registration | F (refused while a registration is retained) |

**(b) DOM mutation outside a bracket (input to C4).** The inventory of who writes outside a bracket, and of who
hears it, is §5 C4 (2); it is kept there only. What Step 0 adds: VM-native `innerHTML` does not use the session's
buffer — it is applied inside the bracket (`firstChild` = `I`, 2 children), and the following unbracketed
`session.flush` returned 0 records **[measured]**. A proof that no DOM mutation happens outside a bracket is not
available — the shell's dialog close and form reset are two (§5 C4 (2)) — so C4 takes the dispatcher-lifetime route (architect
note 3).

## §5. Children (terminal slices)

Order — the edge set of `dependency-order.md` v67, not a chain: **PR-0a → C1 → {C2, C3}; {C1, RC-1a,
`#11-selection-range-unregistered-by-gc`, BX-3, BX-4} → C4**. The two rendering edges carry one fact: a render pass
writes nothing through the tree chokepoints the consumers hear (ruling 2026-12-19 r2, PM 1900; §5 C4 Landing). C4
does not wait for BX-5. RC-1a does not wait for C2 / C3, and C2 / C3 do not wait for RC-1a, BX-3 or BX-4; there is
no edge between C2 and C4, and none between C2 and L3's brand-check PR-1b (PM 1872). Two edges leave the umbrella,
both into the "keep the `Attr` row across brackets" half of `#11-dom-api-attr-entity-model-unification`: the slot's
own unification → that half, and C1 → that half. The
unification itself does not wait for C1.

Common to every child:

- Its own per-PR plan memo, plan-reviewed before implementation (§5a).
- Its first commit is a red test on the production path (two `PipelineResult` brackets on one pipeline —
  `eval_script` then `eval_script`, and `eval_script` then `dispatch_event` / `drain_timers`,
  `crates/shell/elidex-shell/src/lib.rs:323`, `:309`, `:348`), then the fix in the same PR.
- Every clear it moves goes into PR-0a's `release_document_state` (§3a K1).
- Readers of a table it keeps follow §1 I-unbound (gate on `host_if_bound()`, not on row presence; no unbound
  outcome changes except C3's VM-only reads) and §1 Released (a missing row throws; no `expect`). Its tests include
  the unbound read and fix only "no panic, no state change" there.
- It enumerates the pins of its tables (§4 lists, not exhaustive, incl. tests that read a kept table after
  `teardown_document` on the same `dom`) and routes each.
- It sweeps, **by claim and over `crates`** (not by slot name, not only `crates/script/elidex-js`), the comments
  its change makes false, and rewrites each; the sites this umbrella knows are listed per child as "at least".

**Step 0 (no PR)** is complete (§4): (c) goes to C1's plan, the u10b cell to C3's.

### C1 — World binding + bind-time refusal (W2′); delete `bind_epoch`

Ruling 12-13 r2, approved (PM 1858). Tables: u3b. Deps: PR-0a lands first (PM Q3).

- **Mechanism.** The opaque `WorldBinding` + `EcsDom::claim_binding` (NEW) in `elidex-ecs`, no token getter (§3
  condition 1). The binding is stored where `&mut HostData` cannot reach it and has no setter; every bind entry
  claims **before a World reference is stored** (today the pointer writes are `bind.rs:113-:115`); no reset
  anywhere (§3 conditions 2, 3, 5). The docs name the holder neutrally ("the holder of the binding"): the rule is
  per holder, and the opaque type cannot express a `Vm`.
- **Two routes around the binding that the placement leaves** (R4 Axis 2 MIN-3), both closed by C1:
  (a) `HostData::bind` is `pub` (`bind.rs:80`) and takes `&mut self` on `HostData` only, so as it is it cannot see
  a binding kept outside `HostData`; outside `Vm::bind` / `Vm::bind_worker` its only direct caller is the test at
  `bind.rs:535`. It either receives the binding (so it cannot store a World reference without the claim) or stops
  being an entry. (b) Constructing a fresh unset `WorldBinding` over the field would be a reset that type-checks.
  The type therefore has no `Default`, and the trip-wire fixes the non-test construction sites of `WorldBinding`
  (one, at the `Vm`'s construction) as well as the non-test callers of `claim_binding`.
- **Roots.** `EcsDom::root_entities` (`crates/core/elidex-ecs/src/dom/tree/navigation.rs:471-:484`) returns every
  parentless entity except fragments and the inert template document, so the Window and Worker entities, which carry
  only `NodeKind`, are in it today **[read]**; the fallback scan of `elidex-style`'s `find_roots`
  (`crates/css/elidex-style/src/walk.rs:82-:93`) excludes nothing. The dedicated entity would be the next one in.
  The final definition is BX-1's (Owner L3, `docs/plans/2026-12-render-constructs-out-of-dom-tree.md`): a root is a
  Document entity, selected by the component that makes it one. BX-1 has landed first, so C1 uses
  its definition and changes no root enumeration; the standalone PR of driver decision D9 (PM 1906) is withdrawn.
  Roots are never widened again.
- **Other holders of a World pointer.** `elidex-wasm-runtime`'s `HostState::bind`
  (`crates/script/elidex-wasm-runtime/src/host/state.rs:50`) is reached in production only from an exported call
  that passes the bound `Vm`'s session and dom (`vm/host/wasm/exported_func.rs:309`), so C1's check covers it and
  no second claim is needed; C1's list of bind entries says so **[read by R4 Axis 1]**.
- **`HostDriver` contract (driver decision D5).** The engine-independent contract for bind is the `HostDriver`
  trait (`crates/script/elidex-script-session/src/engine.rs:161` ff): `bind` (`:186`) states validity, aliasing
  and no nesting, and a shell author reads the trait, not `WorldBinding`. C1 adds the one-World rule there as
  `# Panics` — binding a second World to the same engine panics, in release builds too, with or without a
  teardown in between — on `bind` and on the methods that bind (`with_bound`, `teardown_document`)
  **[VM-defined]**.
- **StaticRange.** Validity uses the bound-World invariant plus the four DOM §5.5 conditions; the `dom.contains`
  liveness test it keeps (`static_range_proto.rs:365`) is **[VM-defined]**. Where the *valid* predicate lives
  (`vm/host/static_range_proto.rs` today vs `elidex_dom_api`'s range module — Layering mandate) and the split
  with the Validity facet of `#11-range-interface-prototype-chain` (Owner L3, PM 1323), which edits the same
  function, are C1's plan's.
- **Tests bound to a second `EcsDom`** — the 8 of §4, each asserted property in one class (`events.rs:388`
  asserts two: the test is rebuilt as W, and its S half is held by the `should_panic` tests): **(S)** superseded: the property is
  "another World is refused / does not alias", now held by C1's `should_panic` tests → deleted, naming the test
  that holds it; **(F)** folded into a C1 `should_panic` test that keeps the test's setup; **(W)** rewritten on
  the same World: the property needs the same `Vm` across an unbind / rebind — a held object whose entity is gone
  or recycled, or a held object's methods after a rebind — → rebuilt on one `dom` with a despawn (and a recycle
  where the test is about index reuse); **(X)** the asserted property is a defect another slot owns: not
  migrated as an expectation of C1. C1 rebuilds `tests_storage.rs:492` on the same World as a pin named for
  `#11-session-storage-cleared-per-turn`; its comment says that it asserts a known defect and that the slot's PR
  flips the expectation (PM 1894 Q24; no agreement from L3 is needed). Rebuilt on a new `Vm` it would be vacuous.
- **Red tests.** `StaticRange` validity across two shell brackets (today `true` → `false`, §4 u3b);
  `#[should_panic]` for a different World without a teardown (takes over the S / F tests) **and** after
  `teardown_document` (new coverage: no existing test does it, §4); the same refusal after the host state was
  overwritten through `Vm::host_data()` (condition 3); a rebind to the same World keeps held state; a refused
  bind leaves `is_bound()` false; the trip-wire.
- **Acceptance: `git grep -n -w bind_epoch -- crates` = 0.** Sites: `bind.rs:3`, `:126`, `:133-:134`;
  `vm/host_data/mod.rs:107`, `:582`; `vm/host/static_range_proto.rs:131`, `:149`, `:171`, `:236`, `:242`, `:359`;
  and the comments that explain the per-document identity by contrast with `bind_epoch` —
  `vm/host/media_query.rs:125-:127`, `:422-:423`, `vm/mod.rs:1315`, `vm/object_kind.rs:353`, `:1078-:1083` (the
  StaticRange field itself), `vm/tests/tests_match_media.rs:785-:827` — rewritten without the name, keeping their
  point (the document `Entity` is the per-document identity).
- **`#11-wrapper-cache-cross-dom-discriminator` comment sites (PM 1835 Q9).** C1 removes that slot's premise (a
  `Vm` rebound to another `EcsDom`). Of the 14 sites (`git grep -n -w 'wrapper-cache-cross-dom-discriminator' --
  crates | wc -l` = 14, verified 2026-12-19) C1's plan names a handling — rewritten to point at the refusal, or kept, and why — for
  12: `vm/gc/collect.rs:456`; `vm/host/media_query.rs:135`; `vm/host/screen.rs:61`;
  `vm/host/visual_viewport.rs:80`, `:227`; `vm/host/window.rs:707`; `vm/host_data/mod.rs:90`; `LC:377`, `:391`;
  `vm/mod.rs:729`, `:753`; `vm/tests/tests_visual_viewport.rs:453`. The other 2 are C3's.
- **Comment sweep**; C1's plan derives the full list by search. It includes "Rebinding to a different world without teardown can alias reused entity bits
  until … B1" (`LC:123-:125`); "a live `Vm` only ever rebinds the SAME `EcsDom`" as a comment promise
  (`LC:221-:222`, `:316-:318`, `vm/host_data/mod.rs:487-:488`).

### C2 — collections, TreeWalker, the 2D context secondaries

Tables: u4, u2c, and the u5 secondaries the property of §4 keeps (the 2D context kinds; C2's plan runs every
`WrapperKind` secondary through it, with the SW kinds of the same retain as precedent). Clears move from
`Vm::unbind` to `release_document_state`. Deps: C1.

- **2D context: C2 owns the retain of both kinds (PM 1865 Q15, PM 1872 Q20 (a)).** C2 keeps the
  `Canvas2dContext` / `OffscreenCanvas2dContext` registrations across the brackets of one document, so a held
  context stays a valid receiver and a later `getContext('2d')` returns the same object: HTML §4.12.5 `getContext`
  step 2, row "2d" — when this's context mode is already *2d*, "Return this's rendering context" — and the same
  cell of `OffscreenCanvas.getContext` (§4.12.5.3, step 2) **[spec]**. That is IMP 2 of
  `#11-canvas-context-identity-across-batches-and-documents` (Owner DOM-Codex), which C2 takes; its IMP 1 (a
  context called from another live document) stays there. This amends PM 1524 (which tied IMP 2 to B1) and PM
  1537 (which cleared the registration at unbind).
- **The other program on the same lines: `#11-vm-host-receiver-brand-check-unification` (Owner L3)**, plan
  `docs/plans/2026-11-vm-host-receiver-brand-check.md` (branch `vm-host-brand-check-plan`, `063344da`, Rev 5.3,
  not landed). Its PR-1b carried the same retain (its E-8; PM 616, placed by PM 654) and replaces the
  registration-based receiver check; its D-6 makes entity-bodied receivers throw `InvalidStateError` while unbound
  (the 2D contexts in PR-1b; HTMLCollection, NodeList, TreeWalker, NodeIterator, StaticRange in PR-2). The
  division (PM 1872): the retain is C2's and L3 removes it from PR-1b; **the final unbound outcome and the
  receiver check stay with that program** — C2 changes no unbound outcome and adds no second form of the check
  (until PR-1b lands the check is PM 1537's, the registration plus an `ObjectId` match,
  `vm/host/canvas/mod.rs:239-:243`); C2's unbound tests fix only "no panic, no state change", not the exception
  type or the default. **No edge: whichever lands later adapts** — after PR-1b, C2 adds the retain to the
  `Vm::unbind` PR-1b left and keeps PR-1b's check; after C2, PR-1b drops its retain row and replaces the check
  as planned. E-8's reason for delaying the retain (an abort at `ctx.host().dom()`) no longer holds:
  `require_2d_context` checks `host_if_bound()` (`canvas/mod.rs:241`).
- **C1's refusal is the precondition of the retain, not only `Deps: C1`.** The clear at unbind is today's guard
  against an old context passing the check when a second World reuses the same entity bits (the comment at
  `canvas/mod.rs:238`: "Unbind clears context registrations. Entity bits alone can recur in another DOM."). With
  the registration kept, C1's refusal is that guard, so the retain must not land, or be moved to another branch,
  without it. C2 rewrites that comment to say: the registration is kept across the brackets of one document;
  another DOM cannot be bound to this `Vm` (C1's refusal at `claim_binding`), so entity bits cannot recur under
  this check. **Test, in C2's PR**: binding a second World is refused while a 2D context is registered. C1's own
  tests cannot hold this case — before C2 no 2D registration survives an unbind — so C2 adds it in the form of
  C1's class-F test (§4, `tests_worker_parent.rs:261`).
- **GC of the kept registration**: no new clearing or collection path. Release: `release_document_state`. GC:
  the existing mark and sweep (§2 I-hold × I-gc). Despawn: a dead entity fails the component check in
  `require_2d_context`. Another World: C1.
- **Reader gating.** The TreeWalker step methods `parentNode` / `firstChild` / `lastChild` / `previousSibling` /
  `nextSibling` / `previousNode` / `nextNode` (`vm/host/tree_walker_proto.rs:382-:440`, through `run_walker_step`
  `:300-:375`) gate on `host_if_bound()` before the filter's active-flag write (`:328`), so an unbound call leaves
  no flag set. The getters (`:186-:256`): `root` and `currentNode` allocate a wrapper and need the gate for
  safety (§2); `whatToShow` / `filter` read VM-side values and would be safe without one, but ungated they would
  start returning values where today they throw — so they gate too. One rule: **every TreeWalker reader gates
  first and throws what it throws today** (`walker_detached_error`; today from the missing row, after C2 from the
  gate) **[VM-defined]**. `vm/host/html_options_collection.rs:101` gets its own bound gate and keeps today's
  safe default. `collection_methods_after_unbind_return_safe_defaults` stays green.
  Two more readers have no gate: `has_indexed_setter` and `set_option` in `vm/host/legacy_own.rs` (`options[i] = x`,
  `Object.defineProperty(options, i, …)`). With the row kept, the unbound call would reach `invoke_dom_api` and
  panic; they get the bound gate in the commit that keeps the row (C2's plan §1.3).
  `#11-traversal-filter-active-flag-in-host` (Owner L3; it moves the check, the set and the clears of
  `tree_walker_proto.rs:321` / `:328` into `elidex-dom-api`): no order edge — whichever lands second places the
  bound gate before the flag write wherever that write then lives.
- **`Attr` is not kept (PM 1863).** C2 leaves the `Attr` row's drop at unbind as it is (why: §4). The
  hand-synchronisation sites — the freeze in `vm/host/element_attrs.rs:212-:243`, the
  `invalidate_attr_cache_entry` calls after the `<select>` setters (`vm/host/html_select_proto.rs:535`, `:603`) —
  are input to `#11-dom-api-attr-entity-model-unification` (Owner L3), not touched. C2's PR adds a comment on the
  retain naming that slot as the receiver of the `Attr` row, and **one `#[ignore]`d spec-expectation test**
  naming it, which the slot un-ignores. Each arm has its citation (DOM §4.9) **[spec]**:
  1. bracket 1 holds `a = el.getAttributeNode('x')`; in bracket 2 `el.getAttributeNode('x') === a` —
     `getAttributeNode` returns the result of *getting an attribute*, the attribute itself;
  2. `el.setAttributeNode(a)` returns `a` and emits no record — *set an attribute* step 4, "If oldAttr is attr,
     return attr", which comes before the value write;
  3. after `el.removeAttribute('x')` then `el.setAttribute('x', 'n')`, `a.value` is still the removal-time
     value — *remove an attribute* step 3 sets the attribute's element to null, and `setAttribute` then finds no
     attribute of that name (its step 5), creates one and appends it (steps 7–8);
  4. the replace arm: with `a` held and attached, `el.setAttributeNode(b)` (same name) returns `a`, and later
     writes to `el`'s attribute do not change `a.value` — *set an attribute* step 6 replaces oldAttr when it is
     non-null and is not attr, and *replace an attribute* step 5 sets oldAttribute's element to null.
- **Red tests**: L1's A/B scripts on `eval_script` × 2; the six collection kinds of §4 u4; a TreeWalker across
  `eval_script` → `dispatch_event`; a held 2D context and a held offscreen 2D context used in the next bracket,
  with `getContext('2d')` returning the held object; the second-World refusal above; the unbound case — each
  kept table's readers called while unbound neither panic nor change state.
- **Comment sweep, at least**: `vm/wrapper_intern.rs:19` (module doc), `vm/host/html_options_collection.rs:71-:73`,
  `:102`, `vm/host/tree_walker_proto.rs:210`, the canvas module doc where it speaks of unbind, and the
  batch-lifecycle comment of `HostDriver` (`crates/script/elidex-script-session/src/engine.rs:169`: a per-call
  unbind "would tear down cross-script wrapper / live-collection / open-IDB state" — the live-collection part
  becomes false).

### C3 — event-borne and observer state

Tables: u6a, u6b, u10b. Deps: C1. Independent of C2 and of PR-0b (PM Q3).

- **Touch.** Touch attributes persist (Touch Events §3) and a TouchList's items persist (Touch Events §4);
  VM-only reads — including `Touch.target`, an `ObjectId` — return the held value while unbound (PM Q2).
- **DataTransfer: the script-constructed store only.** A script-constructed `DataTransfer` keeps its read/write
  store (HTML §6.11.3 `DataTransfer()` step 2). A UA drag's store, its modes and the association break of *fire
  a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer in elidex (§4 u6b) and go to
  `#11-ua-drag-and-drop-processing-model` (§7). C3 adds no mode or association state and does not change
  `DataTransferState`'s shape — it moves the clear only — so the trigger of
  `#11-data-transfer-drag-data-store-layering` ("the next PR that adds an algorithm to the drag data store, or …
  changes the store's state shape"; site `vm/host/events_modern/data_transfer/mod.rs:24-:29`) does not fire;
  C3's plan confirms that against its diff, and if the diff does change the shape, the slot's move becomes C3's
  prereq in the home the slot's plan decides. `setDragImage(el)` while unbound keeps throwing its TypeError
  (pin `:831`): that throw is **[VM-defined]** — the spec method returns silently when there is no store or the
  mode is not read/write (HTML §6.11.3 `setDragImage` steps 1–2) and has no such throw.
- **Lazy fallbacks.** `EMPTY_DT_STATE` and the `or_insert_with` re-insert in `dt_state_mut`
  (`data_transfer/mod.rs:211`, `:224`, `:230`), `EMPTY_TOUCH_STATE` (`vm/host/events_modern/touch.rs:173`,
  `:189`), and the same default-on-missing-row written inline (`data_transfer/item_list.rs:96-:98`;
  `data_transfer/item.rs:100`, `:119`, `:175`, `:235`; `touch.rs:411`, `:435`) stand in for a missing row. After
  C3 a row is missing only in the released state (§1), whose outcome is a throw — not a default, and not the
  `expect` panic these fallbacks once replaced (comment at `vm/tests/tests_events_modern.rs:757` ff). C3's plan
  replaces each by that outcome, or names the reader that still needs it **[principle: dead code is connected or
  deleted]**.
- **IO explicit root (u10b).** The IO §2.2 `root` attribute returns "the root provided to the
  IntersectionObserver constructor", and the *intersection root* / *implicit root* (§2.2) follow from it; §3.2.1
  *initialize a new IntersectionObserver* sets no root slot (a spec gap, not elidex's) — so the explicit root is
  kept from construction to the observer's collection **[spec]**. Measured: unbind is what drops it (§4). The
  `clear_root_entities` call **moves** from `Vm::unbind` (`LC:299`, its only non-test caller) into
  `release_document_state`; u10a's `clear_pending_records` stays on `Vm::unbind`.
  - **The test goes through delivery.** In production the constructor runs in one bracket and delivery in
    another (`deliver_layout_observations`, `crates/shell/elidex-shell/src/lib.rs:422-:432`), so today the
    explicit root is always `None` at delivery, and C3 is the first time `gather_observations` uses one in
    production. No `root` getter exists to read the root back (facet of
    `#11-intersection-observer-algorithm-conformance`, PM 1865 Q16), and no existing VM test delivers with an
    explicit root (`intersection_observer_init_root_marshals_to_entity`,
    `vm/tests/tests_intersection_observer.rs:195`, only constructs). C3's red test: construct with `{root: el}` in
    bracket 1, deliver in a later bracket, assert `rootBounds` / `isIntersecting` against a root **that is in
    the tree and has a `LayoutBox`**.
  - **What the test must not pin** — three gaps that become reachable with C3 (results do not get worse: today
    the viewport is used anyway). IO §3.2.10 step 1: the observer list is the observers "whose root is in the
    DOM tree of document", so an observer whose explicit root was removed is not processed at all; the code has
    no such filter. IO §2.2 *root intersection rectangle*: a document root → the viewport; otherwise a root with
    a content clip → its padding area; otherwise → *getting the bounding box*, which for an element without boxes
    is a zero rect (CSSOM View *get the bounding box* step 2), not the viewport — the code falls back to the
    viewport (`crates/api/elidex-api-observers/src/intersection/mod.rs:301-:308`), right for a `Document` root
    and wrong for an element root, so a fix that merely deletes the fallback would break `root: document`. IO
    §3.2.10 step 2.2, substeps 5–6: a target that is not in the root's document, or not a descendant of an
    element root in the containing block chain, is skipped; the target loop has no such test **[spec]**. All
    three go to `#11-intersection-observer-algorithm-conformance` as new facets (§7 L-10).
- **Pins for the transient queues.** C3 adds empty-at-bracket-end tests for u10a / u10c / u11 for the two
  bracket kinds Step 0 measured (eval; `dispatch_event`). One production bracket runs neither `drain_tasks` nor a
  CE checkpoint of its own: `animation_microtask_checkpoint` (`lib.rs:335-:343`, `run_microtasks` only); C3's
  pins cover that bracket kind too, or its plan says why its queues are empty. The u10c pin is adjusted by C4
  (§5 C4 (3)).
- **Comments.** With the move C3 rewrites the comment above the scrub (`LC:280-:296`, which names
  `#11-wrapper-cache-cross-dom-discriminator` as the eventual subsumer and "interim form unchanged until B1")
  and the doc of `clear_root_entities` (`intersection/mod.rs:233-:247`: "Called by the embedder at `Vm::unbind`
  time" becomes false); `LC:292` and `intersection/mod.rs:241` are the 2 of the 14 discriminator sites that are
  C3's (PM 1835 Q9). The two comments that cite the closed `#11-event-dispatch-extra` and the false sentence in
  `vm/object_kind.rs` are L-8 (§7). Sweep, at least: `vm/mod.rs:1591`, `data_transfer/mod.rs:205`, `:656`,
  `touch.rs:169`.

### C4 — the mutation dispatcher lives as long as the `Vm` is bound to its World; Range, NodeIterator and Selection rows are kept

Tables: u2a, u2b, u2d; u1's dispatcher half; u10c re-judged. Deps: C1, RC-1a landed (PM Q4),
`#11-selection-range-unregistered-by-gc` fixed (PM 1875), **BX-3 and BX-4 landed (PM 1900)**. Owner stays VM P4
(ruling 5).

**Landing** (ruling 2026-12-19 r2, PM 1900) **[principle: ECS-native first; One issue, one way]**.

- **Why C4 waits for BX-3 and BX-4.** Style and layout write `TreeRelation` through the hooked chokepoints between
  brackets (the render pass row of (2)). Today nobody hears it; a dispatcher that spans brackets would. Two examples,
  by reading: rebuilding `p::before` turns a held boundary `(p, 1)` into `(p, 0)`; fixup that wraps an orphan cell
  moves every boundary inside the cell to the old parent and enqueues `disconnectedCallback` / `connectedCallback`
  for a custom element in it. Range needs both edges: BX-3 removes the first, BX-4 the second. Muting the consumers
  during rendering is not the fix: it is a second mechanism for what the render-constructs program repairs at the
  writer.
- **Condition, checked at C4's base: a render pass alone (style, layout, paint; from `re_render` and from the first
  build) delivers zero events to the dispatcher's entry.** C4's plan decides how to measure it; reusing BX-0's
  measurement (a dispatcher-entry counter with a positive control) is the obvious way. BX-0's allowlist is not
  enough by itself: it lists tree-relation writes, and the condition is about events of every kind. If a rendering
  writer is left, C4 does not merge.
- **One landing unit.** The dispatcher's lifetime (1), the kept rows (4) and the switch of the custom element reaction
  producer (3) land together; main never holds only one of them. The lifetime alone enqueues a flushed mutation's
  reaction twice (the record leg still runs); the producer switch alone loses the reactions of flushed mutations;
  the kept rows alone turn today's noticeable loss into a silently stale boundary. Whether behaviour-neutral
  preparatory PRs go in front is C4's plan's call.
- **C4 is not split further** (driver decision D7). The parts not tied to the two edges are already separate units
  (the Selection GC slot is L3's own PR) or too small to carry alone (the unbound gates of (5)). **Until BX-3 and
  BX-4 land, the loss of Range, NodeIterator and Selection state across brackets stays as it is today** (§4): a held
  Range or NodeIterator throws in the next bracket, and the selection is empty.

**(1) The change is a lifetime.** Today the mutation dispatcher is per bracket: `Vm::bind` builds a
`ConsumerDispatcher`, runs `initialize_consumers` and installs it on the `EcsDom` (`vm/vm_api.rs:280-:330`), and
`Vm::unbind` removes it (`LC:37`) and clears the registries behind it (`LC:49-:64`). After C4 its life is the span
in which the `Vm` is bound to its World and its document is not released — from the first bind (the one that
makes C1's claim) to document release.
Everything else in C4 follows from this.

- **Installed once per document**: at the `Vm`'s first bind, after the init pass — and, in the harness only, at
  the first bind after a document release (§1 Released), which finds none installed. Any other bind of the same
  `Vm` neither builds nor installs a dispatcher. The `debug_assert!(displaced.is_none())` (`vm/vm_api.rs:325-:330`) stays, and **it
  must hold at the second bracket because that bind does not install** — not because the assertion was weakened
  (a release build today would silently replace the dispatcher).
- **`initialize_consumers` runs once, with the install** (it needs the dispatcher before the `EcsDom` owns it).
  It has two delegates (`vm/consumer_dispatcher.rs:146-:149`). The event-handler pass is once per document
  already (marker `PreBindHandlerAttrsProcessed`). The base URL pass today re-derives `<base>` state at every
  bind, which, as a side effect, repairs state after a mutation that fired no event — one made inside a
  take-window (`despawn_subtree`, `crates/core/elidex-ecs/src/dom/tree/teardown.rs:273`; a detached fragment
  parse, `:365`; the inert document, `crates/dom/elidex-form/src/inert_document.rs:116`). C4's plan shows that no
  base URL state can go stale that way, or keeps the re-derivation as an explicit step of its own.
- **One registry pair for that life.** `bind` stops rebuilding `live_range_registry` (`vm/vm_api.rs:280-:283`);
  `node_iterator_states_shared` is already one `Arc`. `LiveRangeRegistry::next_id_marker` /
  `restore_next_id_marker` (`crates/dom/elidex-dom-api/src/range/live.rs:378`, `:387`; only callers
  `vm/vm_api.rs:280`, `:282`) exist only for the rebuild and are deleted, if RC-1a's diff adds no caller (driver
  decision D6) **[principle: dead code is connected or deleted]**.
- **Removed at document release.** When `release_document_state` runs bound (P1–P4, §3a K1) it removes the
  dispatcher first and then clears the registries and rows, the order `LC:17-:29` explains; the strong-count
  assertion (`LC:65-:69`) moves with it. When it runs from the **unbound `Drop` backstop** (`engine.rs:825-:826`;
  P5–P7) the `Vm` cannot reach the `EcsDom` (today's removal is behind `hd.is_bound()`, `LC:33`); the dispatcher
  is then released when the `EcsDom` itself is dropped. That is memory-safe — the consumers hold `Arc`s and ECS
  components, no host pointer **[read]** — but C4's plan must show that no `EcsDom` outlives its `Vm` and is then
  bound by another `Vm` (whose install would displace a live dispatcher and trip the assertion), or put the
  release on that path.
- Worker VMs are unchanged: `bind_worker` installs no dispatcher (`vm/vm_api.rs:393`).

**(2) Who produces and who consumes — today, and after C4.** Derived from (1); each cell was read at the merged
tree unless marked. "Between brackets" = the `Vm` is unbound and no dispatcher is installed.

| Who | Today, in a bracket | Today, between brackets | After C4 |
|---|---|---|---|
| live range consumer (`LiveRangeBridge`) | updates boundary points at each mutation | absent — and its registry was cleared at unbind, so there is nothing to update | hears every DOM mutation; rows kept (4) |
| NodeIterator consumer (`NodeIteratorAdjuster`) | runs the pre-remove steps | absent; states cleared | as above |
| base URL consumer (`BaseUrlMaintainer`) | maintains `BaseFrozenUrl` / `DocumentBaseUrl` on `<base>` mutations | absent; the next bind's init pass re-derives from the tree | hears them; init pass once (1) |
| form control consumer (`FormControlReconciler`) | re-derives `FormControlState` on attribute mutations, attaches it on insert, runs the cloning steps | absent, and it has no init pass — derived state stays stale after an out-of-bracket attribute write | hears them |
| event-handler attribute consumer (`EventHandlerAttributeConsumer`) | records handler source on `AttributeChange` / `Insert` | absent — this is `#11-unbound-attribute-writes-bypass-consumers`; init pass once per document, at the first bind | hears them (compile stays lazy and VM-side, at first read / dispatch); writes before the first bind remain the init pass's |
| canvas consumer (`CanvasReconciler`) | resets the `Canvas2dContext` bitmap on a `width` / `height` change | absent | hears them (it touches the component that C2's kept contexts read) |
| custom element consumer (`CustomElementReactionConsumer`, `crates/dom/elidex-custom-elements/src/consumer.rs`) | enqueues reactions into `ce_reaction_queue` at the mutation; the bracket's checkpoints drain it | absent | **the only producer of reactions** (3) |
| host-side record leg (`enqueue_ce_reactions_from_records`, `vm/host/custom_elements/records.rs:47`, first step of `deliver_mutation_records`, `vm/host/mutation_observer.rs:425-:450`) | runs in the bracket the shell opens after a flush that returned records, and enqueues a reaction per record | — it exists because the dispatcher is absent between brackets (its module doc, "No-double-enqueue invariant": "the shell runs `flush` UNBOUND (dispatcher cleared at `unbind`)") | **removed** (3) |
| MutationObserver records | a `MutationRecord` returned by the record-producing seam and committed by the host (`commit_notify_records`, `vm/host/dom_bridge.rs:57`); #1015's transient registrations are added at that commit (`vm/host/mutation_observer.rs:561`) | records of flushed mutations are returned by `session.flush` and delivered in the next bracket (`deliver_mutation_records`: notify + deliver); a direct write produces none | **unchanged**: records do not ride the dispatcher (DOM §4.3.2 *queue a mutation record* is a separate mechanism). The MutationObserver leg of `deliver_mutation_records` stays, the transient registrations stay cleared per bracket (u1), and the missing producers keep their owners (8) |
| *writer:* the render pass — style and layout (`re_render`, `crates/shell/elidex-shell/src/lib.rs:601`, style `:699`, layout `:720`; first build `pipeline.rs:376`, `:385`) | does not run in a bracket | every style resolution destroys and rebuilds `::before` / `::after` (`crates/css/elidex-style/src/pseudo.rs:15-:22`, `:81-:87`); table fixup moves author nodes under anonymous wrappers (`crates/layout/elidex-layout/src/layout/anonymous_table.rs:106`, `:108`, `:157`, `:166`, `:171`; `crates/layout/elidex-layout-table/src/grid.rs:232`, `:243`, `:433`, `:479`, `:488`, `lib.rs:363`); both through the hooked chokepoints, unheard | not a writer any more: BX-3 and BX-4 took these writes out of the DOM tree (Landing) |
| *writer:* unbracketed `session.flush` (`crates/shell/elidex-shell/src/lib.rs:619`, `:625`; `pipeline.rs:155`) | — | applies the buffered `Mutation`s through `apply_mutation` and the `EcsDom` chokepoints (`crates/script/elidex-script-session/src/session.rs:130-:142`, `mutation/mod.rs:199` ff); no consumer hears them; reactions come from the record leg. No production producer of the buffer is known: the non-test callers of `record_mutation` are `crates/dom/elidex-dom-api/src/element/markup.rs:56`, `:117` only, and `#11-session-mutation-buffer-no-producer` says neither is reached | all seven consumers hear each mutation; one reaction per mutation; records as today |
| *writer:* the shell's dialog close (`crates/shell/elidex-shell/src/content/form_input.rs:176` → `close_the_dialog`, `crates/dom/elidex-dom-api/src/dialog.rs:84`, `remove_attribute("open")`) | (the VM's `dialog.close()` is the in-bracket caller) | no consumer hears it and no record is produced; the bracket of the `close` event follows at once (`form_input.rs:180`) | the consumers hear it; a reaction it enqueues is drained in the `close` event's bracket; still no record (`#11-method-driven-attribute-records`) |
| *writer:* the shell's form reset (`crates/shell/elidex-shell/src/content/form_input.rs:306` → `reset_form`, `crates/dom/elidex-form/src/submit.rs:509`) | (`form.reset()` is the in-bracket caller, `vm/host/html_form_proto.rs:605`) | runs after the `reset` event's bracket has closed; for an `<output>` in value mode it removes every child and appends the default text (`submit.rs:563-:573`); no consumer hears it | the consumers hear it; **no bracket follows in that function**, so a reaction it enqueues waits ((3) item 3). The form program's `fe5` plans to move the call into a bracket (`docs/plans/2026-12-form-entry-list-umbrella.md:434-:436`); C4 does not depend on it |
| *not writers:* `selected` through `init_form_controls`; iframe `src` | — | the two writers the bypass slot's ledger row named. `init_form_controls` (`crates/dom/elidex-form/src/init.rs:37`) writes no attribute and runs before the first bind (`pipeline.rs:576`, before `:589`); the `selected` writes (`select/mod.rs:141-:166`) come from the VM in a bracket; `content/iframe/lifecycle.rs` has no attribute write outside its tests (`git grep -n -F -e 'set_attribute(' -e '.set('` there hits `:584`, `:659` only, inside `mod tests` from `:438`; control: the same expression hits `select/mod.rs:141`) | — |

This inventory is not complete. C4's plan derives it by search — every caller, outside a bracket, of a function that
reaches an `EcsDom` mutation chokepoint (accessibility and wasm included, which no round has read) — and does not
take it from a ledger row or from this table.

**(3) Driver decision D4 — one producer of custom element reactions, for every DOM mutation.** The spec enqueues one
reaction per mutation, at the mutation **[spec]**:

- DOM §4.9 *handle attribute changes*: step 1 queues one "attributes" mutation record; step 2, "If element is
  custom", enqueues one `attributeChangedCallback` reaction; HTML §4.13.7 *enqueue a custom element callback
  reaction* step 5 then returns when the callback is `attributeChangedCallback` and the definition's observed
  attributes do not contain the name.
- DOM §4.2.3 *insert* step 7.7.1.2: `connectedCallback`, when the inclusive descendant is connected, is an
  element, has a non-null custom element registry, and is custom.
- DOM §4.2.3 *remove* steps 12 and 14.1: `disconnectedCallback`, when the node (or descendant) is custom and
  isParentConnected is true.

Two reactions for one mutation are a defect against these steps, and (1) alone would create it: a flush would
fire events into the custom element consumer, and `deliver_mutation_records` would then enqueue the same
mutations again from their records. So after C4 **the dispatcher consumer in `elidex-custom-elements` is the one
producer, for every DOM mutation, in or out of a bracket, flushed or written directly, and the record leg goes**.
Keeping the record leg and muting the consumer while unbound is not the fix: it puts a bound-state branch into
the dispatcher, leaves the producer in `vm/host/`, and leaves the dialog close without a reaction **[principle:
One issue, one way; ECS-native first; Layering mandate]**. Before it removes the leg, C4's plan shows:

1. every `Mutation` variant that `flush` applies reaches the dispatcher — the 11 variants of `apply_mutation`
   (`mutation/mod.rs:199-:245`; set / remove attribute, text data and innerHTML were read in round 4, the
   child-list variants and insertAdjacentHTML were not; the two CSS-rule variants apply nothing). **One case does
   not**: `fire_after_insert` / `fire_after_remove` return before dispatching when the node or its **parent** is a
   shadow root (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:623`, `:677`), so a custom element directly under a
   connected shadow root gets no event when it is inserted or removed. The VM's own mutations take the same
   chokepoints and already lose the reaction; the record leg, which tests only the parent's connectedness
   (`records.rs:99`), covers it for flushed mutations, and goes. DOM *insert* step 7.7.1.2 and *remove* steps 12 /
   14.1 have no such exception, so this is a defect against them **[spec]**. C4 does not lift the guard, on which
   the live range consumer relies (`crates/dom/elidex-dom-api/src/range/live.rs:38-:41`; the tree-model umbrella,
   `docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md:556`). The custom element half
   and the NodeIterator half (*remove* only) belong to `#11-ce-reactions-shadow-root-direct-child` (Owner L3). No edge: no production producer of the buffer is known ((2));
2. the shell's direct writes are covered (the writers of (2), from C4's own inventory);
3. **when reactions queued between brackets run.** Spec: with an empty custom element reactions stack the
   element goes to the backup element queue, which a microtask processes (HTML §4.13.7 *enqueue an element on
   the appropriate element queue* step 2) **[spec]**. In elidex they wait in `ce_reaction_queue` for a bracket;
   today `Vm::unbind` clears that queue (`LC:325`, u10c), so a following bracket that reaches no CE checkpoint
   (`animation_microtask_checkpoint`) would drop them. Worked example: script puts a custom element into an
   `<output>` whose value it has set, and the user clicks the reset button; `reset_form` removes the element after
   the `reset` event's bracket, its `disconnectedCallback` reaction (*remove* step 12) is queued, and no bracket
   follows in that function. C4's plan decides where they run and re-judges that clear; if the queue has to
   survive a bracket end, its clear moves into `release_document_state` (§3a K1) and C4 adjusts C3's u10c pin;
4. what goes with the leg: `records.rs`; `MutationRecord::parent_was_connected` (`mutation/mod.rs:180`, whose
   only reader is `records.rs:99`); the two-leg comments in `consumer.rs:139-:141` and `:288-:306`; the
   record-leg tests in `vm/tests/tests_custom_elements/mutation_delivery.rs`, which hand-build records with no
   DOM write; the shell comments that describe the record → reaction enqueue (`lib.rs:357-:367`, `:607-:617`;
   `pipeline.rs:139-:147`);
5. a red test: one `SetAttribute` on an observed attribute and one insert, made outside a bracket, once through the
   buffer's flush (while the buffer exists: `#11-session-mutation-buffer-no-producer` has no order with C4) and once
   by direct `EcsDom` calls → each time exactly one `attributeChangedCallback` and one `connectedCallback`. The existing
   `no_double_fire_vm_native_and_external_record_same_turn` (`mutation_delivery.rs:26`) asserts only that
   `flush` is empty.

**(4) The kept rows, and what keeps each alive across a GC.**

| Kept | Lives as long as | Note |
|---|---|---|
| a Range's registry entry + its `range_instances` row | the Range wrapper is marked; prune unregisters a dead one (`vm/gc/prune.rs:413-:432`) | A Range with no wrapper is not reached by prune (§2 I-gc × I-dispatch). The selection's active Range is the exception that must outlive its wrapper — next row |
| the active `RangeId` named by `selection_state` | **must be**: as long as `selection_state` names it. **Is today**: as long as the Selection wrapper is marked (§2 I-hold × I-gc) | `#11-selection-range-unregistered-by-gc` (Owner L3, a small separate PR right after its D-1). Edge slot → C4 (PM 1875); if the fix is not in when C4 starts, it is C4's prerequisite PR. Spec: Selection API §2 — "Once a selection is associated with a given range, it must continue to be associated with that same range until this specification requires otherwise"; `addRange()` step 3 sets the range "by a strong reference" **[spec]**; a GC is not a spec step |
| a NodeIterator's state + its `node_iterator_instances` row | the iterator wrapper is marked (`prune.rs:453-:469`); its `filter_object_id` is marked from the wrapper's trace arm (`vm/gc/trace.rs:1072`) | — |
| `selection_state` | document release (no key object) | Selection API §2: "Every document with a browsing context has a unique selection associated with it" **[spec]** |
| `selection_instance` | weak: cleared when the Selection wrapper is unmarked (`prune.rs:478-:481`), re-created by `getSelection()` | wrapper identity, not content |
| `selectionchange_pending` | a pending-event flag, not content | today a flag still set at bracket end is dropped and the event is lost; kept, the event fires in the next bracket that drains tasks (`vm/host/dom_selection_proto.rs:673`). C4 states this and tests it |

**C4 owns the test** that holds no JS reference and runs a GC between two brackets: bracket 1 runs
`(function(){ var r = document.createRange(); r.setStart(t,1); r.setEnd(t,3); getSelection().addRange(r); })()`,
a GC runs, bracket 2 reads `getSelection().rangeCount` = 1 and the same boundary points. (Step 0's probe held
`s`, which kept the trace edge alive, so it could not see this.)

**(5) Unbound and released outcomes: C4 changes none** (§1 I-unbound; PM 1872 (b) puts the final outcome with
L3's brand-check program). Range readers throw the "detached" `InvalidStateError` — they already gate first
(`read_range`, `vm/host/range_proto.rs:344`, and its siblings), which is what `tests_range.rs:396` / `:366` pin.
NodeIterator readers — the five getters and both step methods — throw their "detached" TypeError: today from the
missing row (`vm/host/node_iterator_proto.rs:161-:238`, `:259-:269`), after C4 from a `host_if_bound()` gate
placed before the active-flag write, as in C2. Selection readers throw the `InvalidStateError` their existing
gates throw (`vm/host/dom_selection_proto.rs:361`, `:393`). Released (§1): a Range whose `range_ref(id)` lookup
returns `None` throws the detached `InvalidStateError` (face (a) below); a NodeIterator with no row throws;
`selection_state` starts again empty.

**(6) Faces with RC-1a / X13 (PM 1838).** RC-1a defines `LiveRangeRef` (registry `Arc` + `RangeId`); C4's plan
assumes how one is obtained after RC-1a and changes only the registry's lifetime. (a) RC-1a's invariant U (RC-1a
plan `:334`, today "a Range used after `Vm::unbind` throws the VM-defined detached InvalidStateError before any
engine call") is rewritten by L3 as "a Range whose lookup `range_ref(id)` returns `None` throws the VM-defined
detached InvalidStateError before any engine call" — true before and after C4; RC-1a §4.4 (`:581`) is the lookup.
(b) RC-1a adds a spec-observable test "a held Range is still usable in the next bracket of the same document",
`#[ignore]`d with C4 named as its receiver; **C4 removes the ignore at its cutover**. (c) The RC program's own
reading of the detached error ("a Range used after `Vm::unbind`", program `:967` at `origin/main` `88507838`;
`:1010` at `range-rc1-plan` `c44ba7a9`) and of the bind / unbind dispatcher span (`:695-:697` at `88507838`;
`:737-:739` at `c44ba7a9`) is the same face; L3 fixes both in RC-1a's plan PR together with `:334` (PM 1843 Q11,
§7 L-6), and C4's plan restates them against (1).

**(7) Pins.** C4 flips `vm/tests/tests_selection.rs:867` (§4) and un-ignores RC-1a's test; `tests_range.rs:396`
and `:366` stay; no new pin of the per-bracket detach is added on either side (§7 L-6).

**(8) Neighbouring slots** — from a search of the slot ledger on the symbols and files C4 touches (dispatcher,
consumers, registries, the three tables, `session.flush`, `deliver_mutation_records`, the CE queue), not only
from review findings. "C4's plan" in the last column means C4's plan makes the statement and its plan-review
checks it.

| Slot (Owner) | What it shares with C4 | Edge | Who decides |
|---|---|---|---|
| `#11-selection-range-unregistered-by-gc` (L3) | the GC half of u2d (4) | **slot → C4** | PM 1875 |
| `#11-render-constructs-in-dom-tree` (rendering; BX-3 Layout, BX-4 L1) | the render pass row of (2) | **{BX-3, BX-4} → C4** | ruling 2026-12-19 r2, PM 1900; C4's plan measures the condition of Landing at its base |
| `#11-element-lifecycle-hooks` (L3, program P1; Re-eval 2026-12-16, passed) | its risk P1-R2 is written on "dispatcher lifetime per bind bracket", and its gap names shell-side writers outside a bracket: (1) and (2) change both | none | C4's plan states the lifetime P1 can rely on; the PM tells L3 if P1's plan starts first |
| `#11-unbound-attribute-writes-bypass-consumers` (Layout, the EH-attrs-at-creation program; Re-eval 2026-12-31) | the same gap as (1), seen from the event-handler consumer; EH's D-5 relies on "the consumer is rebuilt at every bind" (`docs/plans/2026-10-event-handler-attrs-at-creation.md`) | none; owner unchanged (PM 1872 Q21) | the slot's row will name BX-4 and BX-3 as the PRs that end its table-fixup part, and `reset_form` as the writer that remains (PM, 2026-12-19). C4's plan states whether the spanning install closes that remainder and what is left (writes and inserts before the first bind; mutations inside a take-window); Layout closes or keeps its slot on that statement |
| `#11-session-mutation-buffer-no-producer` (L3) | it deletes the buffer whose flush is a writer of (2) and whose records feed the record leg; its precondition "confirm the shell's external record → reaction use" is the subject of D4 | none: separate PRs, no order (PM 1894 Q25); whichever lands second finds less to delete | C4's plan states the buffer's status at its base |
| `#11-host-data-full-decomposition` (JS/VM = VM P4 + CS; Re-eval-date 2026-12-16, passed) | its `traversal` sub-struct is exactly C4's rows; Trigger "next heavy host_data field-layout touch (… batch-bind …)" | none | C4's plan says whether its diff is such a touch (changing where fields are cleared is not; moving them is, and then the decomposition is its own PR first); the PM re-dates the slot |
| `#11-nodeiterator-candidate-reference` (L3) | what the pre-remove steps compute (`crates/dom/elidex-dom-api/src/traversal/node_iterator.rs`); C4 only makes them reach kept rows | none | C4's plan: no red test pins a result that slot changes (incl. its facet for a removed last child) |
| `#11-traversal-filter-active-flag-in-host` (L3) | the active-flag lines of `vm/host/node_iterator_proto.rs:268-:269` | none: whichever lands second places the bound gate before the flag write wherever it then lives | C4's plan (the rule of C2) |
| `#11-method-driven-attribute-records` (L3) | the dialog close: C4 changes which consumers hear the write, not whether a record exists | none — not a C4 surface (correction to PM 1843) | — |
| `#11-normalize-mutation-records` (X41, DOM-Codex) | a missing producer on the record channel; `normalize()` is also an I-dispatch source | none | C4's plan: its normalize test asserts live range updates, not records |
| `#11-ce-reaction-mutation-observer-ordering` (DOM/ECS = L3 + DOM-Codex) | D4 edits `deliver_mutation_records`, where the order of reaction enqueue and observer delivery for flushed records is set | none | C4's plan: no test of C4 pins the relative order of a reaction and an observer callback. *Ledger search* |
| `#11-selectionchange-queue-user-interaction-task`, `#11-selection-change-on-noop-range-mutation` (L3) | the flag `selectionchange_pending` | none | C4's plan: C4 changes only whether the flag survives a bracket end. *Ledger search* |
| `#11-dispatcher-take-window-unwind-guard` (L3) | the four take-windows, inside which a mutation fires no event — after C4 also between brackets | none | C4's plan lists the take-windows as the known source of unheard mutations ((1), init pass). *Ledger search* |
| `#11-live-range-bridge-wide-sibling-index`, `#11-mutation-index-linear-sibling-walk` (L3) | what the live range consumer misses past the sibling cap, and its per-mutation cost while installed — after C4 also for out-of-bracket mutations | none | C4's plan: tests stay below the cap; the cost is noted for the slot. *Ledger search* |
| `#11-range-comment-claims-vs-behaviour`, row (3) (L3) | the wiring comment at `vm/host_data/mod.rs:350-:357`, which C4's sweep rewrites | none: whoever lands second re-reads | — *Ledger search* |

Read and found to share nothing with C4: `#11-wasm-dom-op-mutation-records-not-delivered` (VM P4; record channel
only).

**(9) Tests across a render pass.** Two brackets with a `re_render` between them; bracket 2 reads what bracket 1
held. Each row has a positive control in which script makes the same move in a bracket. The fixture `cell` is a
`<span style="display: table-cell">` with one Text `t` = "abcd"; **bracket 1 appends it** to an empty block `div`,
because fixup moves a given cell once and then finds it wrapped (`anonymous_table.rs:45-:56`, `:86-:97`).

| Held in bracket 1 | After `re_render` | Control: script makes the move | Needs |
|---|---|---|---|
| `p` with one Text child and `p::before { content: "x" }`; a Range collapsed at `(p, 1)` | `(p, 1)` | `q` with children `b`, Text; a Range collapsed at `(q, 1)`; script removes `b` and inserts a new Text before `q`'s first child → `(q, 0)`: *live range pre-remove steps* 6–7 (1 is greater than index 0), then *insert* step 5, child non-null, increases only an offset greater than child's index, and 0 is not | BX-3 |
| a Range `(t, 1)`–`(t, 3)` | `(t, 1)`–`(t, 3)` | script inserts `w` before `cell` and appends `cell` to `w` → both boundaries `(div, 1)`: *adopt* step 2 removes the node from its parent, and *live range pre-remove steps* 4–5 set a boundary on an inclusive descendant to (parent, index) | BX-4 |
| a NodeIterator with root `div`, after three `nextNode()` calls: reference `t`, pointer before false | the same reference and pointer | the same move → the reference leaves `t`: *adjust a node pointer* step 3 gives `w`, the previous sibling's last inclusive descendant. The test asserts only that it is not `t`; the choice is `#11-nodeiterator-candidate-reference`'s subject | BX-4 |
| a defined custom element in `cell`; `connectedCallback` ran 1 time, `disconnectedCallback` 0 | 1 and 0, read after a later bracket's CE checkpoint; no reaction queued | the same move → 2 and 1: *remove* step 14.1 (a custom descendant, isParentConnected true), then *insert* step 7.7.1.2 | BX-4 |

The steps are DOM §4.2.3 (*insert*, *remove*), §4.5 (*adopt*), §5.6 and §6.1 **[spec]**. Two guards against a vacuous
pass: each case asserts that the pass rendered the generated text or the anonymous boxes; and, since all four would
also pass with no dispatcher between brackets, one more case mutates the DOM there, **by a direct call of the
`EcsDom` mutation methods in the test**, so that it does not depend on which production writer is left: a Range
`(t', 0)`–`(t', 1)` over the only Text of an element `out`, then `t'` is removed between the brackets → both
boundaries `(out, 0)` (steps 4–5 above) **[spec]**. D4 item 5 is the same guard for reactions. The shell's form reset
of an `<output>` (HTML §4.10.12: string replace all) is the same case end to end while `reset_form` writes between
brackets; the form program's `fe5` moves it into one.

**Comment sweep, at least**: `vm/host_data/mod.rs:351-:354` and the `selection_state` field doc;
`vm/host/dom_selection_proto.rs:234`; `vm/host/range_proto.rs:299-:300`, `:326-:328`;
`crates/dom/elidex-dom-api/src/range/live.rs:344`, `:409`; `crates/core/elidex-ecs/src/dom/mod.rs:233`
("Production caller: `Vm::bind` installs …"); the bind / unbind comments of (1); the module doc of `records.rs`.

**B1 hand-off**: B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) deletes `WorldBinding` and its check once a
`Vm` is bound to its agent's World by construction (ruling 6, ruling 12-13 condition 6), and its §8 "`bind_epoch`
disposition" bullet (`:681`) is discharged by C1. Document-release clears of u2/u4/u6/u10b move to B1's grain rule
(component or per-VM side-store) with the rest of exception (a); C1's check does not open that migration.

### §5a. Per-PR plan memos — what each must settle

Each child writes its own per-PR plan memo and runs `/elidex-plan-review` on it before implementation (CLAUDE.md
Edge-dense work; terminal slices under this umbrella). The lists point at §5, where the design is; they add
nothing to it. Every list also carries the common items of §5 (pins, comment sweep over `crates`, reader audit
against §1, the ✗ rows of §6 that name the child).

- **C1**: spelling and module of `WorldBinding` / `claim_binding` (§5b); the binding's field on `Vm` (ruling 12-13
  condition 3) and what it means for `#11-vm-inner-substruct-decomposition` (PM 1865 Q18); the dedicated entity and
  its four invariants, with every enumeration of the World read (condition 4, PM 1904); the full set of bind entries, each claiming before a World reference is
  stored, with `HostData::bind` either receiving the binding or no longer an entry, and the wasm `HostState::bind`
  line; the trip-wire over callers of `claim_binding` and construction sites of `WorldBinding`;
  the four hecs calls of §3 condition 4 at zero, by clippy with a control test; condition 4's World-swap measurement re-run against C1's diff; the `HostDriver` `# Panics` text (D5); the class of each of
  the 8 tests (§4), `tests_storage.rs:492` as a pin named for its slot; StaticRange *valid*'s home and the
  split with L3's Validity facet; the `bind_epoch` acceptance sites; the docstring rung (VM-defined); the 12
  discriminator comment sites.
- **C2**: the full `WrapperKind` secondary list against the u5 property (`Attr` the stated exception); the 2D
  retain with the receiver check unchanged, the adaptation for either landing order against PR-1b, and the
  statement of C1 as precondition in the rewritten comment at `canvas/mod.rs:238`; the second-World test; the
  pin `assigned_slot.rs:57` term by term (§4); the reader-by-reader gate audit (TreeWalker incl. the
  active-flag write, options, `with_collection`, the 2D check) and the gate's place relative to
  `#11-traversal-filter-active-flag-in-host`; I-gc per kept table — `tree_walker_instances` and
  `filter_object_id` from the trace arm, the kept secondaries from `mark_agent` / `retain` (§2), each strong /
  weak / pruned; the wording of the `#[ignore]`d `Attr` test (four arms) and of the retain comment, and that
  C2's diff touches no `Attr` state.
- **C3**: the confirmation against its diff that `DataTransferState`'s shape is unchanged; the reader audit of
  u6a / u6b with each reader's class — VM-only → held value while unbound; DOM lookup (`setDragImage`'s element
  argument) → today's outcome; every lazy fallback and inline default replaced by the released outcome or its
  reader named; the delivery test for u10b and the three things it does not pin; the pins for the transient
  queues incl. the microtask-only bracket; I-gc from the trace arms for the `Touch` target, a `TouchList`'s
  items and a `DataTransfer`'s `items_wrapper`, `files_wrapper`, File `file_id`s and `file_entries`; the move of
  `clear_root_entities` and its comments; the 2 discriminator sites; L-8.
- **C4** (complete; each item names its place in §5 C4):
  1. the install: where "installed" is recorded, that a later bind neither builds nor installs (a bind after a
     release excepted), that the assertion holds unchanged (1);
  2. the removal: in `release_document_state` when bound; on the `Drop` backstop path, the proof or the release
     (1);
  3. the init pass run once; base URL state against take-window mutations (1);
  4. one registry pair; the marker pair deleted after checking RC-1a's diff (D6); how a `LiveRangeRef` is
     obtained after RC-1a (1), (6);
  5. table (2) re-derived at C4's base, with the writer inventory by search, and every I-dispatch source of §1
     (insert, remove, replace data, split, normalize) reaching kept rows — the ✗ rows of §6;
  6. D4's five items, incl. where between-bracket reactions run and the fate of the u10c clear (3);
  7. I-gc for each kept row from the trace arms and prune; a registered Range with no wrapper; the lock order
     with prune; the Selection slot's fix as prerequisite and C4's GC test (4);
  8. the `selectionchange_pending` statement and its test (4);
  9. the reader audit of u2a / u2b / u2d; unbound outcomes unchanged; the released outcome; the gate's place
     relative to the active-flag slot (5);
  10. the three RC-1a faces (6) and the pins (7);
  11. the statements table (8) assigns to C4's plan;
  12. Selection's "document with a browsing context" condition (§6);
  13. the landing condition measured at its base, and any behaviour-neutral preparatory PRs (Landing);
  14. the tests of (9).

### §5b. Layering and 1000-line tables (per child)

Layering (CLAUDE.md Layering mandate — `vm/host/` = prototype install, brand check, marshalling):

| Child | Stays in `vm/host/` / VM (engine-bound) | Algorithm home (engine-independent) |
|---|---|---|
| C1 | the bind-time call, the binding's field (placed by C1's plan, §3 condition 3), StaticRange brand check | `WorldBinding` / `claim_binding` in `elidex-ecs`; the one-World rule in the `HostDriver` contract (`elidex-script-session`); StaticRange *valid* — C1's plan places it |
| C2 | table lifetime (`LC`, `release_document_state`), reader gates, wrapper_store retain, the charge and the collection at the end of a bracket | collection walkers and TreeWalker steps already in `elidex-dom-api` (unchanged); **new**: `LiveCollection::retained_bytes` in `elidex-dom-api` and `DomString::heap_bytes` in `elidex-plugin`, the size of a collection for the GC trigger (C2's plan §1.4); 2D context state is the `Canvas2dContext` component (`crates/web/elidex-web-canvas/src/context.rs:177`; `elidex-api-canvas` has the plumbing only). No `Attr` algorithm is added or moved (PM 1863) |
| C3 | Touch / TouchList / DataTransfer state lifetime; IO registration call | none added: the drag data store algorithms stay where `#11-data-transfer-drag-data-store-layering`'s plan decides; UA drag → `#11-ua-drag-and-drop-processing-model`; IO registry and root handling in `elidex-api-observers` |
| C4 | when the dispatcher is installed and removed; registry lifetime; reader gates | boundary updates and pre-remove steps in the dispatcher consumers (`elidex-dom-api`), RC-1a's `LiveRangeRef`. **Custom element reactions: the dispatcher consumer in `elidex-custom-elements` is the only producer, for every DOM mutation; the host-side record leg (`vm/host/custom_elements/records.rs`) goes** (D4). No bound-state branch enters a consumer |

1000-line debt (CLAUDE.md touch-time split; line counts at the merged tree):

| Child | Files it touches over / near 1000 lines | Disposition |
|---|---|---|
| C1 | `vm/mod.rs` 2755 (comments `:1315`, `:729`, `:753`; and the binding's field, on `Vm`) | comment-only touches need no seam judgment; the field is on `Vm`, not `VmInner`, so it is no trigger for `#11-vm-inner-substruct-decomposition` (Owner VM P4; Re-eval 2027-01-31; re-evaluated in C1's plan, PM 1865 Q18) |
| C1, C3 | `vm/object_kind.rs` 1601 (C1: `:353` comment, `:1078-:1083` field; C3: the `DataTransfer` doc `:995`, `:1001-:1002`) | flat case table (`ObjectKind` enum `:114-:1536`) — exempt per CLAUDE.md |
| C1 | `vm/gc/collect.rs` 1442 (comment `:456` only) | comment-only touch; the next PR that changes code in it judges |
| C3, C4 | `vm/gc/collect.rs` 1442 (root wiring of the kept tables, `:1265-:1381`), `vm/gc/trace.rs` 1239 (`TouchList` `:1024`, `DataTransfer` `:968`, Selection arm `:1095`) | only if the child's I-gc decision changes an edge's strength; then that child's plan judges the real cohesion seam and, if one exists, splits first as a standalone prereq. The Selection arm's change belongs to `#11-selection-range-unregistered-by-gc`'s PR, which judges for itself |
| C1 | `crates/core/elidex-ecs/src/dom/mod.rs` 949 | may cross 1000 with `WorldBinding`; C1's plan puts it in its own module under `dom/`, or splits first as a standalone prereq. C4 touches a doc comment only (`:233`) |
| C2 | `vm/tests/tests_dom_collection.rs` 930, `vm/tests/tests_named_node_map.rs` 932 (the pin `:788`, beside which the `#[ignore]`d `Attr` test would go), `vm/host/canvas/mod.rs` 826 | under; a new test goes to a new file if its file would cross |
| C3 | `vm/host/events_modern/data_transfer/mod.rs` 713, `touch.rs` 594, `LC` 635, `vm/tests/tests_events_modern.rs` 888 | under; new tests to a new file if `tests_events_modern.rs` would cross |
| C4 | `vm/tests/tests_selection.rs` 955, `crates/shell/elidex-shell/src/pipeline.rs` 969 (comment only), `vm/host/range_proto.rs` 906, `vm/vm_api.rs` 776, `vm/host/mutation_observer.rs` 759, `vm/host_data/mod.rs` 692 (`live_range_registry` `:357`, `selection_state` `:413`), `LC` 635 | under; new tests to a new file if `tests_selection.rs` would cross. `vm/mod.rs` 2755 is touched only if C4's plan moves fields there, and then the first row's disposition applies. `vm/host_data/mod.rs`: see `#11-host-data-full-decomposition` in §5 C4 (8) |

## §6. Spec coverage map

Numbers verified with `.claude/tools/webref` (`heading` / `dfn` / `body`): `heading dom 4.2.3` / `4.2.6` / `4.2.10` /
`4.2.10.1` / `4.2.10.2` / `4.3.1` / `4.4` / `4.9` / `4.9.2` / `4.10` / `4.11` / `5.5` / `5.6` / `6.1` / `6.2`;
`dfn dom "static collection"` / `"live collection"` (§4.2.10), `dfn dom valid` (for=StaticRange → §5.5), `dfn dom
"live range pre-remove steps"` (§5.6), `dfn dom "NodeIterator pre-remove steps"` (§6.1), `dfn dom "replace data"`
(§4.10), `dfn dom "split a Text node"` (§4.11), `dfn dom "normalize()"` (§4.4), `dfn dom move` (§4.2.3; `body dom
move` steps 9, 10, 18), `body dom concept-element-attributes-remove` (step 3), `concept-element-attributes-replace`
(step 5), `concept-element-attributes-set` (step 4); `heading html 4.12.5` / `4.12.5.1.3` / `4.12.5.1.11` /
`4.12.5.3` / `4.12.5.3.1` / `2.6.4.3` / `6.11.3` / `6.11.4`, `dfn html "fire a DND event"` (§6.11.4; `body` steps 4,
14, 15), `dfn html "DataTransfer()"` (§6.11.3; `body` step 2), `body html dom-canvas-getcontext` and
`dom-offscreencanvas-getcontext` (step 2, row "2d", column *2d*: "Return this's rendering context"), `dfn html
fillRect` (§4.12.5.1.11), `dfn html "output bitmap"` (§4.12.5.1.2); `heading touch-events 3` / `4`; `heading
intersection-observer 2.2` / `3.2.1`, `dfn intersection-observer root` (attribute → §2.2), `"intersection root"` /
`"implicit root"` (§2.2), `body intersection-observer initialize-new-intersection-observer` (§3.2.1, no step sets a
root); `heading selection-api 2` / `4.1`, `body selection-api definition` ("Every document with a browsing context
has a unique selection"). Added in Rev 2.4, run at the merged tree: `body dom handle-attribute-changes` (steps 1–2;
`dfn` → §4.9), `body dom concept-node-insert` (step 7.7.1.2), `concept-node-remove` (steps 3, 4, 12, 14.1), `body
dom dom-element-getattributenode`, `dom-element-setattribute` (steps 5, 7–8), `concept-element-attributes-set`
(steps 4, 6); `heading html 4.13.7`, `body html enqueue-a-custom-element-callback-reaction` (step 5) and
`enqueue-an-element-on-the-appropriate-element-queue` (step 2), `body html dom-datatransfer-setdragimage` (steps
1–3; `dfn` → §6.11.3); `heading intersection-observer 3.2.10`, `body intersection-observer
update-intersection-observations-algo` (step 1; step 2.2 substeps 5–6), `intersectionobserver-root-intersection-rectangle`
(`dfn` → §2.2), `body cssom-view-1 element-get-the-bounding-box` (step 2); `heading selection-api 3`, `body
selection-api definition` ("Once a selection is associated with a given range, it must continue to be associated
with that same range …"), `dom-selection-addrange` (step 3), `scheduling-selectionchange-event` (§6.2.1). Added in Rev 2.5: `body dom
live-range-pre-remove-steps` (steps 4–7), `nodeiterator-adjust-a-node-pointer` (step 3; `dfn` → §6.1),
`concept-node-adopt` (step 2; `dfn` → §4.5), `concept-node-insert` (step 5), `concept-node-replace-all` (step 5),
`string-replace-all` (step 3), `body html the-output-element` (the reset algorithm), `concept-form-reset` (step 2).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.6 Mixin ParentNode | querySelectorAll (static result) | held list read in a later bracket of the same document | `live_collection_states` clear moves (C2) | ✓ | yes |
| WHATWG DOM §4.2.10 Old-style collections | static collection / live collection | static: same nodes; live: current matches under the same root in the same World | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item / indexed getter | rebound to the same World → nodes represented | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item | unbound → safe default (VM-defined) | `with_collection` fallback (C2 keeps) | ✓ | no |
| WHATWG DOM §4.2.10.2 Interface HTMLCollection | length / item / namedItem | live collection held across brackets; unbound → safe default (**VM-defined** branch, not spec) | `with_collection` (C2) | ✓ | yes |
| WHATWG HTML §2.6.4.3 The HTMLOptionsCollection interface | length / item / namedItem | held `select.options` across brackets; unbound → safe default (**VM-defined** branch, not spec) | `html_options_collection.rs:101` bound gate (C2) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | valid (four conditions) | same World across brackets → the four conditions only | `isValid` (VM-defined exposure) without `bind_epoch` (C1) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch) | liveness: `dom.contains` of both containers (not one of the four conditions) | a container despawned in the same World → not valid | `static_range_proto.rs:365` (C1 keeps; VM-defined) | ✓ | no |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch, not spec) | bind of a different World | refused before any read (not a spec branch) | the bind entries → `claim_binding` (C1) | ✓ | no |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch) | `isValid()` while unbound | → `false` | `static_range_proto.rs:356-:357` (C1 keeps) | ✓ | no |
| WHATWG DOM §6.2 Interface TreeWalker | root / currentNode / step methods | walker held across brackets; unbound → every reader throws as today (**VM-defined** branch, not spec; the final outcome is L3's brand-check program's, PM 1872) | `tree_walker_states` + `host_if_bound` gate (C2) | ✓ | yes |
| WHATWG HTML §4.12.5 The canvas element | `getContext` step 2, row "2d": when this's context mode is already *2d*, "Return this's rendering context" | held context used in a later bracket, and `getContext('2d')` called again in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` registration kept across brackets, receiver check unchanged (C2, PM 1865 Q15) | ✓ | yes |
| WHATWG HTML §4.12.5.1.3 The canvas state | `fillStyle` and the rest of the drawing state on the held context | state read in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` component (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.1.11 Drawing rectangles to the bitmap | `fillRect()` on the held context (draws to the output bitmap, §4.12.5.1.2 — not canvas state) | drawn in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` receiver check (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.3 The OffscreenCanvas interface; §4.12.5.3.1 The offscreen 2D rendering context | `OffscreenCanvas.getContext` step 2, row "2d", column *2d*: "Return this's rendering context" | held offscreen context used, and re-got, in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `OffscreenCanvas2dContext` registration kept across brackets (C2, PM 1865 Q15) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range boundary points | Range held across brackets; unbound → the detached `InvalidStateError` as today (**VM-defined** branch) | one `live_range_registry` for the `Vm`'s bound life (C4) | ✗ (C4's plan enumerates) | yes |
| WHATWG DOM §4.2.3 / §4.10 / §4.11 / §4.4; §5.6 | insert, remove (live range pre-remove steps), replace data, split a Text node, normalize | DOM mutation in a bracket or between brackets; a render pass makes none | the dispatcher lives as long as the `Vm` is bound to its World (C4, after BX-3 and BX-4) | ✗ (C4) | no |
| WHATWG DOM §4.9 Interface Element (*handle attribute changes*); §4.2.3 Mutation algorithms (*insert*, *remove*); WHATWG HTML §4.13.7 Custom element reactions | *handle attribute changes* step 1 (one "attributes" record) and step 2 ("If element is custom": one `attributeChangedCallback` reaction; *enqueue a custom element callback reaction* step 5 returns when the name is not observed); *insert* step 7.7.1.2 (`connectedCallback`: connected, an element, non-null registry, custom); *remove* steps 12, 14.1 (`disconnectedCallback`: custom and isParentConnected); *enqueue an element on the appropriate element queue* step 2 (empty reactions stack → backup element queue, processed in a microtask) | a DOM mutation made between brackets (flushed, or written directly by the shell) → **exactly one reaction**; directly under a shadow root → none today, the defect `#11-ce-reactions-shadow-root-direct-child` | the custom element consumer of the dispatcher is the one producer; the host-side record leg is removed (C4, D4) | ✗ (C4 enumerates) | no |
| WHATWG DOM §4.2.3 Mutation algorithms | *move* (steps 9–10: live range / NodeIterator pre-remove steps; step 18, when child is non-null: live range offsets in newParent) | — | not implemented (no `moveBefore`, `crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`); not a source today | **deferred → `#11-dom-atomic-move`** (Owner L3) | no |
| WHATWG DOM §4.9 Interface Element; §4.9.2 Interface Attr | `getAttributeNode` (returns the attribute itself); *set an attribute* step 4 ("If oldAttr is attr, return attr") and step 6 (replace, when oldAttr is non-null and is not attr); *remove an attribute* step 3 and *replace an attribute* step 5 (the old attribute's element → null); `setAttribute` steps 5, 7–8 (no attribute of that name → create and append) | held `Attr` in the next bracket: identity, and its value after removal | none in this umbrella — C2 keeps dropping the `Attr` row; C2's PR adds the `#[ignore]`d spec-expectation test (§5 C2) | **deferred → `#11-dom-api-attr-entity-model-unification`** (Owner L3, PM 1863) | yes |
| WHATWG DOM §6.1 Interface NodeIterator | reference / NodeIterator pre-remove steps | iterator held across brackets; unbound → every reader throws as today (**VM-defined** branch) | `node_iterator_states_shared` (C4) | ✗ (C4) | yes |
| Selection API §2 Definition; §4.1 Extensions to Document interface | one selection per document **with a browsing context**; the selection stays associated with its range (§2; §3 `addRange()` step 3, "by a strong reference"); `getSelection()` | selection set in one bracket, read in the next, with or without a JS reference held and across a GC; unbound → `InvalidStateError` as today (**VM-defined** branch) | `selection_state` (C4); the range's registry entry across a GC: `#11-selection-range-unregistered-by-gc` (L3, edge → C4) | ✗ (C4) | yes |
| Touch Events §3 Touch Interface | target / identifier attributes | Touch held across brackets; VM-only reads while unbound return the held value (**VM-defined** branch, PM Q2) | `touch_states` (C3) | ✓ | yes |
| Touch Events §4 TouchList Interface | length / item | TouchList held across brackets; unbound → held value (**VM-defined** branch, PM Q2) | `touch_list_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.3 The DataTransfer interface | `DataTransfer()` step 2 (read/write mode) | script-constructed store held across brackets; unbound VM-only reads → held value (**VM-defined** branch, PM Q2); unbound `setDragImage(el)` → TypeError as today (**VM-defined** branch: the spec method returns silently at its steps 1–2 and has no such throw) | `data_transfer_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.4 The DragEvent interface (fire a DND event) | steps 4, 14, 15 (mode set / restored; association broken) | UA drag `DataTransfer` held past its dispatch | none — no UA drag producer exists (§4 u6b) | **deferred → `#11-ua-drag-and-drop-processing-model`** (PM 1843 Q10) | yes |
| Intersection Observer §2.2 The IntersectionObserver interface | `root` attribute = "the root provided to the IntersectionObserver constructor"; *intersection root* / *implicit root* follow from it (§3.2.1 *initialize* sets no root slot — a spec gap) | explicit root kept after bracket end — **the internal root only**: no `root` getter exists (facet, owner VM P4, of `#11-intersection-observer-algorithm-conformance`, PM 1865 Q16) | `clear_root_entities` call moved to `release_document_state`; observed through delivery with an in-tree root that has a `LayoutBox` (C3) | ✓ for the internal root | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps; §2.2 (*root intersection rectangle*) | step 1 (the observers "whose root is in the DOM tree of document"); the rectangle of an element root (padding area, or the bounding box — a zero rect for an element without boxes, CSSOM View *get the bounding box* step 2); step 2.2 substeps 5–6 (target in the root's document and containing block chain) | an explicit root that is removed from the tree, has no box, or is unrelated to the target | none in C3 — its test avoids the three cases (§5 C3) | **deferred → facets of `#11-intersection-observer-algorithm-conformance`** | yes |
| WHATWG DOM §4.3.1 Interface MutationObserver | record queue / takeRecords | records queued at bracket end — out (u10a, measured empty) | `clear_pending_records` stays; empty-at-bracket-end pin (C3) | ✓ | no |

**Breadth**: K=5 (DOM, HTML, Selection API, Touch Events, Intersection Observer; CSSOM View is cited for one
definition inside an IO row), M=29. Umbrella split already (§5);
each ✗ row is enumerated in the named child's plan (§5a).

## §7. Receivers and landing obligations

**Deferrals, each with its receiver** (owner; where this memo treats it):

| What this umbrella does not do | Receiver |
|---|---|
| u5 identity-only kinds (re-get returns the same wrapper) | `#11-cross-batch-wrapper-identity` (§4) |
| a held `Attr` across brackets | `#11-dom-api-attr-entity-model-unification` (Owner L3, PM 1863); two edges into its "keep the `Attr` row" half: the slot's own unification, and C1 (§5) |
| MutationObserver records of attribute changes that bypass the record-producing seam (the dialog close, in a bracket or from the shell; the two `<select>` setters; the wrong comment at `crates/shell/elidex-shell/src/content/form_input.rs:172`) | `#11-method-driven-attribute-records` (Owner L3; correction to PM 1843) |
| the final unbound outcome of entity-bodied receivers, and the receiver check | `#11-vm-host-receiver-brand-check-unification` (Owner L3; its program plan, §5 C2; PM 1872). No edge with C2 |
| the 2D context called from another live document (IMP 1) | `#11-canvas-context-identity-across-batches-and-documents` (Owner DOM-Codex; its IMP 2 is C2's, PM 1865 Q15) |
| the selection's active Range across a GC | `#11-selection-range-unregistered-by-gc` (Owner L3; edge → C4, PM 1875; C4 owns the test, §5 C4 (4)) |
| consumers missing writes made while no dispatcher is installed | `#11-unbound-attribute-writes-bypass-consumers` (Owner Layout; PM 1872 Q21; §5 C4 (8)): BX-4 and BX-3 end its table-fixup part, `reset_form` is the writer that remains |
| the render pass's writes to the DOM tree | `#11-render-constructs-in-dom-tree`: BX-3 (Owner Layout), BX-4 (Owner L1); edges → C4 (PM 1900) |
| the enumeration of roots | BX-1 of `#11-render-constructs-in-dom-tree` (Owner L3): the final definition; landed before C1, which adds none (§5 C1 "Roots") |
| reactions of a custom element directly under a shadow root, and a NodeIterator's pre-remove steps for a node removed there | `#11-ce-reactions-shadow-root-direct-child` (Owner L3, Re-eval-date 2027-01-31, PM 1906) |
| u7 / u8 / u14 / u15; u9 | PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`); PR-0 plan u9 (`...pr0...md:349`) |
| u12 | the data: `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`), which flips the pin C1 makes of `tests_storage.rs:492` (§5 C1); the instance cache: `#11-storage-holder-document-lifetime` (both Owner L3) |
| `isValid()` removal | `#11-range-interface-prototype-chain` (`vm/host/static_range_proto.rs:89`) |
| DOM *move* for live ranges and NodeIterators | `#11-dom-atomic-move` (Owner L3) |
| the `IntersectionObserver.root` getter; the root-not-in-tree filter, the root intersection rectangle of an element root, the target checks (§5 C3) | facets of `#11-intersection-observer-algorithm-conformance` (getter: owner VM P4, PM 1865 Q16; the three new facets: L-10 (i)) |
| the UA drag store, its modes and the association break (HTML §6.11.4 steps 4, 14, 15) | `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10; Trigger: the first PR in which the UA fires drag events, PM 1865 Q17 — the won't-fix of `#11-event-dispatch-extra` forwarded drag firing to D-14, which #189 did not pick up, memory `m4-12-platform-gap-roadmap.md:1242`) |
| UA-fired clipboard events | `#11-ua-clipboard-event-firing` (Owner Layout, Re-eval-date 2027-01-31; PM 1865 Q17; queued for the ledger) |
| `WorldBinding` deletion | B1 (§5) |

**Landing obligations** (**listed, not made**; the PM / pmo applies, children make the repo-file ones in their PR):

- L-1 (C1's PR): B1 plan §8 `bind_epoch` bullet (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:681`) → discharged
  by C1; add one line to B1's §8 list: "delete `WorldBinding` / `claim_binding` (the early check of §1.2's invariant)".
  Cross-reference the two B1 passages it rests on: §1.2 (`:91-:104`, "the live `Vm` never swaps its World") and `:462`
  (`bind_epoch` loses its cross-world role, not generalized into a `world_id`-style discriminator).
- L-2 (C2's PR): `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md:340` (dispatcher / live-range /
  node-iterator / tree-walker / selection clears as a "strict per-bracket pair") and `:342` ("same-DOM-safe to keep
  clearing") — annotate both premises as superseded by this slot (ruling): whichever of C2 / C3 lands first makes
  both annotations, and the other checks them. C4's PR re-checks `:340` for its rows.
- L-3 (each child): `LC:411-:431` Wrapper-lifetime taxonomy class 3 text (it names touch caches as per-turn) and the
  unbind comments rewritten as the rows move. **The exact words "must be cleared on unbind" stay, on the
  `wrapper_store` retain comment (PM 1835 Q7; no CLAUDE.md edit)**: CLAUDE.md exception (a) points at them with
  `git grep -n 'must be cleared on unbind' -- crates/script/elidex-js`. Today they are at `LC:159` (touch /
  DataTransfer — C3 moves those rows) and `LC:175` (IDB / wasm — PR-0b rewrites it). The PR that would remove the last
  occurrence moves the phrase to the comment on the `wrapper_store` retain (`LC:147-:156`), the entity-keyed per-VM
  identity clear that stays on `Vm::unbind` until `#11-cross-batch-wrapper-identity` and is the clear exception (a) is
  about; acceptance: the grep above returns ≥ 1 line, on that comment. If the re-evaluation of L-7 later removes that
  retain, the PR that removes it must re-home the phrase on whatever entity-keyed per-VM clear remains, or — if none
  remains — raise the CLAUDE.md pointer to the PM (a user-approved text; not edited by a child).
- **One rule for L-4 / L-5's repo-file parts**: both land in **C1's PR** — L-5 describes C1's refusal, so it cannot
  precede C1, and L-4's PR-0 plan rows are in the same file. If PR-0b's PR has edited the same lines first, C1's PR
  rebases on it; PR-0b does not carry either.
- L-4 (PM for the ledger and `dependency-order.md` parts, applied by pmo; the PR-0 plan part in C1's PR): ledger row of
  `#11-unbind-clears-held-object-state` → this umbrella; the PR-0 plan's rows that route u2/u4/u5/u6/u10 to
  `#11-cross-batch-wrapper-identity` / B1 — `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md:131-:133`,
  `:358`, `:872`, `:903` — point here; `dependency-order.md` X24(ii) cell names the children and the edges PR-0a → C1,
  RC-1a → C4 (v57), C1 → the "keep the `Attr` row" half of the unification slot (v61),
  `#11-selection-range-unregistered-by-gc` → C4 (PM 1875) and {BX-3, BX-4} → C4 (v67).
- L-5 (C1's PR; §3a K6) — corrections to `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md`:
  - §9 (`:884-:886`), "`Vm::bind` で前と違う文書かを検出して…": keep the rejection for detect-and-*clear* (W1); narrow
    the reason "検出を足すと撤回した機構を別の名前で作る" to the accept branch (ruling 12-13); replace "文書の同一性を
    表す値が無い" with a pointer to C1's `WorldBinding` (one value at the World grain, read only at the bind entry).
  - D3-5 (`:469-:489`), "§9 が棄却した「bind で検出する」案は取り直さない": add that C1's refusal is not that案 and
    holds the World-swap half of N4 structurally; the pins stay as verification of "new document = new VM" (§3a K4).
  - D3-2 P10 note (`:450-:454`): after C1 the sequence bind A → unbind → bind B panics at bind B, with or without
    teardown, so the "operation newly reaches B" case no longer exists.
  - §1.2 N4 (`:96-:103`): "PR-0b はそれを test の pin で構造として保つ" → the World-swap half is held by C1's check,
    the per-path half by the pins.
- L-6 (C4's PR; PM 1838): remove the `#[ignore]` from RC-1a's test "a held Range is still usable in the next bracket
  of the same document" at C4's cutover. **Before RC-1a's plan-review**, the PM routes the L3 face to L3: RC-1a's
  invariant U (`docs/plans/2026-12-range-rc1a-containment-live-range-ref.md:334`, branch `range-rc1-plan`) is rewritten
  to the `range_ref(id)`-returns-`None` form, the ignored test is added with C4 named as its receiver, and (PM 1843
  Q11) the RC program's two lines of §5 C4 (6)(c) are fixed in the same plan PR. No new pin that asserts today's
  per-bracket detach is added on either side.
- L-7 (PM, at C1's landing — a re-evaluation trigger, not an edge): (a) `#11-cross-batch-wrapper-identity`'s "structural
  repair is B1" placement (ledger facet, PM 運用 12-13, architect note 1 (b); `dependency-order.md` X24(ii)) — with
  only same-World rebinds left, identity may be held under today's per-VM ownership; the outcome can remove the
  `wrapper_store` retain that L-3 anchors on. (b) `#11-wrapper-cache-cross-dom-discriminator`: C1 removes the
  cross-DOM premise on the batch path (X24 (i) already finds navigation builds a new VM); the slot's scope is
  re-read then — the facet is on the slot's ledger row (PM 1835 Q9, L-10). This umbrella re-decides neither.
- L-8 (C3's PR; PM 1843 Q10, PM 1865 Q17): two comments cite `#11-event-dispatch-extra`, a closed, won't-fix slot,
  for UA-fired drag **and** clipboard events — `vm/host/events_modern/mod.rs:90-:91` and the `DataTransfer` doc at
  `vm/object_kind.rs:995`. C3 re-points the drag half of each to `#11-ua-drag-and-drop-processing-model` and the
  clipboard half to `#11-ua-clipboard-event-firing`; **C3 does it, and the clipboard slot's PR does not repeat
  it** (that slot's draft text asks for the same re-point — pmo adjusts it, L-10 (g)). In the same doc,
  `vm/object_kind.rs:1001-:1002` ("`Vm::unbind` additionally clears the entire state map because
  `drag_image_entity` is cross-DOM") becomes false with C3 and is rewritten.
- L-10 (PM actions, applied by pmo; ledger, not repo files):
  (a) PM 1835 Q9 — the "re-read at C1's landing" facet on `#11-wrapper-cache-cross-dom-discriminator` names the 14
  comment sites and their owners, 12 → C1 and 2 → C3 (PM 1865 Q19);
  (b) Q10 / Q17 — `#11-ua-drag-and-drop-processing-model` registered, with its Trigger;
  (c) Q12 — this slot's Re-eval-date 2027-01-31 (applied);
  (d) PM 1863 and the PM 1843 correction — inputs appended to `#11-dom-api-attr-entity-model-unification` (keep
  the `Attr` row across brackets, **precondition: C1 landed**; sources: remove, replace, engine-independent code,
  out of bracket) and to `#11-method-driven-attribute-records` (in-bracket `dialog.close()`, the two `<select>`
  setters, the comment at `form_input.rs:172`); from this slot's own row, remove "C4 fixes the dialog-close
  record" **and the next sentence** (that `form_input.rs:172` is C4's PR's obligation), and replace "unbind 中の
  読みは今の安全な既定値のまま", which is older than Q2 and §1 I-unbound;
  (e) PM 1865 Q15 — on `#11-canvas-context-identity-across-batches-and-documents`, IMP 2 → C2, IMP 1 stays;
  (f) Q16 — the `root` getter facet on `#11-intersection-observer-algorithm-conformance`;
  (g) Q17 — registration of `#11-ua-clipboard-event-firing` (Owner Layout, Re-eval-date 2027-01-31), with the
  re-point left to C3 (L-8);
  (h) Q18 — `#11-vm-inner-substruct-decomposition`'s Re-eval-date 2027-01-31;
  (i) R4 Axis 3 MIN-2 / Axis 4 MIN-3 — three facets on `#11-intersection-observer-algorithm-conformance` (§5 C3);
  (j) PM 1872 — on `#11-vm-host-receiver-brand-check-unification`: the 2D retain leaves PR-1b for C2; the unbound
  outcome and the receiver check stay; no edge;
  (k) PM 1872 Q21 — the row of `#11-unbound-attribute-writes-bypass-consumers` names BX-4 and BX-3 as the PRs that
  end its table-fixup part and `reset_form` as the writer that remains; the two writers it named before are not
  found at the merged tree (§5 C4 (2)); Layout knows before the 12-31 re-evaluation that C4's plan states what the
  spanning install closes;
  (l) PM 1875 — on `#11-selection-range-unregistered-by-gc`: edge → C4; C4 owns the GC test; prerequisite PR of C4
  if not in by then;
  (m) receivers named here whose Re-eval-date has passed or is today (R4 Axis 5): `#11-method-driven-attribute-records`
  12-16, `#11-intersection-observer-algorithm-conformance` 12-15, `#11-canvas-context-identity-across-batches-and-documents`
  12-19, `#11-host-data-full-decomposition` 12-16, `#11-element-lifecycle-hooks` 12-16;
  (n) PM 1900 — the render-constructs umbrella gets one line saying that C4 waits for BX-3 and BX-4 as a reader
  (Layout);
  (o) PM 1894 Q24 — the row of `#11-session-storage-cleared-per-turn` points at the pin C1 makes of
  `tests_storage.rs:492`.
- L-11 (C2's PR; PM 1863, PM 1865 Q15, PM 1872): the `#[ignore]`d `Attr` spec-expectation test and the retain comment,
  both naming `#11-dom-api-attr-entity-model-unification`; the inverted `rejectExpired()` term of
  `assigned_slot.rs:57`; the rewritten comment at `vm/host/canvas/mod.rs:238` naming C1's refusal; the second-World
  test (§5 C2).
- L-12 (C4's PR; D4): the module doc of `vm/host/custom_elements/records.rs` goes with the file; the shell comments
  that describe the record → reaction enqueue are rewritten (§5 C4 (3) item 4).

## §8. Questions for the PM — answers recorded, and what is open

**Answered** (one line each; the text that carries the answer is where the arrow points):

- Q1 World mechanism → ruling 12-13 r2: W2′; approved by the user, PM 1858 (§3).
- Q2 I-unbound → reads that need no DOM lookup return the held value while unbound; applies to C3's kinds (§1).
- Q3 order vs PR-0a → PR-0a → C1; C2 / C3 do not wait for PR-0b (§3a K5).
- Q4 C4 and X13 → RC-1a → C4; the faces are PM 1838's (§5 C4 (6), §7 L-6).
- Q5 / Q8 Step 0 → done in two runs (§4).
- Q6 2D context in scope → yes, C2, by property (§4 u5); mechanism: Q15.
- Q7 CLAUDE.md pointer → the words "must be cleared on unbind" stay on the `wrapper_store` retain comment (§7 L-3).
- Architect note 6 (release-build panic as the fail-closed form) → OK, precedent `bind.rs:86-:96` (§3).
- Q9 `#11-wrapper-cache-cross-dom-discriminator` after C1 → PM 1835: ledger facet; 14 comment sites, 12 C1 / 2 C3 (§5).
- Q10 UA drag-and-drop → PM 1843: `#11-ua-drag-and-drop-processing-model`; C3 = script-constructed store only (§5 C3).
- Q11 RC program lines → PM 1843: L3, in RC-1a's plan PR (§7 L-6).
- Q12 Re-eval-date → PM 1843: 2027-01-31 (header).
- Q13 `Attr` across brackets → PM 1863: leaves C2; `#11-dom-api-attr-entity-model-unification` (§4, §5 C2).
- Q14 dialog-close record → correction to PM 1843: `#11-method-driven-attribute-records`, not C4 (§5 C4 (2), (8)).
- Q15 2D context → PM 1865: C2 keeps the registration; amends PM 1524 / 1537 (§5 C2).
- Q16 `IntersectionObserver.root` getter → PM 1865: facet, owner VM P4 (§5 C3).
- Q17 UA drag trigger; clipboard → PM 1865: Trigger set; `#11-ua-clipboard-event-firing` (§7).
- Q18 `#11-vm-inner-substruct-decomposition` → PM 1865: 2027-01-31, or in C1's plan (§5b).
- Q19 ledger leftovers → PM 1865: pmo's (§7 L-10).
- Q20 2D retain vs L3's PR-1b → PM 1872: (a) C2 owns the retain of both kinds, L3 removes it from PR-1b; (b) the
  final unbound outcome and the receiver check stay with `#11-vm-host-receiver-brand-check-unification`, C2 changes
  no outcome; (c) unbound tests fix only "no panic, no state change"; no edge (§1 I-unbound, §5 C2).
- Q21 `#11-unbound-attribute-writes-bypass-consumers` → PM 1872: owner stays Layout; the memo names it; C4's plan
  states whether the spanning install closes it (§5 C4 (8)).
- Q22 `#11-selection-range-unregistered-by-gc` → PM 1875: stays with L3; edge → C4; C4 owns the GC test (§5 C4 (4)).
- Driver decisions of round 4: D4 one producer of custom element reactions (§5 C4 (3)); D5 the one-World rule in
  the `HostDriver` contract, sweeps over `crates` (§5 C1); D6 the marker pair deleted (§5 C4 (1)); D1 narrowed by
  PM 1872 (c) (§1 I-unbound).

- Q23 released outcome → PM 1894: a released read throws, no panic, no silent default; `InvalidStateError` for Range,
  TypeError elsewhere; VM-defined (§1 Released).
- Q24 `tests_storage.rs:492` → PM 1894: C1 rebuilds it on the same World as a pin named for
  `#11-session-storage-cleared-per-turn` (§5 C1).
- Q25 `#11-session-mutation-buffer-no-producer` and D4 → PM 1894: separate PRs, no order (§5 C4 (8)).
- Order of C4 against rendering → ruling 2026-12-19 r2, PM 1900: {BX-3, BX-4} → C4, not BX-5 (§5 C4 Landing). Driver
  decision D7: C4 is not split further.

**Rev 2.5** (no question is open):

- Q26 (an owner for reactions directly under a shadow root) → PM 1906:
  `#11-ce-reactions-shadow-root-direct-child`, Owner L3. The same guard hides a removal from a NodeIterator; the slot's
  scope names that half too.
- **Note for the PM, no decision asked**: five receivers have a passed or current Re-eval-date (§7 L-10 (m)).

## §9. Revision log

Kind: **S** = structural (§ structure changed: a new section, table or column), **D** = design-affecting (a decision
or requirement changed inside an existing §), **C** = clerical (cite, wording, count, alias).

| Rev | Item | Where fixed | Kind |
|---|---|---|---|
| 2 | Architect R-1 (W2′ missing; W2's reset leaves a later bind to another World) | §3: W2′ added and recommended; W2/W2′/W3 lens; why W2's reset does not fit B1; §2 `window_entity` edge closed; §5 C1 (no reset, both `should_panic` cases) | — |
| 2 | Ruling 12-13 condition 3 (restrict where the value can be read) | §3 condition 3: opaque `WorldBinding`, no getter, one caller pinned by a trip-wire | — |
| 2 | Ruling 12-13 user gate + second opinion | Header, §3 "User gate on C1", §5 C1, §8 Q1 | — |
| 2 | Architect R-2 (PR-0 interface as a contract) | §3a K1–K6; §7 L-5 (PR-0 §9 / D3-5 / D3-2 / N4 corrections, listed not made) | — |
| 2 | PM Q2 | §1 I-unbound, §4 u6a, §5 C3, §8 | — |
| 2 | PM Q3 | §3a K5, §5 order, §8 | — |
| 2 | PM Q4 (RC-1a → C4, L3's `LiveRangeRef` dependency) | §5 order and C4, §8 | — |
| 2 | PM Q5 / architect note 1 (Step 0 first) | §4 measured cells and "not measured, and why"; §5 Step 0; §8 Q8 | — |
| 2 | Architect note 2 (#1015, X41 as dispatcher surfaces) | §5 C4 | — |
| 2 | Architect note 3 (I-dispatch direction) | §4 (b) measured/read; §5 C4 | — |
| 2 | Architect note 4 ("must be cleared on unbind" pointer) | §7 L-3, §8 Q7 | — |
| 2 | Architect note 5 (Q2 boundary) | §8 Q2 | — |
| 2 | Architect note 6 (release assert, §6 numbers) | §8 "Forwarded to plan-review" | — |
| 2 | Step 0 finding: 2D context kinds lose content | §4 u5, §5 C2, §8 Q6 | — |
| 2 | Base merge (#1018, #1019) | Header | — |
| 2.1 | PM 1835 Q6 / Q7 / Q8 answered; Q1 stays open | §8 (moved to Answered), §4 Step 0, §5 Step 0, §7 L-3 | C |
| 2.1 | Architect PASS note 1 (keep / drop by property) + Axis 2 IMP-1 (Attr backs content) + Axis 1 arch note (1) | §4 u5 cell and "Why u5 is cut by property"; §5 C2 (line by property, `Attr` red test); §5a C2 | D |
| 2.1 | Architect PASS note 2 (two 2D mechanisms) + Axis 1 arch note (2) | §5 C2 (both options, C2 chooses); §5a C2 | D |
| 2.1 | Architect PASS notes 3 / 4 (no Rev 3; user question form) | §4 "Not measured", §5 Step 0, §3 "User gate", §8 Q1 | C |
| 2.1 | Axis 3 IMP-1 (per-PR plan memos for C1–C4) + Axis 3 MIN-1 (u10b receiver = C3's plan) | header "Next gate"; new §5a table; §4 u10b; §5 Step 0, C3; §7 deferrals | **S** |
| 2.1 | Axis 3 IMP-2 (command evidence that the release panic is unreachable from page content) | §3 new "Reachability of the release panic" block (re-run with `git grep -n -P`, control `\.pipeline\s*=` = 3 lines) | **S** |
| 2.1 | Axis 2 IMP-2 (readers gate on `host_if_bound`, not row presence; TreeWalker readers) | §1 I-unbound; §2 I-hold × I-unbound; §4 u2c; §5 preamble, C2 (named readers, unbound red tests), C4 | D |
| 2.1 | Axis 2 out-of-axis (`claim_binding` before pointer writes; `bind_epoch` acceptance sites) | §3 condition 3; §5 C1 (order, refused-bind red test, acceptance list) | D |
| 2.1 | Axis 2 MIN-1 (`Touch.target` under Q2) / MIN-2 (I-unbound rung) | §1 I-unbound; §4 u6a; §5 C3; §8 Q2 / §1 I-unbound `[VM-defined]` | C |
| 2.1 | Axis 4 IMP-1 (Canvas 2D rows) + Axis 3 out-of-axis (no 2D row) | §6 rows HTML §4.12.5, §4.12.5.1.3, §4.12.5.3 / §4.12.5.3.1 | C |
| 2.1 | Axis 4 IMP-2 + Axis 1 IMP-1 (DataTransfer lifetime = §6.11.4 steps 4 / 14–15, §6.11.3 step 2; logic home vs `#11-data-transfer-drag-data-store-layering`) | §4 u6b; §5 C3; §5a C3; §5b; §6 rows | D |
| 2.1 | Axis 4 MINs (§1 static claim; StaticRange rows — `dom.contains` VM-defined, World refusal VM-defined, unbound row; HTMLOptionsCollection §2.6.4.3; TouchList §4; I-dispatch sources; MO row; IO §3.2.1 + implicit root; Selection §2 condition + §4.1; C1 docstring rung; Breadth) | §1 Defect, I-dispatch; §3 (docstring rung); §5 C1, C4; §6 (rows, numbers line, Breadth K=5 M=24) | C |
| 2.1 | Axis 5 IMP-1 (RC-1a face) as decided by PM 1838 (U rewritten by L3; ignored test for C4; no pin) | §4 u2a; §5 C4 faces (a)–(c); §5a C4; §7 L-6; §8 Q4 | D |
| 2.1 | Axis 1 MIN-1 (StaticRange *valid* home) / MIN-2 (per-child layering table) | §5a C1; new §5b layering table; §1 lens line | **S** |
| 2.1 | Axis 5 MIN (per-child 1000-line table) | new §5b 1000-line table | **S** |
| 2.1 | Axis 3 MIN-2 (other-World tests: migration classes) | §4 pins paragraph (`tests_worker_parent.rs:246`, `:261`; `events.rs:388`); §5a C1 classes S / R / F | D |
| 2.1 | Axis 3 MIN-3 (`LC:280-:296` world_id comment; discriminator slot vs C1) | §5 C3; §5a C3; §7 L-7 (b); §8 Q9 | D |
| 2.1 | Axis 3 MIN-4 (I-hold × I-gc generalised from u4) | §2 I-hold × I-gc; §5a per child | C |
| 2.1 | Axis 5 MINs: L-2 `:340`; L-1 B1 `:91-:104` / `:462`; L-4 owner of PR-0 rows `:131-:133` / `:358` / `:872` / `:903`; L-7 re-eval trigger at C1 + effect on L-3; `#11-range-interface-prototype-chain` Validity facet shared with C1; aliases → slot ids; "six teardown calls" → 4 production + 2 test | §7 L-1, L-2, L-3, L-4, L-7; §5 C1, §5a C1; header alias paragraph, §3a heading; §3 | C |
| 2.2 | R2 Axis 3 IMP-1 (same-document pins missing; §4 list read as complete) + R2 Axis 2 MIN-4 (C4 "No pin asserts" vs `tests_selection.rs:867`) | §4 new same-document pin table (6 tests, each routed to C2 / C3 / C4; `:804` stays green, `:831` stays — checked); §5 preamble (each child enumerates its pins); §5a C2–C4; §5 C4 (c); §7 L-6 | **S** |
| 2.2 | R2 Axis 2 IMP-1 (kept `Attr` secondary has an un-reconciled mutation source) | §1 I-dispatch (`Attr` added; DOM §4.9 remove / replace an attribute); §2 I-hold × I-dispatch, I-unbound × I-dispatch; §4 u5; §5 order line, C2 (mechanisms (α) / (β), C2 ↔ C4 edge, red tests for `html_dialog_proto.rs:337`, `select/mod.rs:144` / `:162`, `form_input.rs:176` → `dialog.rs:84`); §5a C2; §5b C2; §6 DOM §4.9 row | D |
| 2.2 | R2 Axis 2 side note + PM 1843 (out-of-bracket dialog close emits no MO record; `form_input.rs:172` comment wrong) | §5 C4 (d); §5a C4; §6 DOM §4.9 *handle attribute changes* row; §7 L-9; §8 | D |
| 2.2 | R2 Axis 2 IMP-2 + R2 Axis 4 MIN-5 + R2 Axis 1 IMP-1 + PM 1843 Q10 (no UA DnD producer; receiver `#11-ua-drag-and-drop-processing-model`; C3 adds no mode state, so the layering slot's trigger does not fire; "the home the slot names" → "the home the slot's plan decides") | §1 lens (Layering); §4 u6b (grep + control) and In-scope line; §5 C3; §5a C3; §5b C3; §6 §6.11.4 row "deferred"; §7 deferrals, L-8, L-10 (b); §8 Q10 | D |
| 2.2 | PM's Q9 answer (ledger facet; 14 comment sites (verified 2026-12-13), 12 → C1, 2 → C3) | §5 C1, C3; §5a C1, C3; §5b (`collect.rs:456`); §7 L-7 (b), L-10 (a); §8 Q9 | D |
| 2.2 | R2 Axis 4 IMP-1 (getContext identity condition under (ii); `fillRect` is not canvas state) | §5 C2; §5a C2; §6 getContext row condition, §4.12.5.1.3 row narrowed, new §4.12.5.1.11 row | D |
| 2.2 | R2 Axis 5 IMP-1 + PM 1843 Q11 (RC program `:695-:697` / `:967` @ `88507838` = `:737-:739` / `:1010` @ `c44ba7a9`; L3 fixes them in RC-1a's plan PR) | §5 C4 (c); §5a C4; §7 L-6; §8 Q11 | D |
| 2.2 | PM 1843 Q12 (umbrella Re-eval 2026-12-31 → 2027-01-31, trigger PR-0a + Q1) | Header; §7 L-10 (c); §8 Q12 | C |
| 2.2 | R2 Axis 1 out-of-axis + R2 Axis 2 MIN-3 (reader gate only for entity-resolving / wrapper-allocating readers) | §2 I-hold × I-unbound; §5 preamble | D |
| 2.2 | R2 Axis 2 MIN-1 (TreeWalker `root` / `currentNode` allocate a wrapper, `elements.rs:92-:128`) + MIN-2 (gate before the active-flag write `tree_walker_proto.rs:328`) | §2 I-hold × I-unbound; §5 C2; §5a C2; §6 TreeWalker row | D |
| 2.2 | R2 Axis 3 MIN-1 (C3 / C4 rows: reader gate audit + Q2 class; dispatcher surfaces, `LiveRangeRef`, `session.flush` reach) | §5a C3, C4 | D |
| 2.2 | R2 Axis 3 MIN-3 (same-World dead-entity property of the other-World tests) | §5a C1 new class (W) | D |
| 2.2 | R2 Axis 5 MIN-1 (L-4 / L-5 opposite PR-0b routing) | §7 one rule (both in C1's PR) above L-4; L-5 fallback sentence removed | D |
| 2.2 | R2 Axis 3 MIN-2 (deref replacement `thread.rs:306`; wrong `[read]` line) | §3 reachability block re-run at `5c14d708` (field + deref grep, `dom` 0 lines with the same shape; `git grep -n -A3 'dispatch_unload_events('` and the helper callers) | C |
| 2.2 | R2 Axis 3 MIN-4 (`TouchList` items, `DataTransfer` `items_wrapper` as `ObjectId` values) | §2 I-hold × I-gc; §5a C3 | C |
| 2.2 | R2 Axis 4 MIN-1 (DOM §4.2.3 *move*: not implemented) / MIN-2 (split §1 rungs) / MIN-3 (IO root: §2.2 attribute + intersection / implicit root; §3.2.1 sets none) / MIN-4 (VM-defined labels on unbound branches) | §1 Defect, I-dispatch; §5 C3; §6 rows (move, HTMLOptionsCollection, TreeWalker, Touch, IO), numbers line, Breadth M=28 | C |
| 2.2 | R2 Axis 1 MIN-1 (`Canvas2dContext` is in `elidex-web-canvas` `context.rs:177`) | §5b layering C2 | C |
| 2.2 | R2 Axis 5 MIN-2 (`vm/gc/collect.rs` 1442, `vm/gc/trace.rs` 1239) / MIN-3 (C4 fields in `host_data/mod.rs` 692) | §5b 1000-line table (rows added; C4 row rewritten) | C |
| 2.2 | R2 Axis 5 MIN-4 (order line → v57 edge set) / MIN-5 (L-2 `:342` by whichever of C2 / C3 lands first) | §5 order line; §7 L-2 | C |
| 2.2 | R2 Axis 5 MIN-6 (Step 0 inputs not durable) | §4 "Not measured": `handoff/vm-p4/unbind-step0/` (both files copied, SHA-256 prefixes) | C |
| 2.3 | Base merge (`origin/main` `30ef1bfa`); every `file:line` cite re-read. Moved: `LC` `:449-:450`, `:474-:480`, `:489-:490`, taxonomy `:411-:423` / `:411-:431`; `vm/mod.rs:1315`, `:2208-:2213`; `app/navigation.rs:321`, `:343`; `object_kind.rs` enum end `:1536`; pointer writes `bind.rs:113-:115`; line counts | Header; §2; §3; §4; §5; §5b; §7 | C |
| 2.3 | PM 1858 (ruling 12-13 r2 approved) + R3 Axis 5 IMP-2 + MIN-1 + driver decision D2: six conditions restated from r2 in place of r1's four; binding outside `HostData`, no setter; bind entries and `HostData::bind` visibility to C1's plan; corrected premise on `install_host_data` / `Vm::host_data()`; World-swap measurement; gate status text | Header; §1 lens; §3 (W2′ chosen, conditions, "Status of the gate"); §3a K6; §5 C1, B1 hand-off; §5a C1; §5b; §7 L-5; §8 Q1, Q12 | D |
| 2.3 | PM 1863 (Q13) + R3 Axis 2 IMP-2 / IMP-3 / IMP-4 / MIN-2 + R3 Axis 1 MIN-1 / MIN-2: `Attr` across brackets leaves C2. Removed: the two detach mechanisms, the `Attr` red tests, the C4 → C2 edge, the placement item, `Attr` under I-dispatch. Added: why (§4), the `#[ignore]`d spec-expectation test and retain comment, receiver slot, edge C1 → "keep the `Attr` row" (v61) | §1 I-dispatch, Out of scope, lens; §2 three rows; §4 u5, "Why `Attr` is out", pins (`tests_named_node_map.rs:788` stays); §5 order, C2; §5a C2; §5b; §6 §4.9 row; §7 deferrals, L-11; §8 Q13 | **S** |
| 2.3 | Correction to PM 1843 (Q14) + R3 Axis 2 IMP-1 / MIN-4: the dialog-close record leaves C4 (wrong cause removed everywhere; former C4 face (d), former L-9 and the §6 *handle attribute changes* row deleted); dispatcher vs record channel separated once | §1 Out of scope, I-dispatch; §4 u1, (b); §5 C4 "Two channels"; §5a C4; §6 (row removed, M=27); §7 deferrals, L-10 (d); §8 Q14 | D |
| 2.3 | PM 1865 Q15 + R3 Axis 5 IMP-1 + R3 Axis 4 MIN-1 / MIN-2: C2 keeps the 2D context registration (the decoupled-check alternative dropped); takes IMP 2 of the canvas slot; amends PM 1524 / PM 1537; pin `assigned_slot.rs:57` added | §4 u5, pins; §5 C2; §5a C2; §6 canvas rows; §7 deferrals, L-10 (e), L-11; §8 Q6, Q15 | D |
| 2.3 | Driver decision D1 + R3 Axis 2 MIN-3 + R3 Axis 4 MIN-4: unbound outcome = today's per kind (TreeWalker `root` / `currentNode` / steps and 2D receivers throw; collections keep safe defaults; VM-side values held), replacing the blanket "safe default" | §1 I-unbound; §5 preamble, C2; §5a C2, C3; §6 TreeWalker, canvas, TouchList, DataTransfer rows; §4 pin `:831` wording | D |
| 2.3 | Driver decision D3 + R3 Axis 3 MIN-2: lazy fallbacks `EMPTY_DT_STATE` / `dt_state_mut` re-insert / `EMPTY_TOUCH_STATE` deleted or their reader named | §5 C3; §5a C3; §4 pin `:804` | D |
| 2.3 | R3 Axis 5 MIN-2 + R3 Axis 1 out-of-axis note: u10b's clear **moves** into `release_document_state` (§3a K1 was right); `clear_root_entities` doc rewrite | §5 C3; §5a C3; §6 IO row | C |
| 2.3 | PM 1865 Q16 + R3 Axis 3 MIN-6: IO row covers the internal root only; `root` getter facet | §4 u10b; §5 C3; §6 IO row; §7; §8 Q16 | C |
| 2.3 | PM 1865 Q17 + R3 Axis 2 MIN-1 + R3 Axis 3 MIN-5 / MIN-7: UA drag slot Trigger; clipboard half → `#11-ua-clipboard-event-firing` (registered, correction to PM 1865); second cite site `object_kind.rs:995` and the sentence C3 makes false | §5 C3; §5a C3; §5b; §7 deferrals, L-8, L-10 (b) (g); §8 Q17 | D |
| 2.3 | PM 1865 Q18 + R3 Axis 5 MIN-3 / MIN-4: `vm/mod.rs` row (C1 also edits `:729`, `:753`; re-judged if the binding's field lands there); `#11-vm-inner-substruct-decomposition` Re-eval 2027-01-31 or in C1's plan; X41's owner named | §5 C4; §5a C1; §5b 1000-line table; §8 Q18 | C |
| 2.3 | R3 Axis 3 MIN-1: `ObjectId` values of kept tables (`files_wrapper`, `file_id`, `file_entries`, `filter_object_id`); each child derives the list from the trace arm | §2 I-hold × I-gc; §5a C2, C3, C4 | C |
| 2.3 | R3 Axis 3 MIN-3: neighbouring slots `#11-traversal-filter-active-flag-in-host`, `#11-nodeiterator-candidate-reference` (order and scope) | §5 C2, C4; §5a C2, C4 | D |
| 2.3 | R3 Axis 3 MIN-4 + R3 Axis 4 MIN-3: *move* — step 18 added, receiver `#11-dom-atomic-move` | §1 I-dispatch; §6 move row; §7 | C |
| 2.3 | R3 Axis 5 MIN-5: comments C1 makes false, swept by claim | §5 C1; §5a C1 | D |
| 2.3 | R3 Axis 5 MIN-6 + PM 1865 Q19: L-10 (a) ownership 12 → C1 / 2 → C3; `dependency-order.md` v61 cited; PM 1835 named as the number of the Q9 answer | Header; §5 order; §7 L-4, L-10; §8 Q9 | C |
| 2.3 | R3 Axis 4 bookkeeping: numbers line (unused `html 6.11.2` dropped, `dom 4.2.10.2` added, Rev 2.3 lookups) | §6 numbers line | C |
| 2.3 | R3 Axis 5 "for the PM" note on u12: the Storage instance cache's receiver is `#11-storage-holder-document-lifetime`, the data's is `#11-session-storage-cleared-per-turn` | §4 u12; §7 deferrals | C |
| 2.3 | New in Rev 2.3, not from a finding: C4's plan names each of the dispatcher's seven consumers under the spanning install (replaces the list "#1015, X41", which were record-channel items) | §5 C4; §5a C4 | D |
| 2.4 | Base merge (`origin/main` `26eae0cd`): only `Cargo.lock` and two plan files changed since `30ef1bfa`; no cited file moved | Header | C |
| 2.4 | **C4 region rewritten as a whole** (loop end of round 4: IMP in three consecutive rounds; the driver's answer to the generator-layer question — start from the dispatcher's lifetime, derive the producer / consumer table, take slots from a ledger search). Replaces the former "I-dispatch", "Two channels, kept apart" and "Neighbouring NodeIterator slots" paragraphs and the §5a C4 row | §2 (I-hold × I-gc, I-hold × I-dispatch, I-world × I-dispatch, I-gc × I-dispatch, I-unbound × I-dispatch, closing paragraph); §4 u1, u2a, u2b, u2d, u10c, (b); §5 C4 (1)–(8); §5a C4; §5b C4 rows | **S** |
| 2.4 | R4 Axis 2 IMP-1 + R4 Axis 1 MIN-1 + R4 Axis 4 MIN-1 + driver decision D4: one producer of custom element reactions for every mutation (the consumer in `elidex-custom-elements`); the record leg goes; what C4's plan shows first; spec steps; u10c's clear re-judged; red test | §5 C4 (2), (3); §5b layering C4; §6 new CE row (M = 29, with the IO §3.2.10 row); §4 u10c; §7 L-12 | D |
| 2.4 | R4 Axis 2 MIN-1 (dry-run item 5): install once, `initialize_consumers` once, the `displaced.is_none()` assertion at the second bracket, removal incl. the unbound `Drop` backstop | §5 C4 (1); §5a C4 items 1–3 | D |
| 2.4 | R4 Axis 3 IMP-1 + PM 1875 (Q22): §2 sentence on `selection_state` corrected; `#11-selection-range-unregistered-by-gc` named, edge → C4, C4 owns the no-reference GC test | §2 I-hold × I-gc; §4 u2d; §5 order, C4 (4); §7; §8 Q22 | D |
| 2.4 | R4 Axis 5 IMP-2 + PM 1872 (Q21): `#11-unbound-attribute-writes-bypass-consumers` named; writer inventory checked in code — two of the row's writers (`selected` through `init_form_controls`, iframe `src`) are not found at the merged tree | §5 C4 (2), (8); §7 L-10 (k); §8 Q21 | D |
| 2.4 | Ledger search on C4's symbols (new in Rev 2.4, asked by the driver): `#11-session-mutation-buffer-no-producer`, `#11-ce-reaction-mutation-observer-ordering`, the two `selectionchange` slots, `#11-dispatcher-take-window-unwind-guard`, the two live-range index slots, `#11-range-comment-claims-vs-behaviour` (3) added; each with edge / no edge and who decides | §5 C4 (8); §8 Q25 | D |
| 2.4 | R4 Axis 5 MIN-3 (`#11-host-data-full-decomposition`) + R4 Axis 1 MIN-3 + D6 (`next_id_marker` / `restore_next_id_marker` deleted) | §5 C4 (1), (8); §5b C4 row | D |
| 2.4 | R4 Axis 5 MIN-2 (unbound outcome of Range / NodeIterator / Selection; pins `tests_range.rs:396`, `:366`) + R4 Axis 3 MIN-3 (a) (`selectionchange_pending`) | §1 I-unbound; §4 pins; §5 C4 (4), (5), (7) | D |
| 2.4 | R4 Axis 5 IMP-1 + PM 1872 (Q20) + L3's three inputs + D1 narrowed: C2 owns the 2D retain; brand-check slot and plan named; unbound outcome and receiver check stay with L3; no edge; unbound tests fix "no panic, no state change" only; C1 as precondition of the retain; second-World test in C2's PR. Consequence: TreeWalker `whatToShow` / `filter` keep throwing while unbound (Rev 2.3 had "held value") | §1 I-unbound; §2 I-hold × I-unbound; §5 common, C2; §5a C2; §6 TreeWalker / canvas rows; §7; §8 Q20 | D |
| 2.4 | R4 Axis 3 MIN-1 (third state, *released*): one outcome at umbrella level, PR-0b D4's form; lazy-fallback list completed (`item_list.rs`, `item.rs`, `touch.rs:411`, `:435`); "no row loss left to cover" reason replaced; "a rebind to the same World keeps the held state" qualified | §1 Released; §3 acceptance form; §5 common, C3, C4 (5); §8 Q23 (open) | D |
| 2.4 | Step 0 second run (2026-12-19): u10b measured; (c) = 8 tests, 0 after teardown. R4 Axis 5 MIN-1: a class for each of the 8, the two storage tests included (`:492` → class X, `#11-session-storage-cleared-per-turn`); class R dropped (no test in it); the `should_panic` after teardown is new coverage; §3's W2′ sentence reworded | §3; §4 Step 0, u10b, second-World table; §5 C1; §5a C1; §8 Q24 | D |
| 2.4 | R4 Axis 2 MIN-3 (dry-run item 4): the two routes around the binding (`HostData::bind` `pub`; `WorldBinding::default()` as a reset) | §3 conditions 2, 3, 5; §5 C1; §5a C1 | D |
| 2.4 | R4 Axis 1 MIN-2 + driver decision D5: one-World rule in the `HostDriver` contract; sweeps by claim cover C1–C4 and run over `crates` (also R4 Axis 3 MIN-4, with its sites) ; wasm `HostState::bind` line | §5 common, C1–C4 "comment sweep"; §5b layering C1 | D |
| 2.4 | R4 Axis 2 MIN-2: precondition "C1 landed" in L-10 (d); both edges into the `Attr` half named once | §5 order; §7 deferrals, L-10 (d) | C |
| 2.4 | R4 Axis 2 MIN-4: `wrapper_store` secondaries are marked by `mark_agent` and swept by `retain()`, key = entity; lifetime of a kept 2D registration stated (dry-run item 1) | §2 I-hold × I-gc; §5 C2; §5a C2 | C |
| 2.4 | R4 Axis 3 MIN-2 + R4 Axis 4 MIN-3: C3's u10b test goes through delivery with an in-tree root that has a `LayoutBox`; three gaps → facets of `#11-intersection-observer-algorithm-conformance`; spec values | §5 C3; §6 IO rows; §7 deferrals, L-10 (i) | D |
| 2.4 | R4 Axis 3 MIN-3 (b): the microtask-only bracket (`animation_microtask_checkpoint`) in C3's pins | §5 C3; §4 "Out" line | C |
| 2.4 | R4 Axis 4 MIN-2: VM-defined unbound branches added to the HTMLCollection and DataTransfer rows (`setDragImage` TypeError is not a spec throw) | §5 C3; §6 | C |
| 2.4 | R4 Axis 4 MIN-4: the `#[ignore]`d `Attr` test's arms each get their citation; replace arm added | §5 C2; §6 §4.9 row | C |
| 2.4 | R4 Axis 5 MIN-4: `#11-ua-clipboard-event-firing` owner and date; C3 re-points, the slot does not repeat it | §7 deferrals, L-8, L-10 (g) | C |
| 2.4 | R4 Axis 5 MIN-5: `tests_named_node_map.rs` 932 in the 1000-line table | §5b | C |
| 2.4 | R4 Axis 5 "for the PM" 3, 4: passed Re-eval-dates; ledger row leftovers | §7 L-10 (d), (m) | C |
| 2.4 | Shortening: §5a reduced to lists that point at §5; §7 deferrals as a table; §8 answers one line each; §4 "Not measured" and (b) reduced | §4; §5a; §7; §8 | **S** |
| 2.5 | Base merge (`origin/main` `3504ad0a`): cited lines of `mutation_observer.rs` unmoved, its length 759 | Header; §5b | C |
| 2.5 | Re-check C4-1 + ruling 2026-12-19 r2 (PM 1900): edges {BX-3, BX-4} → C4, "every DOM mutation", the zero-event condition, one landing unit, render pass row, tests across `re_render` | §1 I-dispatch, lens; §2 (I-hold, I-gc, I-unbound × I-dispatch); §4 (b); §5 order, C4 Landing, (2), (3), (8), (9); §5a C4 items 13, 14; §6; §7; §8 | **S** |
| 2.5 | Driver decision D7: C4 is not split further; the loss across brackets stays until BX-3 and BX-4 land | §5 C4 Landing | D |
| 2.5 | Re-check C4-2: no event directly under a shadow root; owner asked | §1 I-dispatch; §5 C4 (3) item 1; §6; §7; §8 Q26 | D |
| 2.5 | Re-check C4-3 (form reset as a writer and as D4 item 3's example), C4-4 (`#11-element-lifecycle-hooks`), C4-5 (bypass slot's row: BX-4, BX-3, `reset_form`) | §5 C4 (2), (3), (8); §7 deferrals, L-10 (k), (m) | D |
| 2.5 | PM 1894: Q23–Q25 closed; the note on `#11-tree-mutation-record-pipeline` dropped | §1 Released; §4; §5 C1, C4 (8); §5a C1; §7 L-10 (o); §8 | D |
| 2.5 | Re-check B-1: the M count in Rev 2.4's custom element row | §9 | C |
| 2.5 | C1's plan (its §12) + PM 1904: the token is a component inside the hecs World (four invariants, pinned hecs calls); no `Default`; the field is on `Vm`; non-test construction sites; class of `events.rs:388`; the sweep list is C1's | §3 conditions 1, 3, 4, 5; §4; §5 C1; §5a C1; §5b | D |
| 2.5 | Delta check of `8399c70c` (CRIT 0 / IMP 1 / MIN 6): roots and BX-1 (IMP-1); guards that do not depend on a production writer; NodeIterator half named; lens line; four hecs calls; classes per property; Q26 closed (PM 1906) | §1; §3; §5 C1, C4 (3), (9); §5a C1; §5b; §6; §7; §8 | D |
| 2.5 | C1's PR (its plan §12, 1–3): the hecs calls are held by clippy; what the check does not say; BX-1 is in, D9 withdrawn | §3 conditions 1, 4; §5 C1; §5a C1; §5b; §7 | C |
| 2.6 | C2's plan: `has_indexed_setter` and `set_option` need the bound gate; the pin `options_collection_methods_no_op_when_state_cleared`; the kinds of u5 | §4 u5, pins; §5 C2 | D |
| 2.7 | Review of C2's plan, finding i: C2 adds engine-independent API | §5b layering C2 | C |
