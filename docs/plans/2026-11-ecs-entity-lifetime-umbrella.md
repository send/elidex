# ECS entity lifetime: an entity's lifetime ends with what it owns — program umbrella

Status: **umbrella**. `/elidex-plan-review` runs on this umbrella and on each per-PR plan before its code
(CLAUDE.md, *Edge-dense work*; §2 has more than 3 intersecting axes). Owner: L3. Every code anchor (path, symbol,
line, count) is at **`5859c86b2`**.

Per-PR plans: PR (is), landed (#820),
[2026-11-ecs-entity-lifetime-pr-is-strict-builder-borrow.md](2026-11-ecs-entity-lifetime-pr-is-strict-builder-borrow.md);
PR (ig), [2026-11-ecs-entity-lifetime-pr-ig-dispatcher-take-guard.md](2026-11-ecs-entity-lifetime-pr-ig-dispatcher-take-guard.md).
The plans of PR (io) and PR (ii) are future work: each is written after the tree-model program's last slice, `ts`
(§5).

**History.** An earlier draft of this umbrella was written against `cee74989`, as the replacement of a single-PR
memo on the shadow root's lifetime. Since then PR (is) landed, and #850 and #872 changed the teardown code: part
of what that draft planned is on `main` (§0.1). This text states the program as it stands.

**Name.** "ECS entity lifetime", not "shadow-root lifetime": the rule (§1) is about owner→owned links, and there
are three of them.

**Rulings.** PM 677 (scope); PM 680 (wrappers are cited by slot id only); PM 684 (reclamation waits for
the reaction drain); PM 686 (a program; the Drop guard; the template's contents in scope); PM 694 (the direction
of ii's Q-2 and Q-3, §6); PM 696 (the inert template document is the third owned link;
`#11-domparser-document-lifetime` is a PR after the program); PM 698 (one guard form for all four take windows);
PM 708 (the unit is composed from one walker; PR (is)); PM 714 (the slices is / ig / io; the unit of an owned
root); PM 718 (each link has a back-link; one reader of the links); PM 730 (the tree-model program lands before
io); PM 761 (the DOM-walker program's slice 1 lands after the tree-model slice `ta`); PM 790 (4) (ii absorbs
`#11-shadow-mutation-observer-disconnected-cleanup`); PM 3661 (Layout's T3 does not wait for io).

## §0. Charter

### §0.1 Defects, and their state on `main`

| # | Defect | State at `5859c86b2` | Slice |
|---|---|---|---|
| 1 | **Destroying a shadow host leaves its shadow tree alive under a stripped root** (`#11-shadowroot-detached-not-despawned-on-host-destroy`). `EcsDom::destroy_entity(host)` removes the `ShadowRoot` component from the root and despawns only the host. The shadow tree stays alive and unreachable, and the stripped root is a plain `DocumentFragment`, a state the spec cannot reach (§3.2). The direct path `destroy_entity(root)` removes the host's `ShadowHost` and orphans the root's children | **open**. Pinned as the contract by `destroy_shadow_host_orphans_shadow_root` and `destroy_host_cleans_up_shadow_root` (`crates/core/elidex-ecs/src/dom/tests/destroy.rs`) | ii |
| 2 | The strip ran before the `Remove` fired, so consumers saw the stripped root as a light child of the host and walked the shadow tree twice | **landed (#872)**: the strip runs after `fire_after_remove`, so dispatch sees the links intact | — |
| 3 | **Destroying a template leaves its contents alive.** `destroy_entity(template)` removes the fragment's `TemplateHost` and leaves the fragment, with no owner. `despawn_subtree` reclaims it | **open** | ii |
| 4 | **No dispatcher-take window is unwind-safe** (`#11-dispatcher-take-window-unwind-guard`). Each of the four windows takes the dispatcher and restores it in straight-line code; the teardown window sets two flags the same way | **open** | ig |
| 5 | **More than one site decides what an entity owns, and they do not agree on the unit.** `destroy_entity` reads the three links itself. `verified_ownership` and `verified_subtree` (`crates/core/elidex-ecs/src/dom/tree/admission.rs`) read all three. `for_each_uncapped_shadow_inclusive` reads two. `destroy_entity(D)` destroys D's inert template document as a single node and orphans its children; `despawn_subtree(D)` reclaims it with its subtree | **open** (changed by #872, which added the admission readers) | io (one reader), ii (one unit) |
| 6 | A panic in the strict fragment parse replaced the caller's document with an empty World (`#11-strict-fragment-parse-unwind-loses-document`) | **landed (#820, PR (is))**: the tree builder borrows the caller's dom | — |

**Also on `main` since #872.** The earlier draft planned these for io and ii; they need no slice now.
- **Each forward link has a back-link**: `TemplateHost` on a template's contents and `InertTemplateDocument(owner)`
  on an inert template document, beside `ShadowRoot.host`. `verified_ownership` checks that each pair is reciprocal
  (`reciprocal_shadow_links` for the shadow pair, added by #850).
- **A template's contents have their host.** `host_including_ancestry`
  (`crates/core/elidex-ecs/src/dom/tree/walkers.rs`) climbs `TemplateHost`, so inserting a template into its own
  contents is refused (`template_link_rejects_host_including_cycle_before_adoption`). That was the defect of
  `#11-template-contents-host-link`.
- **Direct paths.** `destroy_entity` of a template's contents is refused (`verified_single_target`;
  `direct_contents_reclamation_and_foreign_ownership_are_rejected`). `destroy_entity` of an inert template document
  removes its owner's link (`release_inert_association`), so the Document makes a new one on its next need
  (`retiring_an_inert_document_releases_its_owner`).
- **A damaged link is refused, not followed.** `destroy_entity` and `despawn_subtree` return `false` and call
  `invalidate_world_projections` when a pair is not reciprocal
  (`inert_document_redirect_cannot_reclaim_another_live_document`).
- **`despawn_subtree` reclaims the whole unit of every member**: `verified_subtree` enters shadow roots, template
  contents and inert template documents.

### §0.2 Reachability, and why now

No production path destroys a live shadow host, a shadow root, a template that has contents, or a Document that
has an inert template document (§9 P-1, P-2). The production callers destroy fresh nodes (text, `br`, `option`,
an anonymous table wrapper, a generated pseudo-element), rolled-back fresh nodes, consumed declarative-shadow
templates, and fragment-parse throwaways. The defects are fixed now because tests pin the broken behaviour as the
contract (§0.1 item 1), so the next caller would inherit it as documented.

**After the program: when a DOMParser Document ends** (`#11-domparser-document-lifetime`; PM 696). The program
decides *what* is reclaimed with an entity. That slot needs *when* an unowned root Document dies, which belongs to
`#11-wrapper-identity-component-migration` and the agent-scoped World. It is a PR after the program.

### §0.3 Why a program

The work bundles more than three intersecting invariant axes (§2) and touches the custom-element reaction drain,
whose interaction with reclamation has no canonical algorithm in elidex. CLAUDE.md's *Edge-dense* rule requires an
umbrella plus per-PR plans. The slices of §5 are the base case; each has its own plan and its own
`/elidex-plan-review`.

## §1. The rule (the single home; every other site refers here)

> **R-LIFE. An entity's lifetime ends together with every entity it owns.**
> - **Ownership is a pair of link components**: a forward link on the owner and a back-link on the owned entity,
>   written together and removed together. There are three pairs on `main`: `ShadowHost` ↔ `ShadowRoot.host` (a
>   host owns its shadow root), `TemplateContents` ↔ `TemplateHost` (a template owns its contents), and
>   `AssociatedInertTemplateDocument` ↔ `InertTemplateDocument` (a Document owns its associated inert template
>   document, HTML §4.12.3). For a shadow root and a template's contents the back-link is the spec's
>   DocumentFragment *host* (DOM §4.7). For the inert template document the spec is silent and the pair is
>   elidex's (ECS-native: a link-component pair).
> - **One reader decides what an entity owns** (PR (io)). Every walk that enters an owned entity, and every
>   lifetime decision, asks that reader; no other site reads a link to decide ownership. Which walks enter which
>   kind is declared once, on the kind, so a new kind does not compile until it is declared.
> - **The reclaimed unit** of an entity `e` is `e`, every entity `e` owns, and everything reached from those: their
>   subtrees and, transitively, what the members own. If `e` is itself owned, its own subtree is part of its unit.
>   One walker computes it; there is no second walker or mode.
> - **Light children of an unowned root are not owned.** They are removed nodes. They survive as orphans by
>   `destroy_entity`'s single-node contract and can be inserted again (`finish_detached_fragment` depends on it).
>   An owned root's subtree is its owned tree and goes with it.
> - **`destroy_entity` is reclamation, not a DOM removal.** The DOM *remove* algorithm stays in the DOM layer.
>   Reclamation emits no event beyond the destroyed entity's own `Remove`, which fires before anything is
>   reclaimed.
> - **Direct path.** Destroying an owned entity reclaims that entity's own unit and removes its owner's forward
>   link; the owner survives.
> - **Timing (PM 684).** A unit is reclaimed only after the custom element reactions already enqueued for its
>   members have run. Reclamation drops no reaction (§3.2).

**Program test rule.** Every cell that observes custom element reactions asserts a **multiset**, never an order.
The capped walker (`for_each_shadow_inclusive_descendant`) does not visit in the spec's shadow-including tree
order; that divergence is a facet of `#11-capped-walker-deep-element-processing`, and a cell here pinning either
order would pin a contract that slot will change.

## §2. Coupled invariants (edge-matrix)

Elements:
- **LIFE**: R-LIFE. **OWN**: the three link pairs and their reader. **TD**: `destroy_entity`'s single-node
  contract. **ADM**: admission (`verified_single_target`, `verified_subtree`).
- **MEV**: `MutationEvent::Remove` and its consumers. **CE**: the custom element reaction queue. **DRAIN**: the
  drain, `flush_ce_reactions` (`crates/script/elidex-js/src/vm/host/custom_elements/flush.rs`). **CHK**: the VM's
  `check_entry`, which callbacks pass through.
- **SUP**: the dispatcher slot and the teardown window's two flags. **UNW**: unwinding.
- **WR**: VM wrappers. **SIDE**: stores keyed by entity (`LiveRangeRegistry`, observer registrations).
- **WALK**: walker order. **TREE**: the tree-model program's storage change (a shadow root becomes a tree root).

| Pair | Intersection | Slice | Pinned by |
|---|---|---|---|
| SUP × UNW | every take window restores the slot on unwind, and the teardown window its flags | ig | ig U-3, U-5, U-6, U-8 |
| SUP × nesting | an inner window leaves the outer state as it found it; the restore point of a nest is the outermost guard's close | ig | ig U-2, U-9 |
| SUP × version | inside the teardown window version bumps are deferred as markers and paid once at its close | ig | `despawn_subtree_bumps_only_the_external_parent_version`; ig U-11 |
| SUP × MEV | inside a take window nothing reaches a consumer | ig, ii | `despawn_subtree_is_event_free_even_on_a_connected_shadow_host`; ig U-7 |
| SUP × ADM | `destroy_entity` skips its single-target admission only inside the teardown window, where the set was admitted as a whole | ig | ig plan §2 FLAGS × ADM |
| UNW × build | a panic in the strict parse leaves the caller's tree in the caller's dom | is (landed) | `fragment_build_unwind_keeps_the_callers_document` |
| OWN × back-link | each forward link has a back-link, and an operation refuses a pair that is not reciprocal | landed (#872) | the `template_owner.rs` cells of §0.1 |
| OWN × pre-insert | a template's contents have a host, so *ensure pre-insert validity* step 2 rejects a contents cycle | landed (#872) | `template_link_rejects_host_including_cycle_before_adoption` |
| OWN × readers | one reader of the links; the walker, admission and `destroy_entity` ask it | io | io's plan |
| OWN × WALK | the uncapped walker takes a scope in place of `TemplateContentsWalk` at every caller at once, Layout's T3 calls included; the visit set and order of each caller are unchanged | io | the existing walker order cells; T3's cells (§7 hand-offs) |
| OWN × TREE | the shadow pair is the only home of the host relation after `ts`; io is written on that storage | io (after `ts`) | io's plan |
| LIFE × TD | the unit is reclaimed; an unowned root's light children still become orphans | ii | ii's cells |
| LIFE × OWN | `destroy_entity` and `despawn_subtree` reclaim the same unit for the same entity (today they differ for a Document, §0.1 item 5) | ii | ii's cells |
| LIFE × MEV | exactly one `Remove` (the destroyed entity's), fired before any reclaim; the unit adds none | ii | ii's cells |
| CE × LIFE | the reactions of the destroyed entity, of its shadow tree and of its contents run before reclamation | ii | ii's cells (multisets) |
| CE × DRAIN | a drain can run inside a callback; reclamation runs only after the outermost drain exits (PM 694) | ii | ii's cells |
| DRAIN × LIFE | a callback inserts a member of a pending unit into a live tree again; the unit is decided at reclaim time, so that member is not reclaimed (PM 694) | ii | ii's cells |
| DRAIN × CHK | a callback refused by `check_entry` was already taken off the queue; no pending reclamation outlives that drain without a named time | ii | ii's cells |
| SIDE × LIFE | every store tolerates a dead entity; under deferral the death moves to after the drain | ii | ii re-reads each store at its base |
| WR × LIFE | a wrapper of a reclaimed entity stays rooted (`#11-wrapper-identity-component-migration`); the entity's generation prevents aliasing | ii | structural |
| WALK × CE | walker order diverges from the spec; reaction cells are multisets | all | §1 program test rule |
| CHK × SUP | no script runs inside a take window. The despawn hook (`set_before_despawn`) does run there, with a shared borrow | ig | ig plan §2 HOOK × TW |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.8 Interface ShadowRoot | "Shadow roots's associated host is never null" | no live shadow root without a host (no stripped root) | `destroy_entity`'s host path (ii) | ✓ | no |
| WHATWG DOM §4.7 Interface DocumentFragment | *host* ("null or an element in a different node tree") | the nullable host of a plain fragment; the stripped root of defect 1 is this state | the back-links (landed); the strip (ii) | ✓ | yes (through pre-insert) |
| WHATWG DOM §4.2.3 Mutation algorithms | *remove* step 12 (the node's own `disconnectedCallback`), step 13 (its removing steps), step 14 (each shadow-including descendant, once) | the removed node once, then each shadow-including descendant once, in shadow-including tree order | the fire before reclamation, and one walk of the shadow tree per `Remove` (landed, #872; kept by ii) | ✓ | no |
| WHATWG HTML §4.13.7 Custom element reactions | *element queue*; *enqueue a custom element callback reaction*; *invoke custom element reactions* | an enqueued element stays on its queue until invoked, so its callbacks run | `flush_ce_reactions` and the reclaim after it (ii) | ✓ | no |
| WHATWG HTML §4.12.3 The template element | *template contents* ("not children of the element itself") | the contents are owned, not a light child | the link pair (landed); the template's unit (ii) | ✓ | no |
| WHATWG HTML §4.12.3 The template element | *appropriate template contents owner document* steps 1.1.1 and 1.1.3 (*associated inert template document*) | a Document's inert template document is created once and associated with it; the spec gives it no end | the link pair (landed); the Document's unit (ii) | ✓ | yes: script reaches the inert document as `template.content.ownerDocument` and can append to it |

**Breadth**: K=2 specs (DOM, HTML), M=6 rows over 5 sections; HTML §4.12.3 has two rows (`.claude/tools/webref coverage-map dom 4.8 dom 4.7 dom 4.2.3
html 4.13.7 html 4.12.3`: "ok → single PR scope"). The split is not a breadth verdict: it follows from §0.3. The
rows record what the spec fixes around an engine reclamation rule; the DOM defines no lifetime step (§3.2).

### §3.1 User-input touch audit

No `crates/script` code calls `destroy_entity` or `despawn_subtree` outside tests (P-1). Script reaches both
through elidex-dom-api, on fresh nodes only (§0.2, P-2), so R-LIFE changes nothing for those calls. The take
windows PR (ig) guards are script-reachable (`innerHTML`, `outerHTML`, `setHTMLUnsafe`, `insertAdjacentHTML`,
`DOMParser.parseFromString`); the PR (ig) plan §3.1 lists their reach.

### §3.2 Spec basis

Looked up with `.claude/tools/webref` (`dfn` for the anchors, `body` for the prose).
- DOM §4.8 (`body dom interface-shadowroot`): "Shadow roots's associated host is never null." The same section
  defines shadow-including tree order.
- DOM §4.7 (`body dom interface-documentfragment`): a DocumentFragment's host is "null or an element in a
  different node tree. It is null unless otherwise stated." It also defines *host-including inclusive ancestor*.
- DOM §4.2.3 *remove* (`body dom concept-node-remove`): step 12 "If node is custom and isParentConnected is true,
  then enqueue a custom element callback reaction with node, callback name "disconnectedCallback", and « »."; step
  13 "Run the removing steps with node and parent."; step 14 iterates "each shadow-including descendant … in
  shadow-including tree order" with the same two sub-steps. *Remove* keeps the shadow tree with its host and
  reclaims nothing. *Ensure pre-insert validity* step 2 throws when node is a host-including inclusive ancestor of
  parent.
- HTML §4.13.7 (`dfn html "element queue"`, `"enqueue a custom element callback reaction"`, `"invoke custom
  element reactions"`): the queue holds elements, and invoking runs each queued element's reactions.
- HTML §4.12.3 (`body html the-template-element`): "The template contents of a template element are not children
  of the element itself." *Appropriate template contents owner document* step 1.1.1 creates the new Document with a
  null browsing context, and step 1.1.3 sets the association; no step ends the inert document.

**Conclusion.** The DOM defines no lifetime step for a shadow root or a contents fragment, and HTML none for an
associated inert template document; their end is left to garbage collection. But garbage collection does not drop
a pending reaction: the element queue holds the element, so a reaction enqueued by *remove* step 14 runs. Dropping
those reactions at reclamation would be an elidex divergence from HTML §4.13.7. When a unit whose reactions have
run ends is left open by the spec, and elidex's principles decide it (§4).

## §4. Lens block (basis order)

- **Spec (first).** DOM §4.8 excludes a live root without a host; *remove* visits each shadow-including descendant
  once; HTML §4.13.7 runs every enqueued reaction; HTML §4.12.3 makes the contents not-a-child and associates one
  inert template document with a Document. These fix: the strip goes, no reaction is dropped, and the contents
  and the inert document are reached through ownership, not the child list.
- **elidex principles (only where the spec is silent: the lifetime of a reclaimed unit).**
  - *ECS-native*: lifetime is the ECS's. Link-component pairs decide the unit, read by one query. A pending
    reclamation is a marker component reclaimed by one system after the drain. Stale handles are made harmless by
    the entity's generation, not by reference counting.
  - *One issue, one way*: one rule for every entry point; one reader of the links; one guard form for every take
    of the dispatcher, and one teardown window built on it.
  - *Ideal over pragmatic*: delete the strip rather than keep a stripped root and repair its readers.
  - *Layering*: the rule and the reclaim system live in elidex-ecs. The VM calls the system at the end of its
    drain and implements nothing of the rule.
- **Rejected: immediate reclamation that drops pending reactions.** It diverges from HTML §4.13.7 (§3.2).
- **Rejected: refusing `destroy_entity` on a connected node while a dispatcher is installed.** The style pass
  destroys connected pseudo-elements (`remove_pseudo_entities`, `crates/css/elidex-style/src/pseudo.rs`).

## §5. The program

| # | Slice | Primary module(s) | Slot | State |
|---|---|---|---|---|
| **is** | **The strict tree builder borrows the caller's dom.** It also introduced the append-panic fixture | `elidex-html-parser-strict` `tree_builder/mod.rs`; the fixture in `elidex-ecs` | `#11-strict-fragment-parse-unwind-loses-document` (closed) | landed, #820 |
| **ig** | **One dispatcher-take guard.** `DispatcherTake` (NEW) held by all four take windows; `TeardownWindow` (NEW) = that guard + the two flags + the teardown's deferred work. No reclamation behaviour changes | `elidex-ecs` `dom/dispatcher_take.rs` (NEW), `dom/tree/teardown.rs`, `dom/mod.rs`; the windows in `elidex-html-parser`, `elidex-html-parser-strict`, `elidex-form` | `#11-dispatcher-take-window-unwind-guard` (closes) | planned; its plan is linked above |
| **io** | **One reader of the ownership links, and the walk scopes.** The walker, admission and `destroy_entity` ask one query; the uncapped walker takes a scope in place of `TemplateContentsWalk` at every caller. No reclamation behaviour changes | `elidex-ecs` `dom/tree/`; the walker's callers | prepares ii | future: its plan is written after `ts`, on the tree-model storage |
| **ii** | **Deferred reclamation.** The strip goes; `destroy_entity` marks its unit and a reclaim system reclaims marked units after the reaction drain; `destroy_entity` and `despawn_subtree` reclaim one unit | `elidex-ecs` `dom/tree/teardown.rs`; `elidex-js` (the system's one call) | `#11-shadowroot-detached-not-despawned-on-host-destroy` (closes); absorbs `#11-shadow-mutation-observer-disconnected-cleanup` | future: its plan is written after io lands (§6) |

**Order.** Two chains run in parallel.
- **is (landed) → ig → T3-pre → T3.** T3-pre and T3 are Layout's (the event-handler program). T3-pre changes ig's
  guard, so it follows ig. T3 does not wait for io (PM 3661): it calls the walker that is on `main`, and io later
  rewrites T3's two walker calls with the other callers.
- **The tree-model program → io → ii.** The tree-model program
  ([2026-11-tree-model-shadow-root-is-a-root-umbrella.md](2026-11-tree-model-shadow-root-is-a-root-umbrella.md))
  changes how a shadow root is stored. io's central invariant, "each link has one home", is not true of the shadow
  root until its last slice, `ts` (PM 730). io also follows ig: both rewrite `tree/teardown.rs`. ii follows io.

After the program, the PR for `#11-domparser-document-lifetime` adds only *when* a DOMParser Document dies;
destroying it then reclaims its unit by R-LIFE.

**The cut, and why.** ig and io restructure and do not change what `destroy_entity` reclaims. Reclaiming at once,
before ii, would change the shadow tree's `disconnectedCallback`s from "run" to "dropped", which ii would then
reverse. No production path reaches it (§0.2), so landing it earlier buys nothing. With this cut each PR's
acceptance holds at its own head, and ii changes reclamation once, to its final form.

**Acceptance.**
- PR (ig): its plan's DoD. No pre-existing cell changes its expectation.
- PR (io): its plan's DoD. No pre-existing cell changes its expectation, Layout's T3 cells included.
- PR (ii): R-LIFE holds at both entry points and for all three link pairs; the strip is gone; every reaction cell
  is a multiset; the `check_entry` line of §6 is stated and pinned; the cells that pin defect 1 are inverted.

## §6. PR (ii) scope (not a plan)

ii's plan is written after io lands and goes through its own `/elidex-plan-review`. It re-reads every anchor at
its base: the drain and the VM entry guard are changing under other programs. Its scope:

- **The marker and the system.** A marker component on each pending unit's root, and an elidex-ecs system that
  reclaims marked units through ig's teardown window and io's reader. Its call site is the end of the reaction
  drain (`flush_ce_reactions`). If the system cannot be placed without editing a function another program owns,
  the plan sends the PM each function with a one-line change first.
- **Reactions run first.** Both reaction paths are covered: callback reactions (`invoke_callback`) and upgrade
  reactions (`prepare_upgrade`, `crates/dom/elidex-custom-elements/src/upgrade.rs`).
- **The `check_entry` line (required).** If `check_entry` refuses a callback, no reclamation marker outlives the
  drain that consumed the reaction, or a leftover marker is reclaimed at a fixed time that the plan names.
- **Decided directions (PM 694).** Resurrection: the unit is decided at reclaim time; only the members still under
  the pending root are reclaimed. Re-entry: reclamation runs only after the outermost drain exits. If the VM holds
  the outermost-drain state, it holds at most that, and the decision stays in elidex-ecs (*Layering mandate*).
- **Open questions.** The deferral predicate (when a unit is marked rather than reclaimed at once; `despawn_subtree`
  keeps its event-free contract). When reclamation runs on a path with no drain (a direct `destroy_entity` from
  Rust). The drain's overflow. The direct path of a shadow root, which today orphans the root's children.
- **One unit for both entry points.** `destroy_entity(D)` reclaims D's inert template document with its subtree, as
  `despawn_subtree(D)` does today. `u7_destroying_the_document_destroys_its_inert_document` keeps its expectation.
- **Nested teardown windows.** ii's reclaim opens a `TeardownWindow` inside `despawn_subtree`'s. It decides whether
  an inner close skips the pay step (PR (ig) plan §4.2).
- **Side-stores and observers.** `LiveRangeRegistry` and the observer registrations are re-read at ii's base. The
  absorbed slot adds a check: whether the observer side holds target entities outside the `MutationObservedBy`
  component, and if so whether they are released when the shadow root is reclaimed.
- **Wrappers.** Unchanged by the program: a wrapper of a reclaimed entity stays rooted until
  `#11-wrapper-identity-component-migration`, as an orphan's does today. ii's plan states what a member reads on
  such a wrapper; the despawned-entity receiver is `#11-vm-host-receiver-brand-check-unification`'s.

## §7. Slots, hand-offs and landing items

| Slot | State and reason | Trigger |
|---|---|---|
| `#11-dispatcher-take-window-unwind-guard` | the four take windows: `EcsDom::despawn_subtree`; `parse_html_fragment_checked` and `TreeBuilder::build_fragment`, both through `EcsDom::begin_detached_fragment`; `parse_into_inert_document`. A panic leaves the slot `Taken` in each, and the teardown window's flags on. Closed by PR (ig) with one guard form | PR (ig)'s landing (closes it) |
| `#11-strict-fragment-parse-unwind-loses-document` | closed by PR (is), #820 | — |
| `#11-unwind-leaves-detached-build-subtree` (owner L3) | an unwind out of a parse window leaves the throwaway Document and the nodes built under it. An unwind out of the teardown window leaves the subtree half reclaimed, the deferred version bumps of surviving entities unpaid until the next teardown, a focused member that was not despawned still marked, and a slot assignment that can name the detached entity until the next publication of that slot (PR (ig) plan §4.3). Why deferred: cleaning up from a guard's `Drop` would run a teardown during an unwind, and a second panic there aborts the process. The clean-up needs a place outside `Drop`: a boundary that catches the unwind. No PR of the program adds one; a guard catches nothing | a PR adding an unwind boundary around parsing or teardown, or a PR after ii |
| `#11-shadowroot-detached-not-despawned-on-host-destroy` | §0.1 items 1 and 3 | PR (ii)'s landing (closes it) |
| `#11-shadow-mutation-observer-disconnected-cleanup` | an observer that stays on a shadow root nobody reclaims; that is reclamation (PM 790 (4)) | PR (ii) |
| `#11-template-contents-host-link` | not this program's. Its defect is gone on `main` (§0.1, #872) | the slot's own |
| `#11-capped-walker-deep-element-processing` | carries the walker-order facet (§1 program test rule). io edits `walkers.rs` (the uncapped walker only), which fires this slot's trigger; io's plan records it | the slot's own |
| `#11-wrapper-identity-component-migration` | the reclaimed-entity wrapper stays rooted (§6) | the slot's own |
| `#11-vm-host-receiver-brand-check-unification` | owns the despawned-entity receiver. ii removes the "live stripped shadow root" state, so any of its cells that observe that state are re-pointed when ii lands | PR (ii)'s landing |
| `#11-domparser-document-lifetime` (owner L3) | §0.2: the "when" of an unowned root Document | the slot's own |

**Hand-offs.**
- **The tree-model program** (L3). io is written after `ts`. Until then that program's slices and Layout's T3 land
  on the walker and the links as they are on `main`.
- **Layout T3-pre and T3** (L2; `docs/plans/2026-11-eh-attrs-t3-pre-subtree-created-event.md`,
  `docs/plans/2026-10-eh-attrs-t3-target-determination.md`). T3-pre follows ig and changes its guard: it gives the
  `Taken` state a queue, returns it from the guard's restore function, and flushes it in the outermost `close`.
  What it relies on from ig is listed in the PR (ig) plan §8. T3 follows T3-pre and calls
  `for_each_uncapped_shadow_inclusive` with `TemplateContentsWalk::Include`. io rewrites those calls with the other
  callers, and keeps T3's cells green; if a visit set or an observable order would change, io stops and asks.
- **The DOM-walker program** (`#11-dom-walkers-iterative-over-ecs-links`, L3). Its slice 1 lands after the
  tree-model slice `ta` (PM 761). It edits `walkers.rs`, as io does; whichever lands second rebases. Whether
  slice 1 takes its out-of-band children from io's reader (PM 694) is settled when io's plan is written.
- **Three hand-written template-contents frontiers** remain outside the uncapped walker:
  `collect_template_inclusive_descendants` (`crates/dom/elidex-form/src/init.rs`), `derive_element_components`
  (`crates/dom/elidex-html-parser/src/element_init.rs`) and the clone fix-up
  (`crates/dom/elidex-form/src/clone.rs`). io's plan decides whether it folds them or hands them to the DOM-walker
  program.

**Landing items.** pmo writes ledgers; L3 writes its own PR's text.
- PR (ig)'s landing: `#11-dispatcher-take-window-unwind-guard` closes. The text of
  `#11-unwind-leaves-detached-build-subtree` gains the teardown window's remnant (the row above).
- PR (io)'s landing: the trigger record of `#11-capped-walker-deep-element-processing`.
- PR (ii)'s landing: `#11-shadowroot-detached-not-despawned-on-host-destroy` closes with one line ("rule: an
  entity's lifetime ends with what it owns; `destroy_entity` = reclamation; reclamation waits for the unit's
  reactions"); `#11-shadow-mutation-observer-disconnected-cleanup` closes; the brand-check re-pointing.

## §8. Overlap with other programs

Each per-PR plan measures, at its own base, which unmerged branches edit its files. PR (ig)'s contacts outside
elidex-ecs are small: three parse entry points, two elidex-shell test helpers, and two elidex-js test files. PR
(ii)'s call site is in the reaction drain, which VM P4 also edits; §6 says how that is handled.

## §9. Measurements (at `5859c86b2`)

- **P-1.** `git grep -n -w -E 'destroy_entity|despawn_subtree' -- crates/script | grep -v -E '/tests/|tests_'`
  → 0 lines. Positive control: the same `git grep` without the filter → 12 lines.
- **P-2.** `git grep -n -E '\.destroy_entity\(' -- crates`, tests removed → production callers:
  `remove_pseudo_entities` (`crates/css/elidex-style/src/pseudo.rs`); in elidex-dom-api `char_data/split_text.rs`,
  `child_node/mutations.rs` (`destroy_temp_fragment`), `element/rendered_text.rs`, `element/select.rs`,
  `element/tree.rs`; `crates/layout/elidex-layout-table/src/fixup.rs` (a fresh anonymous wrapper); the strict
  builder (`tree_builder/mod.rs`, `tree_builder/shadow.rs`: consumed declarative-shadow templates); and three
  calls inside `teardown.rs` (the inert-document cascade, the reclaim loop, `finish_detached_fragment`).
  `despawn_subtree` has two production callers: the strict rollback and `destroy_temp_fragment`.

## §10. Citation table

| ID | Citation | Anchor | Used by |
|---|---|---|---|
| [C1] | WHATWG DOM §4.8 Interface ShadowRoot | `dom#interface-shadowroot` | §1, §3, §3.2 |
| [C2] | WHATWG DOM §4.7 Interface DocumentFragment — *host*, *host-including inclusive ancestor* | `dom#concept-documentfragment-host`, `dom#concept-tree-host-including-inclusive-ancestor` | §1, §3, §3.2 |
| [C3] | WHATWG DOM §4.2.3 Mutation algorithms — *remove*; *ensure pre-insert validity* step 2 | `dom#concept-node-remove`, `dom#concept-node-ensure-pre-insertion-validity` | §2, §3, §3.2 |
| [C4] | WHATWG HTML §4.13.7 Custom element reactions — *element queue*, *enqueue a custom element callback reaction*, *invoke custom element reactions* | `html#element-queue`, `html#enqueue-a-custom-element-callback-reaction`, `html#invoke-custom-element-reactions` | §1, §3, §3.2, §6 |
| [C5] | WHATWG HTML §4.12.3 The template element — *template contents* | `html#template-contents` | §1, §3, §3.2 |
| [C6] | WHATWG HTML §4.12.3 The template element — *appropriate template contents owner document*, *associated inert template document* | `html#appropriate-template-contents-owner-document`, `html#associated-inert-template-document` | §1, §3, §3.2 |
| [C7] | WHATWG DOM §4.8 Interface ShadowRoot — *shadow-including tree order* | `dom#concept-shadow-including-tree-order` | §1 (program test rule), §3.2 |
