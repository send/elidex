# VM P4 — held-object content across same-document bind brackets (umbrella plan)

**Rev 2.3** (2026-12-19, draft). Rev 2.2 `26d4b648` got `/elidex-plan-review` round 3: CRIT 0 / IMP 6 / MIN 23.
Rev 2.3 folds every finding, with PM 1858 (the user approved ruling 12-13 r2), PM 1863 (`Attr` leaves C2), the
correction to PM 1843 (the dialog-close record leaves C4) and PM 1865 (Q15–Q19). The earlier rounds — the architect's
structural review (REVISE on Rev 1 `bab122bc`, PASS with notes on Rev 2 `1de8aa42`) and plan-review rounds 1 and 2
(on `1de8aa42` and `5c14d708`) — are in §9. Base: `origin/main` `30ef1bfa`, merged into the branch; every `file:line`
cite was re-read at that tree, except a cite pinned to a named sha. Slot `#11-unbind-clears-held-object-state`
(Owner VM P4 = JS/VM, Re-eval-date **2027-01-31**, trigger: PR-0a landed and Q1 approved — PM 1843 Q12; Q1 was
approved in PM 1858, so what remains is PR-0a's landing; registered PM 1788). Authority for scope, invariants and
order: architect ruling `2026-12-12-held-object-state-across-same-document-brackets.md` r1 (adopted, PM 1788; below
"the ruling"), with the prior ruling `2026-12-11-unbind-clear-scope.md` r2 (PM 1719) and, for §3 only,
`2026-12-13-world-token-vs-world-id-retraction.md` r2 ("ruling 12-13"; **approved by the user, PM 1858**; six
conditions, §3). All live in the PM's handoff tree (`handoff/architect/rulings/`), not in this repository. Cell
X24(ii) of the PM's `dependency-order.md` (v61) is this slot. Revision log: §9.

**Next gate**: path + head to the PM → the driver picks the re-review scope from §9's structural / design marks →
the PM's go. Edge-dense (§2): every child C1–C4 gets its **own per-PR plan memo**, plan-reviewed before its
implementation (§5a says what each memo must settle).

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
landed); `#11-normalize-mutation-records` (X41, Owner DOM-Codex). Note: X13's own program has a slice also named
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
  the rung is the VM's own contract, PM Q2): while unbound, a read **that needs a DOM lookup keeps today's outcome
  for its kind** — collections return today's safe defaults
  (`collection_methods_after_unbind_return_safe_defaults`, `vm/tests/tests_dom_collection.rs:633`); the TreeWalker
  `root` / `currentNode` getters and step methods, and the 2D context receivers, throw the TypeError they throw
  today (they have no non-null value to return, and none is invented). Reads served from VM-side state alone (e.g.
  `Touch.identifier`, and `Touch.target`, which holds an `ObjectId` and does no DOM lookup) return the held value
  (PM Q2, §8). "Unbound" and "rebound to the same document" are distinct states. A reader decides "unbound" by
  `host_if_bound()`, never by whether its row exists (§2, §5 C2 / C4).
- **I-gc** (existing, kept): a table row lives no longer than its key object (GC prune, `vm/gc/prune.rs:188`,
  `:413-:460`).
- **I-dispatch** (existing, for Range / NodeIterator): every World mutation that moves a live range boundary or a
  NodeIterator's reference reaches the state, whoever makes it. The sources are all of them, not only removal:
  *insert* and *remove* (DOM §4.2.3; remove runs the *live range pre-remove steps*, §5.6, and the *NodeIterator
  pre-remove steps*, §6.1), *replace data* (§4.10), *split a Text node* (§4.11) and `normalize()` (§4.4) each update
  live ranges **[spec]**. DOM §4.2.3 *move* is a further source in the spec — steps 9–10 run the same two pre-remove
  steps, and step 18, when child is non-null, increases the offsets of live ranges in newParent **[spec]** — but it
  is not implemented: elidex has no `moveBefore` (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`; the only
  move entry is a `#[cfg(test)]` slot-step fixture, `:238-:242`), so it is not a source today **[read]**. Its
  receiver is `#11-dom-atomic-move` (Owner L3), which owns each subscriber's handling of a move, live ranges and
  NodeIterators included. I-dispatch is about the mutation dispatcher only; MutationObserver records travel on
  another channel (§5 C4).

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
- ScriptSession boundary: no new mutation path; Range / NodeIterator boundary updates stay in the dispatcher (C4).
- Layering mandate: an algorithm a child adds or moves (StaticRange *valid*) is placed by the child's plan against
  the engine-independent crates (§5b), not written fresh in `vm/host/`; C3 adds no drag data store algorithm or
  state (UA drag → `#11-ua-drag-and-drop-processing-model`).
- Concurrency by ownership: single writer unchanged; I-dispatch decides whether the dispatcher's install spans
  brackets (C4).
- Security by structure: I-world by a bind-time refusal of another World (§3, W2′), not by the "a live `Vm` only
  rebinds the same `EcsDom`" comment (`LC:221-:222`, `:316-:318`).
- Ideal over pragmatic: fix every in-scope table, not the NodeList alone; no "interim until B1".
- One issue, one way: one World-change detector (§3) replaces `bind_epoch` (§4 u3b); one clear site — PR-0a's
  `release_document_state` — and one moving rule shared with PR-0b (§3a); the 2D context keeps its one receiver
  check (§5 C2); no further `Attr` detach path is added beside the two models that exist.
- TODO 先送り禁止: every out-of-scope row names a receiver (§4, §7).

All lines pick the same direction. Inside §3 the lens picks W2′ over W2 and W3; the user approved that reading
(ruling 12-13 r2, PM 1858).

## §2. Coupled invariants (edge-dense enumeration)

Five axes (I-hold, I-world, I-gc, I-unbound, I-dispatch) → ≥3 intersect, so this is Edge-dense work (CLAUDE.md)
**[principle: Edge-dense work]**. Each pair in one line:

| Pair | Intersection (what must hold where both apply) |
|---|---|
| I-hold × I-world | Rows survive a bracket only because the next bind is checked to be the same World (§3); a different World is refused before any row is read. |
| I-hold × I-gc | Surviving rows are still pruned by key mark; a held object keeps its row, a collected one loses it in the same sweep. u4 adds no keepalive edge (`live_collection_states` values hold no `ObjectId`, `vm/mod.rs:2208-:2213`). The other kept tables do hold `ObjectId` values — `range_instances`, `node_iterator_instances`, `tree_walker_instances`, `selection_instance`; a TreeWalker's and a NodeIterator's `filter_object_id` (`vm/gc/trace.rs:1060`, `:1072`); the `Touch` target; a `TouchList`'s items (`Vec<ObjectId>`, `vm/host/events_modern/mod.rs:289`, marked at `trace.rs:1024`); a `DataTransfer`'s `items_wrapper`, `files_wrapper`, each File item's `file_id` and its `file_entries` (`trace.rs:968-:990`); the 2D-context secondaries. This list is a floor, not the enumeration: each child's plan derives the `ObjectId` values of each kept table from that kind's trace arm in `vm/gc/trace.rs` and states, per value, whether it is a strong edge, weak, or pruned with its key (§5a). `selection_state` has no key object (one per document): it lives to `release_document_state`, not to a key mark. |
| I-hold × I-unbound | Rows survive while unbound, so every reader of a kept table that **resolves an entity or may allocate a wrapper** must gate on `host_if_bound()` itself, not on row presence; a read served from VM-side state alone returns the held value (I-unbound, Q2). Today row absence stands in for "unbound": the TreeWalker step methods read the row (`vm/host/tree_walker_proto.rs:318`), set the filter's active flag (`:328`) and then call `host().dom()` (`:347`) — the gate goes before the active-flag write, not merely before `dom()` — whose `assert!` (`vm/host_data/engine_feature/bind.rs:158`) would panic in release builds once the row survives; `vm/host/html_options_collection.rs:101` likewise; the TreeWalker `root` / `currentNode` getters return `create_element_wrapper(e)`, which asserts bound on a primary-cache miss (`vm/host/elements.rs:92-:128`). `with_collection` (`vm/host/dom_collection.rs:420-:433`) and the TreeWalker `currentNode` setter (`tree_walker_proto.rs:271`) already gate. C2 / C3 / C4 audit every reader of each kept table (§5). |
| I-hold × I-dispatch | A surviving Range / NodeIterator row must see World mutations made outside the VM's own entry points — between brackets, and inside a bracket by engine-independent code (§1 I-dispatch); today the dispatcher is installed per bracket (`vm/vm_api.rs:325`; removed at `LC:37`) and `bind` builds a fresh registry pair (`vm/vm_api.rs:281`). Kept rows therefore need a dispatcher whose install spans the World's life, or a proof that no World mutation happens out of bracket (C4, Q4). |
| I-world × I-gc | GC may run while unbound or after a refused bind; prune is keyed by `ObjectId` only and never resolves entities, so it is World-agnostic (`gc/prune.rs:188`). |
| I-world × I-unbound | An unbound read never resolves entities (I-unbound), so it cannot alias; the World check sits at bind, the only place a World is introduced. |
| I-world × I-dispatch | A World change (with or without teardown, W2′) is refused, so the dispatcher is never re-paired against another World's registry rows. |
| I-gc × I-unbound | Unbound GC must not drop rows of reachable objects (prune is by key mark, not by bound state) — today's unbound-GC behaviour for observer bindings (`LC:271-:277`) is the precedent. |
| I-gc × I-dispatch | Pruning a Range row also unregisters it from the dispatcher-shared registry (`gc/prune.rs:413-:432`); with a spanning install, prune and dispatch share the registry across brackets (C4 states the lock order). |
| I-unbound × I-dispatch | While unbound no script runs, but non-script World mutations (the unbracketed `session.flush`, §4 (b)) must still reach kept Range / NodeIterator rows (C4). |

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
a pipeline replacement, the iframe entry's drop, or the content thread's exit — only the VM test harness binds another World (to be listed in Step 0 (c), §5 C1).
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
- ECS-native first (exception (a), world_id retraction): all three refuse and none carries the token in a key,
  wrapper, component or row; W2's reset undoes the binding without destroying the `Vm`, which ruling 12-13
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
   does not travel with a handle and that no reader branches on it.) *Here*: `elidex-ecs` exposes **no getter**. It
   exposes an opaque `WorldBinding` (default = unset; no public constructor of a set value, no reset, no accessor)
   and one method, `EcsDom::claim_binding(&self, &mut WorldBinding)` (NEW), which sets an unset binding and panics
   on a set one that differs. The token value never leaves `elidex-ecs`.
2. **No accept branch.** A different World is refused; there is no scrub-and-continue (W1). The refusal holds in
   release builds, at every bind entry — direct use of the `Vm` included — and before a reference to the World is
   stored. *Here*: a panic (the precedent is `bind`'s own release `assert!`s on double bind and null pointers,
   `bind.rs:86-:96`), raised before the pointer writes (`bind.rs:113-:115`), so a refused bind leaves the `Vm`
   unbound, not half-bound. The bind entries today: `HostData::bind` (`bind.rs:80`, `pub`), called by `Vm::bind`
   (`vm/vm_api.rs:204`, call at `:226`) and `Vm::bind_worker` (`:396`, call at `:407`). The panic is unreachable
   from page content (evidence below).
3. **The binding lasts the `Vm`'s life.** Only destroying the `Vm` undoes it; neither a teardown nor a replacement
   of the host state does. *Here*: no reset exists (W2′), and **the binding is not reachable through
   `&mut HostData` and has no setter**. Corrected premise (measured by the driver on 2026-12-19 at `30ef1bfa`,
   `handoff/vm-p4/unbind-plan-review/r2-ruling-open-points.md`; the two functions re-read here):
   `Vm::install_host_data` does not replace host state — it `assert!`s that no `HostData` is installed and panics
   otherwise, release builds too (`vm/vm_api.rs:137-:143`). The hole that remains is `Vm::host_data()`
   (`vm/vm_api.rs:146`), `pub`, returning `Option<&mut HostData>`: `*vm.host_data().unwrap() = HostData::new()`
   compiles (the driver found 0 such writes in `crates/script` and `crates/shell`), and it would wipe a binding
   kept in a `HostData` field. So the binding lives outside `HostData` (for example on the `Vm`'s inner state). C1's
   plan picks the field (§5a).
4. **The value moves with the World and is never reused.** No two Worlds in a process hold the same value; if the
   World itself is swapped between brackets, the next bind refuses. *Here*: the token is minted from a process-wide
   atomic counter in `EcsDom::new` (`crates/core/elidex-ecs/src/dom/mod.rs:189`) and is a field of the `EcsDom`;
   `EcsDom` is not `Clone` (`:77`). Measured (same note): no path swaps the World between brackets — the shell's
   `PipelineResult` owns `dom` and `runtime` together, and the replacements replace the whole pipeline (block
   below). Re-run here: `git grep -n -P 'mem::(swap|replace|take)\([^)]*\bdom\b' -- crates/shell
   crates/script/elidex-script-session crates/core/elidex-ecs` = 0 lines (control: the same expression without the
   `dom` part = 20 hits). Not covered by the grep: a swap through a differently named `&mut EcsDom`. `pub dom` means
   the type does not forbid a swap; this condition is what makes the next bind refuse it.
5. **1–4 are held by structure, not by comment**: where the value can be read is restricted by type or visibility,
   and a structural test fixes the count. A public getter in `elidex-ecs` that anyone can store could not hold 1.
   *Here*: the opaque type of 1; the placement of 3; a trip-wire test that pins the non-test callers of
   `claim_binding` to the bind entries C1's plan names. `HostData::bind`'s visibility (`pub` today) is part of
   this: C1's plan settles it together with the set of bind entries (§5a).
6. **B1 owns the deletion.** When the World is fixed at construction, the value and the check are deleted (one line
   in B1 §8, L-1). It is written as "an early check of B1's invariant", not "interim until B1". The value unlocks
   neither a switch to another World nor the component migration (the release of exception (a)): the tables this
   umbrella keeps stay per-VM state.

Acceptance form (ruling 12-13 r2): binding a second World to the same `Vm` is refused with or without a teardown in
between; a rebind to the same World keeps the held state.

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
each call). So the only callers that can reach the refusal are the `Vm` API in tests (Step 0 (c)), which C1 migrates.

**Status of the gate.** Ruling 12-13 carried a user gate (overturn suspicion of CLAUDE.md exception (a) "world_id
discriminator は撤回済", user-approved text, PM 1720). The user approved r2 on 2026-12-13 (PM 1858), so C1 no longer
waits on it. C2–C4 keep rows across brackets only because C1 holds I-world. C1's plan closes conditions 3 and 4
against its own diff and decides the spelling of `WorldBinding` / `claim_binding` (§5a).

## §3a. Contract with PR-0 (`#11-webcrypto-ops-not-in-parallel`, X35)

PR-0 = `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` (PR-0a guard
`#11-teardown-document-bind-without-unbind-guard`, PR-0b the 17 `ObjectId` stores
`#11-wasm-objects-lose-storage-across-bind-brackets`). The two programs solve one problem in two places; this section
fixes who owns what. **[principle: One issue, one way]**

- **K1 — one clear site at document release: PR-0a's `Vm::release_document_state` (NEW, PR-0a)** (PR-0 D6, `:526-:541`; not in
  `crates` at the merged tree — `git grep -n release_document_state -- crates` = 0, control: the same expression hits the
  PR-0 plan 27 times). Every table this umbrella moves off `Vm::unbind` (C2: u4, u2c, the u5 kinds C2 keeps; C3: u6a,
  u6b, u10b; C4: u2a, u2b, u2d) moves **into `release_document_state`**, reached by P1–P4 through the guarded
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
`HostData::bind` on a token change, split by "teardown since the last bind") are kept for the next run outside the
tree, in the PM's handoff tree: `handoff/vm-p4/unbind-step0/tests_step0_probe.rs` and
`handoff/vm-p4/unbind-step0/step0-instrumentation.diff` (copied from the designer's scratchpad in Rev 2.2; SHA-256
`67ad9878…` and `00d19d82…`). Both are measured in **one cargo slot later** (PM 1835 Q8); (c) is received
by C1's plan and the u10b cell by C3's plan (§5a), not by a Rev 3 of this umbrella (architect note 3 on `1de8aa42`).

| id | Table(s) — clear site | Key → value | Backs content? | Refs entities? | Observable today in the next bracket | Decision |
|---|---|---|---|---|---|---|
| u1 | mutation dispatcher — `LC:37`; transient MO registrations — `LC:48` | hook on `EcsDom`; registrations on entities | no (registration; transient entries are delivery-cycle-ephemeral, `LC:38-:47`) | yes | none for held objects | out. Two different things share the row: the dispatcher's lifetime is C4's question (I-dispatch); the transient registrations belong to the MutationObserver record channel, not to the dispatcher (they are added when a removal record is committed, `vm/host/mutation_observer.rs:561`), and stay cleared per bracket (§5 C4) |
| u2a | `live_range_registry`, `range_instances` — `LC:49`, `:55`; `bind` re-pairs a fresh registry (`vm/vm_api.rs:281`) | `RangeId` → `Range` (boundary `Entity`s); `RangeId` → `ObjectId` | yes (Range boundary points) | yes | `startContainer === body, endOffset, collapsed` = `true,1,false` → **throws** `InvalidStateError` "the Range has been detached"; `setStart` in a third bracket throws the same **[measured]** | **in → C4** (X13 boundary; RC-1a face, §5 C4) |
| u2b | `node_iterator_states_shared`, `node_iterator_instances` — `LC:50-:53`, `:57` | `u64` → `NodeIteratorState`; `u64` → `ObjectId` | yes (root, reference, pointerBeforeReference) | yes | `referenceNode,pointerBefore,root` = `BODY,false,true` → **throws** TypeError "the iterator has been detached"; `nextNode()` throws the same **[measured]** | **in → C4** |
| u2c | `tree_walker_states`, `tree_walker_instances` — `LC:54`, `:56` | `u64` → `TreeWalkerState`; `u64` → `ObjectId` | yes (root, currentNode) | yes | `currentNode,root` = `I,true` → **throws** TypeError "the walker has been detached"; `parentNode()` throws the same **[measured]**. The step methods use the row's absence as the unbound gate (§2) | **in → C2** (no pre-remove steps, DOM §6.2; field doc `vm/host_data/mod.rs:383-:389`) |
| u2d | `selection_state`, `selection_instance`, `selectionchange_pending` — `LC:62-:64` | `Option<SelectionState>` (holds `RangeId`s); `Option<ObjectId>`; flag | yes (the document's unique selection) | via u2a | `rangeCount` `1` → `0`; `getSelection() === s` → `false`; held `s.rangeCount` → `0` **[measured]** | **in → C4** |
| u3a | host pointers, global `entity_bits` — `LC:71`, `:100` | raw pointers | no (restored at bind) | — | none | out (the bracket itself) |
| u3b | `bind_epoch` bump — `bind.rs:126` | `u32` compared by StaticRange | yes (StaticRange "valid", exposed as VM-defined `isValid()`, `vm/host/static_range_proto.rs:88-:89`) | — | `isValid()` `true` → `false` (`startContainer` identity kept) **[measured]** | **in → C1**: replaced by the W2′ check; `bind_epoch` deleted |
| u4 | `live_collection_states` — `LC:111` | `ObjectId` → `LiveCollection` (`Entity`, `Vec<Entity>`) | yes (static NodeList, live NodeList / HTMLCollection) | yes | `querySelectorAll`, `children`, `childNodes`, `getElementsByTagName`, `table.rows`, `select.options` lengths `2,2,2,2,1,1` → `0,0,0,0,0,0`; `qsa.item(0)` → `null` **[measured]** (static NodeList also L1). Unbound read of a held `select.options` today: `0,null` **[measured]** — only because the row is gone; `html_options_collection.rs:101` has no bound gate of its own, so C2 must add one when the row survives | **in → C2** |
| u5 | `wrapper_store` secondaries — `LC:149-:156` | `WrapperKey` → `ObjectId` | **by property** (below) | yes | element wrapper: identity and content kept (`el === body.firstChild` true; primary kind). `classList`, `validity`: content kept, identity lost (`cl === el.classList` false, `v === inp.validity` false); `dataset` / `style` getters: content kept **[measured]**. **Canvas 2D context: content lost** — held `g.fillStyle` and `g.fillRect()` throw TypeError "Illegal invocation" in bracket 2 (the receiver must match the current `Canvas2dContext` registration, `vm/wrapper_intern.rs:94-:99`, check at `vm/host/canvas/mod.rs:239-:243`) **[measured]**; `OffscreenCanvas2dContext` has the same receiver rule **[read]**. **`Attr`: getter content kept [measured]**; its registration is also read by two algorithms — the freeze of a JS-held `Attr` at removal (`vm/host/element_attrs.rs:212-:243`) and "oldAttr is attr" in `setAttributeNode` / `setNamedItem` (`element_attrs.rs:595-:601`, `vm/host/named_node_map.rs:386`) — so with the row dropped, a held `Attr` removed in a later bracket is not frozen and re-setting it emits a record **[read]** | the line is a property, not a list of kinds (architect note 1): a secondary whose **registration is read by an algorithm that decides a held object's content or behaviour** is kept → **C2**: the 2D context kinds (receiver validity; PM 1865 Q15). C2's plan runs every `WrapperKind` secondary through the property. **`Attr` meets the property and is out all the same (PM 1863)** → `#11-dom-api-attr-entity-model-unification` (Owner L3); C2 keeps dropping the `Attr` row at unbind (below, §5 C2). Identity-only secondaries (re-get returns the same wrapper) → `#11-cross-batch-wrapper-identity` |
| u6a | `touch_states`, `touch_list_states` — `LC:170-:171` | `ObjectId` → `TouchState` (target `ObjectId`); `ObjectId` → `TouchListState` | yes (Touch attributes, TouchList items) | yes (target wraps an entity) | `identifier,clientX,target===body,list.length` = `7,3,true,1` → `0,0,false,0`; read while unbound → `0,0,0` **[measured]** (after C3: held values, also while unbound for VM-only fields — `identifier`, `clientX`, `target` (an `ObjectId`, no DOM lookup) — Q2) | **in → C3** |
| u6b | `data_transfer_states` — `LC:169` | `ObjectId` → `DataTransferState` (`drag_image_entity`) | yes (drag data store) | yes | script-constructed `DataTransfer`: `getData,types.length,items.length,dropEffect` = `x,1,1,copy` → `'',0,0,none` **[measured]**; no UA drag exists to measure — elidex has no UA drag-and-drop producer (`git grep -n -w -P 'dragstart|dragend|dragover' -- crates ':!*test*'` = 0 lines; control: the same expression without the test exclusion hits `vm/tests/tests_events_modern.rs:224`, `:882`) **[read]** | **in → C3, script-constructed store only**: a script-constructed `DataTransfer` owns its store in read/write mode (HTML §6.11.3 `DataTransfer()` step 2) and keeps it. **Out → `#11-ua-drag-and-drop-processing-model`** (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10): a UA drag's store, its modes and the association break of *fire a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer today; that slot receives them |
| u7 | IDB transaction abort + 7 state maps — `LC:183-:196` | `ObjectId` → state | yes | no | — | out → PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`, `...pr0...md:347`) |
| u8 | `cache_handle_states` — `LC:203` | `ObjectId` → names | yes | no | — | out → PR-0b (`...pr0...md:348`) |
| u9 | SW worker-side dispatch state — `LC:208-:212` | event / client snapshots | per-dispatch transient | no | — | out → PR-0 u9 (`...pr0...md:349`) |
| u10a | MO pending records — `LC:298` | per-observer record queue (`Entity`s) | yes (`takeRecords()`) | yes | at the end of an eval bracket whose last statement mutates, and of a `dispatch_event` bracket whose listener mutates: `has_pending_records()` = `false` before unbind; next bracket `takeRecords().length` = 0 with the callback having run **[measured]** — the bracket's own checkpoint drains it | **out**, with a pin (C3 adds the two cases as tests that assert empty at bracket end) |
| u10b | IO explicit root — `LC:299` (`crates/api/elidex-api-observers/src/intersection/mod.rs:248`) | `RegisteredObserver.init.root: Option<Entity>` | yes (IO §2.2 *intersection root* — the internal root only: elidex installs no `root` getter, `vm/host/intersection_observer.rs` has none; the missing getter is a facet, owner VM P4, of `#11-intersection-observer-algorithm-conformance`, PM 1865 Q16) | yes | after `new IntersectionObserver(cb, {root: body})`: root absent in the next bracket and after unbind **[measured]**; root present inside bracket 1 not measured (cargo stopped; measured in the PM 1835 Q8 slot, received by C3's plan) — the code sets it at construction **[read]** | **in → C3** |
| u10c | CE reaction queue — `LC:325` | transient queue | no | yes | queue length 0 at the end of an eval bracket that upgraded and connected custom elements (reactions ran: `connectedCallback` count 2) **[measured]** | out (transient; C3 pins empty at bracket end) |
| u11 | slot-change signals, notify-MO microtask + flag — `LC:347-:354` | transient queue | no | yes | `pending_slot_change_signals` 0, notify flag false, microtask queue 0 at the end of the same bracket **[measured]** | out (transient; C3 pins empty at bracket end) |
| u12 | Storage instance cache `LC:357`; `session_storage` / `fallback_local_storage` `LC:449-:450` | origin / session data | yes (sessionStorage) | no | sessionStorage emptied per bracket | out → the data: `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`); the instance cache (`a === localStorage` across turns): `#11-storage-holder-document-lifetime` (both Owner L3) |
| u13 | `crypto` singleton slot — `LC:364` | payload-free | no | no | none | out (taxonomy class 1, `LC:411-:423`) |
| u14 | wasm 7 — `LC:474-:480` | `ObjectId` → payload | yes | no | — | out → PR-0b (`...pr0...md:354`) |
| u15 | `CryptoKey` 2 — `LC:489-:490` | `ObjectId` → key | yes | no | — | out → PR-0b (`...pr0...md:355`) |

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
`#11-ua-drag-and-drop-processing-model`). Out: u10a, u10c, u11 (measured empty at bracket end; pinned by C3).

**Same-document pins** — existing tests on one `dom` that encode today's per-bracket loss **[read]**. This list is
the ones the plan-review rounds found; it is **not** a full enumeration — each child's per-PR plan enumerates the
same-document pins of its own tables (§5a) and routes each one (flip / stays / delete):

| Test | Asserts today | Child | After the child |
|---|---|---|---|
| `vm/tests/tests_selection.rs:867` `add_range_unregistered_range_after_rebind_throws_invalid_state` | a Range kept across `unbind` is detached after rebind | C4 | flips (C4 rewrites it to the kept-Range case) |
| `vm/tests/tests_events_modern_touch.rs:362` `touch_post_unbind_reads_inert_defaults` | while unbound, a held `Touch` reads `0` / `target === null` | C3 | flips: VM-only reads return the held value while unbound (Q2) |
| `vm/tests/tests_events_modern.rs:757` `data_transfer_post_unbind_reads_inert_defaults` | while unbound, a script-constructed store reads empty (`dropEffect` / `effectAllowed` `none`, 0 types, 0 items, `getData` `''`) | C3 | flips: the store is held (u6b) |
| `vm/tests/tests_events_modern.rs:804` `data_transfer_post_unbind_set_data_reinserts_state` | `setData` while unbound, then `getData`, round-trips | C3 | stays green (no longer through the lazy re-insert; C3's plan re-words its comment and its name if the re-insert is deleted, §5 C3) |
| `vm/tests/tests_events_modern.rs:831` `data_transfer_post_unbind_set_drag_image_tolerates_missing_host` | `setDragImage(el)` while unbound throws TypeError | C3 | stays (element argument = DOM lookup → today's outcome, I-unbound) |
| `vm/tests/tests_named_node_map.rs:788` `attr_wrapper_cache_cleared_on_unbind` | `Attr`, `ClassList`, `Dataset` secondaries count 0 after `unbind` | C2 | stays: all three still drop (`Attr` is out of C2, PM 1863; `ClassList` / `Dataset` are identity-only, u5) |
| `vm/tests/tests_shadow_dom/assigned_slot.rs:57` `assigned_slot_rejects_canvas_context_on_same_entity` | after `unbind` and a rebind to the same `dom`, held 2D and offscreen contexts reject `save()` — the `rejectExpired()` term of the `expired` expression, asserted before and after `reacquire()` (`:126-:129`) | C2 | the `rejectExpired()` term inverts in both assertions (the held contexts work again, PM 1865 Q15). Unchanged: `readRetained()` (the `assignedSlot` getter rejects a context receiver), `rejectOffCtx()` (`getContext` called on a context receiver), `rejectCrossContext()`, `checkUnbound()` and `reacquire()`'s `.canvas` checks; C2 adds `canvas.getContext('2d') === context` to the reacquire step |

Tests that bind a
**second** `EcsDom` and panic under W2′ **[read]**: `vm/tests/tests_shadow_dom/events.rs:388` (`next_dom`, `:410`, after a
plain `unbind`); `vm/tests/tests_worker_parent.rs:246` (`empty_dom`) and `:261` (`replacement`), both after
`with_retained_closed_worker` unbinds. C1 migrates them by the classes in §5a; the full list is Step 0 (c).

**(b) out-of-bracket World mutation (input to C4)**: `session.flush(&mut dom)` applies buffered mutations outside any
bracket (`crates/shell/elidex-shell/src/lib.rs:619`, `:625`; `pipeline.rs:155`), while the mutation dispatcher is
uninstalled (`LC:37`), so the live-range and NodeIterator consumers do not see them **[read]**.
VM-native `innerHTML` does not use that buffer: applied inside the bracket (`firstChild` = `I`, 2 children), and the
following unbracketed `session.flush` returned 0 records **[measured]**. Producers that do buffer
(`elidex-dom-api` `element/markup.rs:56`, `:117` call `record_mutation`) were not traced to a production caller **[read]**.
So the "no out-of-bracket World mutation" proof is not available from the code shape; C4 takes the dispatcher-lifetime
route (architect note 3).

## §5. Children (terminal slices)

Order — the edge set of `dependency-order.md` v61, not a chain: **PR-0a → C1 → {C2, C3}; {C1, RC-1a} → C4**; Step
0's rest (one cargo slot) feeds C1's and C3's plans. RC-1a does not wait for C2 / C3, and C2 / C3 do not wait for
RC-1a; there is no edge between C2 and C4. One edge leaves the umbrella: C1 → the "keep the `Attr` row across
brackets" half of `#11-dom-api-attr-entity-model-unification` (v61; the unification itself does not wait for C1).
Each child's first commit is a red test on the production path (two `PipelineResult` brackets on one pipeline —
`eval_script` then `eval_script`, and `eval_script` then `dispatch_event` / `drain_timers`,
`crates/shell/elidex-shell/src/lib.rs:323`, `:309`, `:348`), then the fix in the same PR. Each child has its own
per-PR plan memo, plan-reviewed before its implementation (§5a). Every clear a child moves goes into PR-0a's
`release_document_state` (§3a K1). Every child that keeps a table makes **every reader of it that resolves an entity
or may allocate a wrapper gate on `host_if_bound()`, not on row presence**; such a reader's unbound outcome is
today's outcome for its kind, and readers served from VM-side state alone return the held value while unbound (§1
I-unbound, Q2; §2 I-hold × I-unbound). Its red tests include the unbound read. Each child's per-PR plan also
enumerates the same-document pins of its tables (§4 list, not exhaustive) and routes each.

- **Step 0 (no PR).** Done in Rev 2 except (c) the list of VM tests that bind a second `EcsDom`, split into "without
  teardown" and "after teardown" (both panic under W2′), and the u10b in-bracket root. Both are measured in one cargo
  slot later (PM 1835 Q8: the instrumented full `elidex-js` suite + the probe). (c) goes to C1's plan; the u10b cell
  goes to C3's plan. No Rev 3 (architect note 3; R-1: "移す test の数は設計の制約にしない").
- **C1 — World binding + bind-time refusal (W2′); delete `bind_epoch`.** Ruling 12-13 r2, approved (PM 1858).
  Tables: u3b. Adds the opaque `WorldBinding` + `EcsDom::claim_binding` (NEW) in `elidex-ecs` (no token getter). The
  binding is stored where `&mut HostData` cannot reach it and has no setter; every bind entry makes the claim
  **before a World reference is stored** (today the pointer writes are `bind.rs:113-:115`); **no reset anywhere**
  (§3 conditions 2, 3, 5). The binding's field, the set of bind entries and `HostData::bind`'s visibility are C1's
  plan's to settle (§5a).
  StaticRange validity uses the bound-World invariant plus the four DOM §5.5 conditions; the `dom.contains` liveness
  test it keeps (`static_range_proto.rs:365`) is **[VM-defined]**, and so are the doc comments C1 writes on the
  refusal (§3). Red tests: `StaticRange` validity across two shell brackets (today `true` → `false`, §4 u3b);
  `#[should_panic]` VM tests for a different World without teardown **and** after `teardown_document`; the same
  refusal after the host state was overwritten through `Vm::host_data()` (condition 3); a rebind to the same World
  keeps held state; a refused bind leaves `is_bound()` false; a trip-wire test that fixes the non-test callers of
  `claim_binding`. Migrates the Step 0 (c) tests (§5a classes). Deps: PR-0a lands first (PM Q3). Shared surface: the
  Validity facet of `#11-range-interface-prototype-chain` (Owner L3, PM 1323 — `isValid` tests liveness and root
  equality only, retained finding 4) edits the same function; C1's plan states the split with L3. **Acceptance**:
  `git grep -n -w bind_epoch -- crates` = 0 — the sites are `bind.rs:3`, `:126`, `:133-:134`;
  `vm/host_data/mod.rs:107`, `:582`; `vm/host/static_range_proto.rs:131`, `:149`, `:171`, `:236`, `:242`, `:359`; and
  the comments that explain the per-document identity by contrast with `bind_epoch` —
  `vm/host/media_query.rs:125-:127`, `:422-:423`, `vm/mod.rs:1315`, `vm/object_kind.rs:353`, `:1078-:1083` (the
  StaticRange field itself), `vm/tests/tests_match_media.rs:785-:827` — which C1 rewrites without the name, keeping
  their point (the document `Entity` is the per-document identity); no reset of the binding exists.
  **`#11-wrapper-cache-cross-dom-discriminator` comment sites (PM 1835 Q9)**: C1 removes that slot's premise (a `Vm`
  rebound to another `EcsDom`), so C1's per-PR plan names, for each of these 12 sites (`git grep -n -w … -- crates |
  wc -l` = 14 with C3's 2, verified 2026-12-19), whether the comment is rewritten (pointing at C1's refusal) or
  kept, and why — `vm/gc/collect.rs:456`; `vm/host/media_query.rs:135`;
  `vm/host/screen.rs:61`; `vm/host/visual_viewport.rs:80`, `:227`; `vm/host/window.rs:707`;
  `vm/host_data/mod.rs:90`; `LC:377`, `:391`; `vm/mod.rs:729`, `:753`; `vm/tests/tests_visual_viewport.rs:453`. The
  other 2 of the 14 belong to C3 (§5 C3; `git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates` = 14
  lines at the merged tree). **Comments C1 makes false, found by claim, not by slot name**: C1 also falsifies
  comments that name no slot — "Rebinding to a different world without teardown can alias reused entity bits until
  … B1" (`LC:123-:125`), and "a live `Vm` only ever rebinds the SAME `EcsDom`" given as a comment promise
  (`LC:221-:222`, `:316-:318`, `vm/host_data/mod.rs:487-:488`). C1's plan sweeps by claim and rewrites each to point
  at the refusal (§5a).
- **C2 — collections, TreeWalker, the 2D context secondaries.** Tables: u4, u2c, and the u5 secondaries the
  property of §4 keeps (the 2D context kinds; C2's plan runs every `WrapperKind` secondary through it, with the SW
  kinds of the same retain as precedent — architect note 1) — clears move from `Vm::unbind` to
  `release_document_state`.
  **2D context (PM 1865 Q15).** C2 keeps the `Canvas2dContext` / `OffscreenCanvas2dContext` registrations across
  the brackets of one document, so a held context stays a valid receiver and a later `getContext('2d')` returns the
  same object: HTML §4.12.5 `getContext` step 2, row "2d" — when this's context mode is already *2d*, "Return this's
  rendering context" — and the same cell of `OffscreenCanvas.getContext` (§4.12.5.3, step 2) **[spec]**. That is
  IMP 2 of `#11-canvas-context-identity-across-batches-and-documents` (Owner DOM-Codex), which C2 takes from that
  slot; its IMP 1 (a context called from another live document) stays there with DOM-Codex. The receiver check
  stays what PM 1537 decided — the registration plus an `ObjectId` match (`vm/host/canvas/mod.rs:239-:243`) — with no
  new identity type and no second form of the check. This amends PM 1524 (which tied IMP 2 to B1) and PM 1537 (which
  cleared the registration at unbind): PM 1537 cleared it because another World's element with the same entity bits
  could otherwise pass the check (the comment at `canvas/mod.rs:238`), and C1 refuses that bind, so for a rebind to
  the same World the reason is gone. C2's PR rewrites that comment and inverts the pin of §4
  (`assigned_slot.rs:57`). While unbound a 2D receiver keeps throwing its TypeError "Illegal invocation" (the check
  already gates on `host_if_bound()`, `canvas/mod.rs:241`).
  **Reader gating.** The TreeWalker step methods `parentNode` / `firstChild` / `lastChild` / `previousSibling` /
  `nextSibling` / `previousNode` / `nextNode` (`vm/host/tree_walker_proto.rs:382-:440`, through `run_walker_step`
  `:300-:375`) gate on `host_if_bound()` before the filter's active-flag write (`:328`), not merely before
  `host().dom()` (`:347`), so an unbound call leaves no flag set. The getters (`:186-:256`) are classified by
  "resolves an entity or may allocate a wrapper": `root` and `currentNode` return `create_element_wrapper(e)`, which
  asserts bound on a primary-cache miss (`vm/host/elements.rs:92-:128`) → gate. Unbound, the step methods and these
  two getters throw the TypeError they throw today (`walker_detached_error`; today it comes from the missing row,
  after C2 from the gate) — both attributes are non-nullable, so there is no value to return **[VM-defined]**.
  `whatToShow` / `filter` are VM-side values → held value while unbound (Q2; today they throw too, only because the
  row is gone). `vm/host/html_options_collection.rs:101` gets its own bound gate and keeps today's safe default. The
  active-flag lines are also the subject of `#11-traversal-filter-active-flag-in-host` (Owner L3; it moves the check,
  the set and the clears of `tree_walker_proto.rs:321` / `:328` into `elidex-dom-api`): no order edge — whichever of
  the two lands second places the bound gate before the flag write wherever that write then lives; C2's plan says
  so.
  **`Attr` is not kept (PM 1863).** C2 leaves the `Attr` row's drop at unbind exactly as it is today; the reason is
  in §4. Today's hand-synchronisation sites — the freeze in `vm/host/element_attrs.rs:212-:243` and the
  `invalidate_attr_cache_entry` calls after the `<select>` setters (`vm/host/html_select_proto.rs:535`, `:603`) — are
  not touched by C2; they are input to the slot. C2's PR adds two things at the site: a comment on the retain that
  names `#11-dom-api-attr-entity-model-unification` (Owner L3) as the receiver of the `Attr` row, and **one
  `#[ignore]`d spec-expectation test** naming the same slot — bracket 1 holds `a = el.getAttributeNode('x')`; in
  bracket 2 `el.getAttributeNode('x') === a` and `el.setAttributeNode(a)` returns `a` and emits no record (DOM §4.9
  *set an attribute* step 4, "If oldAttr is attr, return attr" — reached when attr's element is element), and after
  `el.removeAttribute('x')` followed by `el.setAttribute('x', 'n')`, `a.value` is still the removal-time value (*remove
  an attribute* step 3 sets attribute's element to null; *replace an attribute* step 5 does the same for
  oldAttribute, so a later write to the element no longer reaches the held object) **[spec]**. The slot removes the
  ignore. The edge is C1 → that half of the slot (v61), not an edge of C2.
  **Red tests**: L1's A/B scripts on `eval_script` × 2; the six collection kinds of §4 u4; a TreeWalker across
  `eval_script` → `dispatch_event`; a held 2D context and a held offscreen 2D context used in the next bracket, with
  `getContext('2d')` returning the held object; **the unbound case** — each kept table's readers called while
  unbound give today's outcome for their kind without panicking (TreeWalker step methods and `root` /
  `currentNode`: the TypeError; `select.options`: the safe default; a 2D receiver: the TypeError). Keeps
  `collection_methods_after_unbind_return_safe_defaults` green. Deps: C1.
- **C3 — event-borne and observer state.** Tables: u6a, u6b, u10b. Touch attributes persist (Touch Events §3) and a
  TouchList's items persist (Touch Events §4); VM-only reads — including `Touch.target`, an `ObjectId` — return the
  held value while unbound (PM Q2). DataTransfer: **the script-constructed store only** — a script-constructed
  `DataTransfer` keeps its read/write store (HTML §6.11.3 `DataTransfer()` step 2). A UA drag's store, its modes and
  the association break of *fire a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer in elidex (§4 u6b) and go
  to `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10; Trigger: the first PR
  in which the UA fires drag events, PM 1865 Q17). C3 therefore adds no
  mode or association state and does not change `DataTransferState`'s shape — it moves the clear only — so the trigger
  of `#11-data-transfer-drag-data-store-layering` ("the next PR that adds an algorithm to the drag data store, or …
  changes the store's state shape"; ledger row; site `vm/host/events_modern/data_transfer/mod.rs:24-:29`) does not
  fire for C3; C3's plan confirms that against its diff, and if its diff does change the shape, the slot's move becomes
  C3's prereq and lands in the home the slot's plan decides. **Lazy fallbacks**: once the rows survive, the inert
  fallbacks that stand in for a cleared row — `EMPTY_DT_STATE` and the `or_insert_with` re-insert in `dt_state_mut`
  (`data_transfer/mod.rs:211`, `:224`, `:230`), `EMPTY_TOUCH_STATE` (`vm/host/events_modern/touch.rs:173`, `:189`) —
  have no row loss left to cover and would hide one if it happened; C3's plan deletes them, or names the reader that
  still needs each after C3 **[principle: dead code is connected or deleted]**. IO root: the IO §2.2 `root`
  attribute returns "the root provided to the IntersectionObserver constructor", and the *intersection root* /
  *implicit root* (§2.2) follow from it; §3.2.1 *initialize a new IntersectionObserver* does not set a root slot (a
  spec gap, not elidex's) — so the explicit root is kept from construction to the observer's collection (C3). What
  C3 keeps is the internal root; no `root` getter exists to read it back (§4 u10b names the receiver). C3 receives
  the Step 0 u10b in-bracket cell (§5a). The `clear_root_entities` call **moves** from `Vm::unbind` (`LC:299`, its
  only non-test caller) into `release_document_state` (§3a K1); u10a's `clear_pending_records` stays on
  `Vm::unbind`. With the move C3 rewrites the comment above the scrub (`LC:280-:296`, which names
  `#11-wrapper-cache-cross-dom-discriminator` as the eventual subsumer and "interim form unchanged until B1") and
  the doc of `clear_root_entities` (`crates/api/elidex-api-observers/src/intersection/mod.rs:233-:247`: "Called by
  the embedder at `Vm::unbind` time" becomes false). `LC:292` and `intersection/mod.rs:241` are the 2 of the 14
  `#11-wrapper-cache-cross-dom-discriminator` sites C3's per-PR plan names a handling for (PM 1835 Q9; the other 12
  are C1's). **Comments that cite the closed `#11-event-dispatch-extra`** (§7 L-8): `vm/host/events_modern/mod.rs:90-:91`
  and the `DataTransfer` doc at `vm/object_kind.rs:995` each speak of UA-fired drag **and** clipboard events; C3
  re-points the drag half to `#11-ua-drag-and-drop-processing-model` and the clipboard half to
  `#11-ua-clipboard-event-firing` (draft, pending PM registration), and rewrites the sentence at
  `vm/object_kind.rs:1001-:1002` ("`Vm::unbind` additionally clears the entire state map because `drag_image_entity`
  is cross-DOM"), which C3 makes false. Adds the empty-at-bracket-end pins for u10a / u10c / u11 (§4). Deps: C1.
  Independent of C2 and of PR-0b (PM Q3).
- **C4 — Range, NodeIterator, Selection.** Tables: u2a, u2b, u2d. **Deps: C1, Step 0, and RC-1a landed (PM Q4)** — the
  Range contents program (`docs/plans/2026-11-range-contents-program.md`) RC-1a defines `LiveRangeRef` (registry
  `Arc` + `RangeId`) and today `bind` rebuilds the registry each bracket (`vm/vm_api.rs:280-:283`); C4's plan assumes
  how a `LiveRangeRef` is obtained after RC-1a and changes only the registry's lifetime. **Faces with RC-1a / X13
  (PM 1838)**: (a) RC-1a's invariant U (RC-1a plan `:334`, today "a Range used after `Vm::unbind` throws the
  VM-defined detached InvalidStateError before any engine call") is rewritten by L3 as "a Range whose lookup
  `range_ref(id)` returns `None` throws the VM-defined detached InvalidStateError before any engine call" — true before
  and after C4; RC-1a §4.4 (`:581`, `range_ref(id)` `None` → `detached_range_error`) is the lookup. (b) RC-1a adds a
  spec-observable test "a held Range is still usable in the next bracket of the same document", `#[ignore]`d with C4
  named as its receiver; **C4 removes the ignore at its cutover** (§7 L-6). (c) The RC program's own reading of the
  detached error — `detached_range_error` "a Range used after `Vm::unbind`" (program `:967` at `origin/main`
  `88507838`; `:1010` at `range-rc1-plan` `c44ba7a9`) and the bind / unbind dispatcher span (`:695-:697` at
  `88507838`; `:737-:739` at `c44ba7a9`) — is the same face; L3 fixes both in RC-1a's plan PR together with `:334`
  (PM 1843 Q11, §7 L-6), and C4's plan restates them against the kept registry. One existing pin asserts today's
  per-bracket detach, `vm/tests/tests_selection.rs:867`; C4 flips it (§4 pins), and no new one is added on either
  side (§7 L-6).
  **I-dispatch.** The out-of-bracket proof is not available (§4 (b)), so C4's plan starts from "dispatcher lifetime =
  the span the `Vm` is bound to its World" (architect note 3) and decides how the unbracketed `session.flush`
  mutations reach kept rows, for every I-dispatch source of §1 (insert, remove, replace data, split, normalize).
  **Two channels, kept apart.** What kept Range / NodeIterator rows depend on is the mutation dispatcher: the
  `ConsumerDispatcher`, seven consumers — live range, NodeIterator, base URL, form control, event-handler
  attributes, canvas, custom elements (`vm/vm_api.rs:298-:300`); none of them is a MutationObserver consumer
  **[read]**. MutationObserver records do not ride it. A record is a `MutationRecord` value returned by the
  record-producing seam and committed by the host (`commit_notify_records`, `vm/host/dom_bridge.rs:57`); the
  transient registrations of #1015 (`#11-mutation-transient-registration-fidelity`, landed; u1) are added at that
  commit (`vm/host/mutation_observer.rs:561`); and `normalize()`'s missing records (X41,
  `#11-normalize-mutation-records`, Owner DOM-Codex) are a missing producer on that same channel. So the dispatcher's
  install span decides none of the three, and none of them is a C4 surface: the transient registrations stay
  cleared per bracket, X41 stays with its owner, and a mutation that emits no record because its code does not go
  through the seam — `close_the_dialog` (`crates/dom/elidex-dom-api/src/dialog.rs:84`), from a bracket or from the
  shell — belongs to `#11-method-driven-attribute-records` (Owner L3), not to this umbrella. What the wider span
  does change is the other five consumers of the dispatcher, which then also see out-of-bracket mutations; C4's plan
  names, per consumer, how it behaves under the spanning install (§5a).
  **Neighbouring NodeIterator slots** (both Owner L3): `#11-nodeiterator-candidate-reference` — the *NodeIterator
  pre-remove steps* elidex runs lack the candidate reference (`crates/dom/elidex-dom-api/src/traversal/node_iterator.rs:92`);
  C4 makes those steps reach kept rows and does not change what they compute, so there is no edge, and C4's red tests
  do not pin the result that slot changes. `#11-traversal-filter-active-flag-in-host` covers
  `vm/host/node_iterator_proto.rs:268` as it covers the TreeWalker lines (§5 C2): the same rule for the bound gate.
  Readers of u2a / u2b / u2d gate on `host_if_bound()`. Owner stays VM P4 (ruling 5).

**B1 hand-off**: B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) deletes `WorldBinding` and its check once a
`Vm` is bound to its agent's World by construction (ruling 6, ruling 12-13 condition 6), and its §8 "`bind_epoch`
disposition" bullet (`:681`) is discharged by C1. Document-release clears of u2/u4/u6/u10b move to B1's grain rule
(component or per-VM side-store) with the rest of exception (a); C1's check does not open that migration.

### §5a. Per-PR plan memos (one per child)

Each child C1–C4 writes its own per-PR plan memo before implementation and runs `/elidex-plan-review` on it
(CLAUDE.md Edge-dense work; terminal slices under this umbrella). What each memo must settle — the ✗ rows of §6 and
this umbrella's open items land here:

| Child | The per-PR plan memo must settle |
|---|---|
| C1 | Spelling of `WorldBinding` / `claim_binding` and their module (1000-line, §5b). **Ruling 12-13 conditions 3 and 5** (§3): the binding's location — not reachable through `&mut HostData`, no setter, so that a whole-value overwrite through `Vm::host_data()` (`vm/vm_api.rs:146`) cannot undo it; the full set of bind entries (today `HostData::bind`, `bind.rs:80`, called from `Vm::bind` `vm/vm_api.rs:226` and `Vm::bind_worker` `:407`), each claiming before a World reference is stored; `HostData::bind`'s visibility (`pub` today); the trip-wire that fixes the callers of `claim_binding`. **Condition 4**: the World-swap measurement of §3 re-run against C1's diff. If the field goes into `vm/mod.rs`, the §5b row is re-judged and `#11-vm-inner-substruct-decomposition` is re-evaluated in this plan (PM 1865 Q18). The Step 0 (c) list with each test's class — **(S)** superseded: the test's property is "another World is refused / does not alias", now held by C1's `should_panic` tests → deleted, naming the test that holds it; **(R)** rewrite: the property is not about World change → rebuilt on a new `Vm`; **(F)** fold into a C1 `should_panic` test; **(W)** rewrite to the same World: the property is "a held wrapper whose entity is gone does not resolve" (a dead entity, not another World — e.g. `tests_shadow_dom/events.rs:388`, `tests_worker_parent.rs:246`'s detached-entity half) → rebuilt on one `dom` with a despawn (and, where the test is about index reuse, a recycle) so the property stays covered. `tests_shadow_dom/events.rs:388` and `tests_worker_parent.rs:246` / `:261` are classified here; where StaticRange's *valid* predicate lives (`vm/host/static_range_proto.rs` today vs `elidex_dom_api`'s range module — Layering mandate) and its split with the `#11-range-interface-prototype-chain` Validity facet (L3); the `bind_epoch` acceptance sites (§5 C1); the docstring rung (VM-defined); the handling of each of the 12 `#11-wrapper-cache-cross-dom-discriminator` comment sites listed in §5 C1 (PM 1835 Q9); **a sweep by claim** for every comment C1 makes false — "a live `Vm` only rebinds the same `EcsDom`" as a promise, "rebinding to a different world can alias" (at least `LC:123-:125`, `:221-:222`, `:316-:318`, `vm/host_data/mod.rs:487-:488`), searched by the claim's words, not by a slot name; C1's same-document pins. |
| C2 | The full `WrapperKind` secondary list against the u5 property, with the SW kinds as precedent and `Attr` as the stated exception (PM 1863). The 2D context kinds: the registration kept across brackets with PM 1537's check unchanged (PM 1865 Q15); the rewrite of the comment at `vm/host/canvas/mod.rs:238` and of the module doc where it speaks of unbind; the pin `assigned_slot.rs:57` term by term (§4). The reader-by-reader gate audit (TreeWalker incl. the active-flag write at `tree_walker_proto.rs:328`, options, `with_collection`, the 2D receiver check) with each reader's unbound outcome (§5 C2), and the classification of each TreeWalker getter (entity / wrapper allocation → gate; VM-side value → held); the placement of the bound gate relative to `#11-traversal-filter-active-flag-in-host`. I-gc per kept table, derived from its trace arm (`tree_walker_instances`, `filter_object_id`, the kept secondaries: strong / weak / pruned). The wording of the `#[ignore]`d `Attr` test and of the retain comment (§5 C2), and that C2's diff touches no `Attr` state. C2's same-document pins (at least `assigned_slot.rs:57`; `tests_named_node_map.rs:788` stays). |
| C3 | Confirmation against its diff that C3 adds no drag data store mode / association state and does not change `DataTransferState`'s shape (so `#11-data-transfer-drag-data-store-layering`'s trigger does not fire; if it does, the slot's move is C3's prereq); the reader gate audit of u6a / u6b with each reader's Q2 class — VM-only (`Touch` attributes incl. `target`, `TouchList` items, `getData` / `types` / `items` / `dropEffect`) → held value while unbound; DOM lookup (`setDragImage`'s element argument → `drag_image_entity`) → today's outcome; **the lazy fallbacks** `EMPTY_DT_STATE` / `dt_state_mut`'s re-insert / `EMPTY_TOUCH_STATE` — deleted, or the reader that still needs each named; the u10b in-bracket cell from the PM 1835 Q8 slot; I-gc, derived from the trace arms, for the `Touch` target `ObjectId`, a `TouchList`'s items (`vm/host/events_modern/mod.rs:289`, `vm/gc/trace.rs:1024`) and a `DataTransfer`'s `items_wrapper`, `files_wrapper`, File `file_id`s and `file_entries` (`trace.rs:968-:990`); the move of `clear_root_entities` into `release_document_state`, the `LC:280-:296` comment and the `clear_root_entities` doc rewrite, and the 2 `#11-wrapper-cache-cross-dom-discriminator` sites of §5 C3 (PM 1835 Q9); the two re-points and the false sentence in `vm/object_kind.rs` (§7 L-8); C3's same-document pins (at least `tests_events_modern_touch.rs:362`, `tests_events_modern.rs:757`, `:804`, `:831`). |
| C4 | The boundary-point and pre-remove enumerations (§6 ✗ rows, all I-dispatch sources); the dispatcher's install span and lock order with prune (§2); how the unbracketed `session.flush` mutations reach kept rows; **each of the dispatcher's seven consumers under the spanning install** (the five that are not live range / NodeIterator now see out-of-bracket mutations too), and a statement against C4's diff that the MutationObserver record channel — records, #1015's transient registrations, X41 — is untouched (§5 C4); how a `LiveRangeRef` is obtained after RC-1a; the RC-1a faces of §5 C4 (U rewritten, the ignored test un-ignored, program `:695-:697` / `:967` at `88507838` = `:737-:739` / `:1010` at `c44ba7a9` restated); the reader gate audit of u2a / u2b / u2d, with the bound gate placed relative to `#11-traversal-filter-active-flag-in-host`; that no red test pins the result `#11-nodeiterator-candidate-reference` changes; I-gc, derived from the trace arms, for `range_instances` / `node_iterator_instances` (and `filter_object_id`) / `selection_instance`; Selection's "document with a browsing context" condition (§6); C4's same-document pins (at least `tests_selection.rs:867`). |

### §5b. Layering and 1000-line tables (per child)

Layering (CLAUDE.md Layering mandate — `vm/host/` = prototype install, brand check, marshalling):

| Child | Stays in `vm/host/` / VM (engine-bound) | Algorithm home (engine-independent) |
|---|---|---|
| C1 | the bind-time call, the binding's field (placed by C1's plan, §3 condition 3), StaticRange brand check | `WorldBinding` / `claim_binding` in `elidex-ecs`; StaticRange *valid* — C1's plan places it (§5a) |
| C2 | table lifetime (`LC`, `release_document_state`), reader gates, wrapper_store retain | collection walkers and TreeWalker steps already in `elidex-dom-api` (unchanged); 2D context state is the `Canvas2dContext` component (`crates/web/elidex-web-canvas/src/context.rs:177`; `elidex-api-canvas` has the plumbing only). No `Attr` algorithm is added or moved (PM 1863) |
| C3 | Touch / TouchList / DataTransfer state lifetime; IO registration call | none added: the drag data store algorithms stay where `#11-data-transfer-drag-data-store-layering`'s plan decides (C3 changes no store shape, §5 C3); UA drag modes / association → `#11-ua-drag-and-drop-processing-model`; IO registry in `elidex-api-observers` |
| C4 | registry / dispatcher install span, reader gates | Range / NodeIterator boundary updates in the dispatcher consumers (`elidex-dom-api`), RC-1a's `LiveRangeRef` |

1000-line debt (CLAUDE.md touch-time split; line counts at the merged tree, `30ef1bfa`):

| Child | Files it touches over / near 1000 lines | Disposition |
|---|---|---|
| C1 | `vm/mod.rs` 2755 (comments `:1315`, `:729`, `:753`; and the binding's field, if C1's plan puts it there) | comment-only touches need no seam judgment. If C1's plan adds a field, that plan re-judges this row, and `#11-vm-inner-substruct-decomposition` (Owner VM P4; Re-eval 2027-01-31, or in C1's plan if it adds a field to `vm/mod.rs` — PM 1865 Q18) is re-evaluated there |
| C1, C3 | `vm/object_kind.rs` 1601 (C1: `:353` comment, `:1078-:1083` field; C3: the `DataTransfer` doc `:995`, `:1001-:1002`) | flat case table (`ObjectKind` enum `:114-:1536`) — exempt per CLAUDE.md |
| C1 | `vm/gc/collect.rs` 1442 (comment `:456` only, PM 1835 Q9) | comment-only touch; no seam judgment needed for a comment rewrite — the next PR that changes code in it judges |
| C3, C4 | `vm/gc/collect.rs` 1442 (root wiring of the kept tables, `:1265-:1381`), `vm/gc/trace.rs` 1239 (`TouchList` `:1024`, `DataTransfer` `:968`, `selection_instance` `:1096`) | only if the child's I-gc decision (§5a) changes an edge's strength; then that child's plan judges the real cohesion seam (one `collect_garbage` body; a per-`ObjectKind` trace match, likely a flat case table) and, if one exists, splits first as a standalone prereq |
| C1 | `crates/core/elidex-ecs/src/dom/mod.rs` 949 | may cross 1000 with `WorldBinding`; C1's plan puts it in its own module under `dom/` so the file does not cross, or splits first as a standalone prereq |
| C2 | `vm/tests/tests_dom_collection.rs` 930, `vm/host/canvas/mod.rs` 826 | under; new red tests go to a new test file if a test file would cross |
| C3 | `vm/host/events_modern/data_transfer/mod.rs` 713, `touch.rs` 594, `LC` 635, `vm/tests/tests_events_modern.rs` 888 | under; new tests to a new file if `tests_events_modern.rs` would cross |
| C4 | `vm/tests/tests_selection.rs` 955, `vm/host/range_proto.rs` 906, `vm/vm_api.rs` 776; `vm/mod.rs` 2755 if dispatcher fields move | under, new tests to a new file if `tests_selection.rs` would cross. The dispatcher / registry fields live in `vm/host_data/mod.rs` (692; e.g. `live_range_registry` `:357`, `selection_state` `:413`), under — so `vm/mod.rs` is touched only if C4's plan moves them there, and then the first C1 row's disposition applies |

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
has a unique selection"). The lookups Rev 2.3 adds or repeats (move, the three attribute algorithms, the two
`getContext` bodies, the headings of the rows it edits) were run at the merged tree.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.2.6 Mixin ParentNode | querySelectorAll (static result) | held list read in a later bracket of the same document | `live_collection_states` clear moves (C2) | ✓ | yes |
| WHATWG DOM §4.2.10 Old-style collections | static collection / live collection | static: same nodes; live: current matches under the same root in the same World | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item / indexed getter | rebound to the same World → nodes represented | `with_collection` (C2) | ✓ | yes |
| WHATWG DOM §4.2.10.1 Interface NodeList | length / item | unbound → safe default (VM-defined) | `with_collection` fallback (C2 keeps) | ✓ | no |
| WHATWG DOM §4.2.10.2 Interface HTMLCollection | length / item / namedItem | live collection held across brackets | `with_collection` (C2) | ✓ | yes |
| WHATWG HTML §2.6.4.3 The HTMLOptionsCollection interface | length / item / namedItem | held `select.options` across brackets; unbound → safe default (**VM-defined** branch, not spec) | `html_options_collection.rs:101` bound gate (C2) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange | valid (four conditions) | same World across brackets → the four conditions only | `isValid` (VM-defined exposure) without `bind_epoch` (C1) | ✓ | yes |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch) | liveness: `dom.contains` of both containers (not one of the four conditions) | a container despawned in the same World → not valid | `static_range_proto.rs:365` (C1 keeps; VM-defined) | ✓ | no |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch, not spec) | bind of a different World | refused before any read (not a spec branch) | the bind entries → `claim_binding` (C1) | ✓ | no |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch) | `isValid()` while unbound | → `false` | `static_range_proto.rs:356-:357` (C1 keeps) | ✓ | no |
| WHATWG DOM §6.2 Interface TreeWalker | root / currentNode / step methods | walker held across brackets; unbound step / `root` / `currentNode` → the TypeError thrown today; unbound `whatToShow` / `filter` → held value (**VM-defined** branches, not spec) | `tree_walker_states` + `host_if_bound` gate (C2) | ✓ | yes |
| WHATWG HTML §4.12.5 The canvas element | `getContext` step 2, row "2d": when this's context mode is already *2d*, "Return this's rendering context" | held context used in a later bracket, and `getContext('2d')` called again in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` registration kept across brackets, receiver check unchanged (C2, PM 1865 Q15) | ✓ | yes |
| WHATWG HTML §4.12.5.1.3 The canvas state | `fillStyle` and the rest of the drawing state on the held context | state read in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` component (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.1.11 Drawing rectangles to the bitmap | `fillRect()` on the held context (draws to the output bitmap, §4.12.5.1.2 — not canvas state) | drawn in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `Canvas2dContext` receiver check (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.3 The OffscreenCanvas interface; §4.12.5.3.1 The offscreen 2D rendering context | `OffscreenCanvas.getContext` step 2, row "2d", column *2d*: "Return this's rendering context" | held offscreen context used, and re-got, in a later bracket; unbound receiver → TypeError as today (**VM-defined** branch) | `OffscreenCanvas2dContext` registration kept across brackets (C2, PM 1865 Q15) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range boundary points | Range held across brackets | `live_range_registry` (C4) | ✗ (C4's plan enumerates) | yes |
| WHATWG DOM §4.2.3 / §4.10 / §4.11 / §4.4; §5.6 | insert, remove (live range pre-remove steps), replace data, split a Text node, normalize | World mutation between brackets | dispatcher install span (C4) | ✗ (C4) | no |
| WHATWG DOM §4.2.3 Mutation algorithms | *move* (steps 9–10: live range / NodeIterator pre-remove steps; step 18, when child is non-null: live range offsets in newParent) | — | not implemented (no `moveBefore`, `crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`); not a source today | **deferred → `#11-dom-atomic-move`** (Owner L3) | no |
| WHATWG DOM §4.9 Interface Element; §4.9.2 Interface Attr | *set an attribute* step 4 ("If oldAttr is attr, return attr"); *remove an attribute* step 3 and *replace an attribute* step 5 (the old attribute's element → null) | held `Attr` in the next bracket: identity, and its value after removal | none in this umbrella — C2 keeps dropping the `Attr` row; C2's PR adds the `#[ignore]`d spec-expectation test (§5 C2) | **deferred → `#11-dom-api-attr-entity-model-unification`** (Owner L3, PM 1863) | yes |
| WHATWG DOM §6.1 Interface NodeIterator | reference / NodeIterator pre-remove steps | iterator held across brackets | `node_iterator_states_shared` (C4) | ✗ (C4) | yes |
| Selection API §2 Definition; §4.1 Extensions to Document interface | one selection per document **with a browsing context**; `getSelection()` | selection set in one bracket, read in the next | `selection_state` (C4) | ✗ (C4) | yes |
| Touch Events §3 Touch Interface | target / identifier attributes | Touch held across brackets; VM-only reads while unbound return the held value (**VM-defined** branch, PM Q2) | `touch_states` (C3) | ✓ | yes |
| Touch Events §4 TouchList Interface | length / item | TouchList held across brackets; unbound → held value (**VM-defined** branch, PM Q2) | `touch_list_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.3 The DataTransfer interface | `DataTransfer()` step 2 (read/write mode) | script-constructed store held across brackets; unbound VM-only reads → held value (**VM-defined** branch, PM Q2) | `data_transfer_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.4 The DragEvent interface (fire a DND event) | steps 4, 14, 15 (mode set / restored; association broken) | UA drag `DataTransfer` held past its dispatch | none — no UA drag producer exists (§4 u6b) | **deferred → `#11-ua-drag-and-drop-processing-model`** (PM 1843 Q10) | yes |
| Intersection Observer §2.2 The IntersectionObserver interface | `root` attribute = "the root provided to the IntersectionObserver constructor"; *intersection root* / *implicit root* follow from it (§3.2.1 *initialize* sets no root slot — a spec gap) | explicit root kept after bracket end — **the internal root only**: no `root` getter exists (facet, owner VM P4, of `#11-intersection-observer-algorithm-conformance`, PM 1865 Q16) | `clear_root_entities` call moved to `release_document_state` (C3) | ✓ for the internal root | yes |
| WHATWG DOM §4.3.1 Interface MutationObserver | record queue / takeRecords | records queued at bracket end — out (u10a, measured empty) | `clear_pending_records` stays; empty-at-bracket-end pin (C3) | ✓ | no |

**Breadth**: K=5 (DOM, HTML, Selection API, Touch Events, Intersection Observer), M=27. Umbrella split already (§5);
each ✗ row is enumerated in the named child's plan (§5a).

## §7. Receivers and landing obligations

Deferrals, each with its receiver: u5 identity-only kinds → `#11-cross-batch-wrapper-identity`; a held `Attr` across
brackets → `#11-dom-api-attr-entity-model-unification` (Owner L3, PM 1863; edge C1 → its "keep the `Attr` row" half,
`dependency-order.md` v61); MutationObserver records of attribute changes that bypass the record-producing seam (the
dialog close, in a bracket or from the shell; the two `<select>` setters; the wrong comment at
`crates/shell/elidex-shell/src/content/form_input.rs:172`) → `#11-method-driven-attribute-records` (Owner L3;
correction to PM 1843); the 2D context called from another live document (IMP 1) →
`#11-canvas-context-identity-across-batches-and-documents` (Owner DOM-Codex; its IMP 2 is C2's, PM 1865 Q15); u7 /
u8 / u14 / u15 → PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`); u9 → PR-0 plan u9 (`...pr0...md:349`);
u12 → `#11-session-storage-cleared-per-turn` for the data (`vm/host_data/mod.rs:314`) and
`#11-storage-holder-document-lifetime` for the instance cache (both Owner L3); `isValid()` removal →
`#11-range-interface-prototype-chain` (`vm/host/static_range_proto.rs:89`); Range/NodeIterator/Selection → C4 (this
umbrella); DOM *move* for live ranges and NodeIterators → `#11-dom-atomic-move` (Owner L3); the missing
`IntersectionObserver.root` getter → facet (owner VM P4) of `#11-intersection-observer-algorithm-conformance` (PM
1865 Q16); Step 0 (c) → C1's plan, the u10b in-bracket root → C3's plan (both measured in the PM 1835 Q8 slot, §5);
`WorldBinding` deletion → B1 (§5); the UA drag store, its modes and the association break (HTML §6.11.4 steps 4,
14, 15) → `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10; Trigger: the
first PR in which the UA fires drag events, PM 1865 Q17 — the won't-fix of `#11-event-dispatch-extra` forwarded drag
firing to D-14, which #189 did not pick up — memory `m4-12-platform-gap-roadmap.md:1242`; PM 1843 cited `:1240`, the
row reads at `:1242` on 12-13); UA-fired clipboard events → `#11-ua-clipboard-event-firing` (draft, pending PM
registration; PM 1865 Q17).

Landing obligations (**listed, not made**; the PM / pmo applies, children make the repo-file ones in their PR):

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
  RC-1a → C4 (added by the architect at v57; v61 adds C1 → the "keep the `Attr` row" half of the unification slot).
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
  to the `range_ref(id)`-returns-`None` form, and the ignored test is added with C4 named as its receiver (§5 C4).
  **PM 1843 Q11**: in the same RC-1a plan PR, L3 also fixes the RC program's two lines that read the detached error and
  the dispatcher span as per-bracket — `docs/plans/2026-11-range-contents-program.md:695-:697` and `:967` at
  `origin/main` `88507838` (the same text is at `:737-:739` and `:1010` on `range-rc1-plan` `c44ba7a9`); the PM tells
  L3. No new pin that asserts today's per-bracket detach is added on either side; the existing one,
  `vm/tests/tests_selection.rs:867`, is flipped by C4 (§4).
- L-7 (PM, at C1's landing — a re-evaluation trigger, not an edge): (a) `#11-cross-batch-wrapper-identity`'s "structural
  repair is B1" placement (ledger facet, PM 運用 12-13, architect note 1 (b); `dependency-order.md` X24(ii)) — with
  only same-World rebinds left, identity may be held under today's per-VM ownership; the outcome can remove the
  `wrapper_store` retain that L-3 anchors on. (b) `#11-wrapper-cache-cross-dom-discriminator`: C1 removes the
  cross-DOM premise on the batch path (X24 (i) already finds navigation builds a new VM); the slot's scope is
  re-read then — the facet is on the slot's ledger row (PM 1835 Q9, L-10). This umbrella re-decides neither.
- L-8 (C3's PR; PM 1843 Q10, PM 1865 Q17): two comments cite `#11-event-dispatch-extra`, a closed, won't-fix slot,
  for UA-fired drag **and** clipboard events — `vm/host/events_modern/mod.rs:90-:91` ("UA-fired drag/clipboard events
  populate this in spec order (deferred via …)") and the `DataTransfer` doc at `vm/object_kind.rs:995`. C3 re-points
  the drag half of each to `#11-ua-drag-and-drop-processing-model` and the clipboard half to
  `#11-ua-clipboard-event-firing` (draft, pending PM registration — if the PM registers it under another id, C3 uses
  that id). In the same doc, `vm/object_kind.rs:1001-:1002` ("`Vm::unbind` additionally clears the entire state map
  because `drag_image_entity` is cross-DOM") becomes false with C3 and is rewritten.
- L-10 (PM actions, applied by pmo; ledger, not repo files): (a) PM 1835 Q9 — the "re-read at C1's landing" facet on
  `#11-wrapper-cache-cross-dom-discriminator`'s ledger row names the 14 comment sites (`git grep -n -w
  'wrapper-cache-cross-dom-discriminator' -- crates | wc -l` = 14, verified 2026-12-19) and their owners, 12 → C1 and
  2 → C3 (§5; pmo adds the ownership, PM 1865 Q19); (b) Q10 — `#11-ua-drag-and-drop-processing-model` is registered
  (PM 1843); its Trigger is added (PM 1865 Q17); (c) Q12 — `#11-unbind-clears-held-object-state`'s Re-eval-date is
  2027-01-31 (applied); (d) PM 1863 and the PM 1843 correction — pmo appends the inputs to
  `#11-dom-api-attr-entity-model-unification` (keep the `Attr` row across brackets; sources: remove, replace,
  engine-independent code, out of bracket) and to `#11-method-driven-attribute-records` (in-bracket
  `dialog.close()`, the two `<select>` setters, the comment at `form_input.rs:172`), and removes "C4 fixes the
  dialog-close record" from the ledger (PM 1865 Q19); (e) PM 1865 Q15 — on
  `#11-canvas-context-identity-across-batches-and-documents`, IMP 2 moves to C2 and IMP 1 stays with DOM-Codex; (f)
  Q16 — the `root` getter facet on `#11-intersection-observer-algorithm-conformance`; (g) Q17 — registration of the
  clipboard slot; (h) Q18 — `#11-vm-inner-substruct-decomposition`'s Re-eval-date 2027-01-31.
- L-11 (C2's PR; PM 1863, PM 1865 Q15): the `#[ignore]`d `Attr` spec-expectation test and the retain comment, both
  naming `#11-dom-api-attr-entity-model-unification` (§5 C2); the inverted `rejectExpired()` term of
  `assigned_slot.rs:57` and the rewritten comment at `vm/host/canvas/mod.rs:238`.

## §8. Open questions for the PM — and answers recorded

Answered (PM 1831; architect review of `bab122bc`; PM 1835; PM 1838; architect PASS on `1de8aa42`; PM 1843 and its
correction; PM 1858; PM 1863; PM 1865):

- **Q1 (World mechanism)** → ruling 12-13 r2: W2′ (refuse, never reset), not W1 and not W2; the token is distinct
  from world_id under six conditions (§3). **Approved by the user on 2026-12-13 (PM 1858).** The PM relayed
  conditions 3 and 4 to this lane; the driver measured both (§3), and C1's plan closes them (§5a).
- **Q2 (I-unbound reading)** → PM: invariant (iii) does **not** extend to reads that need no DOM lookup (e.g.
  `Touch.identifier`, `Touch.target`); such reads return the held value while unbound. Written into I-unbound (§1)
  and C3.
- **Q3 (order vs PR-0a)** → PM: edge PR-0a → C1; C2 and C3 do not wait for PR-0b. Written into §3a K5 and §5. Note:
  under W2′ C1 no longer edits `teardown_document`; the edge still carries the "one clear site exists" premise that
  C2–C4 build on (architect: "技術の辺"), so it stays.
- **Q4 (C4 and X13)** → PM: edge RC-1a → C4. L3: `LiveRangeRef` depends on bind's `live_range_registry` and touches
  the same files and state, so C4's per-PR plan assumes how `LiveRangeRef` is obtained after RC-1a lands. Written into
  §5 C4. **PM 1838** fixes the face: L3 rewrites RC-1a's U to the `range_ref(id)`-returns-`None` form; RC-1a adds the
  held-Range-next-bracket test `#[ignore]`d for C4; C4 removes the ignore; no pin asserts the per-bracket detach (§5
  C4, §7 L-6).
- **Q5 (Step 0)** → PM: Rev 2 carries Step 0's measured results, then one architect re-review (PASS), then
  plan-review. Two items left for the Q8 slot.
- **Q6 (scope: 2D context secondaries)** → PM 1835: in scope, in C2. Architect note 1 widens the reading: C2 draws the
  keep / drop line by property, not by kinds (§4 u5). The mechanism is settled by Q15 below.
- **Q7 (CLAUDE.md pointer)** → PM 1835: keep the exact words "must be cleared on unbind" on the `wrapper_store` retain
  comment; no CLAUDE.md edit (§7 L-3).
- **Q8 (cargo slot)** → PM 1835: one cargo slot later; Step 0 (c) and the u10b cell are measured then (§4, §5 Step 0).
- **Architect note 6 (release-build panic as fail-closed form)** → plan-review Axis 2: OK, precedent `bind.rs:86-:96`
  (release `assert!`s in `bind`); §6 numbers → Axis 4: checked each round.
- **Q9 (`#11-wrapper-cache-cross-dom-discriminator` after C1)** → PM 1835 Q9: add the "re-read at C1's landing" facet
  to that slot's ledger row (pmo applies, §7 L-10 (a)); the owning child's per-PR plan names how each of the 14
  comment sites is handled (`git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates` = 14 lines) — 12 in
  C1, 2 in C3 (§5 C1, C3; §5a).
- **Q10 (receiver of the UA drag-and-drop processing model)** → PM 1843: new slot
  `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31) receives HTML §6.11.4 *fire a DND
  event* (steps 4, 14, 15) and the UA drag store; C3's u6b covers the script-constructed `DataTransfer` only.
  Written into §4 u6b, §5 C3, §5b, §6, §7.
- **Q11 (owner of the RC program lines)** → PM 1843: L3 fixes the RC program's `:695-:697` / `:967` (at `88507838`)
  in RC-1a's plan PR, together with RC-1a's `:334`; the PM tells L3 (§7 L-6).
- **Q12 (umbrella Re-eval 2026-12-31 vs PR-0a's 2027-01-15)** → PM 1843: the Re-eval-date moves to 2027-01-31, trigger
  PR-0a landed and Q1 approved (header; Q1 is approved, PM 1858).
- **Q13 (`Attr` across brackets)** → PM 1863: leaves C2; receiver `#11-dom-api-attr-entity-model-unification`
  (Owner L3); C2's PR adds the `#[ignore]`d test (§4 u5, §5 C2).
- **Q14 (dialog-close MutationObserver record)** → correction to PM 1843: not a face of C4; it belongs to
  `#11-method-driven-attribute-records` (Owner L3), with the two `<select>` setters and the comment at
  `form_input.rs:172` (§5 C4 "Two channels").
- **Q15 (2D context)** → PM 1865: C2 takes IMP 2 of `#11-canvas-context-identity-across-batches-and-documents` by
  keeping the registration across brackets; IMP 1 stays with DOM-Codex; PM 1537's check stays; no new identity
  type. Amends PM 1524 and PM 1537 (§5 C2).
- **Q16 (`IntersectionObserver.root` getter)** → PM 1865: a facet, owner VM P4, of
  `#11-intersection-observer-algorithm-conformance` (§4 u10b, §6).
- **Q17 (UA drag slot trigger; clipboard)** → PM 1865: Trigger = "the first PR in which the UA fires drag events";
  the clipboard half of L-8 → `#11-ua-clipboard-event-firing` (draft, pending PM registration).
- **Q18 (`#11-vm-inner-substruct-decomposition`)** → PM 1865: re-evaluated on 2027-01-31, or in C1's plan if that
  plan adds a field to `vm/mod.rs` (§5b).
- **Q19 (ledger leftovers)** → PM 1865: pmo's (§7 L-10).

New for the PM in Rev 2.3: none that blocks. One id is provisional — `#11-ua-clipboard-event-firing` is written as
"(draft, pending PM registration)" wherever it appears (§5 C3, §7).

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
| 2.3 | PM 1865 Q17 + R3 Axis 2 MIN-1 + R3 Axis 3 MIN-5 / MIN-7: UA drag slot Trigger; clipboard half → `#11-ua-clipboard-event-firing` (draft, pending PM registration); second cite site `object_kind.rs:995` and the sentence C3 makes false | §5 C3; §5a C3; §5b; §7 deferrals, L-8, L-10 (b) (g); §8 Q17 | D |
| 2.3 | PM 1865 Q18 + R3 Axis 5 MIN-3 / MIN-4: `vm/mod.rs` row (C1 also edits `:729`, `:753`; re-judged if the binding's field lands there); `#11-vm-inner-substruct-decomposition` Re-eval 2027-01-31 or in C1's plan; X41's owner named | §5 C4; §5a C1; §5b 1000-line table; §8 Q18 | C |
| 2.3 | R3 Axis 3 MIN-1: `ObjectId` values of kept tables (`files_wrapper`, `file_id`, `file_entries`, `filter_object_id`); each child derives the list from the trace arm | §2 I-hold × I-gc; §5a C2, C3, C4 | C |
| 2.3 | R3 Axis 3 MIN-3: neighbouring slots `#11-traversal-filter-active-flag-in-host`, `#11-nodeiterator-candidate-reference` (order and scope) | §5 C2, C4; §5a C2, C4 | D |
| 2.3 | R3 Axis 3 MIN-4 + R3 Axis 4 MIN-3: *move* — step 18 added, receiver `#11-dom-atomic-move` | §1 I-dispatch; §6 move row; §7 | C |
| 2.3 | R3 Axis 5 MIN-5: comments C1 makes false, swept by claim | §5 C1; §5a C1 | D |
| 2.3 | R3 Axis 5 MIN-6 + PM 1865 Q19: L-10 (a) ownership 12 → C1 / 2 → C3; `dependency-order.md` v61 cited; PM 1835 named as the number of the Q9 answer | Header; §5 order; §7 L-4, L-10; §8 Q9 | C |
| 2.3 | R3 Axis 4 bookkeeping: numbers line (unused `html 6.11.2` dropped, `dom 4.2.10.2` added, Rev 2.3 lookups) | §6 numbers line | C |
| 2.3 | R3 Axis 5 "for the PM" note on u12: the Storage instance cache's receiver is `#11-storage-holder-document-lifetime`, the data's is `#11-session-storage-cleared-per-turn` | §4 u12; §7 deferrals | C |
| 2.3 | New in Rev 2.3, not from a finding: C4's plan names each of the dispatcher's seven consumers under the spanning install (replaces the list "#1015, X41", which were record-channel items) | §5 C4; §5a C4 | D |
