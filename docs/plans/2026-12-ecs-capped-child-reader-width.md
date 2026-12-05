# Capped child-reader width — every child-list reader sees every child (per-PR plan-memo)

**Status.** Draft R0 (2026-12-06). Not reviewed. Slot **`#11-capped-child-reader-width`** (Owner L3 DOM/form,
paydown (c): a slot that is silently wrong in production; PM 1563). The decision is the PM's and is not re-opened
here (PM 1562 / 1563): the child readers of `EcsDom` lose their sibling cap, their budget becomes
`self.world.len()` the way #863 (`c54ae210`) changed `index_in_parent`, and the readers converge. This memo
designs how. Base: `origin/main` `78c34407` (2026-12-06); every code fact below was read there. **No cargo command
was run for this memo** (machine-wide CI queue): each "at base" value is a reading of the code, marked *predicted*,
and is measured red-first by the code PR (§10 item 2). The ledger was not read for this memo: every slot status
below is as the brief or the `tidx` memo states it (§12 U-3).

Neighbour plan, not landed: **`tidx`**
(`docs/plans/2026-12-tree-model-tidx-range-position-derivations.md`, on its own branch; read at its R3.3 text).
House format taken from it; no content is copied. Where this memo says "`tidx` W7b", the cell is defined there.

**Why the slot exists.** `EcsDom::children`, `EcsDom::children_iter` and `EcsDom::children_iter_rev` stop after
`MAX_ANCESTOR_DEPTH` = 10,000 stored siblings (`crates/core/elidex-ecs/src/dom/mod.rs:52`). The constant guards a
corrupt sibling chain, but a parent with more than 10,000 children is a legitimate tree (WHATWG DOM §1.1 Trees: an
object "has children, which is an ordered set of objects"; no bound). Every consumer of the three readers silently
works on a prefix (or, for the reverse reader, a suffix) of the child list. One consumer panics (§5.3 group 1).

## §0. Scope

### §0.1 In scope

One fact: **an `EcsDom` child-list reader yields every tree child of a well-formed parent, at any width, and
terminates on a corrupt chain within `self.world.len()` steps.**

| # | Edit at `78c34407` | Base | After |
|---|---|---|---|
| 1 | `EcsDom::children_iter` (`crates/core/elidex-ecs/src/dom/tree/navigation.rs:404-411`) | `remaining: MAX_ANCESTOR_DEPTH` | `remaining: self.world.len() as usize` |
| 2 | `EcsDom::children_iter_rev` (`navigation.rs:419-426`) | the same constant | the same expression |
| 3 | `EcsDom::children` (`navigation.rs:354-371`) | its own loop, `count > MAX_ANCESTOR_DEPTH` → `break` | `self.children_iter(parent).collect()`: the one walk |
| 4 | `EcsDom::child_list_uncapped` (`navigation.rs:383-397`) | its own loop, a `HashSet` per call | **deleted** (§4.2). Its 18 production calls and 5 test calls become `children(..)` (§5.4) |
| 5 | doc comments that state the cap or the capped / uncapped split | — | rewritten to the one fact (§5.5) |
| 6 | tests that assert the truncation | 3 assertions in 2 files (§5.6; verified 2026-12-06 by reading) | assert the full list |
| 7 | the cells and mutants of §7 | — | new files |

No call site of `children_iter` / `children_iter_rev` / `children` changes its text: 75 production calls (§5.1) get
the full list from the entry. Nothing else.

### §0.2 What `tidx` does and what this PR does

`tidx` and this PR meet on six sites (`tidx` §0.1 rows 1-6: `range/mod.rs` `child_index`, `node_length`,
`child_index_in_ancestor`; `range/mutation.rs` `to_string` / `delete_contents` / `extract_contents` / `insert_node`;
`selection.rs` `node_fully_contained`).

| Owner | What |
|---|---|
| `tidx` | **Which list** Range and Selection's child ↔ offset conversions read: the tree-child list, not the stored sibling count (its row 1, the shadow-host comparison); the helper `children_between_offsets` (NEW: tidx) that clamps both offsets (its row 4: stale and reversed offsets, cells W8 / W8b); the doc comments of those functions; RC-1a's input contract and the edge to RC-1a (**stays on `tidx`**, PM 1384). |
| this PR | **How wide** every child reader is: the cap leaves the entry; `child_list_uncapped` is deleted and its callers renamed. This PR edits none of the six sites' logic. |

The two orders (the order is the PM's, §12 OQ-1):

- **Order A — this PR first.** The six sites still call `children_iter`, which is now uncapped. The width half of
  `tidx` is delivered here; `tidx` keeps its row 1, its clamp and its comments, and its edit names `children` (or
  `children_iter`) instead of the deleted `child_list_uncapped`. `tidx`'s "Predicted at base" column changes for
  every wide cell: **W9b** (base today: `x` appended after `z`) and **W10** (base today: `MAX_ANCESTOR_DEPTH − 1`
  and `(h2, 1)`) are **green at `tidx`'s base**, as are W1-W5, W7a, W7b, W9, E8's width steps and E9. They stop
  being red-first cells of `tidx` and become pins it inherits; this PR writes them (§7, shared-cell rule). `tidx`'s
  mutants M2, M3, M4, M6, M7, M8 ("back to `children_iter`") become equivalent mutants and are replaced by this
  PR's M1 (§7). The `tidx` memo needs an erratum for §6, §7 and its §0.2 rows 11-12; who writes it is §12 OQ-2.
- **Order B — `tidx` first.** The six sites read `child_list_uncapped` and the panic is already gone at this PR's
  base. This PR renames those six reads with the other 18 (§5.4). W9b and W10 keep their expected values and stay
  green through this PR; they need no edit, and they are then killed by this PR's M1 only through the entry, not
  through the six sites. The panic cell (§7 P1) cannot be red at this PR's base in order B: its red run is
  `tidx`'s W7b / E9 record, and this PR cites it instead of repeating it (§12 OQ-1 names the consequence for PM
  1563's "red must show the panic").

**Shared-cell rule.** A cell with the same operation and expected value is written once, by whichever PR lands
first, in that PR's file; the second PR adopts it and does not add a copy.

### §0.3 Out of scope (and whose it is)

| # | Not changed here | Receiver |
|---|---|---|
| 1 | With a dispatcher installed, each insert computes its index by walking the previous siblings (`index_in_parent`, `navigation.rs:163-179`), so building a wide list by `append` is quadratic | `#11-mutation-index-linear-sibling-walk` (neighbour; `tidx` §0.2 row 4 names it). This PR's cells avoid the cost by construction (§7 Fixtures) |
| 2 | Hand-rolled sibling walks that do not go through the three readers: `get_first_child` / `get_next_sibling` / `get_prev_sibling` loops, some bounded by `MAX_ANCESTOR_DEPTH`, some unbounded (e.g. `first_element_child`, `navigation.rs:198-207`; `has_element_preceding`, `crates/dom/elidex-dom-api/src/child_node/mod.rs:102-114`) | a separate concept-sweep slot the PM opens after this PR (brief). Measured input for it: `python3 prodsites.py '\bget_(next\|prev)_sibling\('` → 63 production lines in 23 files (§5.7, verified 2026-12-06) |
| 3 | Depth caps: `for_each_shadow_inclusive_descendant`'s `depth > MAX_ANCESTOR_DEPTH` (`crates/core/elidex-ecs/src/dom/tree/walkers.rs:65`), `ancestor_chain`, `find_tree_root` | `#11-capped-walker-deep-element-processing` (as `tidx` §0.2 row 5 states it). This PR removes that walker's width cut only |
| 4 | `sibling_order`'s 100,000-step cut (`walkers.rs:308-324`) | `#11-tree-order-sibling-order-step-cap` (as `tidx` §0.2 row 1 states it) |
| 5 | `childElementCount` computed in the VM host (`crates/script/elidex-js/src/vm/host/parentnode.rs:204`): a Layering-mandate question | a separate facet (brief). Its width is fixed here by the entry |
| 6 | The rename of the child-side accessors into one set under new names | `tc` (tree-model umbrella §1.3). This PR keeps the existing names so the program renames once (§4.2) |
| 7 | Verified reads that report where a chain is broken (`walk_structural_children`, `checked_composed_children`) | `docs/plans/2026-12-checked-edge-membership.md` (not read for this memo, §12 U-4) |
| 8 | A non-allocating reverse read for the `children(..).into_iter().rev()` callers | not a defect; `tc`'s one set, or `#11-range-position-read-full-scan` for the Range reads (as `tidx` §0.2 row 12 states it) |

### §0.4 The declared behaviour changes

1. **Every child reader yields every child.** Rank (1): WHATWG DOM §1.1 Trees, *child* ("children, which is an
   ordered set of objects"); no algorithm that reads "children", "descendants" or "tree order" has a width bound.
   Base yields the first 10,000 **stored** siblings; `ChildrenIter` spends a step on a stored shadow root before
   skipping it (`dom/mod.rs:900-914`), so a host that stores its shadow root first yields 9,999 tree children.
2. **The reverse readers no longer drop the leading children.** `children_iter_rev` starts at `last_child`, so at
   base its truncation removes the *first* children: `traverse_descendants` and `find_by_id` (`walkers.rs:483-491`,
   `:498`) and dom-api's `subtree_walk` family miss the head of a wide list, the part a "first in tree order"
   algorithm needs most.
3. **A script-reachable panic goes away in order A** (group 1, §5.3). In order B it is already gone.
4. **Corrupt chains (no spec; rank (2)).** A cyclic `next_sibling` / `prev_sibling` chain ends a read after
   `self.world.len()` stored siblings, not after 10,000. For the 18 former `child_list_uncapped` callers the result
   on a cyclic chain changes from "each child once, stop at the first repeat" to "up to `world.len()` entries with
   repeats" (§6). No change on a well-formed tree.
5. **`EcsDom::child_list_uncapped` no longer exists.** No shim (CLAUDE.md: 後方互換性は維持しない).
6. **Cost on a wide parent.** A read that visited at most 10,000 siblings now visits all of them. That is the
   algorithm's own cost. The former `child_list_uncapped` callers lose one `HashSet` allocation and one hash insert
   per child per call.

## §1. Shape and verdict

One accessor edit (rows 1-3: about 15 lines), one deletion with a mechanical rename (row 4: 23 call sites), comment
and test corrections, and cells. Consumers change by consequence, not by edit. **Single PR, two commits**: (a) the
budget and `children` as `collect`, with the cells red-first; (b) the deletion and the rename. Not split further:
a head where some readers are uncapped and a second name still promises "uncapped" is the coexistence that *One
issue, one way* forbids. Whether the Edge-dense rule asks for more than this memo's review is the plan-review's
call; §2 enumerates the coupled invariants for it.

## §2. Coupled invariants of this slice

- **WIDTH**: a reader yields all tree children of a well-formed parent.
- **TERM**: a reader terminates on any stored link state, within `world.len()` steps.
- **DIR**: the forward and reverse readers yield the same set, reversed.
- **SKIP**: a stored `ShadowRoot` entity is never yielded and never costs a tree child its place.
- **ONE**: every surface that exposes "the children" agrees (`childNodes`, `children()`, Range length, events).
- **LIVE**: a mutation event's snapshot (`Remove.descendants`) covers the subtree the consumers adjust.

Pairs:

- WIDTH × TERM: one budget serves both. A well-formed chain visits each live entity at most once, so it cannot
  exhaust `world.len()`; only a cycle can (the argument `index_in_parent` already rests on, `navigation.rs:163-179`).
- WIDTH × DIR: the reverse reader gets the same budget; cells C1 and C4 check the head of the list, not only its
  length.
- WIDTH × SKIP: the budget counts stored siblings, the yield counts tree children. With `world.len()` a stored
  shadow root can no longer displace a child (cell C2; base loses one).
- TERM × SKIP: a skipped entity still spends a step, so a chain of skipped entities cannot loop.
- TERM × ONE: after row 4 there is one termination rule. Today there are two (a count, a `HashSet`), and the
  walkers that own a `visited` set keep it (§6).
- ONE × LIVE: `collect_inclusive_descendants` (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:982-992`) reads
  `children_iter`; `childNodes` reads `child_list_uncapped` since #863. At base a removed wide subtree's event
  lists fewer nodes than script can see (cell C6).
- DIR × LIVE: `adjust_node_iterator_for_removal` seeks the preceding sibling by `children_iter(parent).nth(i)`
  (`crates/dom/elidex-dom-api/src/traversal/node_iterator.rs:172-177`), a forward read used for a backward step
  (cell N1).

## §3. Spec coverage map

Every row is touched **by consequence** of §0.1 rows 1-3: no row's algorithm text is edited. "Full enum?" answers
whether §5 lists every production reader on that row's path.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §1.1 Trees | *child*, *descendant*, *index*, *tree order* | any width | `children_iter` / `children_iter_rev` / `children` | ✓ | yes |
| WHATWG DOM §4.2 Node tree | *length* step 3 | non-CharacterData | `node_length` (`range/mod.rs:406`); `tidx` owns the site | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *ensure pre-insert validity* steps 8.1, 9.1, 11 | parent is a document | `validate_document_element_constraint` (6 reads) | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *replace all* steps 1, 5 | removedNodes = all children | `apply_set_inner_html` (`html_fragment.rs:104`); title setter; output reset | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | *remove* (live range and NodeIterator hooks) | inclusive descendants of node | `collect_inclusive_descendants` → `MutationEvent::Remove.descendants` | ✓ | yes |
| WHATWG DOM §4.2.4 Mixin NonElementParentNode | *get an element by ID* | first in tree order | `traverse_descendants` / `find_by_id` | ✓ | yes |
| WHATWG DOM §4.2.6 Mixin ParentNode | `childElementCount` getter | — | `tree_nav.rs:457`; VM `parentnode.rs:204` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | *clone a node* step 5, *clone the children* step 1; step 6.7 | each child; shadow root's children | `clone_children_recursive`; `clone.rs:299`, `:446` | ✓ | yes |
| WHATWG DOM §4.4 Interface Node | *equals* | same number of children; child at identical index | `nodes_equal` (`equality.rs:94-95`) | ✓ | yes |
| WHATWG DOM §4.8 Interface ShadowRoot | *shadow-including inclusive descendant*, *shadow-including tree order* | — | `for_each_shadow_inclusive_descendant` (width only) | ✓ | yes |
| WHATWG DOM §4.11 Interface Text | *descendant text content* | all Text descendants | `collect_text_recursive` (`element/tree.rs:276`) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | stringification step 4; `deleteContents()`; *extract*; *insert* step 4 | same-container child span; reference child | `range/mutation.rs:30`, `:190`, `:337`, `:450` | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | *live range pre-remove steps* 4-5 | boundary in an inclusive descendant | the `Remove.descendants` snapshot | ✓ | yes |
| WHATWG DOM §6.1 Interface NodeIterator | *adjust a node pointer* steps 2.1, 3 | following / preceding node | `node_iterator.rs:172`, `:176` | ✓ | yes |
| WHATWG HTML §2.4.3 Document base URLs | first `base` element in tree order | — | `document_base.rs:84`, `:135` via `subtree_walk` | ✓ | yes |
| WHATWG HTML §3.1.7 DOM tree accessors | *the html element*, *the body element*, *the title element*, `document.title` setter | first matching child | `first_child_with_tag`; `document_props.rs:168`, `:190`, `:350`; `walk.rs:562`, `:573` | ✓ | yes |
| WHATWG HTML §4.10.4 The label element | *labeled control* | first labelable descendant in tree order | `label.rs:93` | ✓ | yes |
| WHATWG HTML §4.10.5.3.9 The list attribute | *suggestions source element* | first element in tree order with that ID | `input.rs:771` | ✓ | yes |
| WHATWG HTML §4.11.1 The details element | *ensure details exclusivity by closing other elements if needed* | — | `details_exclusion.rs:71` via `subtree_walk` | ✓ | yes |
| WHATWG HTML §4.12.1.1 Processing model | *prepare the script element* (which scripts the load finds) | — | `resource.rs:179`, `:46` | ✓ | yes |
| WHATWG HTML §4.13.5 Upgrades | *upgrade an element*, reached per descendant | — | custom-elements consumer / registry (`for_each_shadow_inclusive_descendant`) | ✓ | yes |
| WHATWG HTML §7.4.6.4 Scrolling to a fragment | *find a potential indicated element* step 1 | first in tree order | `scroll.rs:261`, `:265` | ✓ | yes |
| WHATWG HTML §8.5.5 The innerHTML property | *filter and set HTML* step 2; getter → *fragment serializing algorithm steps* | — | `html_fragment.rs:104`; `markup.rs:249` | ✓ | yes |
| WHATWG HTML §13.3 Serializing HTML fragments | step 5 "For each child node of the node, in tree order" | — | `markup.rs:249`, `:353`, `:451`, `:459` | ✓ | yes |
| CSS Selectors L4 §13.2 :empty pseudo-class | — | — | `matching.rs:152` | ✓ | yes |
| CSSOM §6.2 CSS Style Sheet Collections | *document or shadow root CSS style sheets* | — | `cssom_sheet.rs:844` | ✓ | yes |
| CSS Display L4 §1 Introduction | *box tree*: "for each element, CSS generates zero or more boxes" | — | `composed_children` (21 calls) | ✓ | no |
| CSS Shadow L1 §4.1 Flattening the DOM into an Element Tree | *flat tree* | — | `composed_children` | ✓ | no |
| Selection API §3 Selection interface | `containsNode()` | — | `selection.rs:825`; `tidx` owns the site | ✓ | yes |

**Breadth**: K=7 specs, M=29 entries.
**Split decision**: K≥6 and M≥20 put this at the split default. **Single PR is argued, not assumed**: the breadth
is the breadth of the *readers of one accessor*, not of the edit. The edit is in one file of one crate and changes
no consumer's text; a split by spec or by consumer would need the entry to stay capped for the rows not yet
"migrated", i.e. a second entry beside the first, which is the state this slot exists to end. The rows are in the
map so that each has a cell (§7), not because each is edited.

Every section number and title above was looked up with `.claude/tools/webref` on 2026-12-06 (`heading`, `dfn`);
the quoted prose in §0.4, §5.3 and §7 is from `webref body` (`dom concept-tree-child`, `concept-tree-index`,
`concept-node-length`, `concept-node-ensure-pre-insertion-validity`, `concept-node-replace-all`,
`nodeiterator-pre-removing-steps`, `live-range-pre-remove-steps`, `concept-node-clone`, `concept-node-equals`,
`concept-descendant-text-content`, `get-an-element-by-id`, `dom-range-stringifier`, `concept-range-insert`,
`dom-parentnode-childelementcount`, `concept-shadow-including-tree-order`; `html set-and-filter-html`,
`html-fragment-serialisation-algorithm`, `the-body-element-2`, `find-a-potential-indicated-element`;
`selectors-4 empty-pseudo`; `css-display-4 box-tree`; `selection-api dom-selection-containsnode`). Looked up by
`dfn` / `heading` only, prose not read: HTML §2.4.3, §4.10.4, §4.10.5.3.9, §4.11.1, §4.12.1.1, §4.13.5; CSSOM §6.2;
CSS Shadow L1 §4.1.

### §3.1 User-input touch audit

- Every row marked "yes" is reachable from script or markup: the width is the author's (`append` in a loop, or a
  parsed document with more than 10,000 siblings).
- **Exposure removed**: group 1's out-of-range slice (a panic that unwinds out of a VM call; what it does to the
  embedder is `tidx` §11 Q-S1, not re-derived here).
- **Exposure added**: none in kind. A page can already make any reader O(children) below 10,000; above it the
  readers now do the work the algorithm asks for. Memory: the largest new transient is a `Vec<Entity>` of the
  parent's children, which `child_list_uncapped` callers already allocate today.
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

### §4.2 One entry: which names survive (lens table)

Options for the converged reader set:

- **(A)** keep `children_iter` / `children_iter_rev` (lazy, borrow the DOM) and `children` (owned snapshot =
  `children_iter(..).collect()`); delete `child_list_uncapped`.
- **(B)** keep `child_list_uncapped` as the list; delete `children` (12 production and 308 test calls rewritten).
- **(C)** keep both lists with a documented role difference: `child_list_uncapped` = "each child once on a corrupt
  chain" (its `HashSet`).
- **(D)** introduce one new name for the set now.

| Principle (CLAUDE.md) | Chooses / rejects |
|---|---|
| 至上命題 / 根拠の順位 | (1) spec has one "children" → rejects (C)'s two lists; silent between A / B / D |
| ECS-native first | the list is a query over `TreeRelation` links; one query, not a registry → A (one walk in `ChildrenIter`) |
| Side-store → component rule | not engaged: no per-entity state is added; (C)'s per-call `HashSet` is not state |
| core / compat / deprecated | not engaged (no legacy surface) |
| Plugin-first | not engaged (not an extension point) |
| ScriptSession as sole boundary | not engaged: readers only, no write path, no wrapper cache |
| Concurrency by ownership | A: a lazy iterator holds `&EcsDom`, so a loop that mutates must take the owned `children`; that borrow rule is the real role difference between the two shapes, and (B) alone cannot express the lazy shape |
| Security by structure | A / B / D: the bound is in the accessor, not in each caller's care; rejects (C), where the caller must pick the safe one |
| Ideal over pragmatic | rejects (C) (kept only to avoid deciding); A over B on merit, not on diff size: "uncapped" names a contrast that no longer exists |
| 設計優先 / dead code | A: `child_list_uncapped` would return the same list as `children` → delete |
| One issue, one way | A: one walk, two shapes with a borrow-level reason; rejects (C). (D) is `tc`'s single rename; doing it here renames the program's readers twice → rejects (D) |
| Phase design is not a shortcut | A keeps names until `tc`; no interim trait or shim is introduced |
| Supported-surface testing | all options need §7's cells; no difference |
| TODO 先送り禁止 | A defers nothing it plans; §0.3 rows have receivers |
| 後方互換性は維持しない | rejects keeping `child_list_uncapped` as an alias |
| 1000-line debt | A touches no file over 1000 lines (§7.1); B would touch 39 test files (§5.1, verified 2026-12-06), one check each |
| Edge-dense | no difference |
| html5ever 非依存 | not engaged |
| Layering mandate | the edit is in `elidex-ecs`; no algorithm moves into VM `host/` |

Every engaged row chooses **(A)**. Decided: (A), by design principle (rank 2; the spec is silent on accessor
names).

### §4.3 ECS-native / layering check

The child list stays a read over `TreeRelation` components; nothing is cached, no side-store appears, no component
is added. `elidex-ecs` owns the accessor; `elidex-dom-api`, `elidex-script-session` and the others only call it.

## §5. Populations

### §5.0 Method

Production = not in a test path and not inside a file's inline test module, and not a comment line. The script
below is the method (path rule, inline-module rule, comment rule); run from the repo root at `78c34407`.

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

(dom-api paths are under `crates/dom/elidex-dom-api/src/`.) The other **64 calls are width-sensitive**. The brief's
reviewer sweeps counted 58 + 15; this derivation counts 64 + 11 of 75 and could not reconcile the difference
without their lists (§12 U-1).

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

### §5.3 The 64 width-sensitive calls by severity

Highest first. "Verified" = this memo's author read the site at `78c34407` (not a reviewer's report).

1. **PANIC** — `range/mutation.rs:30-31` (`to_string`), `:190-192` (`delete_contents`), `:337-339`
   (`extract_contents`): `children[self.start_offset..end.min(children.len())]` over the capped list, the start not
   clamped. Live-range offsets are maintained by arithmetic on event indices, so they exceed 10,000 on a wide
   parent: range `(p, 9999)`-`(p, 10000)` on 10,000 children, insert 10 children at `p`'s front, `deleteContents`
   → `children[10009..10000]`. And `:450-451` (`insert_node`'s reference child: `children.get(start_offset)` is
   `None` past the cap, so the node is appended). **Verified** (the four sites; the offset arithmetic is `tidx`
   §6 F-1's reading, not re-read). 4 calls.
2. **PAGE LOAD** — `elidex-navigation` `resource.rs:46` (`collect_text_content`), `:97` (`collect_styles`), `:179`
   (`collect_scripts`), `:220` (`collect_images`); `loader.rs:319`, `:321` (`extract_manifest_url`). A script,
   stylesheet or image after 10,000 siblings is never loaded. Sites listed by the script; not read beyond the
   call line. 6 calls.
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
10. **Range / Selection conversions** — `range/mod.rs:385` (`child_index`), `:406` (`node_length`);
    `selection.rs:825` (`node_fully_contained`). The sites are `tidx`'s (§0.2); their width is this PR's. 3 calls.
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
sites of §5.1.

### §5.4 `child_list_uncapped`: 18 production calls, 5 test calls, renamed

Counts verified 2026-12-06 via `python3 prodsites.py '\bchild_list_uncapped\('` → prod 19 lines in 8 files (1 definition
+ 18 calls), test 5 lines in 4 files (5 calls).

- `elidex-ecs` `tree/walkers.rs:125`, `:212`, `:218`.
- dom-api `char_data/document_props.rs:256`; `element/table_mutation/mod.rs:288`, `:293`, `:361`;
  `focus/delegate.rs:206`, `:242`; `live_collection/mod.rs:281`, `:287`, `:298`, `:319`, `:401`, `:421`;
  `range/mutation.rs:468`, `:573`.
- script-session `mutation/child_list.rs:85`.
- tests: `elidex-ecs` `dom/tests/destroy.rs:458`; dom-api `element/table_mutation/tests.rs:208`, `:216`,
  `element/tests_select.rs:393`; script-session `mutation/html_fragment.rs:318` (inline test).

Each becomes `children(..)`: the same return type, a rename with no judgement per site. The
`.into_iter().rev()` callers keep that shape (not `children_iter_rev`, which reads the other stored link:
§0.3 row 8).

### §5.5 Text that states the cap or the split

Comments and docs the code PR rewrites (each names a contrast that will not exist): `navigation.rs:346-353`,
`:372-382`, `:399-403`, `:413-418`; `dom/mod.rs:916-924`; `tree/walkers.rs:108`, `:164`; `tree/teardown.rs:230-234`,
`:386`; `tree_clone.rs:291-292` (reads true, checked only); dom-api `range/mutation.rs:459-463`, `:568-572`,
`focus/delegate.rs:190`, `:227`; script-session `mutation/child_list.rs:520`; test comments
`range/tests.rs:257-259`, `mutation/tests.rs:841-844`, `dom/tests/destroy.rs:443-446`; VM
`tests_html_select_proto.rs:812-816` (says the option ceiling is "coupled to the `children_iter` walk limit"; the
ceiling is `MAX_OPTIONS` = 100,000 in `element/select.rs:48` since #863, and the test's value 2³² − 1 exceeds
either, so only the comment changes). Found by
`git grep -n -E 'children_iter|children\(|ChildrenIter|sibling (walk|cap)|breadth' -- 'crates/**/*.rs' | grep -E 'cap|truncat|10[_,]?000|MAX_ANCESTOR'`
(18 lines) and `git grep -n 'child_list_uncapped' -- crates` (the comment lines). Plan memos under `docs/plans/`
that name `child_list_uncapped` (19 lines in 10 files: `git grep -n 'child_list_uncapped' -- ':!crates'`) are
records and are not edited.

### §5.6 Intentional reliance on the cap

Searched: tests naming `MAX_ANCESTOR_DEPTH` (verified 2026-12-06: `python3 prodsites.py 'MAX_ANCESTOR_DEPTH' test` → 53 lines in 16
files) and tests built at the boundary
(`python3 prodsites.py '10_?00[0-9]|9_?999|MAX_ANCESTOR_DEPTH *[-+] *[0-9]' test`), each read against the child
readers.

**Must change (3 assertions, 2 files; verified by reading):**

- `crates/core/elidex-ecs/src/dom/tests/structural_edges.rs:301`:
  `assert_eq!(dom.children(host), lights[..MAX_ANCESTOR_DEPTH])` → the full `lights`.
- `structural_edges.rs:317`: `assert_eq!(dom.children(owner), visible[..MAX_ANCESTOR_DEPTH - 1])` (the stored
  internal root "consumes one physical step") → the full `visible`; the comment at `:311` goes with it.
- `crates/core/elidex-ecs/src/dom/tests/destroy.rs:462-466`: `dom.children(root).len() == MAX_ANCESTOR_DEPTH`,
  "the capped enumerator truncates (contrast)" → deleted with the contrast; `:458`'s uncapped assertion becomes
  `children(root).len()`.

**Checked, no change in expected value**: the breadth cells that already expect the full width
(`tests/traversal.rs:299-317`, `tests/adopt_on_insert.rs:409-440`, `tests/template_owner.rs:191-222`,
`tests_bind.rs:144-166` U11, `focus/tests.rs:718-739`, `char_data/tests/document_props.rs:376-386`,
`table_mutation/tests.rs:193-209`, `tests_select.rs:391-393`, `elidex-style` `tests/shadow_compat.rs:497-`,
`:592-`); the depth cells (unrelated). **Production code that relies on the width cut on purpose: none found.**
The only production comment that ties a limit to the reader's cap is the stale select comment of §5.5.

### §5.7 Neighbour population (for the receiver of §0.3 row 2)

`python3 prodsites.py '\bget_(next|prev)_sibling\('` → 63 production lines in 23 files (verified 2026-12-06). Not
classified here.

## §6. Corrupt-tree behaviour and cost

A corrupt chain is a stored link state the mutation API does not produce (tests make one with raw world writes).
No path from script to one is known to this memo; that is an assumption, not a measurement (§12 U-5).

| | Today | After |
|---|---|---|
| `children` / `children_iter` on a cyclic `next_sibling` chain | 10,000 steps, entries repeat | `world.len()` steps, entries repeat |
| `children_iter_rev` on a cyclic `prev_sibling` chain | 10,000 steps | `world.len()` steps |
| `child_list_uncapped` (18 callers) on a cyclic chain | each child once, stops at the first repeat; a `HashSet` per call | the row above |
| world smaller than 10,000 entities, 3-node cycle | 10,000 entries | at most `world.len()` entries (fewer) |
| world larger than 10,000 | 10,000 entries | more, bounded by the world |
| a walker without its own `visited` set over nested cyclic lists | ≤ 10,000 per level, multiplied per level | ≤ `world.len()` per level, multiplied per level: the same kind, a different constant |
| a walker with a `visited` set (`for_each_uncapped_shadow_inclusive`, `for_each_clone_created`: `walkers.rs:111-143`, `:172-198`) | each entity once | each entity once (the set dedupes the repeats; one list read costs ≤ `world.len()`) |
| well-formed list of width w | min(w, 10,000) steps | w steps |

Termination argument: `ChildrenIter`'s `next` decrements `remaining` on every stored sibling it visits, yielded or
skipped, and ends at 0; `world.len()` is finite. Soundness of the bound: a well-formed chain visits each live
entity at most once, so it ends before the budget does.

Neighbours on cost: §0.3 rows 1 and 8.

## §7. Cells and mutants

Expected values are spec values (§3, rank (1)) except C3 (**elidex-defined**: the corrupt-chain bound, §0.4 item
4). None is taken from another implementation, and none asserts a known defect as the result.

**Fixtures.** `WIDE` = 10,002 (a local constant in each new file, commented "past the former sibling cap of
10,000"; the cells do not name `MAX_ANCESTOR_DEPTH`, which no longer describes width). Wide parent **WP**: `p` with
`WIDE` children, the first `a`, the last `z`. **Construction is linear**: either one
`insert_children_before(p, &nodes, None)` (as `focus/tests.rs:723-726` does), or `append_child` with no dispatcher
installed (O(1) at the `last_child` link), or from script by `prepend` (index 0). A cell that needs a dispatcher
builds the tree first and installs it after (§0.3 row 1).

**`crates/core/elidex-ecs/src/dom/tests/wide_children.rs` (NEW)**, registered in `dom/tests/mod.rs`.

| Cell | Operation | Expected | Predicted at base |
|---|---|---|---|
| C1 | WP: `children(p)`, `children_iter(p)`, `children_iter_rev(p)` | each `WIDE` long; forward first = `a`, last = `z`; reverse = forward reversed | 10,000 each; forward lacks `z`; reverse lacks `a` |
| C2 | host with its shadow root stored first and exactly 10,000 tree children: `children(h)` | 10,000 | 9,999 |
| C3 | a 3-child list made cyclic by a raw link write, in a world of fewer than 100 entities: `children_iter(p).count()`, `children_iter_rev` on the mirrored write | terminates; `≤ world.len()`; every cycle member present | 10,000 (red: the bound) |
| C4 | WP with `id="k"` on `a`: `find_by_id(root, "k")`; `traverse_descendants` collecting | `Some(a)`; `WIDE` nodes in tree order | `None`; 10,000 nodes, starting at the third child |
| C5 | WP, and a shadow root with `WIDE` children: `for_each_shadow_inclusive_descendant` | visits all | 10,001 / 10,000 + host |
| C6 | **`Remove.descendants`**: `g` > WP; a recording dispatcher installed after construction; `remove_child(g, p)` | the event's `descendants` has `WIDE + 1` entries and contains `z` | 10,001 entries, no `z` |
| C7 | `clone_subtree` of WP | the clone has `WIDE` children | 10,000 |
| C8 | two WPs equal except the last child's data: `nodes_equal` | `false` | `true` |
| C9 | `composed_children(p)` | `WIDE` | 10,000 |
| C10 | document = [10,000 comments, `html`]: `first_child_with_tag(doc, "html")` | `Some` | `None` |

**`crates/dom/elidex-dom-api/src/wide_children_tests.rs` (NEW)**, registered in `lib.rs` as the existing
`creation_owner_tests` is (`lib.rs:15-16`).

| Cell | Operation | Expected | Predicted at base |
|---|---|---|---|
| **P1** (PM-required; = `tidx` W7b, shared-cell rule) | `p` with exactly 10,000 children, live range `(p, 9999)`-`(p, 10000)`, two inserts at the front, then `to_string`; `delete_contents`; `extract_contents` (three tests). **Written and run first; the PR body quotes the panic message** | the last child's text; one record removing it; a fragment holding it | **a panic in each** (`children[10001..10000]`) |
| P2 (= `tidx` W9) | range collapsed at `(p, WIDE − 1)`: `insert_node(x)` | `x` at index `WIDE − 1`, before `z` | `x` appended after `z` |
| **V1** (PM-required) | document = [10,000 comments, `html`]: `appendChild(doc, el)` through the handler | `HierarchyRequestError` (pre-insert validity step 9.1: "parent has an element child") | accepted: two element children |
| V2 | document = [10,000 comments, doctype]: insert a second doctype | `HierarchyRequestError` (step 11) | accepted |
| V3 | fragment = [10,000 comments, Text] into a document; fragment = [10,000 comments, `el`, `el`] | `HierarchyRequestError` twice (step 8.1) | accepted twice |
| **S1** (PM-required) | WP of `<i>`: the `innerHTML` getter | `WIDE` occurrences of `<i></i>` | 10,000 |
| S2 | WP of Text "x" with `z` = "Z": the `textContent` getter | length `WIDE`, ends with "Z" | length 10,000, no "Z" |
| K1 | template whose contents have `WIDE` children, and a clonable shadow root with `WIDE` children: `cloneNode(true)` | `WIDE` each | 10,000 each |
| **N1** (PM-required, facet (e)) | NodeIterator rooted at `p`, reference `z`, pointer before = false; remove `z` (`removed_index` = `WIDE − 1`) | reference = the child now last, pointer before = false (§6.1 *adjust a node pointer* steps 3-4) | reference = `p` (the root), pointer before = true |
| N2 | NodeIterator rooted at `g`, reference `z` inside WP; remove `p` from `g` | the reference leaves the removed subtree (steps 1-4) | unchanged: `z` is not in the snapshot |
| **D1** (PM-required, with C6) | live range with its start in `z`; remove `p` from `g` through the live-range bridge | start = `(g, index of p)` (*live range pre-remove steps* 4) | start stays in `z` |
| G1 | connected WP with `id` on `a`: the `getElementById` handler | `a` | null |
| B1 | `head` with `WIDE` children, the first a `base href`: the document base URL | that `base`'s URL | the fallback: the `base` is not found |
| T1-T6 | group 12, one each: `childElementCount` (`WIDE`); `document.body` after 10,000 comments in `html` (found); `title` setter on a `title` with `WIDE` children (one child after); `tBodies`-side row collection on a section of `WIDE` rows (`WIDE`); a `style` element after 10,000 siblings in `styleSheets` (present); first `summary` after 10,000 comments (is the first summary) | as stated | 10,000 / not found / `WIDE − 9,999` children / 10,000 / absent / not the first summary |
| R1 (= `tidx` W1, W4; shared-cell rule) | `node_length(p)`; `select_node(z)` | `WIDE`; `(p, WIDE − 1)`-`(p, WIDE)` | 10,000; `(p, 0)`-`(p, 1)` |

**Other crates** (one new file each; none of the hosts is near 1000 lines except where noted in §7.1).

| Cell | File | Operation | Expected | Predicted at base |
|---|---|---|---|---|
| H1 | `crates/script/elidex-script-session/src/mutation/tests_wide_children.rs` (NEW), registered in `mutation/mod.rs` beside `tests_replace_all` | `apply_set_inner_html` on WP with one new node | `p`'s children = the new node only (*replace all* steps 1, 5) | 2 old children remain before the new node |
| L1-L4 | `crates/shell/elidex-navigation/src/resource_wide_tests.rs` (NEW) | `body` = [10,000 `<i>`, then the element]: `extract_script_sources`, `extract_style_sources`, `extract_image_sources`; an inline `script` whose text is its 10,001st Text child | one source each; the text is read | zero sources; empty text |
| L5 | the same file if `extract_manifest_url` (private, `loader.rs:315`) is reachable from it, else `loader.rs`'s inline `mod tests` (`:503`; the file is 648 lines) | `head` = [10,000 comments, `link rel=manifest`] | the manifest URL | `None` |
| Y1 | `crates/layout/elidex-layout/src/layout/tests/wide_children.rs` (NEW) | `body` with `WIDE` block children of fixed height, `layout_tree` | the last child has a layout box at y = (`WIDE` − 1) × height; the parent's height covers all | the children past 10,000 have no box |
| Y2 | the same file | an absolutely positioned child at index 10,001 of its containing block (`positioned/mod.rs:194`) | it is laid out | it is skipped |
| E0 | `elidex-css` selector tests, a new file beside the existing ones | 10,000 comments then one element: `:empty` | does not match | matches |
| E1-E5 | `crates/script/elidex-js/src/vm/tests/tests_wide_children.rs` (NEW), registered in `vm/tests/mod.rs`; trees built from script by `prepend` | E1 = `tidx` E9 verbatim (the panic script; shared-cell rule). E2 `p.innerHTML = '<b></b>'` → `p.childNodes.length === 1`. E3 10,000 comments prepended to `document`, then `document.appendChild(el)` throws `HierarchyRequestError`. E4 `p.childElementCount === 10002`. E5 `document.getElementById` of the first child of a connected wide parent | as stated | E1 a panic that unwinds out of the VM call; E2 3; E3 no throw; E4 10000; E5 null |

Helper names the sketches assume and the code PR confirms before writing (§12 U-2): the recording dispatcher for
C6 (`install_mock` in `dom/tests/mutation_hook.rs:163` records `MockEvent`s; whether it keeps `descendants` was not
read), the live-range registry harness for P1 / D1 (`range/live_tests.rs`), the layout test harness for Y1 / Y2,
and the selector test location for E0.

**Cost.** About 35 wide tests. Each builds 10,002 nodes linearly. The code PR reports their wall time (debug
profile) per crate; a single test over about one second is reported to the driver before landing, not dropped
(§12 OQ-5).

**Mutants** (final head only, at most 2 in parallel; each must be red on the cells named):

- M1 `children_iter`'s budget back to `MAX_ANCESTOR_DEPTH` → C1 (forward), C2, C5-C10, P1, P2, V1-V3, S1, S2, K1,
  N1, N2, D1, T1-T6, R1, H1, L1-L5, Y1, Y2, E0, E1-E4.
- M2 `children_iter_rev`'s budget back → C1 (reverse), C4, G1, B1, E5.
- M3 `children` back to its own capped loop → C1 (`children`), C7, C9, H1, L5, K1, and the three edited
  assertions of §5.6.
- M4 either budget to a constant larger than any test world (e.g. `usize::MAX`) → C3 does not terminate; the
  runner's timeout is the red. If the code PR finds that unusable as evidence, C3's small-world bound
  (`≤ world.len()` in a world of fewer than 100) is the cell that kills "budget = 1,000,000".
- M5 `collect_inclusive_descendants` reading a capped copy → C6, D1, N2.
- Known equivalent: budget `world.len() − 1` (the parent is one of the live entities, so a well-formed child list
  has at most `world.len() − 1` members); not run.

### §7.1 1000-line count at `78c34407`

`wc -l`: production files edited: `tree/navigation.rs` 485, `dom/mod.rs` 958 (comment lines only; stays under),
`tree/walkers.rs` 511, `tree/teardown.rs` 411, `live_collection/mod.rs` 552, `table_mutation/mod.rs` 640,
`document_props.rs` 410, `focus/delegate.rs` 254, `range/mutation.rs` 608, `mutation/child_list.rs` 550,
`mutation/html_fragment.rs` 899 (one test line renamed). **`tree/mutation.rs` is 1005 lines and is not edited**
(`collect_inclusive_descendants` calls `children_iter`, whose text does not change), so the touch-time split does
not fire. Test files edited: `structural_edges.rs` 321, `destroy.rs` 634, `table_mutation/tests.rs` 320,
`tests_select.rs` 452, `range/tests.rs` 678 and `mutation/tests.rs` 924 (comment only), VM
`tests_html_select_proto.rs` 955 (comment only, no added line). Every cell goes into a new file, so no file
crosses 1000. Re-counted on the code PR's base (§10 item 6).

## §8. Edges and landing items

- **`tidx`**: §0.2. At landing the driver reports which order happened and, in order A, that the `tidx` memo's
  §6 / §7 / §0.2 rows 11-12 need the erratum (§12 OQ-2).
- **Tree-model umbrella §1.3** lists "the list, the uncapped list" in `tc`'s one set, and `tidx` §0.2 row 11 says
  "`tc`'s one set keeps a capped iterator beside the uncapped list". After this PR there is one list and no capped
  iterator. The umbrella's text is the tree-model program's to correct (§12 OQ-3); this PR does not edit it.
- **`#11-capped-walker-deep-element-processing`**: the comment at `walkers.rs:164` ("the capped
  `for_each_shadow_inclusive_descendant` and this uncapped walk coexist only until that slot's PR") stays true for
  depth and is reworded for width. What the ledger records is the PM's (§12 OQ-4).
- **RC-1a / Range contents program**: no edge from this PR; the edge stays on `tidx`.
- **Plan-memo checkers**: this memo is outside the VM-P4 family; no family checker applies.

## §9. Gate

`/elidex-plan-review` on this memo before any code (the review decides whether §1's single-PR verdict holds).
Preflight: `python3 .claude/skills/elidex-plan-review/preflight.py docs/plans/2026-12-ecs-capped-child-reader-width.md`
(run for R0: §12 U-7 records the result).

## §10. Definition of done

1. `git grep -n 'child_list_uncapped' -- crates` → 0 (control: the same grep at `78c34407` → 37).
2. Every cell of §7 was run at the code PR's base before the edit and its result recorded in the PR body: red as
   predicted, or the difference reported to the driver before the edit is applied. P1 first, with the panic
   message quoted (order A), or the citation of `tidx`'s record (order B).
3. `python3 prodsites.py 'remaining: MAX_ANCESTOR_DEPTH|count > MAX_ANCESTOR_DEPTH'` → 0 in `navigation.rs`
   (control at `78c34407`: 3).
4. The three assertions of §5.6 assert the full list; no test asserts a truncated child list
   (`git grep -n -E 'children\(.*\[\.\.MAX_ANCESTOR_DEPTH' -- crates` → 0; control at base → 2).
5. Every comment of §5.5 states the one fact; none says "capped", "uncapped" or "truncate" about a child reader.
6. No file over 1000 lines gained a line (§7.1 re-counted).
7. Mutants M1-M3 and M5 red on their cells at the final head.
8. `cargo test -p elidex-ecs -p elidex-dom-api -p elidex-script-session -p elidex-navigation -p elidex-layout
   -p elidex-css -p elidex-js --all-features`, then `mise run ci`, by the code PR.

## §11. Premises found wrong or not foreseen

- **P-1. `EcsDom::children` is in `tree/navigation.rs`**, not `dom/mod.rs` (the brief's location); `dom/mod.rs`
  holds the constant and the two iterator types.
- **P-2. "REPLACE" needs no call-site edit.** With the budget in the entry, the 64 width-sensitive calls change by
  consequence. The only call-site edits are the 23 renames of §5.4.
- **P-3. A seventh capped wrapper family**: dom-api `subtree_walk` (reverse reader; details exclusivity and base
  URL lose the *leading* children). And two `composed_children` callers in `hit_test.rs`, a production file a
  `*test*` path exclusion hides.
- **P-4. The panic group is already in `tidx`'s plan** (its F-1, W7a / W7b / E9, row 4). Which PR shows the red
  depends on the order (§0.2).
- **P-5. The select length-setter comment** ties its ceiling to the reader's cap; the code does not (§5.5).
- **R-1 (risk). Corrupt chains for the 18 renamed callers** change from "each child once" to "repeats up to
  `world.len()`" (§6). Callers with their own `visited` set are unaffected; `live_collection`, `table_mutation`,
  `focus/delegate`, `range/mutation.rs:468` / `:573` and `child_list.rs:85` have none. No reachable corrupt chain
  is known (§12 U-5); the plan-review weighs it.
- **R-2 (risk). Wide cells' wall time** (§7 Cost).

## §12. Open questions

**For the PM (this memo decides none of them):**

- **OQ-1. Landing order with `tidx`.** Order A: this PR shows the panic red and delivers the width half of
  `tidx`; `tidx` shrinks to its shadow-host row, its clamp and its comments, and its memo needs an erratum. Order
  B: `tidx` lands as written; this PR's P1 / E1 are green at its base, so PM 1563's "the red must show the panic"
  is met by `tidx`'s record, not by this PR's run. Which order, and in order B whether that citation satisfies
  PM 1563.
- **OQ-2. Who writes the `tidx` erratum in order A** (its §6 predictions, §7 "Predicted at base" for W1-W5, W7a,
  W7b, W9, W9b, W10, E8, E9, its mutants M2-M4 and M6-M8, its §0.2 rows 11-12, and its edit's accessor name), and
  whether `tidx`'s R3 review status survives it.
- **OQ-3. The umbrella's §1.3 "the uncapped list"** and `tidx` §0.2 row 11's "capped iterator beside the uncapped
  list": an erratum for the tree-model program after this PR. Who carries it.
- **OQ-4. Ledger dispositions at landing**: this slot's closure evidence; the width part of
  `#11-capped-walker-deep-element-processing` (its depth part stays); `#11-range-position-read-full-scan` (its
  `HashSet` half disappears, its full-scan half stays).
- **OQ-5. The cost of about 35 wide tests** in CI: acceptable as is, or a ceiling the code PR must meet.
- **OQ-6. The concept-sweep slot for hand-rolled sibling walks** (§0.3 row 2): §5.7's count is offered as its
  input. Some of those loops are unbounded, which is a termination question on a corrupt chain as well as a width
  one; whether that belongs in the same slot.
- **OQ-7. The script-reachable panic at base** (group 1): whether it is handled under `SECURITY.md` in addition
  to this slot.

**Could not verify (U):**

- **U-1.** The reviewers' 58 REPLACE / 15 KEEP split: this memo measures 64 / 11 of 75 and has no access to their
  lists.
- **U-2.** The test helpers named in §7 (their exact names and whether they expose what the cells assert).
  Questions for a scout: does `MockEvent` keep `Remove.descendants`; which harness in `range/live_tests.rs`
  registers a live range and drives `after_remove_with_descendants`; which helper in
  `crates/layout/elidex-layout/src/layout/tests/` builds a styled tree for `layout_tree`; where `elidex-css`'s
  `:empty` tests live; whether `extract_manifest_url` is reachable from a sibling test file.
- **U-3.** The ledger: no slot text or status was read (it is outside this repository).
- **U-4.** `docs/plans/2026-12-checked-edge-membership.md` was not read: whether it plans to change the unchecked
  readers.
- **U-5.** That no script path produces a corrupt sibling chain: assumed, not measured.
- **U-6.** No cargo, no test, no mutant was run. Every "predicted at base" is a code reading. Read by the author
  at `78c34407`: the entry (`navigation.rs:343-427`, `dom/mod.rs:886-947`), #863's diff of `navigation.rs` /
  `tree/mod.rs` / `dom/mod.rs`, `range/mutation.rs:24-34`, `:186-194`, `:334-341`, `:444-453`,
  `html_fragment.rs:96-110`, `child_node/mod.rs:96-226`, `node_iterator.rs:118-250`, `walkers.rs:55-222`,
  `:466-494`, `tree/mutation.rs:915-995`, and the tests of §5.6. Every other site is a line the script listed with
  its enclosing function, not a read of the function.
- **U-7.** Preflight on R0 (2026-12-06): exit 0. Citation verify ok for the 21 unique citations it parses (DOM,
  HTML, Selectors). Four labels are not in its table (CSS Display L4, CSS Shadow L1, CSSOM, Selection API), so
  those four rows were checked by hand with `webref dfn` / `heading` only. It reports the split default (K=7,
  M=29), which §3 answers, and 9 soft grep-pass notes (width figures such as "10,000 entries" read as
  enumeration claims, and the glob in §5.0's script).
