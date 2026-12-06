# Capped child-reader width, PR-1: the child readers see every child (per-PR plan-memo)

**Status.** R2.1 (2026-12-06): the focused re-review of R2 (Step 4.5, H1-H13) + PM 1584 applied (§13); R2 was the
full re-review of R1 (Axes 1-5, G1-G16) + PM 1572 / PM 1579. The gate verdict is the driver's (§9). Slot
**`#11-capped-child-reader-width`** (Owner L3 DOM/form, paydown (c): a slot that is silently wrong in production;
PM 1563). The decision is the PM's and is not re-opened here (PM 1562 / 1563): the child readers of `EcsDom` lose
their sibling cap, and their budget becomes `self.world.len()`, the way #863 (`c54ae210`) changed `index_in_parent`.
**PM 1570 (1) splits the slot into two PRs; this memo is PR-1's plan only** (§1). PR-2 gets its own plan and plan-review
(§1.1). Base: `origin/main` `78c34407` (2026-12-06); every code fact below was read there. **No cargo command was
run for this memo** (machine-wide CI queue): each "at base" value comes from reading the code, is marked *predicted*,
and is measured red-first by the code PR (§10 item 2). Apart from one row read for R2.1 (§12 U-3), the ledger was
not read for this memo: every slot status below is as the PM decisions or the `tidx` memo state it.

Neighbour plan, not landed: **`tidx`**
(`docs/plans/2026-12-tree-model-tidx-range-position-derivations.md`, on its own branch; read at R3.3.1 `f4f20f81`).
House format taken from it; no content is copied. Where this memo says "`tidx` W7b", the cell is defined there.
**Landing order (PM 1567 (1)): `tidx` lands first; PR-1 is written against a base that contains it.**

**Why the slot exists.** `EcsDom::children`, `EcsDom::children_iter` and `EcsDom::children_iter_rev` stop after
`MAX_ANCESTOR_DEPTH` = 10,000 stored siblings (`crates/core/elidex-ecs/src/dom/mod.rs:52`). The constant guards
against a corrupt sibling chain, but a parent with more than 10,000 children is a legitimate tree (WHATWG DOM §1.1 Trees: an
object "has children, which is an ordered set of objects"; no bound). Every consumer of the three readers silently
works on a prefix (or, for the reverse reader, a suffix) of the child list.

## §0. Scope

### §0.1 In scope

One fact: **`children_iter`, `children_iter_rev` and `children` yield every tree child of a well-formed parent, at any
width, and terminate on a corrupt chain within `self.world.len()` steps.**

| # | Edit at `78c34407` | Base | After |
|---|---|---|---|
| 1 | `EcsDom::children_iter` (`crates/core/elidex-ecs/src/dom/tree/navigation.rs:404-411`) | `remaining: MAX_ANCESTOR_DEPTH` | `remaining: self.world.len() as usize` |
| 2 | `EcsDom::children_iter_rev` (`navigation.rs:419-426`) | the same constant | the same expression |
| 3 | `EcsDom::children` (`navigation.rs:354-371`) | its own loop, `count > MAX_ANCESTOR_DEPTH` → `break` | `self.children_iter(parent).collect()`: the one walk |
| 4 | `EcsDom::child_list_uncapped` (`navigation.rs:383-397`) | its own loop, a `HashSet` per call | **code unchanged**; its doc comment (`:372-382`) stops contrasting it with a capped `children` (§5.5). Deleting it and renaming its callers is PR-2's (§1.1) |
| 5 | doc comments that become false when the cap leaves the three readers | — | rewritten to the one fact (§5.5). The rewritten accessor docs cite WHATWG DOM §1.1 Trees (*child*: "an ordered set of objects", no bound) and call the `world.len()` corrupt-chain bound **elidex-defined** |
| 6 | tests that assert the truncation | 3 assertions in 2 files (§5.6; verified 2026-12-06 by reading) | 2 rewritten to assert the full list; 1 deleted with its contrast (§5.6) |
| 7 | the cells and mutants of §7 | — | new files |
| 8 | the `tidx` erratum that PR-1 makes true (PM 1567 (2)) | `tidx` §0.2 row 11: "the other readers of the capped iterator", "The capped iterator keeps its other readers", "`tc`'s one set keeps a capped iterator beside the uncapped list (umbrella §1.3)" | reworded: after PR-1 no child reader is capped in width. The rest of the erratum (the accessor name in `tidx` rows 1-6 and the umbrella's "the uncapped list") is PR-2's (§1.1, §8) |

No call site of `children_iter` / `children_iter_rev` / `children` / `child_list_uncapped` changes its text: the
production calls of the first three (75 at `78c34407`, §5.1) get the full list from the entry. Nothing else.

### §0.2 What `tidx` does and what PR-1 does

`tidx` lands first (PM 1567 (1)). Its six sites (`tidx` §0.1 rows 1-6: `range/mod.rs` `child_index`, `node_length`,
`child_index_in_ancestor`; `range/mutation.rs` `to_string` / `delete_contents` / `extract_contents` / `insert_node`;
`selection.rs` `node_fully_contained`) then read `child_list_uncapped`, so at PR-1's base they no longer read a
capped reader.

| Owner | What |
|---|---|
| `tidx` | **Which list** Range and Selection's child ↔ offset conversions read (the tree-child list, `child_list_uncapped`); the helper `children_between_offsets` (NEW: tidx) that clamps both offsets; the doc comments of those functions; RC-1a's input contract and the edge to RC-1a (**stays on `tidx`**, PM 1384). **`tidx` removes the script-reachable panic** of the same-container child span (its F-1, cells W7a / W7b / E9), and its record is the panic's red (PM 1567 (1)) |
| PR-1 | **How wide** `children_iter`, `children_iter_rev` and `children` are: the cap leaves the entry. PR-1 edits none of the six sites and renames nothing |

**Shared-cell rule.** A cell with the same operation and expected value is written once, by whichever PR lands
first, in that PR's file; the second PR adopts it and does not add a copy. Under order B the cells shared with `tidx`
are `tidx`'s; PR-1 adopts them (§7, "Adopted from `tidx`").

### §0.3 Out of scope (and whose it is)

| # | Not changed here | Receiver |
|---|---|---|
| 1 | With a dispatcher installed, each insert computes its index by walking the previous siblings (`index_in_parent`, `navigation.rs:163-179`), so building a wide list by `append` is quadratic | `#11-mutation-index-linear-sibling-walk` (neighbour; `tidx` §0.2 row 4 names it). PR-1's cells avoid the cost by construction (§7 Fixtures) |
| 2 | Hand-rolled sibling walks that do not go through the readers: `get_first_child` / `get_next_sibling` / `get_prev_sibling` loops, some bounded by `MAX_ANCESTOR_DEPTH`, some unbounded (e.g. `first_element_child`, `navigation.rs:198-207`; `has_element_preceding`, `crates/dom/elidex-dom-api/src/child_node/mod.rs:102-114`). Also the corrupt-chain cost of the descend-walkers with no `visited` set (§6 family B: the k-level blow-up of `collect_inclusive_descendants` and its siblings, and a vertical cycle, a `first_child` that points back at an ancestor), whose property PR-1 leaves as at base (§2 TERM × LIVE) | **`#11-hand-rolled-sibling-loop-bounds`** (Owner L3, after this slot; includes whether the unbounded loops terminate; PM 1567 (5); the descend-walkers' blow-up and the vertical cycle, PM 1579 Q1). Measured input for it: §5.7 |
| 3 | Depth caps: `for_each_shadow_inclusive_descendant`'s `depth > MAX_ANCESTOR_DEPTH` (`crates/core/elidex-ecs/src/dom/tree/walkers.rs:65`), `ancestor_chain`, `find_tree_root` | `#11-capped-walker-deep-element-processing` (as `tidx` §0.2 row 5 states it). PR-1 removes that walker's width cut only |
| 4 | `sibling_order`'s 100,000-step cut (`walkers.rs:308-324`) | `#11-tree-order-sibling-order-step-cap` (as `tidx` §0.2 row 1 states it) |
| 5 | Algorithms computed in the VM host that an engine-independent crate also walks (a Layering-mandate question). (a) `childElementCount`: `crates/script/elidex-js/src/vm/host/parentnode.rs:202-209` duplicates dom-api `GetChildElementCount` (`crates/dom/elidex-dom-api/src/tree_nav.rs:456-459`). (b) The `customElements.upgrade()` candidate walk in `crates/script/elidex-js/src/vm/host/custom_elements/lookup.rs:159-176` has the walk shape of `collect_upgrade_candidates` (`crates/dom/elidex-custom-elements/src/registry.rs:357-385`) and is not a full duplicate: both run `for_each_shadow_inclusive_descendant` (`lookup.rs:159`, `registry.rs:368`) and keep an `Undefined` element in the Document registry, but the host keeps any of the registry's defined names (`registry.names()`, `lookup.rs:156`), while the engine function takes one name and also checks the local name (`upgrade_matches_local_name`, `registry.rs:380`). No engine API takes a set of names (`git grep -n -P 'pub fn \w*(candidate\|upgrade)\w*' -- crates/dom/elidex-custom-elements/src` → `registry.rs:117`, `:357`, `upgrade.rs:55`, all one-name or one-element) | **`#11-vm-host-child-element-count-layering`** (Owner L3, after this program; PM 1570 (3)) for both: (b) is a facet of the same slot, whose text widens to "VM host/ walker duplicates" (PM 1572, OQ-8). Their width is fixed here by the entry |
| 6 | The rename of the child-side accessors into one set under new names | `tc` (`docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` §1.3). PR-1 keeps every existing name |
| 7 | Verified reads that report where a chain is broken (`walk_structural_children`, `verify_child_prefix`, `navigation.rs:69`, `:90`; `checked_composed_children`, `crates/core/elidex-ecs/src/dom/slot/mod.rs:236`) | `docs/plans/2026-12-checked-edge-membership.md` (read for R2: it names no unchecked reader, §12 U-4) |
| 8 | A non-allocating reverse read for the callers that collect a child list and reverse it: `for_each_shadow_inclusive_descendant` (`walkers.rs:75-76`, `:80-81`, over `children_iter`); the `child_list_uncapped` ones (`walkers.rs:125`, `:212`, `:218`; `live_collection/mod.rs:287`) are PR-2's population | not a defect. Receiver: **`tc`** (umbrella `docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` §1.3, `:232`: the one set's two iterators, with every child-side reader listed in `tc`'s plan with the read it takes). `#11-range-position-read-full-scan` is not the receiver: none of these callers is a Range read (that slot's cost is the six Range / Selection reads, `tidx` §0.2 row 12, which waits for the same `tc` read) |
| 9 | Deleting `child_list_uncapped`, renaming its callers, and the R-1 decision (DEDUP on a corrupt chain) | **PR-2** of this slot, its own plan (§1.1; PM 1570 (1)) |
| 10 | The `output` reset in default mode: `reset_output_value_mode` returns before touching the children when no `OutputValueOverride` is present (`crates/dom/elidex-form/src/submit.rs:489-503`), while HTML §4.10.12's reset algorithm runs step 1, *string replace all* with the default value, unconditionally (in default mode the default value is the descendant text content, so the children collapse to one Text node). A pre-existing defect against the spec, independent of width | **`#11-output-reset-default-mode-skips-replace-all`** (Owner L3 form, Re-eval 2026-12-31; trigger: the PM's registration, PM 1579 Q2, which gives Owner and Re-eval and no other trigger). Cell T10 is built in value mode so that it reaches `submit.rs:517` (§7). The same slot receives the stale section number in the comments of the same code: `crates/core/elidex-ecs/src/components.rs:398` (`OutputDefaultValue`), `:404` (`OutputValueOverride`), `elidex-form` `submit.rs:455`, `:482` (the output reset) cite "HTML §4.10.13", which is *The progress element*; the output element is §4.10.12 (`webref heading html 4.10.12` / `4.10.13`). PR-1 does not edit them. Other output cites with the same stale number, outside this code, are §12 OQ-12 |

### §0.4 The declared behaviour changes

1. **The three readers yield every child.** Rank (1): WHATWG DOM §1.1 Trees, *child* ("children, which is an
   ordered set of objects"); no algorithm that reads "children", "descendants" or "tree order" has a width bound.
   Base yields the first 10,000 **stored** siblings; `ChildrenIter` spends a step on a stored shadow root before
   skipping it (`dom/mod.rs:900-914`), so a host that stores its shadow root first yields 9,999 tree children.
2. **The reverse readers no longer drop the leading children.** `children_iter_rev` starts at `last_child`, so at
   base its truncation removes the *first* children: `traverse_descendants` and `find_by_id` (`walkers.rs:483-491`,
   `:498`) and dom-api's `subtree_walk` family miss the head of a wide list, the part a "first in tree order"
   algorithm needs most.
3. *(R0's item 3, the panic, is `tidx`'s: at PR-1's base it is already gone, §0.2.)*
4. **Corrupt chains (no spec; rank (2), elidex-defined).** The basis is the #863 precedent: #863 (`c54ae210`) gave
   `index_in_parent` the same bound, `world.len()`. No Design-philosophy principle decides the bound, so it is
   elidex-defined at rank (2). The reader terminates by its own count (no chain outlasts it without repeating), and
   U-5 shows who writes links, not that they keep the chain acyclic. A cyclic `next_sibling` / `prev_sibling` chain ends a read
   of the three readers after `self.world.len()` stored siblings, not after 10,000; the entries repeat, as today.
   The cost class per caller family is §6. `child_list_uncapped` and its callers are unchanged, so `childNodes`
   (which reads it since #863) still shows each child once on a corrupt chain; it may show repeats only after
   PR-2, and only if R-1 drops the dedupe (§1.1). No change on a well-formed tree.
5. **`child_list_uncapped` stays, unchanged in code**, until PR-2. On a well-formed chain it now returns the same
   list as `children`; the two differ only on a corrupt chain. This coexistence is bounded by PR-2 (§1).
6. **Cost on a wide parent.** A read that visited at most 10,000 siblings now visits all of them. That is the
   algorithm's own cost.

## §1. Shape and verdict

**Two PRs in this slot (PM 1570 (1)).** **PR-1 (this memo):** the budget becomes `world.len()` in
`children_iter` / `children_iter_rev`, `children` becomes `children_iter(..).collect()`, plus the cells. It fixes
the page-load group and every other width-sensitive consumer of the three readers. **PR-2 (its own plan, §1.1):**
`child_list_uncapped` is deleted, its callers are renamed, and R-1 is decided. PR-2 stacks right after PR-1 in the
same slot.

**Stacking condition (One issue, one way).** After PR-1 there are two entries that return the same list on a
well-formed tree (`children` and `child_list_uncapped`). They coexist only until PR-2 lands; PR-2 is the next L3
work in this slot after PR-1, not a later program. The split is by invariant, not by consumer: PR-2 carries DEDUP
(R-1), which PR-1 does not touch (Edge-dense rule; PM 1570 (1)).

**PR-1 is not split further** (PM 1572, OQ-9: PM 1570 (1) set the extent). PR-1's edit is about 15 lines in one file and changes no consumer's text. Splitting it
by spec row or by consumer would keep the entry capped for the rows not yet "migrated", i.e. a second reader beside
the first, the state the slot exists to end. Commits: (a) the cells, red-first at base; (b) the edit of §0.1 rows
1-5 with the test corrections of row 6; (c) the erratum of row 8.

### §1.1 PR-2 (separate plan; pointer only)

PR-2's plan is written after R-1 is decided, with its own `/elidex-plan-review` (PM 1570 (1)). This section only
records what moves to it from R0 (`2350077a`), as its input.

**End of the two-entry coexistence (§0.4 item 5).** Trigger: PR-2 is stacked right after PR-1 in the same slot
(PM 1570 (1)), so the coexistence ends at PR-2's landing. R-1 is decided when PR-1 lands (the trigger for writing
PR-2's plan). **Date (PM 1584, §12 OQ-10):** the R-1 decision and PR-2's per-PR plan are due within 7 days of PR-1's
landing. The slot's Re-eval, 2026-12-19 (PM 1563), is the review date; if PR-1 has not landed by then, the PM re-sets
the date.

- **Carries:** deleting `EcsDom::child_list_uncapped` (`navigation.rs:383-397`) and renaming its callers. At
  `78c34407` there are 18 production calls and 5 test calls (R0 §5.4, recorded at `2350077a`). `tidx` adds its six
  reads (`tidx` §0.1 rows 1-6), so the population is recounted at PR-2's base. Also carried: which accessor names
  survive (R0 §4.2's options A-D and its lens table, an input and not a decision for PR-2); the comments that only name
  `child_list_uncapped` or "uncapped" (§5.5, "PR-2's"); destroy.rs:458's uncapped assertion; the erratum for the
  accessor name (umbrella §1.3 `:243` "the uncapped list", and `tidx`'s rows 1-6 if the name changes).
- **R-1 is PR-2's to decide** (PM 1570 (1), PM 1567 (7)): whether the converged reader keeps "each child once, stop
  at the first repeat" on a corrupt chain (today's `HashSet`), or accepts repeats up to `world.len()`. Its inputs:
  (i) the descend-walkers that read `child_list_uncapped` today and have no `visited` set:
  `live_collection/mod.rs:281`, `:287`, `:298`, `:319`; `focus/delegate.rs:206`, `:242`;
  `element/table_mutation/mod.rs:288`, `:293` (all under `crates/dom/elidex-dom-api/src/`). With repeats, each of
  them goes from O(subtree) to O(`world.len()` × subtree) per corrupt level, and k nested corrupt levels give
  O(`world.len()`^k). The flat readers among the 18 (`range/mutation.rs:468`, `:573`, `child_list.rs:85`, ...) go from
  O(n) to O(`world.len()`). (ii) `childNodes` would expose repeats on a corrupt chain (a list where the spec has an
  ordered set). (iii) U-5's evidence that only three elidex-ecs files write sibling links (§12). (iv) After PR-1,
  `children_iter` is a non-allocating read with no width cap, the read `tidx` §0.2 row 12 says
  `#11-range-position-read-full-scan` waits for.
- **Closes:** the slot closes when both PRs have landed (§8).

## §2. Coupled invariants of this slice

- **WIDTH**: a reader yields all tree children of a well-formed parent.
- **TERM**: a reader terminates on any stored link state, within `world.len()` steps.
- **DIR**: the forward and reverse readers yield the same set, reversed.
- **SKIP**: a stored `ShadowRoot` entity is never yielded and never costs a tree child its place.
- **ONE**: every surface that exposes "the children" agrees on a well-formed tree (`childNodes`, `children()`,
  Range length, events).
- **LIVE**: a mutation event's snapshot (`Remove.descendants`) covers the subtree the consumers adjust.

Not PR-1's: **DEDUP** (a reader yields each child once on a corrupt chain), the invariant PR-2 carries (§1.1).

Termination rules in elidex-ecs's child reads after PR-1: (1) the count, `world.len()` steps, in `ChildrenIter` /
`ChildrenIterRev` (PR-1); (2) `child_list_uncapped`'s `HashSet` (PR-2's, §1.1); (3) the **checked family**
(`walk_structural_children` / `verify_child_prefix`, `navigation.rs:69`, `:90`), which stops with a
`StructuralStop` at the first inconsistent link instead of counting. The checked family belongs to §0.3 row 7's
owner, and PR-1 does not change it.

All 15 pairs (an empty pair is written as empty):

- WIDTH × TERM: one budget serves both. A well-formed chain visits each live entity at most once, so it cannot
  exhaust `world.len()`; only a cycle can (the argument `index_in_parent` already rests on, `navigation.rs:163-179`).
- WIDTH × DIR: the reverse reader gets the same budget; cells C1 and C4 check the head of the list, not only its
  length.
- WIDTH × SKIP: the budget counts stored siblings, the yield counts tree children. With `world.len()` a stored
  shadow root can no longer displace a child (cells C2, C2r; base loses one).
- WIDTH × ONE: at base `childNodes` (via `child_list_uncapped`, #863) shows the full list while `children()` and the
  readers built on the three readers show 10,000; PR-1 makes them agree (cells S1, E2, E4 against `childNodes`).
- WIDTH × LIVE: `collect_inclusive_descendants` (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:982-992`) reads
  `children_iter`, so at base a removed wide subtree's event lists fewer nodes than script can see (cells C6, D1, N2).
- TERM × DIR: the same budget expression in both iterators; C3 runs both directions on mirrored cyclic writes.
- TERM × SKIP: a skipped entity still spends a step, so a chain of skipped entities cannot loop.
- TERM × ONE: two count-free surfaces disagree only on a corrupt chain: the three readers repeat entries up to
  `world.len()`, while `child_list_uncapped` (and so `childNodes`) stops at the first repeat. Where they disagree is
  DEDUP, PR-2's (§1.1). On a well-formed tree they agree (ONE).
- TERM × LIVE: `collect_inclusive_descendants` has no `visited` set (`mutation.rs:982-992`: a stack, each child
  pushed as `children_iter` yields it). On a cyclic chain `Remove.descendants` gets up to `world.len()` entries per
  corrupt level, with repeats, multiplied per nested level; today it gets up to 10,000 per level. The same kind, a
  different constant (§6 family B). The consumers (live ranges, NodeIterator) test membership, so a repeat changes
  only cost, up to an out-of-memory abort for k ≥ 2 nested corrupt levels (a release abort; ruled by PM 1579 Q1
  (a)). **PR-1 changes only the constant; the property is the same as at base. Receiver:
  `#11-hand-rolled-sibling-loop-bounds` (PM 1579 Q1), which also takes the vertical cycle and the k-level blow-up of
  `collect_inclusive_descendants`.** No `visited` set goes into PR-1.
- DIR × SKIP: a host whose shadow root is stored **last** loses its last tree child to the reverse reader at base,
  just as one stored first loses the forward reader's last child (C2). Cell C2r reads it in reverse.
- DIR × ONE: empty. No surface reads the reverse reader to expose a list. Its readers (`traverse_descendants`,
  `subtree_walk`, `lastChild`) expose single nodes or visit order, which WIDTH × DIR covers.
- DIR × LIVE: `adjust_node_iterator_for_removal` seeks the preceding sibling by `children_iter(parent).nth(i)`
  (`crates/dom/elidex-dom-api/src/traversal/node_iterator.rs:172-177`), a forward read used for a backward step
  (cell N1).
- SKIP × ONE: `child_list_uncapped` and the three readers skip the same entities (a `ShadowRoot` component test), so
  no surface counts a shadow root (C2 asserts `children` against the tree children).
- SKIP × LIVE: `collect_inclusive_descendants` walks the light tree through `children_iter`, so a removed host's
  shadow tree is not in `Remove.descendants`, at base and after. PR-1 does not change which entities are in the
  snapshot, only how many siblings per level. Empty as a change.
- ONE × LIVE: the snapshot and `childNodes` now list the same children of each removed node (C6 against the tree).

## §3. Spec coverage map

Every row is touched **by consequence** of §0.1 rows 1-3: no row's algorithm text is edited. "Full enum?" answers
whether §5 lists every production reader on that row's path. Rows whose sites `tidx` moves to `child_list_uncapped`
(DOM §4.2 *length*, DOM §5.6 stringification / `deleteContents()` / *extract* / *insert*, Selection API
`containsNode()`) are not on PR-1's path at its base and are not rows here; their cells are adopted (§7).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §1.1 Trees | *child*, *descendant*, *index*, *tree order* | any width | `children_iter` / `children_iter_rev` / `children` | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *ensure pre-insert validity* steps 8.1, 9.1, 11 | parent is a document | `validate_document_element_constraint` (6 reads) | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *replace all* steps 1, 5 | removedNodes = all children | `apply_set_inner_html` (`html_fragment.rs:104`); title setter | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *insert* step 7.7 ("for each shadow-including inclusive descendant … in shadow-including tree order") | connected custom elements | `CustomElementReactionConsumer` via `for_each_shadow_inclusive_descendant` | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *remove* (live range and NodeIterator hooks) | inclusive descendants of node | `collect_inclusive_descendants` → `MutationEvent::Remove.descendants` | ✓ | yes |
| WHATWG DOM §4.2.4 Mixin NonElementParentNode | *get an element by ID* | first in tree order | `traverse_descendants` / `find_by_id` | ✓ | yes |
| WHATWG DOM §4.2.6 Mixin ParentNode | `childElementCount` getter | — | `tree_nav.rs:456-459`; VM `parentnode.rs:202-209` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | *clone a node* step 5, *clone the children* step 1; step 6.7 | each child; shadow root's children | `clone_children_recursive`; `clone.rs:299`, `:446` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | *equals* | same number of children; child at identical index | `nodes_equal` (`equality.rs:94-95`) | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | *string replace all* | all children replaced | `elidex-form` `submit.rs:517` (`replace_children_with_text`, the output reset) | ✓ | yes |
| WHATWG DOM §4.5 Interface Document | `doctype` getter | the child that is a doctype | `char_data/doctype.rs:17` (`find_doctype`) | ✓ | yes |
| WHATWG DOM §4.8 Interface ShadowRoot | *shadow-including inclusive descendant*, *shadow-including tree order* | — | `for_each_shadow_inclusive_descendant` (width only) | ✓ | yes |
| WHATWG DOM §4.11 Interface Text | *descendant text content* | all Text descendants | `collect_text_recursive` (`element/tree.rs:276`) | ✓ | yes |
| WHATWG DOM §4.11 Interface Text | *child text content* | Text children of a `script` | `elidex-navigation` `resource.rs:46` (`collect_text_content`) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | *live range pre-remove steps* 4-5 | boundary in an inclusive descendant | the `Remove.descendants` snapshot | ✓ | yes |
| WHATWG DOM §6.1 Interface NodeIterator | *adjust a node pointer* steps 2.1, 3 | following / preceding node | `node_iterator.rs:172`, `:176` | ✓ | yes |
| WHATWG HTML §2.4.3 Document base URLs | first `base` element in tree order | — | `document_base.rs:84`, `:135` via `subtree_walk` | ✓ | yes |
| WHATWG HTML §3.1.7 DOM tree accessors | *the html element*, *the body element*, *the title element*, `document.title` setter | first matching child | `first_child_with_tag`; `document_props.rs:168`, `:190`, `:350`; `walk.rs:562`, `:573` | ✓ | yes |
| WHATWG HTML §4.2.6 The style element | *update a style block* (which `style` elements the load finds) | — | `resource.rs:97` (`collect_styles`) | ✓ | yes |
| WHATWG HTML §4.6.8.11 Link type "manifest" | the `link rel=manifest` the load finds | — | `loader.rs:319`, `:321` (`extract_manifest_url`) | ✓ | yes |
| WHATWG HTML §4.8.4.3.5 Updating the image data | *update the image data* (which `img` elements the load finds) | — | `resource.rs:220` (`collect_images`) | ✓ | yes |
| WHATWG HTML §4.9.1 The table element | `tHead` getter ("the first thead element child"), `tBodies`, `rows`; section insert position | first matching child | `table_mutation/mod.rs:83`, `:105`, `:159` | ✓ | yes |
| WHATWG HTML §4.9.5 The tbody element | `rows`, `deleteRow(index)` | index into the section's rows | `table_mutation/mod.rs:317` (`collect_section_rows`) | ✓ | yes |
| WHATWG HTML §4.9.8 The tr element | `cells`, `deleteCell(index)` | index into the row's cells | `table_mutation/mod.rs:324` (`collect_row_cells`) | ✓ | yes |
| WHATWG HTML §4.10.4 The label element | *labeled control* | first labelable descendant in tree order | `label.rs:93` | ✓ | yes |
| WHATWG HTML §4.10.5.3.9 The list attribute | *suggestions source element* | first element in tree order with that ID | `input.rs:771` | ✓ | yes |
| WHATWG HTML §4.10.12 The output element | reset algorithm step 1 ("String replace all with this element's default value") | — | `submit.rs:517` | ✓ | yes |
| WHATWG HTML §4.11.1 The details element | *ensure details exclusivity by closing other elements if needed* | — | `details_exclusion.rs:71` via `subtree_walk` | ✓ | yes |
| WHATWG HTML §4.11.2 The summary element | *summary for its parent details* (the first `summary` child) | — | `focus/predicate.rs:139` | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | *prepare the script element* (which scripts the load finds) | — | `resource.rs:179`, `:46` | ✓ | yes |
| WHATWG HTML §4.13.4 The CustomElementRegistry interface | *upgrade particular elements within a document* step 1 (shadow-including descendants, shadow-including tree order); `upgrade(root)` step 1 | — | custom-elements registry / VM `lookup.rs:159` (`for_each_shadow_inclusive_descendant`) | ✓ | yes |
| WHATWG HTML §7.4.6.4 Scrolling to a fragment | *find a potential indicated element* step 1 | first in tree order | `scroll.rs:261`, `:265` | ✓ | yes |
| WHATWG HTML §8.1.8.1 Event handlers | *event handler content attribute* (an element's `on…` attributes take effect) | inserted subtree (an elidex mechanism, slot `#11-eh-attrs-creation-time-call-sites`) | `event_handler_consumer.rs:456` (`handle_insert` via `traverse_descendants`) | ✓ | yes |
| WHATWG HTML §8.5.5 The innerHTML property | *filter and set HTML* step 2; getter → *fragment serializing algorithm steps* | — | `html_fragment.rs:104`; `markup.rs:249` | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | step 5 "For each child node of the node, in tree order" | — | `markup.rs:249`, `:353`, `:451`, `:459` | ✓ | yes |
| CSS Selectors L4 §13.2 :empty pseudo-class | — | — | `matching.rs:152` | ✓ | yes |
| CSSOM §6.2 CSS Style Sheet Collections | *document or shadow root CSS style sheets* | — | `cssom_sheet.rs:844` | ✓ | yes |
| CSS Display L4 §1 Introduction | *box tree*: "for each element, CSS generates zero or more boxes" | — | `composed_children` (21 calls); render `walk.rs:770`; layout `layout/mod.rs:235` | ✓ | no |
| CSS Shadow L1 §4.1 Flattening the DOM into an Element Tree | *flat tree* | — | `composed_children` | ✓ | no |
| CSS Positioned Layout L3 §2 Choosing A Positioning Scheme: position property | *absolute positioning containing block* | abspos descendants of a containing block | layout-block `positioned/mod.rs:194` (`collect_inner`) | ✓ | no |
| CSS 2 §E Elaborate description of Stacking Contexts | *Painting order* step 8: "All positioned descendants with 'z-index: auto' or 'z-index: 0', in tree order" | non-stacking-context descendants | layout-block `paint_order.rs:143` (`bubble_up`) | ✓ | no |

**Breadth**: K=8 specs, M=41 entries (the preflight's count is §12 U-7).
**Split decision**: thresholds (`.claude/skills/elidex-plan-review/SKILL.md:47`): K≥6 **or** M≥30 → split default;
K≥4 **or** M≥20 → split recommended. PR-1 is at the split default. The split has been decided by PM 1570 (1): the
slot splits by invariant into PR-1 and PR-2 (§1), and PR-1 is defined as the budget, `children` as `collect`, and
the cells. The breadth is that of the *readers of one accessor*, not of the edit: the edit is in one file of one crate
and changes no consumer's text, and a further split by row would need a capped entry beside the uncapped one (§1).
The rows are in the map so that each has a cell (§7), not because each is edited.

Every section number and title above was looked up with `.claude/tools/webref` on 2026-12-06 (`heading`, `dfn`);
the quoted prose in §0.4, §2, §5.3 and §7 is from `webref body` (`dom concept-tree-child`, `concept-tree-index`,
`concept-node-ensure-pre-insertion-validity`, `concept-node-replace-all`, `concept-node-insert`,
`nodeiterator-pre-removing-steps`, `live-range-pre-remove-steps`, `concept-node-clone`, `concept-node-equals`,
`concept-descendant-text-content`, `get-an-element-by-id`, `dom-parentnode-childelementcount`,
`concept-shadow-including-tree-order`; `html set-and-filter-html`, `html-fragment-serialisation-algorithm`,
`the-body-element-2`, `find-a-potential-indicated-element`, `the-output-element`,
`upgrade-particular-elements-within-a-document`, `dom-table-thead`; `selectors-4 empty-pseudo`;
`css-display-4 box-tree`; R2: `CSS2 elaborate-stacking-contexts`, whose *Painting order* subsection holds step 8
as quoted in the §E row; webref indexes no section number below §E, so the subsection is cited by its title, not
as "§E.2"). Looked up by `dfn` / `heading` only, prose not read: HTML §2.4.3, §4.2.6, §4.6.8.11,
§4.8.4.3.5, §4.9.1 (`tBodies`, `rows`), §4.9.5, §4.9.8, §4.10.4, §4.10.5.3.9, §4.11.1, §4.11.2, §4.12.1.1, §8.1.8.1;
DOM §4.4 *string replace all*, §4.5 `doctype`, §4.11 *child text content*; CSSOM §6.2; CSS Shadow L1 §4.1;
CSS Positioned Layout L3 §2 (`css-position-3`). HTML §4.10.12's reset algorithm steps 1-2 were read with
`webref body html the-output-element` for R2 (§0.3 row 10, §7 T10).

### §3.1 User-input touch audit

- Every row marked "yes" is reachable from script or markup: the width is the author's (`append` in a loop, or a
  parsed document with more than 10,000 siblings).
- **Exposure removed by PR-1**: none in kind. The script-reachable panic of the same-container child span is removed by
  `tidx`, which lands first (§0.2); what it does to the embedder is `tidx` §11 Q-S1.
- **Exposure added**: none in kind. A page can already make any reader O(children) below 10,000; above it the
  readers now do the work the algorithm asks for. Memory: the largest new transient is a `Vec<Entity>` of the
  parent's children, which `child_list_uncapped` callers already allocate today. Corrupt chains: §6.
- **Cost class per consumer (why "none in kind").** Uncapping changes a consumer's class only if it does more than
  O(1) work per yielded child beyond its own per-node work (an O(w²) consumer, e.g. a `nth(i)` inside a loop over
  the same list). Read for this memo, each is one pass over the list, so O(w) per call for a flat reader and
  O(subtree) for a descend-walker: pre-insert validity (`child_node/mod.rs:96-226`, one pass per check); NodeIterator
  (`node_iterator.rs:172-177`, two `nth` per removal, O(index)); `table_mutation/mod.rs:317`, `:324` (collect once,
  then index, `:464-545`); `html_fragment.rs:104` and `submit.rs:517` (one snapshot, then one `remove_child` per
  child in snapshot order); `element/tree.rs:268-285`, `equality.rs:63-100`, `subtree_walk.rs:25-95`,
  `walkers.rs:55-222`, `:466-500`, `tree/mutation.rs:915-995`, `tree_clone.rs:289-325`,
  `positioned/mod.rs:170-200`, `paint_order.rs:115-150`, `cssom_sheet.rs:828-847`, style `walk.rs:556-576`, render
  `walk.rs:768-776`. **Not checked for class**: the other sites of §5.3 (the script listed their lines; their
  functions were not read, U-6) and the nine `composed_children` consumers §6 lists as unread. The code PR reads
  each of them and records its family and cost class, or names the cell that covers it (§10 item 11); the
  wall-clock measurement (§7 Cost) times only the new tests.
- Adjacent pre-existing code: the unbounded hand-rolled loops of §0.3 row 2 are unchanged: exposure neither grows
  nor shrinks.

## §4. Mechanism

### §4.1 The edit

```rust
// navigation.rs — the one budget, the expression #863 gave index_in_parent.
pub fn children_iter(&self, parent: Entity) -> ChildrenIter<'_> {
    let next = self.read_rel(parent, |rel| rel.first_child);
    ChildrenIter { dom: self, next, remaining: self.world.len() as usize }
}
// children_iter_rev: the same, from last_child.
pub fn children(&self, parent: Entity) -> Vec<Entity> {
    self.children_iter(parent).collect()
}
```

The two iterators' `next` (`ChildrenIter` and `ChildrenIterRev`, `dom/mod.rs:897-947`) are unchanged: they already stop when
`remaining` reaches 0. Exhaustion stays silent (the iterator ends), as today; a reader that needs a verdict on a
broken chain uses the checked family (§0.3 row 7). `index_in_parent` answers `None` on exhaustion because its
answer is one number that would be wrong; a list reader's prefix is still a list of real children. No new symbol,
no new type, no helper for the budget expression (three uses of `self.world.len()` in one file do not earn one).

`MAX_ANCESTOR_DEPTH` stays exported: it still bounds depth walks (66 production lines in 29 files name it, verified 2026-12-06 via
`python3 prodsites.py 'MAX_ANCESTOR_DEPTH'`). `navigation.rs` stops importing it only if no other use remains in
that file (it has 8 mentions today; the code PR lets the compiler say).

### §4.2 Names

PR-1 changes no name. `children_iter` / `children_iter_rev` (lazy, borrowing the DOM) and `children` (an owned snapshot,
now `children_iter(..).collect()`) keep their roles: a loop that mutates must take the owned snapshot, the borrow-level
reason for two shapes of one walk. Which names survive the convergence with `child_list_uncapped` is PR-2's (§1.1);
R0's lens table on it (§4.2 at `2350077a`) is PR-2's input, not a decision of this memo.

### §4.3 ECS-native / layering check

The child list stays a read over `TreeRelation` components; nothing is cached, no side-store appears, no component
is added. `elidex-ecs` owns the accessor; `elidex-dom-api`, `elidex-script-session` and the others only call it.

## §5. Populations

### §5.0 Method

Production = not in a test path and not inside a file's inline test module, and not a comment line. The script
below is the method (path rule, inline-module rule, comment rule); run from the repo root at `78c34407`.
**Every count in §5 was measured at `78c34407` and is recounted by the code PR at its own base**, which contains
`tidx`. `tidx` moves seven of the width-sensitive calls below (groups 1 and 10 of §5.3) to `child_list_uncapped`
and adds child_list_uncapped readers. The latter matters to PR-2's population (§1.1).

```python
# prodsites.py <perl-regex> [prod|test|comment]
import os, re, subprocess, sys
pattern, mode = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else "prod")
TEST_NAME = re.compile(r"^(tests\.rs|tests_.*\.rs|.*_tests(_.*)?\.rs|test_.*\.rs|.*_test_support\.rs)$")
def test_path(p):
    return "/tests/" in p or "/benches/" in p or bool(TEST_NAME.match(os.path.basename(p)))
starts = {}
def inline_test_start(p):  # first column-0 `#[cfg(test)]` (+ attributes) followed by `mod x {`
    if p not in starts:
        lines, start = open(p).read().split("\n"), None
        for i, line in enumerate(lines):
            if line == "#[cfg(test)]":
                j = i + 1
                while j < len(lines) and lines[j].startswith("#["):
                    j += 1
                if j < len(lines) and re.match(r"(pub(\(.*\))? )?mod \w+ \{", lines[j]):
                    start = i + 1
                    break
        starts[p] = start
    return starts[p]
hits = subprocess.run(["git", "grep", "-n", "-P", pattern, "--", "crates/**/*.rs"],
                      capture_output=True, text=True).stdout.splitlines()
out = {"prod": [], "test": [], "comment": []}
for hit in hits:
    path, line, text = hit.split(":", 2)
    start = inline_test_start(path)
    if test_path(path) or (start and int(line) > start):
        out["test"].append(hit)
    elif text.lstrip().startswith("//"):
        out["comment"].append(hit)
    else:
        out["prod"].append(hit)
print("\n".join(out[mode]))
print({k: (len(v), len({h.split(":")[0] for h in v})) for k, v in out.items()}, file=sys.stderr)
```

Controls (run): `html_fragment.rs:104` is classified production and the 24 `.children(` / `child_list_uncapped(`
hits after that file's `mod tests` (`:286`) are classified test; `crates/layout/elidex-layout/src/hit_test.rs` (a
production file with "test" in its name) is classified production. `git grep -P` is used because `git grep -E`
answers 0 for `\b` in this environment (met while deriving: the first wrapper count was a silent 0).

Raw counts the brief gave, re-measured at `78c34407`: `git grep -n 'child_list_uncapped' -- crates | wc -l` → 37
lines, `-l` → 15 files (matches); `git grep -n -P '\bchildren_iter(_rev)?\(' -- crates | wc -l` → 121 lines, `-l` →
46 files (the brief's 122 is the `-E` pattern without `\b`, which also matches the test name
`shadow_root_not_in_children_iter()`).

### §5.1 The capped readers' production calls: 75

| Pattern | prod (lines, files) | of which definitions | calls |
|---|---|---|---|
| `\bchildren_iter\(` | 58, 27 | 1 | 57 |
| `\bchildren_iter_rev\(` | 7, 5 | 1 | 6 |
| `\.children\(` | 12, 8 | 0 | 12 |

75 calls verified 2026-12-06 via `python3 prodsites.py '\b(children_iter|children_iter_rev)\(|\.children\('` (77
lines, minus the two `pub fn` lines). By crate: elidex-ecs 11, elidex-dom-api 43, elidex-navigation 6, elidex-js 4,
elidex-style 2, elidex-layout-block 2, elidex-script-session 2, and one each in elidex-render, elidex-css,
elidex-form, elidex-layout, elidex-wpt. Test side: 53 + 0 + 308 lines (in 16, 0 and 39 files).

**11 calls read only the first (or last) child and are unchanged in behaviour** (`.next()`; verified 2026-12-06
by `python3 prodsites.py '\bchildren_iter(_rev)?\(' | grep -c '\.next()'` → 11). A budget of 10,000 or of
`world.len()` cannot matter to one step: at most one stored shadow root precedes the first tree child.

| Site | Reads | Why width cannot matter |
|---|---|---|
| `child_node/mutations.rs:70` | is the temp fragment empty | first child only |
| `child_node/mutations.rs:112` | viable next sibling when no previous exists | first child only |
| `child_node/mutations.rs:282` | `prepend`'s reference child | first child only |
| `element/select.rs:318` | is the temp fragment empty | first child only |
| `element/table_mutation/mod.rs:79` | caption insert position | first child only |
| `element/tree.rs:464` | `afterbegin` reference child | first child only |
| `range/mod.rs:487` | first child in the preorder step | first child only |
| VM `host/node_proto.rs:358` | `firstChild` | first child only |
| VM `host/node_proto.rs:367` | `lastChild` | last child only (reverse reader's first step) |
| VM `host/node_proto.rs:611` | `hasChildNodes()` | first child only |
| `script-session mutation/child_list.rs:182` | last child as the previous sibling of an append | last child only |

(dom-api paths are under `crates/dom/elidex-dom-api/src/`.) The other **64 calls are width-sensitive** at
`78c34407`; at PR-1's base, after `tidx`, 57 are predicted (§5.0). **Reconciled (R1 Axis 5):** 64 + 11 = 75. The
re-review re-ran §5.0's script at `78c34407` and matched every site against the reviewer sweeps' lists: dom-api 43
(36 width-sensitive + 7 first / last child) and the other crates 32 (27 + 4 + 1, the one being `harness.rs:136`, a
tool), zero site differences. The sweeps' tallies (58 / 15) were miscounts of the same rows; PM 1579 corrects
PM 1563's 58 / 15 to 64 / 11 (§12 U-1, closed).

### §5.2 Capped wrappers: readers that pass the truncation on

Six in `elidex-ecs` (the brief's) and one family in `elidex-dom-api` (found here). Caller counts are production
calls, verified 2026-12-06 via `python3 prodsites.py '\b<name>\('` minus the definition.

| Wrapper (site) | Truncates | Production callers |
|---|---|---|
| `clone_children_recursive` (`tree_clone.rs:308`) | trailing children of every cloned node | `clone_subtree` paths (1 internal call) |
| `for_each_shadow_inclusive_descendant` (`walkers.rs:75`, `:80`) | trailing light and shadow children | 7 calls: `elidex-custom-elements` `consumer.rs:327`, `:356`, `registry.rs:368`; dom-api `tree_nav.rs:56`; `elidex-form` `init.rs:116`, `reconciler.rs:90`; `elidex-html-parser` `element_init.rs:66`; VM `custom_elements/lookup.rs:159` (8 lines with the VM one) |
| `traverse_descendants` (`walkers.rs:485`, `:490`) and `find_by_id` (`:498`) | **leading** children (reverse reader) | `traverse_descendants`: 6 external calls (dom-api `document.rs:40`, `:80`; `elidex-form-core` `input.rs:771`; `elidex-form` `label.rs:93`; script-session `event_handler_consumer.rs:456`; `elidex-shell` `content/scroll.rs:265`) + `find_by_id`'s own. `find_by_id`: `document.rs:111`, `scroll.rs:261` |
| `collect_inclusive_descendants` (`tree/mutation.rs:987`) | trailing children at every level of a removed subtree | 1: `fire_after_remove` → `MutationEvent::Remove.descendants` (`:929`) |
| `composed_children` (`shadow.rs:363`, `:371`) | trailing children of the shadow root or the element | 21 calls in 14 files (verified 2026-12-06): render `builder/inline.rs:216`, `builder/walk.rs:228`; style `slot.rs:73`; a11y `names.rs:126`, `tree.rs:49`, `:133`; layout-block `block/children/helpers.rs:382`, `block/children/shift.rs:222`, `helpers.rs:361`, `:386`, `inline/collect.rs:311`, `inline/mod.rs:513`, `positioned/layout.rs:546`; layout-table `grid.rs:156`, `:210`, `:282`, `:400`, `:480`; layout `hit_test.rs:211`, `:260`, `layout/anonymous_table.rs:104` |
| `first_child_with_tag` (`navigation.rs:284`) | a match past 10,000 siblings | `document_props.rs:146`; VM `document_accessors.rs:78` |
| dom-api `subtree_walk` (`subtree_walk.rs:36`, `:76`: `walk_inclusive`, `walk_inclusive_until`, `walk_inclusive_filtered_until`) | **leading** children (reverse reader) | `element/details_exclusion.rs:71`; `element/document_base.rs:84`, `:135` |

`nodes_equal` (`equality.rs:94-95`) is a direct reader, listed in group 12.

### §5.3 The 64 width-sensitive calls by severity (at `78c34407`)

Highest first. "Verified" = this memo's author read the site at `78c34407` (not a reviewer's report). Groups 1 and
10 are `tidx`'s sites; at PR-1's base they read `child_list_uncapped` (§0.2) and leave PR-1's population.

1. **PANIC** (`tidx`'s; gone at PR-1's base) — `range/mutation.rs:30-31` (`to_string`), `:190-192`
   (`delete_contents`), `:337-339` (`extract_contents`): `children[self.start_offset..end.min(children.len())]` over
   the capped list, the start not clamped; and `:450-451` (`insert_node`'s reference child). 4 calls.
2. **PAGE LOAD** — `elidex-navigation` `resource.rs:46` (`collect_text_content`), `:97` (`collect_styles`), `:179`
   (`collect_scripts`), `:220` (`collect_images`); `loader.rs:319`, `:321` (`extract_manifest_url`). A script,
   stylesheet or image after 10,000 siblings is never loaded. Sites listed by the script; the four `collect_*`
   functions recurse by `children_iter` (read at their call lines). 6 calls.
3. **layout / render / a11y** — through `composed_children` (§5.2), and direct: layout-block
   `positioned/mod.rs:194` (`collect_inner`), `paint_order.rs:143` (`bubble_up`); layout
   `layout/mod.rs:235` (`publish_relative_offset`); render `builder/walk.rs:770` (`is_cell_empty`). 4 direct
   calls + the wrapper's 2 (`shadow.rs:363`, `:371`) = 6 calls.
4. **innerHTML setter** — script-session `mutation/html_fragment.rs:104` (`apply_set_inner_html`): `removed` is
   the capped list, so children past 10,000 stay and the new nodes are appended after them. **Verified.** 1 call.
5. **pre-insert validity** — `child_node/mod.rs:105`, `:143`, `:164`, `:176`, `:190`, `:215`: "parent has an
   element child" / "a doctype child" / the fragment's "more than one element child or has a Text node child" are
   decided on the first 10,000 children, so a second document element or doctype is accepted. **Verified.**
   6 calls.
6. **serialization and text** — `element/markup.rs:249`, `:353`, `:451`, `:459`; `element/tree.rs:276`
   (`collect_text_recursive`). 5 calls.
7. **clone** — `tree_clone.rs:308` (wrapper); `node_methods/clone.rs:299` (shadow root's children), `:446`
   (template contents). 3 calls.
8. **`traverse_descendants` users** (§5.2): `getElementById`, label's labeled control, `input.list`,
   scroll-to-fragment, event-handler attributes. **Verified** (the wrapper: the reverse read drops the head).
   2 calls.
9. **`for_each_shadow_inclusive_descendant` users** (§5.2): custom-element callbacks and upgrade, form init and
   reconcile, the parser's post-pass. **Verified** (the wrapper). 2 calls.
10. **Range / Selection conversions** (`tidx`'s; read `child_list_uncapped` at PR-1's base) — `range/mod.rs:385`
    (`child_index`), `:406` (`node_length`); `selection.rs:825` (`node_fully_contained`). 3 calls.
11. **NodeIterator pre-remove** — `traversal/node_iterator.rs:172`, `:176`: `nth(removed_index)` /
    `nth(removed_index − 1)` answer `None` past the cap, so a removal after index 10,000 collapses the reference
    to the root. **Verified.** 2 calls.
12. **lower** — `equality.rs:94`, `:95` (`isEqualNode`); `tree_nav.rs:457` and VM `host/parentnode.rs:204`
    (`childElementCount`); `elidex-css` `selector/matching.rs:152` (`:empty`); `elidex-form` `submit.rs:517`
    (output reset); `char_data/doctype.rs:17`, `document_props.rs:168`, `:190`, `:350` (doctype, body, the
    children getter's first element, title setter); `elidex-style` `walk.rs:562`, `:573` (html / body lookup);
    `table_mutation/mod.rs:83`, `:105`, `:159`, `:317`, `:324`; `cssom_sheet.rs:844` (`styleSheets`);
    `focus/predicate.rs:139` (first `summary`); `first_child_with_tag` (`navigation.rs:284`, wrapper);
    `collect_inclusive_descendants` (`tree/mutation.rs:987`, wrapper, cell C6); `subtree_walk.rs:36`, `:76`
    (details exclusivity, base URL); `elidex-wpt` `harness.rs:136` (a tool). 24 calls.

Sum: 4 + 6 + 6 + 1 + 6 + 5 + 3 + 2 + 2 + 3 + 2 + 24 = 64, each call in exactly one group (the 11 first / last-child
calls of §5.1 are in none). The population of record is the script's output:
`python3 prodsites.py '\b(children_iter|children_iter_rev)\(|\.children\('`, minus the 2 definitions and the 11
sites of §5.1; PR-1's population is that output at its base.

### §5.4 `child_list_uncapped`

Moved to PR-2 (§1.1). PR-1 renames none of its calls.

### §5.5 Text that states the cap or the split

Found by
`git grep -n -E 'children_iter|children\(|ChildrenIter|sibling (walk|cap)|breadth' -- 'crates/**/*.rs' | grep -E 'cap|truncat|10[_,]?000|MAX_ANCESTOR'`
(18 lines) and `git grep -n 'child_list_uncapped' -- crates` (the comment lines), then split by one test: is the
text false at PR-1's head?

**PR-1 rewrites** (false once the three readers are uncapped):

- `navigation.rs:346-353` (`children`), `:399-403` (`children_iter`), `:413-418` (`children_iter_rev`);
  `dom/mod.rs:917-924` (`ChildrenIterRev`). The new docs cite WHATWG DOM §1.1 Trees, *child* ("an ordered set of
  objects", no bound), and mark the `world.len()` corrupt-chain bound as **elidex-defined** (§0.1 row 5).
- `navigation.rs:372-382` (`child_list_uncapped`): "unlike `children` / `children_iter`, which truncate a very
  wide child list". The rewrite says it returns the same list as `children` on a well-formed chain and differs only
  on a corrupt chain (it stops at the first repeat). It also names the slot that decides it,
  `#11-capped-child-reader-width` (PR-2), as the receiver (CLAUDE.md: TODO 先送り禁止).
- `tree/walkers.rs:171` (`#11-capped-walker-deep-element-processing`: "the capped
  `for_each_shadow_inclusive_descendant` and this uncapped walk coexist only until that slot's PR…"): it stays true
  for depth and is reworded for width.
- `tree/teardown.rs:230-234` ("not the `MAX_ANCESTOR_DEPTH`-capped `children` / `for_each_shadow_inclusive_descendant`").
- dom-api `range/mutation.rs:459-463`, `:568-572` ("NOT `children_iter`, which truncates at `MAX_ANCESTOR_DEPTH`").
- dom-api `focus/delegate.rs:190-193`, `:228-230` ("the `MAX_ANCESTOR_DEPTH`-capped `children_iter`").
- script-session `mutation/html_fragment.rs:323-324`, inline test: "PM 1429: the writer currently leaves one child at
  this width (#11-capped-walker-deep-element-processing, L3)". After PR-1 the writer leaves none; the assertion
  beside it (`removed_nodes` + the physical children = the original children) still holds, so only the comment
  changes.
- test comments: script-session `mutation/tests.rs:840-844` ("not the 10k-capped `children_iter`");
  elidex-ecs `dom/tests/destroy.rs:443-446` ("`children` / `children_iter` cap the *sibling* walk").
- VM `tests_html_select_proto.rs:812-816`: it says the option ceiling is "coupled to the `children_iter` walk
  limit". The ceiling is `MAX_OPTIONS` = 100,000 in `element/select.rs:48` since #863, and the test's value
  2³² − 1 exceeds either, so only the comment changes.

**PR-2's** (true until `child_list_uncapped` is deleted; they name it or its "uncapped" contrast):
`tree/walkers.rs:108`, `:164`; `tree/teardown.rs:386`; `tree_clone.rs:291-292` (reads true; checked only);
script-session `mutation/child_list.rs:520`; dom-api `range/tests.rs:257-261`.

Plan memos under `docs/plans/` that name `child_list_uncapped` (19 lines in 10 files:
`git grep -n 'child_list_uncapped' -- ':!crates'`) are records and are not edited, except the erratum of §0.1 row 8.

### §5.6 Intentional reliance on the cap

Searched: tests naming `MAX_ANCESTOR_DEPTH` (verified 2026-12-06: `python3 prodsites.py 'MAX_ANCESTOR_DEPTH' test` → 53 lines in 16
files) and tests built at the boundary
(`python3 prodsites.py '10_?00[0-9]|9_?999|MAX_ANCESTOR_DEPTH *[-+] *[0-9]' test`), each read against the child
readers.

**Must change (3 assertions, 2 files; verified by reading): 2 rewritten, 1 deleted.**

- `crates/core/elidex-ecs/src/dom/tests/structural_edges.rs:301`:
  `assert_eq!(dom.children(host), lights[..MAX_ANCESTOR_DEPTH])` → the full `lights`.
- `structural_edges.rs:317`: `assert_eq!(dom.children(owner), visible[..MAX_ANCESTOR_DEPTH - 1])` (the stored
  internal root "consumes one physical step") → the full `visible`; the comment at `:311` goes with it.
- `crates/core/elidex-ecs/src/dom/tests/destroy.rs:462-466`: `dom.children(root).len() == MAX_ANCESTOR_DEPTH`,
  "the capped enumerator truncates (contrast)" → deleted with the contrast. Reason for deleting rather than
  rewriting to `MAX_ANCESTOR_DEPTH + 5`: on this well-formed chain the rewritten assertion would duplicate the guard
  just above it (`:457-461`, `child_list_uncapped(root).len() == MAX_ANCESTOR_DEPTH + 5`, the same list after PR-1)
  and cell C1 (the full width of `children`). The `:457-461` assertion stays as written (its rename is PR-2's). So
  M3 reds the 2 rewritten assertions, not 3 (§7).

**Checked, no change in expected value**: the breadth cells that already expect the full width
(`tests/traversal.rs:299-317`, `tests/adopt_on_insert.rs:409-440`, `tests/template_owner.rs:191-222`,
`tests_bind.rs:144-166` U11, `focus/tests.rs:718-739`, `char_data/tests/document_props.rs:376-386`,
`table_mutation/tests.rs:193-209`, `tests_select.rs:391-393`, `elidex-style` `tests/shadow_compat.rs:497-`,
`:592-`); the depth cells (unrelated). **Production code that relies on the width cut on purpose: none found.**
The only production comment that ties a limit to the reader's cap is the stale select comment of §5.5.

### §5.7 Neighbour population (for the receiver of §0.3 row 2)

`python3 prodsites.py '\bget_(next|prev)_sibling\('` → 63 production lines in 23 files (verified 2026-12-06). Not
classified here; input for `#11-hand-rolled-sibling-loop-bounds`.

## §6. Corrupt-tree behaviour and cost

A corrupt chain is a stored link state the mutation API does not produce (tests make one with raw world writes).
No path from script to one is known to this memo; §12 U-5 gives the evidence (only three elidex-ecs files write
sibling links) and what it does not prove.

PR-1 changes the corrupt-chain cost only of the readers whose budget it changes, i.e. the consumers of
`children_iter` / `children_iter_rev` / `children`. `child_list_uncapped`'s callers are unchanged (their family is
PR-2's input, §1.1).

| Family (consumers of the three readers) | Members | Today, on a cyclic chain | After PR-1 |
|---|---|---|---|
| A. flat readers: one child list, no descent | pre-insert validity (`child_node/mod.rs`), `childElementCount`, `:empty`, `first_child_with_tag`, the doctype / body / title readers, `table_mutation` (`:83`-`:324`), NodeIterator `nth`, `focus/predicate.rs:139`, `html_fragment.rs:104` (`apply_set_inner_html`), `elidex-form` `submit.rs:517` (`replace_children_with_text`), `elidex-style` `walk.rs:562`, `:573` (html / body lookup), render `builder/walk.rs:770` (`is_cell_empty`); the flat `composed_children` consumers are in the unread list below | ≤ 10,000 steps per call, entries repeat | ≤ `world.len()` steps per call: **constant 10,000 → `world.len()`**, linear in the world |
| B. descend-walkers with no `visited` set and no depth bound | `collect_inclusive_descendants` (`Remove.descendants`), `traverse_descendants` / `find_by_id`, dom-api `subtree_walk` family, `clone_children_recursive`, dom-api `node_methods/clone.rs:299`, `:446` (each child cloned with subtree true through `clone_recording` → `clone_subtree`, `clone.rs:335`), `nodes_equal` (`equality.rs:63-`), `collect_text_recursive` (Rust recursion), `markup.rs` serialization, `elidex-navigation` `collect_text_content` / `collect_styles` / `collect_scripts` / `collect_images`, dom-api `styleSheets` (`cssom_sheet.rs:828-847`, `walk_styles_inner`, Rust recursion), layout-block `shift_descendants_inner` (`block/children/shift.rs`: a stack loop at `:153` that descends at `:222` through `composed_children`; entered from layout `layout/mod.rs:235` (`publish_relative_offset`, a direct `children_iter` read) and layout-block `inline/mod.rs:513`) | each repeat is descended again: ≤ 10,000 × subtree per corrupt level, multiplied per nested corrupt level (≤ 10,000^k) | **multiplicative**: ≤ `world.len()` × subtree per corrupt level, ≤ `world.len()`^k for k nested corrupt levels. The same kind, a different constant. **PR-1 changes only the constant; the property is the same as at base. Receiver: `#11-hand-rolled-sibling-loop-bounds` (PM 1579 Q1), which also takes the vertical cycle and the k-level blow-up of `collect_inclusive_descendants`** (§0.3 row 2) |
| C. descend-walkers with a depth bound but no `visited` set | `for_each_shadow_inclusive_descendant` (`depth > MAX_ANCESTOR_DEPTH`, `walkers.rs:65`); layout-block `collect_inner` (`MAX_LAYOUT_DEPTH`, `positioned/mod.rs:191`), `bubble_up` (`MAX_ANCESTOR_DEPTH`, `paint_order.rs:140`); `elidex-wpt` `harness.rs:136` (`find_matching`, `MAX_FIND_DEPTH` = 10,000, `:104`, `:126`); the `composed_children` consumers whose guard was read: render `builder/inline.rs:216` (`MAX_INLINE_DEPTH`, `:186`), render `builder/walk.rs:228` (`MAX_ANCESTOR_DEPTH`, `:95`), a11y `names.rs:126` (`MAX_TEXT_DEPTH`, `:115`), a11y `tree.rs:133` (`MAX_WALK_DEPTH`, `:84`), layout-block `helpers.rs:386` (`MAX_LAYOUT_DEPTH`, `:381`), `inline/collect.rs:311` (`MAX_LAYOUT_DEPTH`, `:246`), layout `hit_test.rs:211`, `:260` (through `hit_test_subtree`'s `MAX_LAYOUT_DEPTH`, `:109`) | as B, with k bounded by the depth cap | as B, with k bounded by the depth cap |
| world smaller than 10,000 entities, 3-node cycle, one list | — | 10,000 entries | at most `world.len()` entries (fewer) |
| well-formed list of width w | — | min(w, 10,000) steps | w steps |

The other `composed_children` consumers (§5.2's 21 calls, read for R2 only as far as their enclosing function's
signature and depth mentions): layout-block `block/children/helpers.rs:382` and `positioned/layout.rs:546` carry
`depth + 1` into a child `LayoutInput` (`helpers.rs:313`, `layout.rs:515`), whose guard is the layout dispatch's and
was not read; **not read for their bound or descent** (no depth parameter): style `slot.rs:73`, a11y `tree.rs:49`,
layout-block `helpers.rs:361`, layout-table `grid.rs:156`, `:210`, `:282`, `:400`, `:480`, layout
`layout/anonymous_table.rs:104`. Their family is the code PR's to confirm; PR-1 changes their per-list constant
only, as for every row above.

Not in the table, because PR-1 does not change them: the walkers that own a `visited` set
(`for_each_uncapped_shadow_inclusive`, `for_each_clone_created`, teardown) read `child_list_uncapped`.

Termination argument: `ChildrenIter`'s `next` decrements `remaining` on every stored sibling it visits, yielded or
skipped, and ends at 0; `world.len()` is finite. Soundness of the bound: a well-formed chain visits each live
entity at most once, so it ends before the budget does.

Neighbours on cost: §0.3 rows 1 and 8.

## §7. Cells and mutants

Expected values are spec values (§3, rank (1)) except C3 (**elidex-defined**: the corrupt-chain bound, §0.4 item
4) and H2 (an elidex mechanism, §3's event-handler row). None is taken from another implementation, and none
asserts a known defect as the result.

**Fixtures.** `WIDE` = 10,002 (a local constant in each new file, commented "past the former sibling cap of
10,000"; the cells do not name `MAX_ANCESTOR_DEPTH`, which no longer describes width). Wide parent **WP**: `p` with
`WIDE` children, the first `a`, the last `z`. **Construction is linear**: either one
`insert_children_before(p, &nodes, None)` (as `focus/tests.rs:723-726` does), or `append_child` with no dispatcher
installed (O(1) at the `last_child` link), or from script by `prepend` (index 0). A cell that needs a dispatcher
builds the tree first and installs it after (§0.3 row 1). **Shared fixtures (PM 1567 (4))**: each new file has
one builder per tree shape, and cells that only read (C1 with C9, C4, C8, the T-family getters) share one built tree
per test.

**Adopted from `tidx` (shared-cell rule; not new rows).** These are `tidx`'s cells, already green at PR-1's base.
PR-1 neither copies nor edits them. Their red is `tidx`'s record (PM 1567 (1): the panic's red is cited from it).

| `tidx` cell | What it pins | At PR-1's base and head |
|---|---|---|
| W7b (three tests), E9 | the same-container span: the former panic (R0's P1, E1) | green (`tidx`'s fix) |
| W9 | `insert_node`'s reference child past the former cap (R0's P2) | green |
| W1, W4 | `node_length`; `select_node(z)` (R0's R1) | green |
| W9b, W10 | the boundary at `MAX_ANCESTOR_DEPTH` (used there as the number 10,000) | green; expected values unchanged |

**PR-1's M1 does not reach the adopted cells**: their sites read `child_list_uncapped` from `tidx` on, and PR-1
leaves that reader as it is. After PR-2 renames those sites to the converged reader, M1 reaches them; PR-2's plan
lists them (§1.1).

**`crates/core/elidex-ecs/src/dom/tests/wide_children.rs` (NEW)**, registered in `dom/tests/mod.rs`.

| Cell | Operation | Expected | Predicted at base |
|---|---|---|---|
| C1 | WP: `children(p)`, `children_iter(p)`, `children_iter_rev(p)` | each `WIDE` long; forward first = `a`, last = `z`; reverse = forward reversed | 10,000 each; forward lacks `z`; reverse lacks `a` |
| C2 | host with its shadow root stored first and exactly 10,000 tree children: `children(h)` | 10,000 | 9,999 |
| C2r | host with its shadow root stored **last** and exactly 10,000 tree children: `children_iter_rev(h)` (construction confirmed by the code PR, §12 U-2) | 10,000, the first tree child last | 9,999: the first tree child missing |
| C3 | a 3-child list made cyclic by a raw link write, in a world of fewer than 100 entities: `children_iter(p).count()`, `children_iter_rev` on the mirrored write | terminates; `≤ world.len()`; every cycle member present | 10,000 (red: the bound) |
| C4 | WP with `id="k"` on `a`: `find_by_id(root, "k")`; `traverse_descendants` collecting | `Some(a)`; `WIDE` nodes in tree order | `None`; 10,000 nodes, starting at the third child |
| C5 | WP, and a shadow root with `WIDE` children: `for_each_shadow_inclusive_descendant` | visits all | 10,001 / 10,000 + host |
| C6 | **`Remove.descendants`**: `g` > WP; `DescendantSnapshotHook` (`dom/tests/mutation_hook_specialised.rs:16-32`, which records `Remove`'s `node` and `descendants`) installed after construction; `remove_child(g, p)`. Not `install_mock`: its `MockEvent::Remove` keeps no descendants (`mutation_hook.rs:23-27`; its comment says so, `:68-71`). The hook is private to its file, and so is its `snapshot` field (`mutation_hook_specialised.rs:16-18`). C6 reuses it and adds no second copy: **the struct and its `snapshot` field are made `pub(super)`** (as `install_mock` is, `mutation_hook.rs:163`), and C6 installs it as the file's own tests do (`hook.snapshot.clone()`, then `set_mutation_dispatcher`, `:51-53`, `:85-87`). Chosen over a `pub(super)` installer returning the `Arc` because the file's two tests would keep the inline form beside the installer (two ways to install one hook) | the event's `descendants` has `WIDE + 1` entries and contains `z` | 10,001 entries, no `z` |
| C7 | `clone_subtree` of WP | the clone has `WIDE` children | 10,000 |
| C8 | two WPs equal except the last child's data: `nodes_equal` | `false` | `true` |
| C9 | `composed_children(p)` | `WIDE` | 10,000 |
| C10 | document = [10,000 comments, `html`]: `first_child_with_tag(doc, "html")` | `Some` | `None` |

**`crates/dom/elidex-dom-api/src/wide_children_tests.rs` (NEW)**, registered in `lib.rs` as the existing
`creation_owner_tests` is (`lib.rs:15-16`).

| Cell | Operation | Expected | Predicted at base |
|---|---|---|---|
| **V1** (PM-required) | document = [10,000 comments, `html`]: `appendChild(doc, el)` through the handler | `HierarchyRequestError` (pre-insert validity step 9.1: "parent has an element child") | accepted: two element children |
| V2 | document = [10,000 comments, doctype]: insert a second doctype | `HierarchyRequestError` (step 11) | accepted |
| V3 | fragment = [10,000 comments, Text] into a document; fragment = [10,000 comments, `el`, `el`] | `HierarchyRequestError` twice (step 8.1) | accepted twice |
| **S1** (PM-required) | WP of `<i>`: the `innerHTML` getter | `WIDE` occurrences of `<i></i>` | 10,000 |
| S2 | WP of Text "x" with `z` = "Z": the `textContent` getter | length `WIDE`, ends with "Z" | length 10,000, no "Z" |
| K1 | template whose contents have `WIDE` children, and a clonable shadow root with `WIDE` children: `cloneNode(true)` | `WIDE` each | 10,000 each |
| **N1** (PM-required, facet (e)) | NodeIterator rooted at `p`, reference `z`, pointer before = false; remove `z` (`removed_index` = `WIDE − 1`) | reference = the child now last, pointer before = false (§6.1 *adjust a node pointer* steps 3-4) | reference = `p` (the root), pointer before = true |
| N2 | NodeIterator rooted at `g`, reference `z` inside WP; remove `p` from `g`. The descendants must come from `fire_after_remove` through an installed dispatcher that calls `NodeIteratorAdjuster::handle` (`traversal/node_iterator.rs:431`; wired in elidex-js `ConsumerDispatcher`, `vm/consumer_dispatcher.rs:46`), not from a hand-built list, so that M1 and M5 reach it (harness: §12 U-2) | the reference leaves the removed subtree (steps 1-4) | unchanged: `z` is not in the snapshot |
| **D1** (PM-required, with C6) | live range with its start in `z`; build the tree first, then install `make_range_only_test_dispatcher(bridge)` (`range/mod.rs:21`, `#[cfg(test)] pub(crate)`) with `dom.set_mutation_dispatcher(..)` (the call as written at `range/live_tests.rs:89` and `:369`; cited for the call only), then `remove_child(g, p)`. **The dispatcher is installed after the wide build**: those two tests install it before building, and copying that order makes the build quadratic (§0.3 row 1). Removing after the install means the descendants come from `fire_after_remove` (`collect_inclusive_descendants`). **Never a hand-written list** passed to `after_remove_with_descendants` (the `live_tests.rs:331` / `:501` pattern): that is green at base and no mutant reaches it | start = `(g, index of p)` (*live range pre-remove steps* 4) | start stays in `z`. Killed by M1 and by M5 |
| G1 | connected WP with `id` on `a`: the `getElementById` handler | `a` | null |
| B1 | `head` with `WIDE` children, the first a `base href`: the document base URL | that `base`'s URL | the fallback: the `base` is not found |
| T1 | `childElementCount` on WP of elements | `WIDE` | 10,000 |
| T2 | `document.body` after 10,000 comments in `html` | the `body` | not found |
| T3 | `title` setter on a `title` with `WIDE` children | one child after | `WIDE − 9,999` children |
| T4 | tbody with `WIDE` rows: `deleteRow(WIDE − 1)` (§4.9.5) | the last row is removed | `IndexSizeError` (`table_mutation/mod.rs:469-480`: the index ≥ the collected 10,000) |
| T5 | a `style` element after 10,000 siblings: `styleSheets` | present | absent |
| T6 | first `summary` after 10,000 comments in a `details` | is the summary for its parent details (§4.11.2) | is not |
| T7 | tr with `WIDE` cells: `deleteCell(WIDE − 1)` (§4.9.8) | the last cell is removed | `IndexSizeError` (`:531-545`) |
| T8 | table = [10,000 comments, `thead`]: `tHead` (§4.9.1: "the first thead element child") | that `thead` | null |
| T9 | document = [10,000 comments, doctype]: `document.doctype` (DOM §4.5) | the doctype | null |

T10 is in `elidex-form` (below), not here: `reset_form` is in `elidex-form`, which depends on `elidex-dom-api`
(`crates/dom/elidex-form/Cargo.toml:17`), so a dom-api test cannot call it.

**Other crates** (one new file each; none of the hosts is near 1000 lines except where noted in §7.1).

| Cell | File | Operation | Expected | Predicted at base |
|---|---|---|---|---|
| H1 | `crates/script/elidex-script-session/src/mutation/tests_wide_children.rs` (NEW), registered in `mutation/mod.rs` beside `tests_replace_all` | `apply_set_inner_html` on WP with one new node | `p`'s children = the new node only (*replace all* steps 1, 5) | 2 old children remain before the new node |
| H2 | the same file, or `event_handler_consumer.rs`'s test module if the arm is not reachable from it (§12 U-2) | a WP whose first child carries an `onclick` content attribute is inserted through the parser / `innerHTML` arm (`handle_insert`, `event_handler_consumer.rs:451`) | the first child has its handler (§8.1.8.1) | no handler: `traverse_descendants` drops the head |
| L1-L4 | `crates/shell/elidex-navigation/src/resource_wide_tests.rs` (NEW) | `body` = [10,000 `<i>`, then the element]: `extract_script_sources`, `extract_style_sources`, `extract_image_sources`; an inline `script` whose text is its 10,001st Text child | one source each; the text is read | zero sources; empty text |
| L5 | the same file if `extract_manifest_url` (private, `loader.rs:315`) is reachable from it, else `loader.rs`'s inline `mod tests` (`:503`; the file is 648 lines) | `head` = [10,000 comments, `link rel=manifest`] | the manifest URL | `None` |
| Y1 | `crates/layout/elidex-layout/src/layout/tests/wide_children.rs` (NEW) | `body` with `WIDE` block children of fixed height, `layout_tree` | the last child has a layout box at y = (`WIDE` − 1) × height; the parent's height covers all | the children past 10,000 have no box. Style reads the checked family (`elidex-style` `walk.rs:445`), so the base red comes from layout's `composed_children` (`shadow.rs:363`, `:371`) |
| Y2 | the same file | an absolutely positioned child at index 10,001 of its containing block (`positioned/mod.rs:194`) | it is laid out | it is skipped |
| Y3 | the same file | a stacking context whose non-stacking child has `WIDE` children, the last `position: relative` (`paint_order.rs:143`) | the last child is in the stacking context's layers (CSS 2 §E *Painting order* step 8: "All positioned descendants with 'z-index: auto' or 'z-index: 0', in tree order") | absent |
| T10 | `crates/dom/elidex-form/src/wide_children_tests.rs` (NEW), registered from `submit.rs` the way `submit_tests.rs` is (`submit.rs:542-544`) | a form holding an `output` element built by `attached_element(dom, "output", &[])` (`test_support.rs:31`; it runs the production attach, so the element carries its `FormControlState`). Not `control` (`test_support.rs:18`), which builds an `<input>`. **In this order:** insert `OutputValueOverride(Some("v"))` and `OutputDefaultValue("d")` on it (the state the VM's `value` setter leaves, `vm/host/html_output_proto.rs:323-348`), then give it `WIDE` Text children, then `reset_form(form)`. Spec: HTML §4.10.12 The output element, *reset algorithm* step 1 ("String replace all with this element's default value within this element") and step 2 ("Set this element's default value override to null"). Mapping: the spec's *default value override* (null or a string) is two components in elidex: its non-null state is the value-mode marker `OutputValueOverride`, and its string is `OutputDefaultValue`; so the *default value* here is "d" (step *default value* 1: the override is non-null), and step 2 is the removal of `OutputValueOverride`. Both components are required: without the override `reset_output_value_mode` returns before reading the children (`submit.rs:489-497`), and with an empty default no Text is appended (`:521`), so base and head would agree | one Text child, "d"; no `OutputValueOverride` | `replace_children_with_text` removes the first 10,000 (`submit.rs:517`), so 2 old Text children remain beside the new "d" (3 children) |
| E0 | `elidex-css` selector tests, a new file beside the existing ones | 10,000 comments then one element: `:empty` | does not match | matches |
| E2-E5 | `crates/script/elidex-js/src/vm/tests/tests_wide_children.rs` (NEW), registered in `vm/tests/mod.rs`; trees built from script by `prepend` | E2 `p.innerHTML = '<b></b>'` → `p.childNodes.length === 1`. E3 10,000 comments prepended to `document`, then `document.appendChild(el)` throws `HierarchyRequestError`. E4 `p.childElementCount === 10002`. E5 `document.getElementById` of the first child of a connected wide parent | as stated | E2 3; E3 no throw; E4 10000; E5 null |

Helpers settled for R2: C6's dispatcher is `DescendantSnapshotHook` (row C6); D1's is
`make_range_only_test_dispatcher` (row D1); T10's element is `attached_element(dom, "output", &[])`
(`test_support.rs:31`, as `focus_snapshot.rs:488-490` already uses it for `output`). Helper names the sketches still
assume and the code PR confirms before writing (§12 U-2): the dispatcher harness for N2, the layout test harness for
Y1-Y3, and the selector test location for E0.

**Cost (PM 1567 (4)).** About 45 wide tests. Each builds 10,002 nodes linearly, fewer builds where fixtures are shared.
The code PR measures the wall-clock time the new tests add (debug profile, per crate) and writes it in the PR; the
PM judges from the numbers. No ceiling is set in advance.

**Mutants** (final head only, at most 2 in parallel; each must be red on the cells named):

- M1 `children_iter`'s budget back to `MAX_ANCESTOR_DEPTH` → C1 (forward), C2, C3 (forward), C5-C10, V1-V3, S1, S2, K1, N1, N2,
  D1, T1-T10, H1, L1-L5, Y1-Y3, E0, E2-E4.
- M2 `children_iter_rev`'s budget back → C1 (reverse), C2r, C3 (reverse), C4, G1, B1, H2, E5.
- M3 `children` back to its own capped loop → C1 (`children`), C7, C9, H1, L5, K1, T6, T10, and the two rewritten
  assertions of §5.6 (`structural_edges.rs:301`, `:317`; the third, `destroy.rs:462-466`, is deleted).
- M4 either budget to a constant larger than any test world (e.g. `usize::MAX`) → C3 does not terminate; the
  runner's timeout is the red. If the code PR finds that unusable as evidence, C3's small-world bound
  (`≤ world.len()` in a world of fewer than 100) is the cell that kills "budget = 1,000,000".
- M5 `collect_inclusive_descendants` reading a capped copy → C6, D1, N2.
- Known equivalent: budget `world.len() − 1` (the parent is one of the live entities, so a well-formed child list
  has at most `world.len() − 1` members); not run.

**Every PR-1 cell is killed by PR-1's own mutants** (PM 1572: PR-1's own mutants must kill PR-1's own cells). The
adopted `tidx` cells are the one accepted exception: they are killed after PR-2's rename (PM 1572; §7 "Adopted from
`tidx`").

| Cell | Killed by |
|---|---|
| C1 | M1 (forward), M2 (reverse), M3 (`children`) |
| C2, C5, C8, C10 | M1 |
| C2r, C4 | M2 |
| C3 | M1 and M2 (each direction yields 10,000 > `world.len()`, C3's predicted base red), M4 (timeout; or C3's small-world bound against "budget = 1,000,000") |
| C6 | M1, M5 |
| C7, C9 | M1, M3 |
| V1, V2, V3, S1, S2 | M1 |
| K1 | M1, M3 |
| N1 | M1 |
| N2, D1 | M1, M5 |
| G1, B1 | M2 |
| T1, T2, T3, T4, T5, T7, T8, T9 | M1 |
| T6, T10 | M1, M3 |
| H1 | M1, M3 |
| H2 | M2 |
| L1, L2, L3, L4 | M1 |
| L5 | M1, M3 |
| Y1, Y2, Y3 | M1 |
| E0, E2, E3, E4 | M1 |
| E5 | M2 |
| `structural_edges.rs:301`, `:317` (rewritten, §5.6) | M3 |

No PR-1 cell is without a mutant. The table is the mutant lists above read per cell; the code PR records each
mutant's red cells at the final head (§10 item 7) and reports any cell no mutant reds before landing.

### §7.1 1000-line count at `78c34407`

`wc -l`: production files edited: `tree/navigation.rs` 485, `dom/mod.rs` 958 (comment lines only; stays under),
`tree/walkers.rs` 511 (comment `:171`), `tree/teardown.rs` 411 (comment), dom-api `range/mutation.rs` 608 (comments),
`focus/delegate.rs` 254 (comments), script-session `mutation/html_fragment.rs` 899 (one inline-test comment).
**`tree/mutation.rs` is 1005 lines and is not edited** (`collect_inclusive_descendants` calls `children_iter`,
whose text does not change), so the touch-time split does not fire. Test files edited: `structural_edges.rs` 321,
`destroy.rs` 634, script-session `mutation/tests.rs` 924 (comment only), VM `tests_html_select_proto.rs` 955
(comment only, no added line). R2 adds: `elidex-form` `submit.rs` 544 (three lines to register T10's file),
`dom/tests/mutation_hook_specialised.rs` 179 (`DescendantSnapshotHook` and its `snapshot` field made `pub(super)`,
no added line). Every cell
goes into a new file, so no file crosses 1000. The erratum edits words in
the `tidx` memo's §0.2 row 11 without adding a line. That memo is a plan document, not source or test, and is 1007
lines at `f4f20f81`. Re-counted on the code PR's base (§10 item 6).

## §8. Edges and landing items

- **`tidx`**: lands first (PM 1567 (1)); PR-1 is written against a base that contains it (§0.2). The panic's red is
  `tidx`'s W7b / E9 record, cited in PR-1's body.
- **Erratum (PM 1567 (2); L3 writes it, inside this slot).** PR-1: `tidx` §0.2 row 11's "capped iterator" wording
  (§0.1 row 8). PR-2: umbrella `docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` §1.3 (`:232-250`;
  the one set's "the uncapped list", `:243`), and `tidx`'s accessor name in its rows 1-6 if PR-2 changes it (§1.1).
- **Facet moves to `#11-vm-host-child-element-count-layering`** (PM 1570 (3), PM 1572 OQ-8): the VM host's
  `childElementCount` (§0.3 row 5 (a)) and the `customElements.upgrade()` walk duplicate (row 5 (b)) are both facets
  of that slot, whose text widens to "VM host/ walker duplicates". The landing report names both for pmo.
- **New receiver rows from R2** (registered by the PM, not by this memo): `#11-output-reset-default-mode-skips-replace-all`
  (§0.3 row 10; PM 1579 Q2); `#11-hand-rolled-sibling-loop-bounds` takes the descend-walkers' corrupt-chain blow-up
  and the vertical cycle (§0.3 row 2, §6 family B; PM 1579 Q1).
- **LC-1 (Layout lane; plan `docs/plans/2026-11-lc1-per-element-counter-step.md` on branch `layout-lc1-plan`,
  worktree `wt-lc1-plan`, rev 3.8.8 `7428cfe0`, not landed).** Its D-L1-10 "Width" (`:1140-`) rests on
  `composed_children` ending where `EcsDom::children` ends (10,000 siblings), and its reach clause says: "If the slot
  lifts the run's sibling cap first, `reach` must stay the cascade walk's cut until the clause is deleted" (`:1481-1483`;
  cells W-L1-WIDE, W-L1-WIDE3). PR-1 is that lift: after it `composed_children` (`shadow.rs:363`, `:371`) has no
  sibling cap. PR-1's landing report names this for the Layout lane; the PM notifies that lane (PM 1579 Q3).
- **Ledger at landing (PM 1567 (3); timing as proposed, PM 1572); pmo applies, with these cell names as evidence:**
  - PR-1's landing report: `#11-capped-walker-deep-element-processing`'s width part, in three members (its depth
    part stays):
    (i) **closed by PR-1**: `for_each_shadow_inclusive_descendant` and `clone_children_recursive` (C5, C7); the
    PM 1198 append's first half, "`EcsDom::children` silently omits the sibling suffix beyond `MAX_ANCESTOR_DEPTH`"
    (C1); and the PM 1429 facet, "innerHTML removal leaves the last child" (`apply_set_inner_html` snapshots the old
    children through `children`, `html_fragment.rs:104`; E2, H1). The PM 1198 append's second half
    (`child_list_uncapped` stops silently on a cycle, so a caller cannot prove closure from the list's length) is
    not width and not PR-1's: PR-1 leaves `child_list_uncapped` unchanged. The ledger row names no receiver for that
    half, so this memo does not pick one (§12 OQ-11);
    (ii) **already closed at base by the checked family**: the cascade walk's cap — `elidex-style` reads children
    through `checked_structural_children` / `checked_composed_children` (`walk.rs:382`, `:445` at `78c34407`), which
    stop at the first inconsistent link and count nothing (`navigation.rs:69-110`), so no PR-1 cell is its evidence.
    The evidence is #850 (`4b2c3e7c`), which put both checked reads into `walk.rs` (`git log -S` of either name on
    `walk.rs` → `4b2c3e7c` only; `:382` was later moved, not changed, by #886 `e1ce7242`) (PM 1567 (3)); §11 P-8;
    (iii) **the LC-1c2 member** (the precompute and its clause, PM 1289 / PM 1293): held by the Layout lane
    (PM 1579 Q3), not closed by PR-1's landing report.
    `#11-live-range-bridge-wide-sibling-index`'s remaining face, the `Remove` snapshot's cut (PM 1560 / 1563),
    closes (C6, D1, N2). Facet (e) of **`#11-capped-child-reader-width`**, NodeIterator's pre-remove step, closes
    (N1, N2). The `childElementCount` width facet of **`#11-capped-child-reader-width`** closes (T1, E4). If the slot's
    text states the REPLACE / KEEP counts, they are 64 / 11 (PM 1579 corrects PM 1563's 58 / 15; §5.1).
  - The architect's note X10: **already corrected** (PM 1579 Q4). `elidex-pm-trial/handoff/architect/dependency-order.md`
    v22 (base `a15f483d`) splits X10's note into PR-1 (lift the cap) and PR-2 (converge the entries), and the
    architect's `STATE.md` entry "PM 1562 (通知、2026-12-06)" records the same split. Nothing is left for this memo
    or PR-1's landing report beyond the landing notice that entry asks for.
  - PR-2's landing report: `#11-range-position-read-full-scan` loses its `HashSet` half (it goes with
    `child_list_uncapped`; its full-scan half stays).
  - **This slot closes when both PRs have landed**, at PR-2's landing report.
- **RC-1a / Range contents program**: no edge from PR-1; the edge stays on `tidx`.
- **Plan-memo checkers**: this memo is outside the VM-P4 family; no family checker applies.

## §9. Gate

`/elidex-plan-review` on R0 (`2350077a`): Axes 1-4 done (CRIT 0, IMP 7, MIN 9 → F1-F16, all applied in R1, §13).
Full re-review of R1 (`a4d1b724`), Axes 1-5 all done: CRIT 0, IMP 4 (A2 ×2, A3, A5), MIN 16, FP 3 → G1-G16, all
applied in R2 (§13). Focused re-review of R2 (`1b08b0c7`, Step 4.5): A1 clean, A2 MIN 4, A3 MIN 3, A4 MIN 2, A5
IMP 1 MIN 2 → H1-H13 (with PM 1584), all applied in R2.1 (§13). The gate verdict is the driver's. Preflight on R2.1:
§12 U-7.

## §10. Definition of done

1. No call site of `children_iter`, `children_iter_rev`, `children` or `child_list_uncapped` changes its text
   (`git diff <base>..HEAD -- crates` touches, in production code, only `navigation.rs`'s three bodies and comment
   lines).
2. Every new cell of §7 was run at the code PR's base before the edit and its result recorded in the PR body: red as
   predicted, or the difference reported to the driver before the edit is applied. The adopted `tidx` cells are
   green at that base, and the PR body cites `tidx`'s W7b / E9 record for the panic's red (PM 1567 (1)).
3. `python3 prodsites.py 'remaining: MAX_ANCESTOR_DEPTH|count > MAX_ANCESTOR_DEPTH'` → 0 in `navigation.rs`
   (control at `78c34407`: 3).
4. The three assertions of §5.6 assert the full list or are deleted with their contrast; no test asserts a truncated
   child list (`git grep -n -E 'children\(.*\[\.\.MAX_ANCESTOR_DEPTH' -- crates` → 0; control at base → 2).
5. Every comment in §5.5's "PR-1 rewrites" list states the one fact; none says "capped" or "truncate" about the three
   readers. The rewritten accessor docs cite WHATWG DOM §1.1 Trees and mark the `world.len()` bound elidex-defined.
6. No file over 1000 lines gained a line (§7.1 re-counted).
7. Mutants M1-M3 and M5 red on their cells at the final head (M4 as §7 states), and every PR-1 cell red under at
   least one of them, as §7's cell × mutant table says (PM 1572).
8. The erratum of §0.1 row 8 is in the PR (PM 1567 (2)).
9. The PR body records the added wall-clock time of the new tests (PM 1567 (4)), and the landing report names the
   cells of §8 for pmo.
10. `cargo test -p elidex-ecs -p elidex-dom-api -p elidex-form -p elidex-script-session -p elidex-navigation
    -p elidex-layout -p elidex-css -p elidex-js --all-features`, then `mise run ci`, by the code PR.
11. Every site §3.1 lists as "not checked for class" (the other sites of §5.3, and the nine `composed_children`
    consumers §6 lists as unread) was read by the code PR, and the PR body records, per site, its §6 family and its
    cost class, or names the §7 cell that covers it. On a finding: a family-B site (§6) goes to
    `#11-hand-rolled-sibling-loop-bounds`; an O(w²) consumer goes back to the PM before landing (fixing it inside
    PR-1 would be a new design decision, PM 1572).

## §11. Premises found wrong or not foreseen

- **P-1. `EcsDom::children` is in `tree/navigation.rs`**, not `dom/mod.rs` (the brief's location); `dom/mod.rs`
  holds the constant and the two iterator types.
- **P-2. "REPLACE" needs no call-site edit.** With the budget in the entry, the width-sensitive calls change by
  consequence. PR-1 edits no call site; PR-2 edits the `child_list_uncapped` callers (§1.1).
- **P-3. A seventh capped wrapper family**: dom-api `subtree_walk` (reverse reader; details exclusivity and base
  URL lose the *leading* children). And two `composed_children` callers in `hit_test.rs`, a production file a
  `*test*` path exclusion hides.
- **P-4. The panic group is `tidx`'s** (its F-1, W7a / W7b / E9, row 4). It lands first, so PR-1 cites its red
  (PM 1567 (1)).
- **P-5. The select length-setter comment** ties its ceiling to the reader's cap; the code does not (§5.5).
- **P-6 (R1). The plan-review names the NodeIterator consumer `NodeIteratorConsumer`**; the type is
  `NodeIteratorAdjuster` (`traversal/node_iterator.rs:413`, `handle` at `:431`).
- **P-7 (R2). T10 cannot live in `elidex-dom-api`**: `reset_form` is in `elidex-form`, which depends on dom-api
  (§7). And T10 is red at base only in value mode: in default mode the reset never reads the children (§0.3 row 10).
- **P-8 (R2). LC-1's width premise**: its D-L1-10 "Width" assumes both the cascade walk and `counter_walk`'s run
  read through capped `EcsDom::children`; at `78c34407` the cascade walk already reads the checked family (since
  #850 `4b2c3e7c`, the evidence of §8 member (ii)), and PR-1 lifts the run's cap (§8).
- **R-1 (risk) moved to PR-2** (§1.1; PM 1570 (1), PM 1567 (7)).
- **R-2 (risk). Wide cells' wall time** (§7 Cost; measured by the code PR, judged by the PM).

## §12. Open questions

**Closed by the PM:**

- **OQ-1** (landing order with `tidx`) → PM 1567 (1): `tidx` first; the panic's red is cited from `tidx`'s record.
- **OQ-2** (who writes the `tidx` erratum) → PM 1567 (2): L3, inside this slot. Order A's prediction erratum is moot
  under order B. What remains is §0.1 row 8 (PR-1) and the accessor name (PR-2).
- **OQ-3** (the umbrella's §1.3 "the uncapped list") → PM 1567 (2): L3, inside this slot; PR-2's half (§8).
- **OQ-4** (ledger dispositions) → PM 1567 (3); split across the two landing reports in §8.
- **OQ-5** (cost of the wide tests) → PM 1567 (4): measured at implementation, judged by the PM, fixtures shared.
- **OQ-6** (the hand-rolled sibling-walk slot) → PM 1567 (5): `#11-hand-rolled-sibling-loop-bounds`, termination
  included.
- **OQ-7** (SECURITY.md) → PM 1567 (6): not a SECURITY.md matter; paydown (c); the PR text states facts only.
- **R-1** → PM 1567 (7) put it to the plan-review; PM 1570 (1) moved it to PR-2.
- **OQ-8** (the `customElements.upgrade()` walk duplicate) → PM 1572: a facet of
  `#11-vm-host-child-element-count-layering`, whose text widens to "VM host/ walker duplicates" (§0.3 row 5, §8).
- **OQ-9** (a further split of PR-1) → PM 1572: PR-1 is not split further; PM 1570 (1) set its extent (§1).
- **R2's questions** → PM 1579: Q1 (a), no `visited` set in PR-1, receiver `#11-hand-rolled-sibling-loop-bounds`
  (§2 TERM × LIVE, §6 B); Q2, new slot `#11-output-reset-default-mode-skips-replace-all` (§0.3 row 10); Q3, the
  LC-1c2 member is the Layout lane's and the PM notifies it (§8); Q4, the PM routes the X10 note (§8).
- **OQ-10** (a date for R-1 and PR-2) → PM 1584: the R-1 decision and PR-2's per-PR plan within 7 days of PR-1's
  landing; the slot's Re-eval 2026-12-19 is the review date, and if PR-1 has not landed by then the PM re-sets the
  date (§1.1).

**Open for the PM (this memo decides none of them):**

- **OQ-11.** The receiver of the PM 1198 append's second half on `#11-capped-walker-deep-element-processing`
  (`child_list_uncapped` stops silently on a cycle at the first already-visited sibling, so a caller cannot prove
  from the list's length that the enumeration is closed). It is not width and not PR-1's (§8 member (i)). The
  ledger row closes the width part at PR-1's landing and keeps the depth part, and names no receiver for this half.
  Candidates, not chosen here: PR-2 (its R-1 decides the same stop-at-the-first-repeat behaviour, §1.1); the
  checked family's owner (§0.3 row 7: reads that report where a chain breaks); `#11-hand-rolled-sibling-loop-bounds`;
  or it stays on the capped-walker slot with the depth part.
- **OQ-12.** Other `<output>` cites with the stale "HTML §4.10.13" (= *The progress element*; output is §4.10.12),
  outside the reset code that §0.3 row 10 gives to `#11-output-reset-default-mode-skips-replace-all`:
  `crates/script/elidex-js/src/vm/globals.rs:340`, `vm/host/html_output_proto.rs:2`, `:5`, `vm/mod.rs:1082`,
  `vm/tests/tests_html_t2d_protos.rs:902` (`git grep -n -F '§4.10.13' -- crates` at HEAD; `idl_coerce.rs:92` and
  `tests_html_t2d_protos.rs:1052` cite §4.10.13 for `progress`, correctly). Receiver not given; PR-1 edits none of
  them.

**Could not verify (U):**

- **U-1 (closed, R2).** The reviewers' 58 / 15 split: reconciled by R1's Axis 5 site by site, 64 + 11 = 75, zero
  site differences; PM 1579 corrects PM 1563's figures to 64 / 11 (§5.1).
- **U-2.** The test helpers named in §7 (their exact names and whether they expose what the cells assert).
  Closed in R2: `MockEvent::Remove` keeps no descendants, so C6 uses `DescendantSnapshotHook`; D1 uses
  `make_range_only_test_dispatcher` (§7 rows C6, D1). Still open, questions for a scout: **for N2, which dom-api test harness installs a
  dispatcher whose `Remove` handling calls `NodeIteratorAdjuster::handle` (the production wiring is elidex-js
  `ConsumerDispatcher`), so that the descendants come from `fire_after_remove`; if none exists in dom-api, N2
  lives in elidex-js's VM tests**; where `attach_shadow` links the shadow root in the sibling chain, for C2 / C2r's
  construction; whether the parser / `innerHTML` arm of `event_handler_consumer.rs` is reachable from the
  script-session test file (H2); which helper in `crates/layout/elidex-layout/src/layout/tests/` builds a styled
  tree for `layout_tree`, and how a test reads the paint-order layers (Y3); where `elidex-css`'s `:empty` tests
  live; whether `extract_manifest_url` is reachable from a sibling test file.
- **U-3.** The ledger (outside this repository): one row was read for R2.1, read-only,
  `#11-capped-walker-deep-element-processing` (its PM 1198 append, PM 1429 facet and PM 1567 (3) / PM 1572 width
  closure; §8 member (i), OQ-11). No other slot text or status was read.
- **U-4 (closed, R2).** `docs/plans/2026-12-checked-edge-membership.md` (42 lines at HEAD) names no unchecked reader
  (`/usr/bin/grep -c -E 'children_iter|children\(|child_list_uncapped|composed_children'` → 0; control `checked` → 2).
  Branch `origin/l1-checked-edge-membership` (`b6de3a0b`): its only added line that names a reader is a
  `children_iter(p).count()` in the test file `dom/tests/checked_membership.rs`; per R1's Axis 5 it otherwise shifts
  lines in files PR-1 edits.
- **U-5.** That no script path produces a corrupt sibling chain. Evidence (2026-12-06, at `78c34407`):
  `python3 prodsites.py '\.(next_sibling|prev_sibling|first_child|last_child|parent)\s*=[^=]'` → 15 production lines
  in 3 files: `crates/core/elidex-ecs/src/dom/tree/mutation.rs` (`:773`-`:821`, the link and unlink steps),
  `tree/mod.rs:91-93` (clearing a node's links), `slot/evidence.rs:256`. Control: the same pattern hits 61 test lines
  in 7 files (the raw writes that build corrupt chains). This bounds who writes links and does not prove that those
  writers keep the chain acyclic. R1's Axis 3 found the consequence (k nested cycles → `world.len()`^k entries in `Remove.descendants`; a
  vertical cycle, unbounded k): the cost goes up to an out-of-memory abort for k ≥ 2 (a release abort). PM 1579 Q1 (a): PR-1 leaves the property as at base (only the constant changes) and
  the question goes to `#11-hand-rolled-sibling-loop-bounds` (§2 TERM × LIVE, §6 B).
- **U-6.** No cargo, no test, no mutant was run. Every "predicted at base" is a code reading. Read by the author
  at `78c34407`: the entry (`navigation.rs:66-110`, `:343-427`, `dom/mod.rs:886-947`), #863's diff of
  `navigation.rs` / `tree/mod.rs` / `dom/mod.rs`, `range/mutation.rs:24-34`, `:186-194`, `:334-341`, `:444-464`,
  `:567-573`, `html_fragment.rs:96-110`, `:315-330`, `child_node/mod.rs:96-226`, `node_iterator.rs:118-250`,
  `walkers.rs:55-222`, `:466-500`, `tree/mutation.rs:915-995`, `tree_clone.rs:289-325`, `equality.rs:63-100`,
  `subtree_walk.rs:25-95`, `element/tree.rs:268-285`, `positioned/mod.rs:170-200`, `paint_order.rs:115-150`,
  `event_handler_consumer.rs:440-460`, `submit.rs:505-525`, `table_mutation/mod.rs:464-545`,
  `focus/predicate.rs:130-142`, `char_data/doctype.rs:12-20`, the comments of §5.5, and the tests of §5.6. Every
  other site is a line the script listed with its enclosing function, not a read of the function.
- **U-7.** Preflight on R2.1: see the R2.1 entry of §13 for its exit code, K/M and split verdict.

## §13. Revisions

### R2.1 — Step 4.5 of R2 + PM 1584

Applies the driver's fix decisions on the focused re-review of R2 (`1b08b0c7`; `step35-R2.md`, H1-H13) and PM 1584.
Every new or changed file:line cite was read at HEAD (crates identical to `78c34407`); spec numbers and the output
reset steps by `webref heading html 4.10.12` / `4.10.13` and `webref body html the-output-element`.

| H | Fixed in |
|---|---|
| H1 | §8 member (i) (PM 1198's first half, C1; PM 1429's innerHTML facet, `html_fragment.rs:104`, E2 / H1; PM 1198's second half not PR-1's); §12 OQ-11 (its receiver); §12 U-3, header (the one ledger row read) |
| H2 | §8 member (ii) (#850 `4b2c3e7c` as evidence); §11 P-8 |
| H3 | §8 X10 item (already applied in `dependency-order.md` v22, base `a15f483d`; STATE.md cited by entry name) |
| H4 | §10 item 11 (new); §3.1 (backstop sentence points to it) |
| H5 | §0.3 row 10 (trigger: the PM's registration, PM 1579 Q2) |
| H6 | §2 TERM × LIVE; §12 U-5 (up to an out-of-memory abort for k ≥ 2) |
| H7 | §7 C6 (struct and `snapshot` field `pub(super)`; chosen over an installer, reason in the row); §7.1 |
| H8 | §7 T10 (`attached_element(dom, "output", &[])`, `test_support.rs:31`); §7 helpers paragraph |
| H9 | §7 D1 (`live_tests.rs:89` / `:369` cited for the call only; dispatcher installed after the wide build) |
| H10 | §0.4 item 4 (#863 precedent; no Design-philosophy principle decides it) |
| H11 | §7 T10 (reset steps 1-2 quoted; *default value override* → `OutputValueOverride` + `OutputDefaultValue`) |
| H12 | §0.3 row 10 (stale "§4.10.13" at `components.rs:398`, `:404`, `submit.rs:455`, `:482`); §12 OQ-12 (the VM-side cites) |
| H13 | §1.1; §12 OQ-10 closed (PM 1584) |

Also: Status, §9 (Step 4.5 tallies), §12 U-7. H12 adds `components.rs:398` (`OutputDefaultValue`, same file and
number as `:404`), which the review row did not name.

Checks on R2.1 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (unchanged); SPLIT-DEFAULT (answered by PM 1570 (1) and PM 1572, §1, §3); citation verify ok (30 unique);
0 hard, 11 soft grep-pass notes (the same kinds as R2); the five unmapped labels as in R2.
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned (no umbrella table), as on R2; not the same as clean.

### R2 — full re-review of R1 + PM 1572/1579

Applies the driver's fix decisions on the full re-review of R1 (`a4d1b724`; `step35-R1.md`, G1-G16; Axes 1-5 all
done) and PM 1572 / PM 1579. Every new or changed file:line cite was read at HEAD (crates identical to `78c34407`).

| G | Finding (short) | Fixed in |
|---|---|---|
| G1 | T10 not red at base (reset returns early without `OutputValueOverride`; empty default appends nothing) | §7 T10 (moved to `elidex-form`, value-mode setup in order, base re-derived from `submit.rs:489-525`); §0.3 row 10 (default-mode defect → `#11-output-reset-default-mode-skips-replace-all`, PM 1579 Q2); §3 lookup note; §7.1; §10 item 10 (`-p elidex-form`); §11 P-7 |
| G2 | D1 from a hand-written list is green at base; M5 cannot kill it | §7 D1 (installed `make_range_only_test_dispatcher`, `live_tests.rs:331` / `:501` pattern forbidden, M1 + M5 kill it); §7 helpers paragraph; §12 U-2 |
| G3 | descend-walkers' k-level blow-up / vertical cycle | §2 TERM × LIVE and §6 family B (the PM 1579 Q1 (a) line, no `visited` set); §0.3 row 2 (receiver widened); §8 new receiver rows; §12 U-5 |
| G4 | LC-1 edge missing; capped-walker width part not split | §8 (LC-1 edge with D-L1-10 "Width" and the reach clause; ledger width part split into (i) C5 / C7, (ii) checked family `walk.rs:382` / `:445`, (iii) LC-1c2, held by the Layout lane, PM 1579 Q3); §11 P-8 |
| G5 | OQ-8 / OQ-9 answered; PR-1 mutants must kill PR-1 cells | §0.3 row 5, §1, §8, §12 (OQ-8 / OQ-9 closed, PM 1572); §7 cell × mutant table (every PR-1 cell; C3 added to M1 / M2); §10 item 7 |
| G6 | upgrade() walk is not a full duplicate | §0.3 row 5 (b) (same walk shape, different filter; no multi-name engine API) |
| G7 | §6 families incomplete | §6 A (`html_fragment.rs:104`, `submit.rs:517`, style `walk.rs:562` / `:573`, render `walk.rs:770`; `styleSheets` out), B (`styleSheets`, `clone.rs:299` / `:446`, the shift walk with `layout/mod.rs:235` and `inline/mod.rs:513`), C (`harness.rs:136`; 8 `composed_children` consumers with their guards), and the unread list (2 carried depth, 9 not read) |
| G8 | `install_mock` keeps no descendants | §7 C6 (`DescendantSnapshotHook`, reused as `pub(super)`); §7.1; §12 U-2 |
| G9 | rank (2) without a principle | §0.4 item 4 (*Security by structure, not review convention*; #863 as precedent) |
| G10 | M3 reds 2 assertions; deletion reason | §0.1 row 6, §5.6 (2 rewritten, 1 deleted; duplicate of `destroy.rs:457-461` and C1), §7 M3 |
| G11 | §0.3 row 8 names two receivers | §0.3 row 8 (`tc`, umbrella §1.3; callers named; not the Range slot) |
| G12 | coexistence lacks an end | §1.1 (trigger: PR-2 stacked after PR-1, R-1 when PR-1 lands); §12 OQ-10 (date) |
| G13 | COST "none in kind" unjustified | §3.1 (cost class per consumer; read sites named; unchecked ones listed) |
| G14 | CSS 2 §E step | §3 row and §7 Y3 (*Painting order* step 8, quoted from `webref body CSS2 elaborate-stacking-contexts`; cited by title, webref has no "§E.2") |
| G15 | U-1 / U-4 closable | §5.1 (reconciliation, PM 1579 64 / 11); §12 U-1, U-4 closed; §8 (counts for the slot text) |
| G16 | slot IDs beside facets; X10 | §8 (facet (e) and the `childElementCount` width facet of `#11-capped-child-reader-width`; X10 routed by the PM, PM 1579 Q4) |

Also: Status, §9 (R1 re-review tallies, next step), §12 (PM 1579's answers recorded), U-7.

Checks on R2 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (unchanged from R1); SPLIT-DEFAULT (answered by PM 1570 (1) and PM 1572, §1, §3); citation verify ok (30
unique); 0 hard, 11 soft grep-pass notes (the same kinds as R1); the five unmapped labels as in R1.
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned (no umbrella table), as on R1; not the same as clean.

### R1 — plan-review R0 (A1-A4; A5 pending) + PM 1570 split

Applies the driver's fix decisions on the R0 plan-review (`step35.md`, F1-F16) and PM 1567 / PM 1570.

| F | Finding (short) | Fixed in |
|---|---|---|
| F1 | edge-dense single PR; seam (b) carries DEDUP | Title, Status, §1 (2-PR shape, stacking condition, PR-1 not split further), §1.1 (PR-2 pointer: carries, R-1 inputs, closure), §0.1 row 4, §0.3 row 9, §4.2, §5.4, §11 R-1; threshold quote fixed in §3 (K≥6 or M≥30 → default; K≥4 or M≥20 → recommend); K/M re-measured after F7 (§3, U-7) |
| F2 | P1/P2/R1/E1 contradict PM 1567 (1) | §0.2 (order B only; order A paragraphs removed), §0.4 item 3, §3.1 (exposure removed is `tidx`'s), §3 preamble (`tidx`'s rows leave the map), §5.3 groups 1 / 10, §7 "Adopted from `tidx`" (W7b, E9, W9, W1, W4; P1 / P2 / R1 / E1 removed), §10 item 2 |
| F3 | §2 missing DEDUP, TERM×LIVE, DIR×SKIP | §2: DEDUP named as PR-2's, all 15 pairs written (empty ones as empty), TERM×LIVE and DIR×SKIP; new cell C2r |
| F4 | erratum not in scope | §0.1 row 8 (PR-1's half: `tidx` row 11's "capped iterator"), §8 (PR-2's half: umbrella §1.3 `:243`, accessor name), §10 item 8 |
| F5 | childElementCount host facet without receiver | §0.3 row 5 (a) → `#11-vm-host-child-element-count-layering` (PM 1570 (3)); §8 facet move |
| F6 | corrupt-chain cost class wrong for descend-walkers | §6 rewritten per caller family of the three readers (A flat / B descend, no `visited` / C depth-bounded); the `child_list_uncapped` descend-walkers moved to §1.1 as R-1's input; §0.4 item 4 (childNodes repeats only after PR-2); U-5 evidence command |
| F7 | §3 rows missing for surfaces the cells assert | §3: rows for DOM §4.4 *string replace all*, §4.5 `doctype`, §4.11 *child text content*; HTML §4.2.6, §4.6.8.11, §4.8.4.3.5, §4.9.1, §4.9.5, §4.9.8, §4.10.12, §4.11.2, §8.1.8.1; CSS Positioned Layout L3 §2; CSS 2 §E. Cells T4-T10, H2, Y3 added so each row has one; K/M re-measured |
| F8 | VM `customElements.upgrade` walker duplicate not listed | §0.3 row 5 (b), §8; OQ-8 |
| F9 | checked family = second termination rule; Y1 rationale | §2 (termination rules (1)-(3), owner §0.3 row 7); §7 Y1 (style reads the checked family, base red from `composed_children`) |
| F10 | N2 harness | §7 N2 (descendants via `fire_after_remove` → `NodeIteratorAdjuster::handle`), §12 U-2 (harness question; location), §11 P-6 |
| F11 | receivers not named | §0.3 row 2 → `#11-hand-rolled-sibling-loop-bounds`; row 6 → umbrella file path |
| F12 | `html_fragment.rs:323-324` comment; walkers cite | §5.5 (PR-1 rewrites `html_fragment.rs:323-324`); walkers cite `:164` → `:171` for the coexist comment (§5.5; `:164` stays listed as PR-2's "breadth uses the uncapped" line) |
| F13 | PM 1567 not reflected | §7 Fixtures and Cost (shared fixtures; wall-clock measured, PM decides), §8 ledger with cell names per landing report and slot closure at both, §12 OQ-1-OQ-7 closed with PM numbers, §10 item 9 |
| F14 | recount at base after `tidx` | §5.0, §5.1, §5.3 (measured at `78c34407`, recounted at the code PR's base); §1.1 (PR-2's population grows with `tidx`) |
| F15 | docstring citation | §0.1 row 5, §5.5, §10 item 5 (DOM §1.1 Trees, *child*; `world.len()` bound elidex-defined) |
| F16 | §3 row "§4.13.5 Upgrades" | §3: HTML §4.13.4 The CustomElementRegistry interface (*upgrade particular elements within a document* step 1, `upgrade(root)` step 1) and DOM §4.2.3 *insert* step 7.7 |

One deviation from `step35.md`: F2 says the adopted cells are "killed by M1". At PR-1 they are not, because their sites
read `child_list_uncapped` from `tidx` on and PR-1 leaves that reader alone. They come under M1 only after PR-2's
rename (§7, "Adopted from `tidx`"). Reported to the driver.

Checks on R1 (2026-12-06):
`python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 0;
K=8, M=41 (R0: K=7, M=29); SPLIT-DEFAULT (answered in §3 by PM 1570 (1), OQ-9); citation verify ok (30 unique). Five
labels are not in its table (CSS 2, CSS Display L4, CSS Positioned Layout L3, CSS Shadow L1, CSSOM), so those rows were
checked by hand with `webref dfn` / `heading`. There are 11 soft grep-pass notes: width figures read as enumeration
claims, the glob in §5.0's script, and `NodeIteratorAdjuster::handle`, which its symbol search misses (the method is at
`traversal/node_iterator.rs:431`).
`python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-12-ecs-capped-child-reader-width.md` → exit 2: not
scanned, which is not the same as clean. No table matches its umbrella schemas (citation / stub / slice / slot). The same
script exits 2 on R0 and on the `tidx` memo, because these per-PR memos have no umbrella rows.

### R0 — draft (2026-12-06, `2350077a`)

Single-PR plan covering the budget, `children` as `collect`, the deletion of `child_list_uncapped` with 23 renames,
and the cells.
