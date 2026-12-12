# VM P4 — held-object content across same-document bind brackets (umbrella plan)

**Rev 2.2** (2026-12-13, draft). Rev 2.1 `5c14d708` got the `/elidex-plan-review` re-review CRIT 0 / IMP 6 / MIN 21
(run `c3774825`, round 2); Rev 2.2 folds every finding (fix-all), the PM's Q9 answer and PM 1843 (Q10–Q12)
(§9). Rev 2 `1de8aa42` got the architect's structural re-review **PASS** with notes 1–4
(`handoff/architect/reviews/2026-12-vm-unbind-held-object-state.md-1de8aa42.md`) and `/elidex-plan-review` CRIT 0 /
IMP 9 / MIN 24 (run `c3774825`, round 1), folded in Rev 2.1 with PM 1835 / PM 1838. Rev 1
`bab122bc` was REVISE (R-1 / R-2, answered by Rev 2 with PM 1831). Base merged to `2271f123` (#1018) and `1c9054d9`;
`file:line` cites are at `4e4fe923` unless marked, and the files they cite did not change in the merge except
`structured_clone*.rs` (not cited); the cites Rev 2.1 adds were read at `1de8aa42` (merge-base `1c9054d9`), and the
cites Rev 2.2 adds at `5c14d708` (same merge-base). Slot
`#11-unbind-clears-held-object-state` (Owner VM P4 = JS/VM, Re-eval-date **2027-01-31**, trigger: PR-0a landed and Q1
approved — PM 1843 Q12; registered PM 1788). Authority for scope,
invariants and order: architect ruling `2026-12-12-held-object-state-across-same-document-brackets.md` r1 (adopted, PM
1788; below "the ruling"), with the prior ruling `2026-12-11-unbind-clear-scope.md` r2 (PM 1719; "r2") and, for §3
only, `2026-12-13-world-token-vs-world-id-retraction.md` r1 ("ruling 12-13"; **user gate + second opinion pending**,
§3). All live in the PM's handoff tree (`handoff/architect/rulings/`), not in this repository. Cell X24(ii) of the PM's
`dependency-order.md` is this slot (the same slot `#11-unbind-clears-held-object-state`). Revision log: §9.

**Next gate**: path + head to the PM → the driver picks the re-review scope from §9's structural / clerical marks →
the PM's go. **C1 is additionally gated on the user** (§3). Edge-dense (§2): every child C1–C4 gets its **own per-PR
plan memo**, plan-reviewed before its implementation (§5a says what each memo must settle).

**Family placement.** Outside the VM-P4 family (`docs/plans/2026-07-vm-p4-*.md` glob does not match); links nothing
in it.

Paths are relative to `crates/script/elidex-js/src/` unless they start with `crates/` or `docs/`. `LC` =
`vm/lifecycle.rs`. The `u`-ids reuse the census ids of `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md`
§4 (`:341-:355`, cited there at an older base) so the two plans name the same rows; lines are re-read here at
`4e4fe923`. Each decision ends with its rung: **[spec]** / **[principle: <name>]** / **[measured]** / **[read]**
(read in code, not run) / **[VM-defined]**.

Names of other programs, by slot id (the PM's `dependency-order.md` row in parentheses): PR-0 = the document-lifetime
PR of the WebCrypto in-parallel program `#11-webcrypto-ops-not-in-parallel` (X35); PR-0a = its guard,
`#11-teardown-document-bind-without-unbind-guard`; PR-0b = its store move,
`#11-wasm-objects-lose-storage-across-bind-brackets`; the Range contents program
`docs/plans/2026-11-range-contents-program.md` = slots `#11-range-full-impl` et al. (X13), whose slice RC-1a is
planned in `docs/plans/2026-12-range-rc1a-containment-live-range-ref.md` (branch `range-rc1-plan`, `c44ba7a9`, not
landed); `#11-normalize-mutation-records` (X41). Note: X13's own program has a slice also named "C1" (`RC-2a → C1 →
RC-4`); in this memo C1 always means this umbrella's child.

## §1. Problem and scope

**Defect.** `Vm::unbind` (`LC:15`) runs at the end of every bind bracket. The shell opens a separate bracket per
turn on the same document and the same VM (`git grep -c 'with_bound(' --` `crates/shell/elidex-shell/src/lib.rs` = 13,
`crates/shell/elidex-shell/src/pipeline.rs` = 3 at `4e4fe923`; the ruling read 7 of them in `lib.rs:315-:426` at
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
- **I-unbound** **[VM-defined]** (no spec models a VM without a document; the rung is the VM's own contract, PM Q2):
  reads **that need a DOM lookup** keep today's safe defaults while unbound
  (`collection_methods_after_unbind_return_safe_defaults`, `vm/tests/tests_dom_collection.rs:633`); reads served
  from VM-side state alone (e.g. `Touch.identifier`, and `Touch.target`, which holds an `ObjectId` and does no DOM
  lookup) return the held value (PM Q2, §8). "Unbound" and "rebound to the same document" are distinct states. A
  reader decides "unbound" by `host_if_bound()`, never by whether its row exists (§2, §5 C2 / C4).
- **I-gc** (existing, kept): a table row lives no longer than its key object (GC prune, `vm/gc/prune.rs:188`,
  `:413-:460`).
- **I-dispatch** (existing for Range / NodeIterator; Rev 2.2 adds the kept `Attr` secondary): every World mutation
  that moves a live range boundary, a NodeIterator's reference, or an attribute out of its element reaches the state,
  whoever makes it. The sources are all of them, not only removal: *insert* and *remove* (DOM §4.2.3; remove runs the
  *live range pre-remove steps*, §5.6, and the *NodeIterator pre-remove steps*, §6.1), *replace data* (§4.10), *split
  a Text node* (§4.11) and `normalize()` (§4.4) each update live ranges **[spec]**. DOM §4.2.3 *move* (steps 9–10 run
  the same two pre-remove steps) is not implemented — elidex has no `moveBefore` (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`)
  — so it is not a source today **[read]**. For `Attr`: *remove an attribute* and *replace an attribute* (DOM §4.9)
  end the attribute's element, so a JS-held `Attr` keeps its own value from then on **[spec]**; today only the VM's own
  `removeAttribute` path freezes it (`vm/host/element_attrs.rs:212-:243`), and removals made by engine-independent
  code do not — inside a bracket `HTMLDialogElement.close()` (`vm/host/html_dialog_proto.rs:337` →
  `elidex_dom_api::close_the_dialog`, `crates/dom/elidex-dom-api/src/dialog.rs:84`) and the `<select>` setters
  (`crates/dom/elidex-form/src/select/mod.rs:144`, `:162`), and **out of any bracket** the `<form method=dialog>`
  close (`crates/shell/elidex-shell/src/content/form_input.rs:176` → `dialog.rs:84`) **[read]**. So `Attr` is in the
  same class as Range / NodeIterator (C2, §5).

**Out of scope**: wrapper identity (re-getting returns the same wrapper) — `#11-cross-batch-wrapper-identity`; the 17
`ObjectId` tables PR-0b moves (§4 u7/u8/u14/u15); cross-agent / B1 World structure.

**Lens** (one line per CLAUDE.md principle; which option each picks for "where do the in-scope clears go"):

- Supreme goal / rung order: spec says held content persists → move the clears off the bracket end, now (ruling 6).
- ECS-native first (exception (a), #939 text): the clear guards World change, not bracket end; per-table judgment →
  per-table census (§4), clears at World change only.
- Core/compat consistency: no compat surface involved; `StaticRange.isValid()` is a VM-defined exposure, not core
  (§4 u3b).
- Plugin-first: no extension point is added (neutral).
- ScriptSession boundary: no new mutation path; Range/NodeIterator boundary updates stay in the dispatcher (C4); the
  `Attr` detach follows the mutation, not the entry point that made it (I-dispatch, C2).
- Layering mandate: algorithms a child adds or moves (StaticRange *valid*, the `Attr` detach under (α)) are placed by
  the child's plan against the engine-independent crates (§5b), not written fresh in `vm/host/`; C3 adds no drag data
  store algorithm or state (UA drag → `#11-ua-drag-and-drop-processing-model`).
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
| I-hold × I-gc | Surviving rows are still pruned by key mark; a held object keeps its row, a collected one loses it in the same sweep. u4 adds no keepalive edge (`live_collection_states` values hold no `ObjectId`, `vm/mod.rs:2210-:2215`). The other kept tables do hold `ObjectId` values — `range_instances`, `node_iterator_instances`, `tree_walker_instances`, `selection_instance`, the `Touch` target, a `TouchList`'s items (`Vec<ObjectId>`, `vm/host/events_modern/mod.rs:289`, marked at `vm/gc/trace.rs:1024`), a `DataTransfer`'s `items_wrapper` (`data_transfer_states`, `trace.rs:968`), the 2D-context and `Attr` secondaries — and each child's plan states, per table, whether that value is a strong edge, weak, or pruned with its key (§5a). `selection_state` has no key object (one per document): it lives to `release_document_state`, not to a key mark. |
| I-hold × I-unbound | Rows survive while unbound, so every reader of a kept table that **resolves an entity or may allocate a wrapper** must gate on `host_if_bound()` itself, not on row presence; a read served from VM-side state alone returns the held value (I-unbound, Q2). Today row absence stands in for "unbound": the TreeWalker step methods read the row (`vm/host/tree_walker_proto.rs:318`), set the filter's active flag (`:328`) and then call `host().dom()` (`:347`) — the gate goes before the active-flag write, not merely before `dom()` — whose `assert!` (`vm/host_data/engine_feature/bind.rs:158`) would panic in release builds once the row survives; `vm/host/html_options_collection.rs:101` likewise; the TreeWalker `root` / `currentNode` getters return `create_element_wrapper(e)`, which asserts bound on a primary-cache miss (`vm/host/elements.rs:92-:128`). `with_collection` (`vm/host/dom_collection.rs:420-:433`) and the TreeWalker `currentNode` setter (`tree_walker_proto.rs:271`) already gate. C2 / C3 / C4 audit every reader of each kept table (§5). |
| I-hold × I-dispatch | A surviving Range / NodeIterator row, and a kept `Attr` secondary, must see World mutations made outside the VM's own entry points — between brackets, and inside a bracket by engine-independent code (§1 I-dispatch); today the dispatcher is installed per bracket (`vm/vm_api.rs:281`, `:325`; removed at `LC:37`) and `bind` replaces the registry (`vm/vm_api.rs:281`). Kept rows therefore need a dispatcher whose install spans the World's life, or a proof that no World mutation happens out of bracket (C4, Q4). |
| I-world × I-gc | GC may run while unbound or after a refused bind; prune is keyed by `ObjectId` only and never resolves entities, so it is World-agnostic (`gc/prune.rs:188`). |
| I-world × I-unbound | An unbound read never resolves entities (I-unbound), so it cannot alias; the World check sits at bind, the only place a World is introduced. |
| I-world × I-dispatch | A World change (with or without teardown, W2′) is refused, so the dispatcher is never re-paired against another World's registry rows. |
| I-gc × I-unbound | Unbound GC must not drop rows of reachable objects (prune is by key mark, not by bound state) — today's unbound-GC behaviour for observer bindings (`LC:271-:277`) is the precedent. |
| I-gc × I-dispatch | Pruning a Range row also unregisters it from the dispatcher-shared registry (`gc/prune.rs:413-:432`); with a spanning install, prune and dispatch share the registry across brackets (C4 states the lock order). |
| I-unbound × I-dispatch | While unbound no script runs, but non-script World mutations (if any — Q4) must still reach kept Range / NodeIterator rows and kept `Attr` secondaries (the `<form method=dialog>` close is one, §1). |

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
`teardown_document`, the same `Vm` can be bound to another World. Production never does that: the shell has 4
production `teardown_document()` calls (`crates/shell/elidex-shell/src/app/navigation.rs:322`,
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
2. No accept branch: a different World panics (release builds too; the precedent is `bind`'s own release `assert!`s
   on double bind and null pointers, `bind.rs:86-:96`); there is no scrub-and-continue. The panic is unreachable from
   page content (evidence below).
3. Held by structure, not comment: `elidex-ecs` exposes **no getter** for the token. It exposes an opaque
   `WorldBinding` (default = unset; no public constructor of a set value, no reset, no accessor) and one method,
   `EcsDom::claim_binding(&self, &mut WorldBinding)` (NEW), which sets an unset binding and panics on a set one that
   differs. The token value therefore never leaves `elidex-ecs`; `HostData` stores a `WorldBinding`, not a token. In
   `HostData::bind` the `claim_binding` call comes **before** the pointer writes (`bind.rs:111-:113`), so a refused
   bind leaves the `Vm` unbound, not half-bound. A trip-wire test pins `claim_binding` to exactly one non-test call
   site (`HostData::bind`). C1 decides the spelling.
4. Deleted by B1 when the `Vm` is bound to its agent's World by construction (B1 §8 line, L-1). Written as "an
   early check of B1's invariant", not "interim until B1".

The refusal and its doc comments are **[VM-defined]**: no spec defines Worlds or a bind. C1's docstrings on
`WorldBinding`, `claim_binding` and the StaticRange validity path say so and do not cite DOM §5.5 for the refusal
(§6).

**Reachability of the release panic (cond. 2–3), command evidence at `5c14d708`** (Rev 2.2 widens the replacement
grep to the deref form and replaces Rev 2.1's `[read]` line with commands). Page content cannot make a `Vm` bind a
second World, because every production bind passes the `EcsDom` owned by the same struct that owns the engine, that
`EcsDom` is never replaced in place, and navigation replaces the whole pipeline:

```
$ git grep -n -P 'pub dom: EcsDom|pub runtime: ElidexJsEngine' -- crates/shell/elidex-shell/src/lib.rs
crates/shell/elidex-shell/src/lib.rs:207:    pub dom: EcsDom,
crates/shell/elidex-shell/src/lib.rs:213:    pub runtime: ElidexJsEngine,
$ git grep -c -P 'ScriptContext::new\(&mut self\.session, &mut self\.dom' -- crates/shell
crates/shell/elidex-shell/src/lib.rs:14
$ git grep -n -P '(\.pipeline|\*pipeline)\s*=(?!=)' -- crates     # control: field and deref forms both hit
crates/shell/elidex-shell/src/app/events.rs:113:            // `teardown_document()` and then `interactive.pipeline = new_pipeline`,
crates/shell/elidex-shell/src/app/navigation.rs:344:                interactive.pipeline = new_pipeline;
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

**User gate on C1.** The reading in 1–4 is ruling `rulings/2026-12-13-world-token-vs-world-id-retraction.md` r1, which
carries a **user gate** (overturn suspicion of CLAUDE.md exception (a) "world_id discriminator は撤回済", user-approved
text, PM 1720) and a **second opinion** (`second-opinion/2026-12-13-world-token-vs-world-id-retraction.md@r1`, answer
pending). **C1 does not take effect — no C1 implementation, no C1 plan-review — until the user approves that gate.**
C2–C4 keep rows across brackets only because C1 holds I-world; if the user does not approve, the umbrella goes back to
the architect (no other mechanism in §3 is admissible for entity-holding rows). The object of the user question is
the reset-free form (value written once, never leaves `elidex-ecs`) — architect note 4 on `1de8aa42`.

Token shape (C1 decides the spelling): minted from a process-wide atomic counter in `EcsDom::new`
(`crates/core/elidex-ecs/src/dom/mod.rs:189`); `EcsDom` is not `Clone` (`:77`), so two Worlds cannot share a token.

## §3a. Contract with PR-0 (`#11-webcrypto-ops-not-in-parallel`, X35)

PR-0 = `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md` (PR-0a guard
`#11-teardown-document-bind-without-unbind-guard`, PR-0b the 17 `ObjectId` stores
`#11-wasm-objects-lose-storage-across-bind-brackets`). The two programs solve one problem in two places; this section
fixes who owns what. **[principle: One issue, one way]**

- **K1 — one clear site at document release: PR-0a's `Vm::release_document_state` (NEW, PR-0a)** (PR-0 D6, `:526-:541`; not in
  `crates` at `2a94dfc0` — `git grep -n release_document_state -- crates` = 0, control: the same expression hits the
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
  §1.2 N4 gain the C1 refusal. All conditional on the user gate above.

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
| u1 | mutation dispatcher; transient MO registrations — `LC:37`, `:48` | hook on `EcsDom`; registrations on entities | no (registration; transient entries are delivery-cycle-ephemeral, `LC:38-:47`) | yes | none for held objects | out; dispatcher lifetime is C4's question (I-dispatch) |
| u2a | `live_range_registry`, `range_instances` — `LC:49`, `:55`; `bind` re-pairs a fresh registry (`vm/vm_api.rs:281`) | `RangeId` → `Range` (boundary `Entity`s); `RangeId` → `ObjectId` | yes (Range boundary points) | yes | `startContainer === body, endOffset, collapsed` = `true,1,false` → **throws** `InvalidStateError` "the Range has been detached"; `setStart` in a third bracket throws the same **[measured]** | **in → C4** (X13 boundary; RC-1a face, §5 C4) |
| u2b | `node_iterator_states_shared`, `node_iterator_instances` — `LC:50-:53`, `:57` | `u64` → `NodeIteratorState`; `u64` → `ObjectId` | yes (root, reference, pointerBeforeReference) | yes | `referenceNode,pointerBefore,root` = `BODY,false,true` → **throws** TypeError "the iterator has been detached"; `nextNode()` throws the same **[measured]** | **in → C4** |
| u2c | `tree_walker_states`, `tree_walker_instances` — `LC:54`, `:56` | `u64` → `TreeWalkerState`; `u64` → `ObjectId` | yes (root, currentNode) | yes | `currentNode,root` = `I,true` → **throws** TypeError "the walker has been detached"; `parentNode()` throws the same **[measured]**. The step methods use the row's absence as the unbound gate (§2) | **in → C2** (no pre-remove steps, DOM §6.2; field doc `vm/host_data/mod.rs:383-:389`) |
| u2d | `selection_state`, `selection_instance`, `selectionchange_pending` — `LC:62-:64` | `Option<SelectionState>` (holds `RangeId`s); `Option<ObjectId>`; flag | yes (the document's unique selection) | via u2a | `rangeCount` `1` → `0`; `getSelection() === s` → `false`; held `s.rangeCount` → `0` **[measured]** | **in → C4** |
| u3a | host pointers, global `entity_bits` — `LC:71`, `:100` | raw pointers | no (restored at bind) | — | none | out (the bracket itself) |
| u3b | `bind_epoch` bump — `bind.rs:126` | `u32` compared by StaticRange | yes (StaticRange "valid", exposed as VM-defined `isValid()`, `vm/host/static_range_proto.rs:88-:89`) | — | `isValid()` `true` → `false` (`startContainer` identity kept) **[measured]** | **in → C1**: replaced by the W2′ check; `bind_epoch` deleted |
| u4 | `live_collection_states` — `LC:111` | `ObjectId` → `LiveCollection` (`Entity`, `Vec<Entity>`) | yes (static NodeList, live NodeList / HTMLCollection) | yes | `querySelectorAll`, `children`, `childNodes`, `getElementsByTagName`, `table.rows`, `select.options` lengths `2,2,2,2,1,1` → `0,0,0,0,0,0`; `qsa.item(0)` → `null` **[measured]** (static NodeList also L1). Unbound read of a held `select.options` today: `0,null` **[measured]** — only because the row is gone; `html_options_collection.rs:101` has no bound gate of its own, so C2 must add one when the row survives | **in → C2** |
| u5 | `wrapper_store` secondaries — `LC:149-:156` | `WrapperKey` → `ObjectId` | **by property** (below) | yes | element wrapper: identity and content kept (`el === body.firstChild` true; primary kind). `classList`, `validity`: content kept, identity lost (`cl === el.classList` false, `v === inp.validity` false); `dataset` / `style` getters: content kept **[measured]**. **Canvas 2D context: content lost** — held `g.fillStyle` and `g.fillRect()` throw TypeError "Illegal invocation" in bracket 2 (the receiver must match the current `Canvas2dContext` registration, `vm/wrapper_intern.rs:94-:99`, check at `vm/host/canvas/mod.rs:236-:243`) **[measured]**; `OffscreenCanvas2dContext` has the same receiver rule **[read]**. **`Attr`: getter content kept [measured], but the registration backs two algorithms** — the freeze of a JS-held `Attr` at removal finds the wrapper through the secondary (`vm/host/element_attrs.rs:212-:243`), and `setAttributeNode` / `setNamedItem` decide "oldAttr is attr" by the secondary's identity (`element_attrs.rs:595-:601`, `vm/host/named_node_map.rs:386`); with the row dropped, a held `Attr` removed in a later bracket is not frozen and re-setting it emits a record **[read]**. Keeping the row is not enough: removals made by engine-independent code never freeze it, in a bracket or out of one (§1 I-dispatch) **[read]** | the line is a property, not a list of kinds (architect note 1): a secondary whose **registration is read by an algorithm that decides a held object's content or behaviour** (receiver validity, detach freeze, oldAttr identity) is kept → **C2** (2D context kinds, `Attr`; C2's plan runs every `WrapperKind` secondary through the property; `Attr` also comes under I-dispatch, §5 C2). Identity-only secondaries (re-get returns the same wrapper) → `#11-cross-batch-wrapper-identity` |
| u6a | `touch_states`, `touch_list_states` — `LC:170-:171` | `ObjectId` → `TouchState` (target `ObjectId`); `ObjectId` → `TouchListState` | yes (Touch attributes, TouchList items) | yes (target wraps an entity) | `identifier,clientX,target===body,list.length` = `7,3,true,1` → `0,0,false,0`; read while unbound → `0,0,0` **[measured]** (after C3: held values, also while unbound for VM-only fields — `identifier`, `clientX`, `target` (an `ObjectId`, no DOM lookup) — Q2) | **in → C3** |
| u6b | `data_transfer_states` — `LC:169` | `ObjectId` → `DataTransferState` (`drag_image_entity`) | yes (drag data store) | yes | script-constructed `DataTransfer`: `getData,types.length,items.length,dropEffect` = `x,1,1,copy` → `'',0,0,none` **[measured]**; no UA drag exists to measure — elidex has no UA drag-and-drop producer (`git grep -n -w -P 'dragstart|dragend|dragover' -- crates ':!*test*'` = 0 lines; control: the same expression without the test exclusion hits `vm/tests/tests_events_modern.rs:224`, `:882`) **[read]** | **in → C3, script-constructed store only**: a script-constructed `DataTransfer` owns its store in read/write mode (HTML §6.11.3 `DataTransfer()` step 2) and keeps it. **Out → `#11-ua-drag-and-drop-processing-model`** (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10): a UA drag's store, its modes and the association break of *fire a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer today; that slot receives them |
| u7 | IDB transaction abort + 7 state maps — `LC:183-:196` | `ObjectId` → state | yes | no | — | out → PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`, `...pr0...md:347`) |
| u8 | `cache_handle_states` — `LC:203` | `ObjectId` → names | yes | no | — | out → PR-0b (`...pr0...md:348`) |
| u9 | SW worker-side dispatch state — `LC:208-:212` | event / client snapshots | per-dispatch transient | no | — | out → PR-0 u9 (`...pr0...md:349`) |
| u10a | MO pending records — `LC:298` | per-observer record queue (`Entity`s) | yes (`takeRecords()`) | yes | at the end of an eval bracket whose last statement mutates, and of a `dispatch_event` bracket whose listener mutates: `has_pending_records()` = `false` before unbind; next bracket `takeRecords().length` = 0 with the callback having run **[measured]** — the bracket's own checkpoint drains it | **out**, with a pin (C3 adds the two cases as tests that assert empty at bracket end) |
| u10b | IO explicit root — `LC:299` (`crates/api/elidex-api-observers/src/intersection/mod.rs:248`) | `RegisteredObserver.init.root: Option<Entity>` | yes (IO §2.2 `root`; elidex installs no `root` getter — `vm/host/intersection_observer.rs` has none) | yes | after `new IntersectionObserver(cb, {root: body})`: root absent in the next bracket and after unbind **[measured]**; root present inside bracket 1 not measured (cargo stopped; measured in the PM 1835 Q8 slot, received by C3's plan) — the code sets it at construction **[read]** | **in → C3** |
| u10c | CE reaction queue — `LC:325` | transient queue | no | yes | queue length 0 at the end of an eval bracket that upgraded and connected custom elements (reactions ran: `connectedCallback` count 2) **[measured]** | out (transient; C3 pins empty at bracket end) |
| u11 | slot-change signals, notify-MO microtask + flag — `LC:347-:354` | transient queue | no | yes | `pending_slot_change_signals` 0, notify flag false, microtask queue 0 at the end of the same bracket **[measured]** | out (transient; C3 pins empty at bracket end) |
| u12 | Storage instance cache `LC:357`; `session_storage` / `fallback_local_storage` `LC:458-:459` | origin / session data | yes (sessionStorage) | no | sessionStorage emptied per bracket | out → `#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`) |
| u13 | `crypto` singleton slot — `LC:364` | payload-free | no | no | none | out (taxonomy class 1, `LC:411-:427`) |
| u14 | wasm 7 — `LC:483-:489` | `ObjectId` → payload | yes | no | — | out → PR-0b (`...pr0...md:354`) |
| u15 | `CryptoKey` 2 — `LC:498-:499` | `ObjectId` → key | yes | no | — | out → PR-0b (`...pr0...md:355`) |

**Why u5 is cut by property (architect note 1).** `Vm::unbind`'s retain drops entity-keyed secondaries so that a
rebind to another World does not return a stale wrapper (`LC:147-:156` comment). Once C1 refuses a World swap, that
reason is gone for **every** secondary, not only the 2D context kinds. So no list of kinds can carry the keep / drop
line; the line is the property above, and its precedent is the same retain, which already keeps `ServiceWorkerRegistration`
/ `ServiceWorker` because they are document-lifetime state (`reg === getRegistration()` must hold across a per-turn
unbind; released at `teardown_document`, `LC:127-:138`). What still drops (identity-only kinds) drops because
identity is `#11-cross-batch-wrapper-identity`'s question, whose "structural repair is B1" placement is re-evaluated
after C1 lands (§7 L-7).

In scope: u2a–u2d, u3b, u4, u6a, u6b, u10b, and the u5 secondaries that meet the property (2D context kinds, `Attr`;
C2's plan settles the full list). u6b covers the script-constructed store only (UA drag → `#11-ua-drag-and-drop-processing-model`).
Out: u10a, u10c, u11 (measured empty at bracket end; pinned by C3).

**Same-document pins** — existing tests on one `dom` that encode today's per-bracket loss **[read]**. This list is
the ones the round-2 plan-review and Rev 2.2 found; it is **not** a full enumeration — each child's per-PR plan
enumerates the same-document pins of its own tables (§5a) and routes each one (flip / stays / delete):

| Test | Asserts today | Child | After the child |
|---|---|---|---|
| `vm/tests/tests_selection.rs:867` `add_range_unregistered_range_after_rebind_throws_invalid_state` | a Range kept across `unbind` is detached after rebind | C4 | flips (C4 rewrites it to the kept-Range case) |
| `vm/tests/tests_events_modern_touch.rs:362` `touch_post_unbind_reads_inert_defaults` | while unbound, a held `Touch` reads `0` / `target === null` | C3 | flips: VM-only reads return the held value while unbound (Q2) |
| `vm/tests/tests_events_modern.rs:757` `data_transfer_post_unbind_reads_inert_defaults` | while unbound, a script-constructed store reads empty (`dropEffect` / `effectAllowed` `none`, 0 types, 0 items, `getData` `''`) | C3 | flips: the store is held (u6b) |
| `vm/tests/tests_events_modern.rs:804` `data_transfer_post_unbind_set_data_reinserts_state` | `setData` while unbound, then `getData`, round-trips | C3 | stays green (no longer through the lazy re-insert; C3's plan re-words its comment) |
| `vm/tests/tests_events_modern.rs:831` `data_transfer_post_unbind_set_drag_image_tolerates_missing_host` | `setDragImage(el)` while unbound throws TypeError | C3 | stays (element argument = DOM lookup → safe default, I-unbound) |
| `vm/tests/tests_named_node_map.rs:788` `attr_wrapper_cache_cleared_on_unbind` | `Attr`, `ClassList`, `Dataset` secondaries count 0 after `unbind` | C2 | the `Attr` assertion flips (kept); `ClassList` / `Dataset` stay 0 (identity-only, u5) |

Tests that bind a
**second** `EcsDom` and panic under W2′ **[read]**: `vm/tests/tests_shadow_dom/events.rs:388` (`next_dom`, `:410`, after a
plain `unbind`); `vm/tests/tests_worker_parent.rs:246` (`empty_dom`) and `:261` (`replacement`), both after
`with_retained_closed_worker` unbinds. C1 migrates them by the classes in §5a; the full list is Step 0 (c).

**(b) out-of-bracket World mutation (input to C4)**: `session.flush(&mut dom)` applies buffered mutations outside any
bracket (`crates/shell/elidex-shell/src/lib.rs:619`, `:625`; `pipeline.rs:155`), with no dispatcher installed **[read]**.
VM-native `innerHTML` does not use that buffer: applied inside the bracket (`firstChild` = `I`, 2 children), and the
following unbracketed `session.flush` returned 0 records **[measured]**. Producers that do buffer
(`elidex-dom-api` `element/markup.rs:56`, `:117` call `record_mutation`) were not traced to a production caller **[read]**.
So the "no out-of-bracket World mutation" proof is not available from the code shape; C4 takes the dispatcher-lifetime
route (architect note 3).

## §5. Children (terminal slices)

Order — the edge set of `dependency-order.md` v57, not a chain: **PR-0a → C1 (user gate) → {C2, C3}; {C1, RC-1a} →
C4**; Step 0's rest (one cargo slot) feeds C1's and C3's plans. RC-1a does not wait for C2 / C3, and C2 / C3 do not wait
for RC-1a. C2's out-of-bracket `Attr` case may add C4 → C2 or a shared slice (§5 C2). Each child's first commit
is a red test on the production path (two `PipelineResult` brackets on one pipeline — `eval_script` then
`eval_script`, and `eval_script` then `dispatch_event` / `drain_timers`, `crates/shell/elidex-shell/src/lib.rs:323`,
`:309`, `:348`), then the fix in the same PR. Each child has its own per-PR plan memo, plan-reviewed before its
implementation (§5a). Every clear a child moves goes into PR-0a's `release_document_state` (§3a K1). Every child that
keeps a table makes **every reader of it that resolves an entity or may allocate a wrapper gate on `host_if_bound()`,
not on row presence**; readers served from VM-side state alone return the held value while unbound (§1 I-unbound, Q2;
§2 I-hold × I-unbound). Its red tests include the unbound read. Each child's per-PR plan also enumerates the
same-document pins of its tables (§4 list, not exhaustive) and routes each.

- **Step 0 (no PR).** Done in Rev 2 except (c) the list of VM tests that bind a second `EcsDom`, split into "without
  teardown" and "after teardown" (both panic under W2′), and the u10b in-bracket root. Both are measured in one cargo
  slot later (PM 1835 Q8: the instrumented full `elidex-js` suite + the probe). (c) goes to C1's plan; the u10b cell
  goes to C3's plan. No Rev 3 (architect note 3; R-1: "移す test の数は設計の制約にしない").
- **C1 — World binding + bind-time refusal (W2′); delete `bind_epoch`.** **Gated on the user (§3).** Tables: u3b.
  Adds the opaque `WorldBinding` + `EcsDom::claim_binding` (NEW) in `elidex-ecs` (no token getter), a `WorldBinding` field in
  `HostData`, the call in `HostData::bind` **before the pointer writes** (`bind.rs:111-:113`); **no reset anywhere**.
  StaticRange validity uses the bound-World invariant plus the four DOM §5.5 conditions; the `dom.contains` liveness
  test it keeps (`static_range_proto.rs:365`) is **[VM-defined]**, and so are the doc comments C1 writes on the
  refusal (§3). Red tests: `StaticRange` validity across two shell brackets (today `true` → `false`, §4 u3b);
  `#[should_panic]` VM tests for a different World without teardown **and** after `teardown_document`; a refused bind
  leaves `is_bound()` false; a trip-wire test that `claim_binding` has one non-test caller. Migrates the Step 0 (c)
  tests (§5a classes). Deps: PR-0a lands first (PM Q3), user approval. Shared surface: the Validity facet of
  `#11-range-interface-prototype-chain` (Owner L3, PM 1323 — `isValid` tests liveness and root equality only, retained
  finding 4) edits the same function; C1's plan states the split with L3. **Acceptance**: `git grep -n -w bind_epoch --
  crates` = 0 — the sites are `bind.rs:3`, `:126`, `:133-:134`; `vm/host_data/mod.rs:107`, `:582`;
  `vm/host/static_range_proto.rs:131`, `:149`, `:171`, `:236`, `:242`, `:359`; and the comments that explain the
  per-document identity by contrast with `bind_epoch` — `vm/host/media_query.rs:125-:127`, `:422-:423`,
  `vm/mod.rs:1317`, `vm/object_kind.rs:353`, `:1078-:1083` (the StaticRange field itself),
  `vm/tests/tests_match_media.rs:785-:827` — which C1 rewrites without the name, keeping their point (the document
  `Entity` is the per-document identity); no reset of the binding exists. **`#11-wrapper-cache-cross-dom-discriminator`
  comment sites (PM's Q9 answer)**: C1 removes that slot's premise (a `Vm` rebound to another `EcsDom`), so C1's per-PR
  plan names, for each of these 12 sites (`git grep -n -w … -- crates | wc -l` = 14 with C3's 2, verified 2026-12-13), whether the comment is rewritten (pointing at C1's refusal) or kept, and why —
  `vm/gc/collect.rs:456`; `vm/host/media_query.rs:135`; `vm/host/screen.rs:61`; `vm/host/visual_viewport.rs:80`,
  `:227`; `vm/host/window.rs:707`; `vm/host_data/mod.rs:90`; `LC:377`, `:391`; `vm/mod.rs:729`, `:753`;
  `vm/tests/tests_visual_viewport.rs:453`. The other 2 of the 14 belong to C3 (§5 C3; list:
  `git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates` at `5c14d708`).
- **C2 — collections, TreeWalker, the u5 secondaries that back content.** Tables: u4, u2c, and the u5 secondaries the
  property of §4 keeps (2D context kinds and `Attr` at least) — clears move from `Vm::unbind` to
  `release_document_state`. The keep / drop line is written by property, with the SW kinds of the same retain as
  precedent (architect note 1); C2's plan runs every `WrapperKind` secondary through it. **2D context: C2's plan lays
  out both mechanisms and chooses** (architect note 2; evidence `vm/host/canvas/mod.rs:18-:22`, `:236-:243`): (i) keep
  the registration across brackets (identity is fixed too), or (ii) decouple the receiver check from the registration
  (check the `HostObject`'s entity and the `Canvas2dContext` component only; identity stays with
  `#11-cross-batch-wrapper-identity`). This umbrella does not choose, but the spec rung constrains the choice: HTML
  §4.12.5 `getContext('2d')` ends "Return this's rendering context", the same object on every call, so (ii) satisfies
  it only if wrapper identity for the 2D context kinds is in C2's scope — otherwise a `getContext('2d')` in the next
  bracket returns a new wrapper and the step fails (§6 row). Reader gating: the TreeWalker step methods
  `parentNode` / `firstChild` / `lastChild` / `previousSibling` / `nextSibling` / `previousNode` / `nextNode`
  (`vm/host/tree_walker_proto.rs:382-:440`, through `run_walker_step` `:300-:375`) gate on `host_if_bound()` before
  the filter's active-flag write (`:328`), not merely before `host().dom()` (`:347`), so an unbound call leaves no flag
  set; the getters (`:186-:256`) are classified by "resolves an entity or may allocate a wrapper": `root` and
  `currentNode` return `create_element_wrapper(e)`, which asserts bound on a primary-cache miss
  (`vm/host/elements.rs:92-:128`) → gate, safe default while unbound; `whatToShow` / `filter` are VM-side values →
  held value (Q2); `vm/host/html_options_collection.rs:101` gets its own bound gate. **`Attr` under I-dispatch**
  (§1): keeping the `Attr` secondary is not enough, because removals made by engine-independent code never freeze a
  held `Attr` — in a bracket (`HTMLDialogElement.close()`, `vm/host/html_dialog_proto.rs:337` →
  `crates/dom/elidex-dom-api/src/dialog.rs:84`; the `<select>` setters, `crates/dom/elidex-form/src/select/mod.rs:144`,
  `:162`) and out of any bracket (the `<form method=dialog>` close, `crates/shell/elidex-shell/src/content/form_input.rs:176`
  → `dialog.rs:84`). C2's plan chooses the mechanism and names both: **(α) mutation-driven detach** — the freeze
  becomes a consumer of the attribute-removal mutation, so it runs whoever removes the attribute; **(β) per-site
  freeze** — each removal entry point calls the freeze. The ECS-native lens favours (α) (the state follows the World
  mutation, as Range / NodeIterator do; (β) needs every future removal site to remember the call)
  **[principle: ECS-native first; One issue, one way]**. Under (α), the out-of-bracket case needs a dispatcher that is
  installed out of bracket — C4's install span (§5 C4); so either C2's plan scopes the out-of-bracket `Attr` red test
  to land with C4 (edge C4 → C2 for that test only), or C2 and C4 agree a shared slice. C2's plan states which. Red tests: L1's A/B scripts on `eval_script` × 2; the six collection kinds of §4 u4; a TreeWalker across
  `eval_script` → `dispatch_event`; a held 2D context; **`Attr` removal followed by re-set across brackets** (bracket
  1 holds `a = el.getAttributeNode('x')`; bracket 2 `removeAttribute('x')` then `setAttribute('x', 'n')` — `a.value`
  stays the removal-time value; and `setAttributeNode(a)` on the current attribute in a later bracket emits no record);
  **`Attr` removal by engine-independent code** — a held `Attr` of a `<dialog>`'s `open` stays at its removal-time
  value after `dialog.close()` (in bracket) and after a `<form method=dialog>` submission closes it (out of bracket,
  `form_input.rs:176`); a held `Attr` of an `<option>`'s `selected` after the `select.value` / `selectedIndex` setters
  (`select/mod.rs:144`, `:162`);
  **the unbound case** — each kept table's readers called while unbound return the safe default without panicking
  (TreeWalker step methods, `select.options`). Keeps `collection_methods_after_unbind_return_safe_defaults` green.
  Deps: C1.
- **C3 — event-borne and observer state.** Tables: u6a, u6b, u10b. Touch attributes persist (Touch Events §3) and a
  TouchList's items persist (Touch Events §4); VM-only reads — including `Touch.target`, an `ObjectId` — return the
  held value while unbound (PM Q2). DataTransfer: **the script-constructed store only** — a script-constructed
  `DataTransfer` keeps its read/write store (HTML §6.11.3 `DataTransfer()` step 2). A UA drag's store, its modes and
  the association break of *fire a DND event* (HTML §6.11.4 steps 4, 14, 15) have no producer in elidex (§4 u6b) and go
  to `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10). C3 therefore adds no
  mode or association state and does not change `DataTransferState`'s shape — it moves the clear only — so the trigger
  of `#11-data-transfer-drag-data-store-layering` ("the next PR that adds an algorithm to the drag data store, or …
  changes the store's state shape"; ledger row; site `vm/host/events_modern/data_transfer/mod.rs:24-:29`) does not
  fire for C3; C3's plan confirms that against its diff, and if its diff does change the shape, the slot's move becomes
  C3's prereq and lands in the home the slot's plan decides. IO root: the IO §2.2 `root` attribute returns "the root
  provided to the IntersectionObserver constructor", and the *intersection root* / *implicit root* (§2.2) follow from
  it; §3.2.1 *initialize a new IntersectionObserver* does not set a root slot (a spec gap, not elidex's) — so the
  explicit root is kept from construction to the observer's collection (C3). C3 receives the Step 0 u10b in-bracket
  cell (§5a). Rewrites the comment above
  the scrub (`LC:280-:296`, which names `#11-wrapper-cache-cross-dom-discriminator` as the eventual subsumer and "interim
  form unchanged until B1") when it removes the `clear_root_entities` call, since u10a's `clear_pending_records` stays
  on `Vm::unbind`. That comment (`LC:292`) and `crates/api/elidex-api-observers/src/intersection/mod.rs:241` are the
  2 of the 14 `#11-wrapper-cache-cross-dom-discriminator` sites C3's per-PR plan names a handling for (PM's Q9 answer; the
  other 12 are C1's). Re-points the comment at `vm/host/events_modern/mod.rs:90-:91` (it cites the closed
  `#11-event-dispatch-extra`) to `#11-ua-drag-and-drop-processing-model` (§7 L-8). Adds the empty-at-bracket-end pins
  for u10a / u10c / u11 (§4). Deps: C1. Independent of C2 and of PR-0b (PM Q3).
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
  side (§7 L-6). (d) **Out-of-bracket MutationObserver records (PM 1843)**: an attribute removal made out of any
  bracket — the `<form method=dialog>` close, `form_input.rs:176` → `dialog.rs:84` — emits no MutationObserver record
  today, because no dispatcher is installed; the comment at `form_input.rs:172` says it does ("removes `open` via the
  chokepoint → MutationObserver"). This is a present-day defect and a face of C4's dispatcher span; C4's red tests
  include it, and C4's PR fixes that comment (§7 L-9). I-dispatch: the out-of-bracket proof is not available (§4 (b)), so C4's plan starts from
  "dispatcher lifetime = the span the `Vm` is bound to its World" (architect note 3) and decides how the unbracketed
  `session.flush` mutations reach kept rows, for every I-dispatch source of §1 (insert, remove, replace data, split,
  normalize) and for the out-of-bracket attribute removals of §1 that C2's `Attr` case may route through it. The
  dispatcher carries seven consumers (`vm/vm_api.rs:298-:300` comment); C4's plan names, as dispatcher
  surfaces it must keep: the RC slices it touches (X13), **#1015** (`#11-mutation-transient-registration-fidelity`,
  landed — the transient MutationObserver registrations of u1) and **X41** (`#11-normalize-mutation-records`,
  normalize's records ride the same dispatcher). Readers of u2a / u2b / u2d gate on `host_if_bound()`. Owner stays VM
  P4 (ruling 5).

**B1 hand-off**: B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`) deletes `WorldBinding` and its check once a
`Vm` is bound to its agent's World by construction (ruling 6, ruling 12-13 condition 4), and its §8 "`bind_epoch`
disposition" bullet (`:681`) is discharged by C1. Document-release clears of u2/u4/u6/u10b move to B1's grain rule
(component or per-VM side-store) with the rest of exception (a).

### §5a. Per-PR plan memos (one per child)

Each child C1–C4 writes its own per-PR plan memo before implementation and runs `/elidex-plan-review` on it
(CLAUDE.md Edge-dense work; terminal slices under this umbrella). What each memo must settle — the ✗ rows of §6 and
this umbrella's open items land here:

| Child | The per-PR plan memo must settle |
|---|---|
| C1 | Spelling of `WorldBinding` / `claim_binding` and their module (1000-line, §5b); the Step 0 (c) list with each test's class — **(S)** superseded: the test's property is "another World is refused / does not alias", now held by C1's `should_panic` tests → deleted, naming the test that holds it; **(R)** rewrite: the property is not about World change → rebuilt on a new `Vm`; **(F)** fold into a C1 `should_panic` test; **(W)** rewrite to the same World: the property is "a held wrapper whose entity is gone does not resolve" (a dead entity, not another World — e.g. `tests_shadow_dom/events.rs:388`, `tests_worker_parent.rs:246`'s detached-entity half) → rebuilt on one `dom` with a despawn (and, where the test is about index reuse, a recycle) so the property stays covered. `tests_shadow_dom/events.rs:388` and `tests_worker_parent.rs:246` / `:261` are classified here; where StaticRange's *valid* predicate lives (`vm/host/static_range_proto.rs` today vs `elidex_dom_api`'s range module — Layering mandate) and its split with the `#11-range-interface-prototype-chain` Validity facet (L3); the `bind_epoch` acceptance sites (§5 C1); the docstring rung (VM-defined); the handling of each of the 12 `#11-wrapper-cache-cross-dom-discriminator` comment sites listed in §5 C1 (PM's Q9 answer); C1's same-document pins. |
| C2 | The full `WrapperKind` secondary list against the u5 property, with the SW kinds as precedent; the 2D context mechanism, (i) vs (ii) (architect note 2), and under (ii) whether wrapper identity for the context kinds is in scope (§6 getContext row: the spec step "Return this's rendering context" holds under (ii) only if it is); the `Attr` I-dispatch mechanism, (α) mutation-driven detach vs (β) per-site freeze, and the C2 ↔ C4 edge if (α)'s out-of-bracket case needs C4's dispatcher span; the must-cover `Attr` removal sites — `vm/host/element_attrs.rs:212-:243` (today's freeze), `vm/host/html_dialog_proto.rs:337`, `crates/dom/elidex-form/src/select/mod.rs:144`, `:162` (in bracket), `crates/shell/elidex-shell/src/content/form_input.rs:176` → `crates/dom/elidex-dom-api/src/dialog.rs:84` (out of bracket) — and any other engine-independent `remove_attribute` caller its sweep finds; the reader-by-reader gate audit (TreeWalker incl. the active-flag write at `tree_walker_proto.rs:328`, options, `with_collection`, `Attr` freeze / oldAttr) and the classification of each TreeWalker getter (entity / wrapper allocation → gate; VM-side value → held); I-gc per kept table (`tree_walker_instances`, the kept secondaries: strong / weak / pruned); C2's same-document pins (at least `tests_named_node_map.rs:788`). |
| C3 | Confirmation against its diff that C3 adds no drag data store mode / association state and does not change `DataTransferState`'s shape (so `#11-data-transfer-drag-data-store-layering`'s trigger does not fire; if it does, the slot's move is C3's prereq); the reader gate audit of u6a / u6b with each reader's Q2 class — VM-only (`Touch` attributes incl. `target`, `TouchList` items, `getData` / `types` / `items` / `dropEffect`) → held value while unbound; DOM lookup (`setDragImage`'s element argument → `drag_image_entity`) → safe default; the u10b in-bracket cell from the PM 1835 Q8 slot; I-gc for the `Touch` target `ObjectId`, a `TouchList`'s items (`vm/host/events_modern/mod.rs:289`, `vm/gc/trace.rs:1024`) and a `DataTransfer`'s `items_wrapper` (`trace.rs:968`); the `LC:280-:296` comment rewrite and the 2 `#11-wrapper-cache-cross-dom-discriminator` sites of §5 C3 (PM's Q9 answer); the `events_modern/mod.rs:90-:91` re-point (§7 L-8); C3's same-document pins (at least `tests_events_modern_touch.rs:362`, `tests_events_modern.rs:757`, `:804`, `:831`). |
| C4 | The boundary-point and pre-remove enumerations (§6 ✗ rows, all I-dispatch sources); the dispatcher's install span and lock order with prune (§2); how the unbracketed `session.flush` mutations and other out-of-bracket World mutations (the `<form method=dialog>` close) reach kept rows and MutationObservers (§5 C4 (d)); the dispatcher surfaces it keeps — the RC slices it touches (X13), #1015, X41 — each with how it behaves under the spanning install; how a `LiveRangeRef` is obtained after RC-1a; the RC-1a faces of §5 C4 (U rewritten, the ignored test un-ignored, program `:695-:697` / `:967` at `88507838` = `:737-:739` / `:1010` at `c44ba7a9` restated); the reader gate audit of u2a / u2b / u2d; I-gc for `range_instances` / `node_iterator_instances` / `selection_instance`; Selection's "document with a browsing context" condition (§6); C4's same-document pins (at least `tests_selection.rs:867`). |

### §5b. Layering and 1000-line tables (per child)

Layering (CLAUDE.md Layering mandate — `vm/host/` = prototype install, brand check, marshalling):

| Child | Stays in `vm/host/` / VM (engine-bound) | Algorithm home (engine-independent) |
|---|---|---|
| C1 | the bind-time call, `HostData` field, StaticRange brand check | `WorldBinding` / `claim_binding` in `elidex-ecs`; StaticRange *valid* — C1's plan places it (§5a) |
| C2 | table lifetime (`LC`, `release_document_state`), reader gates, wrapper_store retain | collection walkers and TreeWalker steps already in `elidex-dom-api` (unchanged); 2D context state is the `Canvas2dContext` component (`crates/web/elidex-web-canvas/src/context.rs:177`; `elidex-api-canvas` has the plumbing only); the `Attr` detach under (α) is a consumer of the attribute-removal mutation — C2's plan places it (the removal itself stays `EcsDom::remove_attribute`) |
| C3 | Touch / TouchList / DataTransfer state lifetime; IO registration call | none added: the drag data store algorithms stay where `#11-data-transfer-drag-data-store-layering`'s plan decides (C3 changes no store shape, §5 C3); UA drag modes / association → `#11-ua-drag-and-drop-processing-model`; IO registry in `elidex-api-observers` |
| C4 | registry / dispatcher install span, reader gates | Range / NodeIterator boundary updates in the dispatcher consumers (`elidex-dom-api`), RC-1a's `LiveRangeRef` |

1000-line debt (CLAUDE.md touch-time split; line counts at `1de8aa42`, rows added in Rev 2.2 at `5c14d708`):

| Child | Files it touches over / near 1000 lines | Disposition |
|---|---|---|
| C1 | `vm/mod.rs` 2758 (comment `:1317` only) | precedent: no real cohesion seam judged; receiver `#11-vm-inner-substruct-decomposition` (ledger, PM 517) — no prereq split |
| C1 | `vm/object_kind.rs` 1602 (`:353` comment, `:1078-:1083` field) | flat case table (`ObjectKind` enum `:114-:1537`) — exempt per CLAUDE.md |
| C1 | `vm/gc/collect.rs` 1442 (comment `:456` only, PM's Q9 answer) | comment-only touch; no seam judgment needed for a comment rewrite — the next PR that changes code in it judges |
| C3, C4 | `vm/gc/collect.rs` 1442 (root wiring of the kept tables, `:1265-:1381`), `vm/gc/trace.rs` 1239 (`TouchList` `:1024`, `DataTransfer` `:968`, `selection_instance` `:1096`) | only if the child's I-gc decision (§5a) changes an edge's strength; then that child's plan judges the real cohesion seam (one `collect_garbage` body; a per-`ObjectKind` trace match, likely a flat case table) and, if one exists, splits first as a standalone prereq |
| C1 | `crates/core/elidex-ecs/src/dom/mod.rs` 949 | may cross 1000 with `WorldBinding`; C1's plan puts it in its own module under `dom/` so the file does not cross, or splits first as a standalone prereq |
| C2 | `vm/tests/tests_dom_collection.rs` 930, `vm/tests/tests_named_node_map.rs` 932, `vm/host/element_attrs.rs` 889, `vm/host/canvas/mod.rs` 826 | under; new red tests go to a new test file if a test file would cross |
| C3 | `vm/host/events_modern/data_transfer/mod.rs` 713, `touch.rs` 594, `LC` 654, `vm/tests/tests_events_modern.rs` 888 | under; new tests to a new file if `tests_events_modern.rs` would cross |
| C4 | `vm/tests/tests_selection.rs` 955, `vm/host/range_proto.rs` 906, `vm/vm_api.rs` 776; `vm/mod.rs` 2758 if dispatcher fields move | under, new tests to a new file if `tests_selection.rs` would cross. The dispatcher / registry fields live in `vm/host_data/mod.rs` (692; e.g. `live_range_registry` `:357`, `selection_state` `:413`), under — so `vm/mod.rs` is touched only if C4's plan moves them there, and then the C1 row's disposition applies (`#11-vm-inner-substruct-decomposition`, VM P4, Re-eval 2026-12-15) |

## §6. Spec coverage map

Numbers verified with `.claude/tools/webref` (`heading` / `dfn` / `body`): `heading dom 4.2.3` / `4.2.6` / `4.2.10` /
`4.2.10.1` / `4.3.1` / `4.4` / `4.10` / `4.11` / `5.5` / `5.6` / `6.1` / `6.2`; `dfn dom "static collection"` /
`"live collection"` (§4.2.10), `dfn dom valid` (for=StaticRange → §5.5), `dfn dom "live range pre-remove steps"` (§5.6),
`dfn dom "NodeIterator pre-remove steps"` (§6.1), `dfn dom "replace data"` (§4.10), `dfn dom "split a Text node"`
(§4.11), `dfn dom "normalize()"` (§4.4); `heading html 4.12.5` / `4.12.5.1.3` / `4.12.5.3` / `4.12.5.3.1` /
`2.6.4.3` / `6.11.2` / `6.11.3` / `6.11.4`, `dfn html "fire a DND event"` (§6.11.4; `body` steps 4, 14, 15),
`dfn html "DataTransfer()"` (§6.11.3; `body` step 2), `body html dom-canvas-getcontext` ("Return this's rendering
context"); `heading touch-events 3` / `4`; `heading intersection-observer 2.2` / `3.2.1`, `dfn intersection-observer
"implicit root"` (§2.2); `heading selection-api 2` / `4.1`, `body selection-api definition` ("Every document with a
browsing context has a unique selection"). L1's §4.2.6 / §4.2.10.1 re-verified. Rev 2.2 adds (looked up at
`5c14d708`): `dfn dom move` (§4.2.3; `body` steps 9–10), `heading dom 4.9` / `4.9.2`, `dfn dom "remove an attribute"` /
`"replace an attribute"` / `"handle attribute changes"` (§4.9; `body` remove step 3, handle step 1); `heading html
4.12.5.1.11`, `dfn html fillRect` (§4.12.5.1.11), `dfn html "output bitmap"` (§4.12.5.1.2); `dfn
intersection-observer root` (attribute → §2.2), `"intersection root"` (§2.2), `body intersection-observer
initialize-new-intersection-observer` (§3.2.1, no step sets a root).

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
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch, not spec) | bind of a different World | refused before any read (not a spec branch) | `HostData::bind` → `claim_binding` (C1) | ✓ | no |
| WHATWG DOM §5.5 Interface StaticRange (VM-defined branch) | `isValid()` while unbound | → `false` | `static_range_proto.rs:356-:357` (C1 keeps) | ✓ | no |
| WHATWG DOM §6.2 Interface TreeWalker | root / currentNode / step methods | walker held across brackets; unbound step / `root` / `currentNode` → safe default (**VM-defined** branch, not spec) | `tree_walker_states` + `host_if_bound` gate (C2) | ✓ | yes |
| WHATWG HTML §4.12.5 The canvas element | getContext('2d') → "Return this's rendering context" (the same object on every call) | held context used in a later bracket, and `getContext('2d')` called again in a later bracket | `Canvas2dContext` registration / receiver check (C2) | ✓ under (i); under (ii) only if wrapper identity for the 2D context kinds is in C2's scope — otherwise the next bracket's `getContext('2d')` returns a new wrapper and this step fails. The spec rung constrains C2's choice (§5a C2) | yes |
| WHATWG HTML §4.12.5.1.3 The canvas state | `fillStyle` and the rest of the drawing state on the held context | state read in a later bracket | `Canvas2dContext` component (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.1.11 Drawing rectangles to the bitmap | `fillRect()` on the held context (draws to the output bitmap, §4.12.5.1.2 — not canvas state) | drawn in a later bracket | `Canvas2dContext` receiver check (C2) | ✓ | yes |
| WHATWG HTML §4.12.5.3 The OffscreenCanvas interface; §4.12.5.3.1 The offscreen 2D rendering context | getContext('2d') on OffscreenCanvas | held offscreen context in a later bracket | `OffscreenCanvas2dContext` (C2) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | live range boundary points | Range held across brackets | `live_range_registry` (C4) | ✗ (C4's plan enumerates) | yes |
| WHATWG DOM §4.2.3 / §4.10 / §4.11 / §4.4; §5.6 | insert, remove (live range pre-remove steps), replace data, split a Text node, normalize | World mutation between brackets | dispatcher install span (C4) | ✗ (C4) | no |
| WHATWG DOM §4.2.3 Mutation algorithms | *move* (steps 9–10: live range / NodeIterator pre-remove steps) | — | not implemented (no `moveBefore`, `crates/core/elidex-ecs/src/dom/tree/mutation.rs:670`); not a source today | n/a | no |
| WHATWG DOM §4.9 Interface Element; §4.9.2 Interface Attr | *remove an attribute* (step 3: the attribute's element → null) / *replace an attribute*, whoever removes it | held `Attr` across brackets; removal by engine-independent code in bracket and out of bracket | `Attr` secondary + detach mechanism (C2, (α) or (β)) | ✗ (C2's plan enumerates the removal sites) | yes |
| WHATWG DOM §4.9 Interface Element (*handle attribute changes* step 1, queue a mutation record) | attribute removal out of any bracket (`<form method=dialog>` close) | no MutationObserver record today (present-day defect) | dispatcher install span (C4, §5 C4 (d)) | ✗ (C4) | yes |
| WHATWG DOM §6.1 Interface NodeIterator | reference / NodeIterator pre-remove steps | iterator held across brackets | `node_iterator_states_shared` (C4) | ✗ (C4) | yes |
| Selection API §2 Definition; §4.1 Extensions to Document interface | one selection per document **with a browsing context**; `getSelection()` | selection set in one bracket, read in the next | `selection_state` (C4) | ✗ (C4) | yes |
| Touch Events §3 Touch Interface | target / identifier attributes | Touch held across brackets; VM-only reads while unbound return the held value (**VM-defined** branch, PM Q2) | `touch_states` (C3) | ✓ | yes |
| Touch Events §4 TouchList Interface | length / item | TouchList held across brackets | `touch_list_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.3 The DataTransfer interface | `DataTransfer()` step 2 (read/write mode) | script-constructed store held across brackets | `data_transfer_states` (C3) | ✓ | yes |
| WHATWG HTML §6.11.4 The DragEvent interface (fire a DND event) | steps 4, 14, 15 (mode set / restored; association broken) | UA drag `DataTransfer` held past its dispatch | none — no UA drag producer exists (§4 u6b) | **deferred → `#11-ua-drag-and-drop-processing-model`** (PM 1843 Q10) | yes |
| Intersection Observer §2.2 The IntersectionObserver interface | `root` attribute = "the root provided to the IntersectionObserver constructor"; *intersection root* / *implicit root* follow from it (§3.2.1 *initialize* sets no root slot — a spec gap) | explicit root kept after bracket end | `clear_root_entities` call removed (C3) | ✓ | yes |
| WHATWG DOM §4.3.1 Interface MutationObserver | record queue / takeRecords | records queued at bracket end — out (u10a, measured empty) | `clear_pending_records` stays; empty-at-bracket-end pin (C3) | ✓ | no |

**Breadth**: K=5 (DOM, HTML, Selection API, Touch Events, Intersection Observer), M=28. Umbrella split already (§5);
each ✗ row is enumerated in the named child's plan (§5a).

## §7. Receivers and landing obligations

Deferrals, each with its receiver: u5 identity-only kinds → `#11-cross-batch-wrapper-identity`; u7 / u8 / u14 / u15 →
PR-0b (`#11-wasm-objects-lose-storage-across-bind-brackets`); u9 → PR-0 plan u9 (`...pr0...md:349`); u12 →
`#11-session-storage-cleared-per-turn` (`vm/host_data/mod.rs:314`); `isValid()` removal →
`#11-range-interface-prototype-chain` (`vm/host/static_range_proto.rs:89`); Range/NodeIterator/Selection → C4 (this
umbrella); Step 0 (c) → C1's plan, the u10b in-bracket root → C3's plan (both measured in the PM 1835 Q8 slot, §5);
`WorldBinding` deletion → B1 (§5); the UA drag store, its modes and the association break (HTML §6.11.4 steps 4,
14, 15) → `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31, PM 1843 Q10 — the won't-fix of
`#11-event-dispatch-extra` forwarded drag firing to D-14, which #189 did not pick up — memory `m4-12-platform-gap-roadmap.md:1242`; PM 1843 cited `:1240`, the row reads at `:1242` on 12-13).

Landing obligations (**listed, not made**; the PM / pmo applies, children make the repo-file ones in their PR):

- L-1 (C1's PR): B1 plan §8 `bind_epoch` bullet (`docs/plans/2026-06-agent-scoped-ecsdom-world.md:681`) → discharged
  by C1; add one line to B1's §8 list: "delete `WorldBinding` / `claim_binding` (the early check of §1.2's invariant)".
  Cross-reference the two B1 passages it rests on: §1.2 (`:91-:104`, "the live `Vm` never swaps its World") and `:462`
  (`bind_epoch` loses its cross-world role, not generalized into a `world_id`-style discriminator).
- L-2 (C2's PR): `docs/plans/2026-07-per-batch-unbind-document-lifetime-plan.md:340` (dispatcher / live-range /
  node-iterator / tree-walker / selection clears as a "strict per-bracket pair") and `:342` ("same-DOM-safe to keep
  clearing") — annotate both premises as superseded by this slot (ruling): whichever of C2 / C3 lands first makes
  both annotations, and the other checks them. C4's PR re-checks `:340` for its rows.
- L-3 (each child): `LC:411-:434` Wrapper-lifetime taxonomy class 3 text (it names touch caches as per-turn) and the
  unbind comments rewritten as the rows move. **The exact words "must be cleared on unbind" stay, on the
  `wrapper_store` retain comment (PM 1835 Q7; no CLAUDE.md edit)**: CLAUDE.md exception (a) points at them with
  `git grep -n 'must be cleared on unbind' -- crates/script/elidex-js`. Today they are at `LC:159` (touch /
  DataTransfer — C3 moves those rows) and `LC:175` (IDB / wasm — PR-0b rewrites it). The PR that would remove the last
  occurrence moves the phrase to the comment on the `wrapper_store` retain (`LC:147-:156`), the entity-keyed per-VM
  identity clear that stays on `Vm::unbind` until `#11-cross-batch-wrapper-identity` and is the clear exception (a) is
  about; acceptance: the grep above returns ≥ 1 line, on that comment. If the re-evaluation of L-7 later removes that
  retain, the PR that removes it must re-home the phrase on whatever entity-keyed per-VM clear remains, or — if none
  remains — raise the CLAUDE.md pointer to the PM (a user-approved text; not edited by a child).
- **One rule for L-4 / L-5's repo-file parts**: both land in **C1's PR** — L-5 is user-gated and describes C1's
  refusal, so it cannot precede C1, and L-4's PR-0 plan rows are in the same file. If PR-0b's PR has edited the same
  lines first, C1's PR rebases on it; PR-0b does not carry either. (Rev 2.1 routed them in opposite directions.)
- L-4 (PM for the ledger and `dependency-order.md` parts, applied by pmo; the PR-0 plan part in C1's PR): ledger row of
  `#11-unbind-clears-held-object-state` → this umbrella; the PR-0 plan's rows that route u2/u4/u5/u6/u10 to
  `#11-cross-batch-wrapper-identity` / B1 — `docs/plans/2026-12-webcrypto-pr0-document-lifetime-stores.md:131-:133`,
  `:358`, `:872`, `:903` — point here; `dependency-order.md` X24(ii) cell names the children and the edges PR-0a → C1,
  RC-1a → C4 (added by the architect at v57).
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
  repair is B1" placement (ledger facet, PM 運用 12-13, architect note 1 (b); `dependency-order.md` v57 X24(ii)) — with
  only same-World rebinds left, identity may be held under today's per-VM ownership; the outcome can remove the
  `wrapper_store` retain that L-3 anchors on. (b) `#11-wrapper-cache-cross-dom-discriminator`: C1 removes the
  cross-DOM premise on the batch path (X24 (i) already finds navigation builds a new VM); the slot's scope is
  re-read then — the facet is on the slot's ledger row (Q9, L-10). This umbrella re-decides neither.
- L-8 (C3's PR; PM 1843 Q10): re-point the comment at `vm/host/events_modern/mod.rs:90-:91` ("UA-fired drag/clipboard
  events populate this in spec order (deferred via `#11-event-dispatch-extra`)" — a closed, won't-fix slot, ledger
  `:957`) to `#11-ua-drag-and-drop-processing-model`.
- L-9 (C4's PR; PM 1843): fix the comment at `crates/shell/elidex-shell/src/content/form_input.rs:172`, which says
  the dialog close "removes `open` via the chokepoint → MutationObserver": out of any bracket no dispatcher is
  installed and no record is queued today (§5 C4 (d)). No slot (PM 1843); C4's red test covers the behaviour.
- L-10 (PM actions, applied by pmo; ledger, not repo files): (a) Q9 — add a "re-read at C1's landing" facet to
  `#11-wrapper-cache-cross-dom-discriminator`'s ledger row, naming the 14 comment sites (`git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates | wc -l` = 14, verified 2026-12-13) and their owners (12 → C1,
  2 → C3, §5); (b) Q10 — `#11-ua-drag-and-drop-processing-model` in the ledger as answered in PM 1843 (Gap, Owner L3,
  Re-eval 2027-01-31) if pmo has not registered it yet; (c) Q12 — `#11-unbind-clears-held-object-state`'s Re-eval-date
  2026-12-31 → 2027-01-31, trigger PR-0a landed and Q1 approved.

## §8. Open questions for the PM — and answers recorded

Answered (PM 1831; architect review of `bab122bc`; PM 1835; PM 1838; architect PASS on `1de8aa42`; the PM's Q9 answer; PM 1843):

- **Q1 (World mechanism)** → architect ruling 12-13: W2 family (refuse), not W1; the token is distinct from world_id
  under four conditions (§3). Rev 2 adds W2′ and recommends it (R-1); architect PASS on `1de8aa42`. **Open**: the
  ruling's user gate and second opinion; C1 does not take effect until the user approves (§3). The question to the
  user is about the reset-free form (architect note 4).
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
  plan-review (done, folded in Rev 2.1). Two items left for the Q8 slot.
- **Q6 (scope: 2D context secondaries)** → PM 1835: in scope, in C2. Architect note 1 widens the reading: C2 draws the
  keep / drop line by property, not by kinds (§4 u5); note 2: C2's plan chooses between keeping the registration and
  decoupling the receiver check (§5 C2).
- **Q7 (CLAUDE.md pointer)** → PM 1835: keep the exact words "must be cleared on unbind" on the `wrapper_store` retain
  comment; no CLAUDE.md edit (§7 L-3).
- **Q8 (cargo slot)** → PM 1835: one cargo slot later; Step 0 (c) and the u10b cell are measured then (§4, §5 Step 0).
- **Architect note 6 (release-build panic as fail-closed form)** → plan-review Axis 2: OK, precedent `bind.rs:86-:96`
  (release `assert!`s in `bind`); §6 numbers → Axis 4: all Rev 2 pairs correct, rows added in Rev 2.1.

- **Q9 (`#11-wrapper-cache-cross-dom-discriminator` after C1)** → PM: add the "re-read at C1's landing" facet to
  that slot's ledger row (pmo applies, §7 L-10 (a)); the owning child's per-PR plan names how each of the 14 comment
  sites is handled (`git grep -n -w 'wrapper-cache-cross-dom-discriminator' -- crates` = 14 lines at `5c14d708`, not
  the 5 the question named) — 12 in C1, 2 in C3 (§5 C1, C3; §5a).
- **Q10 (receiver of the UA drag-and-drop processing model)** → PM 1843: new slot
  `#11-ua-drag-and-drop-processing-model` (Gap, Owner L3, Re-eval 2027-01-31) receives HTML §6.11.4 *fire a DND
  event* (steps 4, 14, 15) and the UA drag store; C3's u6b covers the script-constructed `DataTransfer` only. C3's PR
  re-points `vm/host/events_modern/mod.rs:90-:91` (§7 L-8). Written into §4 u6b, §5 C3, §5b, §6, §7.
- **Q11 (owner of the RC program lines)** → PM 1843: L3 fixes the RC program's `:695-:697` / `:967` (at `88507838`)
  in RC-1a's plan PR, together with RC-1a's `:334`; the PM tells L3 (§7 L-6).
- **Q12 (umbrella Re-eval 2026-12-31 vs PR-0a's 2027-01-15)** → PM 1843: the Re-eval-date moves to 2027-01-31, trigger
  PR-0a landed and Q1 approved (header; §7 L-10 (c)).
- **Dialog-close MutationObserver record (R2 Axis 2 side note)** → PM 1843: no slot; a C4 face (§5 C4 (d)); C4's PR
  fixes the comment at `form_input.rs:172` (§7 L-9).

New for the PM: none in Rev 2.2.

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
