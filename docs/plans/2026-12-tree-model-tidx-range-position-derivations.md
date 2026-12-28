# Tree model tidx — Range's position and length derivations count one uncapped tree-child list (per-PR plan-memo)

**Status.** Draft R3 (2026-12-03). The architect's structural review PASSED at `13c4d111` (r1,
`handoff/architect/reviews/2026-12-tree-model-tidx-range-position-derivations.md-13c4d111.md`). R1 applied PM 1386
(scope, OQ-1 / OQ-2) and answered that review's four plan-review items. R2 applied an advisory pre-review of R1
(PM 948, on `2b84196c`; §13); R2.1 recorded the PM's 12-03 resolutions. `/elidex-plan-review` then ran in full on
R2.1 (`5573a0d9`). **R3 answers its findings (§14) and applies PM 1398.** The six sites and the edit are unchanged;
R3 corrects what the memo declares about them: every receiver's status as the ledger has it (all registered,
§0.2), the writers bounded by `index_in_parent` (§0.2 row 2, §2 CAP × LIVE), OQ-3's trigger for B (PM 1398:
§10 item 7, §11 R-1, §12), the receiver of the interim cost (`#11-range-position-read-full-scan`, PM 1398: registered
2026-12-03, Re-eval 2026-12-31), and the citations of §3. The plan PR now also carries the umbrella's PM 1384 erratum (§8).
**R3.2 (2026-12-06) re-grounds the memo at `51e5e682`** (this branch merged with `origin/main` `78c34407`, which
contains #863 `c54ae210` and #900 `7e78a49f`). Two code facts R3 relied on are gone, both removed by #863:
`EcsDom::index_in_parent` has no sibling cap, so the writers of §0.2 row 2 report their index at every width, and
`childNodes` no longer stops at 10,000 (§0.2 rows 2, 4, 5, 11; §2 CAP × LIVE; §8; §15). The six sites, the edit, the
cells and the mutants are unchanged; R3.2 decides no slot's status (§12).
**R3.3 (2026-12-06, at `d5fc0565`; code identical to `51e5e682`)** answers a focused re-review of R3.2 (§15): the
index is right at every width, but the `Remove` event's descendant snapshot still stops at 10,000 stored children
per node (`children_iter`), so a boundary inside a wide removed subtree can miss DOM §5.6 *live range pre-remove
steps* 4–5 at base and after `tidx` alike (§0.2 row 2, §2 CAP × LIVE). It records PM 1556 and PM 1557 (§12).
R3.3's new line cites into `range/live.rs` and `tree/mod.rs` (both differ from `4b2c3e7c`) are lines at
`d5fc0565`, whose `crates/` is identical to `51e5e682` (`git diff --stat 51e5e682 d5fc0565 -- crates` → empty) (§16).
Next: the re-check of R3 that the plan-review's Step 5 asks for (the driver's). `tidx` is a provisional slice name
(PM 1384).

Slice **`tidx`** of the umbrella
[2026-11-tree-model-shadow-root-is-a-root-umbrella.md](2026-11-tree-model-shadow-root-is-a-root-umbrella.md)
(ratified, PR #648). Added by **PM 1384** (2026-12-03), ordered **before `ta`**: tp → tsel → tq → **tidx** → ta.
Census: [2026-11-tree-model-census.md](2026-11-tree-model-census.md) (C-3). Format precedent: the `tq` plan
([2026-11-tree-model-tq-range-contained-walk.md](2026-11-tree-model-tq-range-contained-walk.md), #660; code #670
`398df797`). Base: `origin/main` `4b2c3e7c` (2026-12-03); every code fact below was read there, except the facts
R3 adds (§0.2 row 2's writers), read at this branch's `5573a0d9`, which merges `origin/main` `7490a59f`. Of the
files this memo cites, that merge changes one, `live_collection/mod.rs` (#854), which is cited by symbol
(`git diff --name-only 4b2c3e7c 5573a0d9`, each path looked up in this memo → 1; control: `range/mod.rs` is cited
and is not in the diff). **R3.2** re-read every cited file at `51e5e682`. Of the files this memo cites by line, these
differ from `4b2c3e7c`: in `crates/core/elidex-ecs/src/dom`, `mod.rs`, `shadow.rs`, `tree/navigation.rs`,
`tree/walkers.rs`, `tree/mutation.rs`, `tree/teardown.rs`; `char_data/split_text.rs`, `node_methods/core.rs`;
`elidex-script-session`'s `mutation/child_list.rs`; the VM's `tests_selection.rs` (a line count). Outside §13 and §14,
a line cite into one of them is a line at `51e5e682`; every other line cite is a line at `4b2c3e7c` in a file that is
byte-identical at `51e5e682` (`git diff --name-only 4b2c3e7c 51e5e682`, each cited path looked up → not listed;
control: `tree/navigation.rs` is listed). §13 and §14 are records of their reviews and keep the lines read then. **No cargo command was run for this memo** (machine-wide CI queue): each "today" value is a reading of the code, marked *predicted*, and
is measured red-first by the code PR (§10 item 2). Owner lane: L3 DOM/form. Implementer: DOM-Codex after ratify
(PM 1356 / 1358).

**Why the slice exists.** The architect ruling
`handoff/architect/rulings/2026-12-02-range-rc1-order-split-null-parent.md` (r3, adopted by PM 1374), Q-1: the Range
contents program's RC-1a enumerates the common ancestor's tree children by index, and its input contract is "start ≤
end in the same child list it enumerates". The setters that keep that contract compare with a different list on a
shadow host, so script can build a reversed range there. The ruling's item 1 asks the tree-model program to deliver,
before RC-1a, "the three derivations of Range position and length on one uncapped exposed child list". PM 1384 takes
the small-slice form: `tidx` satisfies D13 (a)'s input contract first, and **PM 747 Q-2 is amended** (RC-1a waits
for `tidx`, not for `tc`); `tc` later renames these reads, as it does `tq`'s (PM 820).

Stated in the umbrella and only referred to here: the rule (§1), the child side and its rename (§1.3), the pair
matrix (§2), the program order (§5.1), the slots (§7.1). This memo adds the population, the edit, the declared
changes, the cells and the mutants. The umbrella's own text about `tidx` (its slice row, order, pairs and slots) is
the PM 1384 erratum this plan PR carries (§8).

## §0. Scope

### §0.1 In scope

One fact, for every read in Range and Selection that converts between a child and an offset: **the list is
`EcsDom::child_list_uncapped`** (`crates/core/elidex-ecs/src/dom/tree/navigation.rs:383-397`: the stored children
without `ShadowRoot` entities, no sibling cap, a `visited` set against a cyclic chain). No new `EcsDom` accessor.

| # | Site at `4b2c3e7c` | Base | `tidx` |
|---|---|---|---|
| 1 | `child_index_in_ancestor` (`crates/dom/elidex-dom-api/src/range/mod.rs:452-473`), the index step of `compare_points` (`:411-446`) | climbs by `get_parent` (`:455`), then counts **stored** siblings with `get_first_child` / `get_next_sibling` (`:461`, `:467`): a shadow root stored before the child is counted | the climb is unchanged (`ta` / `tr`); the count is `child_index(ancestor, current, dom)` (row 2), so the function keeps one job, the climb |
| 2 | `child_index` (`range/mod.rs:384-388`) | `children_iter(parent).position(..).unwrap_or(0)`: tree children, capped at `MAX_ANCESTOR_DEPTH` (10,000, `crates/core/elidex-ecs/src/dom/mod.rs:52`) | `child_list_uncapped(parent)`, same `position(..).unwrap_or(0)` |
| 3 | `node_length`, non-CharacterData branch (`range/mod.rs:406`) | `children_iter(node).count()`: capped | `child_list_uncapped(node).len()` |
| 4 | the same-container child span of `to_string`, `delete_contents`, `extract_contents` (`crates/dom/elidex-dom-api/src/range/mutation.rs:30-31`, `:190-192`, `:337-339`) | `children_iter(start).collect()`, then `children[start_offset..end_offset.min(len)]`: capped list, the end clamped, the start not | one private helper `children_between_offsets` (NEW: tidx) in `range/mod.rs`: `child_list_uncapped(container)`, both offsets clamped to the list (`end.min(len)`, then `start.min(end)`), returns the span in the list's own allocation |
| 5 | `insert_node`'s reference child (`range/mutation.rs:450-451`) | `children_iter(start).collect()`, `children.get(start_offset)`: capped | `child_list_uncapped(start_container).get(start_offset)` |
| 6 | `node_fully_contained` (`crates/dom/elidex-dom-api/src/selection.rs:825-828`), the index of `Selection.containsNode` | `children_iter(parent).collect()`, `position(..)`, `false` when not found: capped | `child_list_uncapped(parent)`, same `position` / `false` |

Rows 1-3 are the three derivations PM 1384 names. Rows 4-6 are the rest of the same population, found by measuring
it (§5.2); rows 4-5 are required for rows 2-3 to be safe (§11 P-1). **PM 1386** (2026-12-03) approved them as scope:
the same-container span helper with both offsets clamped, replacing the three spans of `range/mutation.rs` (row 4),
`insert_node`'s reference child (row 5) and Selection's `node_fully_contained` (row 6), all reading the uncapped
list (§12 OQ-1, resolved).

Plus doc comments in two places, so no comment keeps reading true over a different list: the comments of the three
functions and of the new helper (a **target**, §4.1 and §10 item 5: each will cite the definition it implements and
name the one list. At base only `node_length`'s cites the spec, §4.2 *length*; `child_index`'s and
`child_index_in_ancestor`'s cite nothing), and the root-clause
bullet of `contained_top_level_nodes` (`range/mutation.rs:84-94`), whose last clause says the exclusion of
shadow-start candidates rests on `child_index_in_ancestor` counting the stored shadow root "so this holds only until
that slot changes the count". `tidx` is that change; §4.3 shows the exclusion does not rest on that count, and the
clause is rewritten to name what it does rest on. Plus the cells of §7. Nothing else.

### §0.2 Out of scope (and whose it is)

| # | Not changed by `tidx` | Receiver |
|---|---|---|
| 1 | `tree_order_cmp`'s `sibling_order` stops after 100,000 steps and answers "after" (`crates/core/elidex-ecs/src/dom/tree/walkers.rs:308-324`, the cut at `:318`); `compare_points` reaches it for two containers neither of which is an ancestor of the other (`range/mod.rs:441`), so past 100,000 siblings it can misorder two boundary points | `#11-tree-order-sibling-order-step-cap` (registered 2026-12-03; ledger read 2026-12-03: its text names `sibling_order`'s 100,000-step cut and, among what it reaches, `compare_points`' neither-ancestor branch). It is a different cap from the one `#11-index-in-parent-sibling-cap` names (`MAX_ANCESTOR_DEPTH` in `EcsDom::index_in_parent`, as that slot's text records; that cap is gone at `51e5e682`, row 4), and it is unchanged at `51e5e682` |
| 2 | **The index a mutation reports, at any width (re-grounded R3.2: the cap this row described is gone).** At `4b2c3e7c` `EcsDom::index_in_parent` answered `None` past 10,000 stored preceding siblings, and every writer that takes its index from it dropped the live-range update; R3 stated that as a silent result `tidx` made reachable by one explicit call. #863 (`c54ae210`) removed the cutoff. At `51e5e682` the predecessor walk is bounded by `self.world.len()` and answers `None` only when the entity has no parent or its predecessor chain is cyclic (`navigation.rs:159-179`; a chain without a cycle visits each live entity at most once, so it cannot exhaust that budget; a stored shadow root is still left out of the index). **So on a well-formed child list of any width each of the four writers reports its index** (read at `51e5e682`, not run). (a) `MutationEvent::Insert`: `link_child_batch`, the linking step under `append_child`, `insert_before` and the batch inserts (`crates/core/elidex-ecs/src/dom/tree/mutation.rs`: `index_in_parent` for the first child linked, carried forward for the rest of the batch), and `replace_child_phases`' insert of the new child at the old child's index. (b) `MutationEvent::Remove`: `remove_child` and `remove_children_reversed`, both through `remove_child_at` (the reversed form derives each index from the previous removal's, `index_walking_back`, and falls back to `index_in_parent`); `replace_child_phases` for the old child; the removal half of a move (`adopt_into` calls `remove_child`); `destroy_entity` (`tree/teardown.rs`, when a dispatcher is installed). (c) `MutationEvent::SplitText` carries `node_index: Some(..)` (`split_text_at_offset`, `crates/dom/elidex-dom-api/src/char_data/split_text.rs:164`), so `LiveRangeBridge::after_split_text` (`range/live.rs`) runs the top-up of WHATWG DOM §4.11 *split a Text node* steps 7.4–7.5. (d) `MutationEvent::NormalizeMerge` carries `merged_child_index: Some(..)` (`normalize_entity`, `node_methods/core.rs:138`, through `fire_normalize_merge`), so `after_normalize_merge` runs §4.4 `normalize()` steps 6.3–6.4. **The index is not the whole input (R3.3).** `range/live.rs` calls no child-side accessor (§5.2) and adjusts the parent-side offsets by arithmetic on the event's index, so DOM §5.6 *live range pre-remove steps* 6–7 are right at every width. Steps 4–5 ("For each live range whose start node is an inclusive descendant of node, set its start to (parent, index)", and the same for the end; webref `body dom live-range-pre-remove-steps`) are not: the bridge's `adjust_ranges_for_removal_snapshot` (`range/mod.rs:152-173`, called from `range/live.rs:188`) collapses a boundary only if its container is in `MutationEvent::Remove`'s `descendants`, and `fire_after_remove` builds that snapshot (`tree/mutation.rs:929`) with `collect_inclusive_descendants` (`:982-992`), which walks `children_iter` and so takes at most `MAX_ANCESTOR_DEPTH` (10,000) stored children of each node of the removed subtree (`navigation.rs:404-411`, `dom/mod.rs:900-914`; a stored shadow root spends a step). A boundary in a child past that cut, or in its subtree, is left where it was, in the detached tree; `finalize_pending` (`range/live.rs:428-444`) repairs only a container that no longer exists, and no removal despawns a descendant of the removed node (`removeChild` despawns nothing; `destroy_entity` despawns the node, which is always in the snapshot, and orphans its children, `tree/teardown.rs:24`, `:111`). Example (derived from the code, not executed): `p` has 10,002 Text children, the last is `z`; a range at `(z, 0)`-`(z, 1)`; `body.removeChild(p)`: `Remove` carries the right index, `z` is not in the snapshot, and the range stays on `z` instead of collapsing to `(body, index(p))`. Base `4b2c3e7c` does the same (its snapshot walked the same iterator), and no site of §0.1 feeds the snapshot, so this is independent of `tidx` and outside its scope (§12). Two cells on `main` pin the new value: `parented_split_in_wide_tree_migrates_endpoint` (`char_data/split_text.rs`: `index_in_parent(t)` is `Some(MAX_ANCESTOR_DEPTH + 1)`, and a range collapsed at `(parent, MAX_ANCESTOR_DEPTH + 2)` moves by one on the split; at `4b2c3e7c` the test in its place asserted `is_none()`) and `removal_clears_focus_in_wide_dom` (`focus/tests.rs`). This reading found no cell on `main` that pins a wide `Insert` or `Remove` against a live range's offset. **What is left of the old row.** (1) The index is still an `Option` in two variants (`git grep -n 'Option<usize>' -- crates/core/elidex-ecs/src/dom/mutation_event.rs` → 2, `node_index` and `merged_child_index`; `Insert.index` and `Remove.removed_index` are `usize`), and `index_in_parent` still answers `None` for a cyclic predecessor chain: then (a) and (b) fire no event and (c) and (d) skip the parent-side step. That needs a corrupt chain, not a wide one. (2) R3's stale example is the adjusted value now: 10,005 children, range `(p, 10003)`-`(p, 10004)`, remove the child at index 10,001 → `Remove` fires with `removed_index` 10,001 and the range reads `(p, 10002)`-`(p, 10003)` (derived from the code, not executed). **What base still does, and `tidx` changes.** Offsets past the capped length reach script at base without an explicit offset argument, by two writers that never consult `node_length`: (i) live adjustment of a parent-side offset (inserts at the front move the offsets up: F-1, §6), now right at every width (what is still cut is the collapse of a boundary *inside* a removed subtree, above; that moves a boundary out of the tree, it does not write an offset past the length); (ii) `insertNode`'s newOffset (*insert* steps 10–11, written by step 13), computed from the uncapped list (`range/mutation.rs:573-577`) and written into the registered range by the VM (`crates/script/elidex-js/src/vm/host/range_proto_mutation.rs:173-176`): a collapsed range at `(p, 10000)` on a 10,000-child `p` ends at `(p, 10001)` after one `insertNode`. These are correct offsets that base's capped reads cannot serve (the length says 10,000, a late child's index is 0, the same-container span panics: F-1); that is IDX × LEN × SPAN's defect (§2), not a stale range. What base refuses is an **explicit** offset past the capped length: the `IndexSizeError` of `Range.setStart` / `setEnd` (`range_proto.rs:511`), `comparePoint` / `isPointInRange` (`range/boundary.rs:167`, `:206`) and `Selection.collapse` / `setPosition` / `extend` / `setBaseAndExtent` (`selection.rs:362`, `:452`, `:515-516`). From `tidx` those calls accept an offset up to the real length, and live adjustment keeps such an offset right; `tidx` adds no way to reach a stale range. Base's wrong answers at this width are the reads' own: `selectNodeContents`' end as 10,000 and a late child's index as 0 (§0.3 item 2) | `#11-live-range-bridge-wide-sibling-index` (registered; ledger read 2026-12-03, not re-read for R3.2: it carries the stale-range consequence as a "PM 1371 (c) candidate (2026-12-03, architect review of tidx 13c4d111)"). By the reading in this row that consequence, as R3 stated it (a missing index), does not occur at `51e5e682` on a well-formed tree; a live range is still left unadjusted by a wide removal through the `Remove` snapshot's cut (R3.3, above), at base as after `tidx`. The slot stays open (PM 1557 places the wide `Insert` / `Remove` × live-range cell in L3's regression-test PR, not in `tidx`; §12); who receives the snapshot cut is open for the PM (§12), and `tidx` records no consequence text on it (§8). `tidx` keeps the Range reads total on a pair that is not a correct range (§0.1 row 4's clamp, cells W8 / W8b). §2 CAP × LIVE states the pair as it stands |
| 3 | The upward step: `get_parent` climbs from a shadow root to its host, in `child_index_in_ancestor` (`range/mod.rs:455`), in `is_ancestor_or_self` (the two tests of `compare_points`, `:428`, `:435`), in `next_in_preorder_global` (`:495`) and in the setters' `get_parent(node)` (`range/boundary.rs:76`, `:84`, `:92`, `:100`: `setStartAfter(shadowRoot)` takes the host as the parent) | `ta` (the climb is re-typed, `Flip::Tr` (NEW: `ta`)), then `tr` (flipped); the null-parent step of the setters: RC-1b (ruling Q-3) |
| 4 | `EcsDom::index_in_parent` (re-grounded R3.2). At `4b2c3e7c` it had its own sibling cap, the subject of `#11-index-in-parent-sibling-cap`; at `51e5e682` the cap is gone (#863 `c54ae210`, row 2) | `tidx` does not touch the function at either commit: none of the six sites calls it (`git grep -n -P '\bindex_in_parent\(' 51e5e682 -- crates/dom/elidex-dom-api/src/range crates/dom/elidex-dom-api/src/selection.rs` → 0; control: the same pattern over `crates/core/elidex-ecs/src/dom/tree/mutation.rs` → 4; both counts as at `4b2c3e7c`). It is elidex-ecs's event index with its own population (the same pattern over `crates` at `51e5e682` → 15 lines: the definition, 5 in `tree/mutation.rs` and `tree/teardown.rs`, 2 in dom-api's `split_text.rs` and `node_methods/core.rs`, 7 in tests). The receiver was `#11-index-in-parent-sibling-cap` (ledger read 2026-12-03, not re-read for R3.2). **Decided by PM 1556 (R3.3): the slot is closed, its cause #863.** The two `Option`s of the event contract (`SplitText.node_index`, `NormalizeMerge.merged_child_index`) stay, because `None` now means a corrupt chain only; the linear sibling walk the index takes is the new slot `#11-mutation-index-linear-sibling-walk` (§12) |
| 5 | The depth caps on the same path: `ancestor_chain` and `find_tree_root` stop after `MAX_ANCESTOR_DEPTH` ancestors (`walkers.rs:291-303`, `:437-454`). `EcsDom::is_ancestor` did at `4b2c3e7c` and does not at `51e5e682` (R3.2: #863 bounds it by `self.world.len()`, `crates/core/elidex-ecs/src/dom/tree/mod.rs`) | The depth facet of `#11-capped-walker-deep-element-processing` (**registered**; ledger read 2026-12-03: "Facet (2026-12-03, tidx plan §0.2 row 5; L3 draft, code reading only, not executed)", which names `EcsDom::is_ancestor`, `ancestor_chain` and `find_tree_root` and what they reach in Range and Selection). Its trigger reads "a PR touching these three walkers or compare_points, this slot's cap rule, tree-model ta / tr". **For `tidx` the trigger fires**, on its `compare_points` arm: `tidx` rewrites `child_index_in_ancestor`, which is `compare_points`' index step and has no other caller (§5.1), so the PR changes what `compare_points` computes although `compare_points`' own lines and the three climbs are untouched (a trigger is read by what a PR changes, not by which function's lines move). Disposition: recorded, not absorbed. `tidx` changes no climb and no depth bound (the facet's text: "tidx does not touch these climbs"), so the facet keeps its remedy and its other triggers; the firing is recorded at landing (§8). R3.2: the facet's text names three climbs and one of them, `is_ancestor`, is no longer capped at `51e5e682`. **PM 1557 (R3.3)** narrows the facet to `ancestor_chain` and `find_tree_root` (`is_ancestor` lost its cap in #863: `tree/mod.rs:48-51`, `successors(..).take(self.world.len())`); the firing above does not depend on it (§12) |
| 6 | What Selection does with a comparison across a shadow boundary, at its two callers of `direction_between` (`git grep -n -w direction_between 4b2c3e7c -- crates` → 3: the definition `selection.rs:777`, the calls `:465`, `:529`). **`extend`**: the comparison runs before the root test (`:465`, `:467`) and its result is stored (`:484`); the range is set to the focus either way, so only the stored direction depends on it. **`setBaseAndExtent`**: there is no root test in the caller (`:520-529`: both nodes only have to be in the document's shadow-including tree); the comparison picks the order of the two writes (`:531-537`), each setter collapses the range at the point written last when the roots differ (`range/boundary.rs:45-70`), and so the comparison decides **which tree holds the resulting collapsed range**, and through `range_in_document_tree` (`selection.rs:321-336`) the value of `rangeCount`, `type` and `getRangeAt(0)` (§0.3 item 3) | facet (g) of `#11-selection-api-algorithm-conformance` (**registered, both halves**; ledger read 2026-12-03: "Facet (g) (2026-12-03, PM 1386 OQ-2; L3 draft)" names `extend`'s cross-root direction, and "Facet (g) extended (2026-12-03, tidx R2 1e21bb2d §0.2 row 6 / §0.3 item 3; …)" names `setBaseAndExtent()` steps 5 / 7, the tree that holds the range with `rangeCount` / `type` / `getRangeAt(0)`, and `containsNode(node, false)` not checking the range's root). Not `tidx`'s to fix: both values are undefined by the spec, and a root test before the comparison is that facet's remedy (a change to Selection's algorithm, outside PM 1384 / 1386) |
| 7 | `insert_node`'s newOffset (*insert* steps 10–11, written by step 13; `range/mutation.rs:573-577`) and the fragment's child list (`:468`) | already on `child_list_uncapped`; unchanged. RC-1a rewrites `insert_node` |
| 8 | Replacing the walk and its `compare_points` filter by the index partition; reversed / cross-tree input before the first write | RC-1a (ruling Q-1 item 2) |
| 9 | The renaming of these reads into the program's one child set | `tc` (umbrella §1.3) |
| 10 | Which entities the list holds. `child_list_uncapped` leaves out `ShadowRoot` entities only, so the anonymous table entities the table fixup puts into the DOM tree and the generated-content Text entities the style pass puts there are counted in Range's index and length, at base and from `tidx` alike. "One tree-child list" in this memo is the list the six conversions of §0.1 read; it is the author's child list only after the receiver's exit | `#11-render-constructs-in-dom-tree` (registered 2026-12-03, PM 1383; ledger read 2026-12-03; exit: "no path creates, enumerates or moves a render-only entity as an ordinary DOM node"). The insertion sites are that slot's (not re-read for this memo) |
| 11 | `childNodes`, and the other readers of the formerly capped iterator (re-grounded R3.2). At `4b2c3e7c` the `ChildNodes` filter (`CollectionFilter::ChildNodes`, built in `crates/script/elidex-js/src/vm/host/node_proto.rs`) enumerated through `collect_direct_children` as a loop over `children_iter`, which stops after 10,000 stored siblings, so R3 declared that from `tidx` a valid Range offset can exceed `childNodes.length`. At `51e5e682` `collect_direct_children` (`crates/dom/elidex-dom-api/src/live_collection/mod.rs`, cited by symbol) reads `child_list_uncapped` (#863 `c54ae210`), the list the six sites read from `tidx`. So from `tidx` the two agree on a wide node (`selectNodeContents(p)` on 10,002 children: `endOffset` 10,002, `p.childNodes.length` 10,002; read, not run), which is the spec's one list (WHATWG DOM §4.4 `childNodes`: "a NodeList rooted at this matching only children"; §4.2 *length*: "the number of node's children"). At base they disagree the other way until `tidx` lands: `endOffset` 10,000 against `childNodes.length` 10,002. At the tidx base the capped iterator kept its other readers (`git grep -c -P '\bchildren_iter\(' 51e5e682 -- crates ':!*test*'`, summed → 65 lines); none is a Range or Selection conversion after `tidx` (§10 item 1) | The `childNodes` facet of `#11-capped-walker-deep-element-processing` (registered; ledger read 2026-12-03, not re-read for R3.2: "Facet (2026-12-03, tidx R2 MIN 1; L3 draft)": `childNodes` stops at 10,000 stored siblings, and after `tidx` `selectNodeContents(p).endOffset` exceeds `p.childNodes.length`). Neither half of that text holds at `51e5e682` by this reading. **PM 1557 (R3.3):** the facet closes once a direct engine cell is green, which it is now (§12); `tidx` records nothing on it at landing (§8). After #11-capped-child-reader-width PR-1 every child reader covers the full width. PR-2 consolidates the accessors (umbrella §1.3). |
| 12 | The cost of the reads. Each of the six sites now walks the parent's whole stored child list and allocates (`EcsDom::child_list_uncapped`: a `Vec` and a `HashSet` per call), so the setters, `compare_points`, `intersectsNode` and Selection's reads go from O(position of the child) to O(the parent's children) (§11 R-1) | `#11-range-position-read-full-scan` (Owner L3; **decided by PM 1398**, 2026-12-03; registered 2026-12-03, PM 1398, Re-eval 2026-12-31, from R3's report text). The cost is interim: it lasts until `tc` gives the one set a non-allocating uncapped read (a new accessor is outside `tidx`, PM 1384). Its trigger: R-1's measured values, or `tc`'s plan |

### §0.3 The declared behaviour changes

1. **On a shadow host, a boundary point in the host is compared with a boundary point under one of its children in
   tree-child order.** Basis, rank (1): WHATWG DOM §5.2 *position* step 4.3 reads "If child's index is less than
   offsetA, then return after."; §1.1 Trees: "The index of an object is its number of preceding siblings, or 0 if it
   has none."; a sibling shares "the same non-null parent"; §4.2.2: "A shadow tree is a node tree whose root is a
   shadow root.", and a root's parent is null (§1.1), so a shadow root is not a child of its host and is not a
   preceding sibling of any of the host's children. Base counts it when it is stored before the child (script
   order `attachShadow` then `append`: stored `[shadow root, a, b]`; `attach_shadow_with_init` appends,
   `crates/core/elidex-ecs/src/dom/shadow.rs:202`).
2. **A node with more than 10,000 children has its real length, its children their real index, and an offset past
   10,000 selects the child at that offset.** Basis, rank (1): §4.2 *length* step 3 "Return the number of node's
   children."; §1.1 *index* (above). Neither has a bound. Base truncates at 10,000 (length) or answers 0 (index of a
   child past the cap). Base's cut is at 10,000 **stored** siblings: `ChildrenIter` spends a step on a stored
   shadow root before skipping it (`crates/core/elidex-ecs/src/dom/mod.rs:900-914`), so a host that stores its
   shadow root first and has exactly 10,000 tree children reports length 9,999 and index 0 for its last child (cell
   W10). Which calls stop throwing `IndexSizeError`: the explicit-offset calls listed in §0.2 row 2. Offsets past
   the capped length are not new to script (§0.2 row 2, writers (i) and (ii)); validating them against the real
   length is.
3. **A comparison the spec does not define changes value: a boundary point in a host against one inside that host's
   own shadow tree.** §5.2 *position* step 1 is "Assert: nodeA and nodeB have the same root.", so no rank (1) value
   exists. Base answers with the stored position of the shadow root among the host's children; `tidx` answers with
   index 0, `child_index`'s existing not-a-child value. Decided by rank (2), lens (CLAUDE.md *Design philosophy* /
   *Design discipline*), options: (A) index 0 through the one derivation; (B) keep the stored position, which needs
   a stored-sibling read kept beside the tree-child list:
   - ECS-native first (umbrella R-TREE: a reader names its relation and does not read the storage; `ts` moves the
     shadow root out of the list) → A; rejects B.
   - One issue, one way (one index derivation, one not-a-child value) → A; rejects B.
   - Ideal over pragmatic (the ideal is that no caller compares across roots: `tr`. A adds nothing `tr` deletes; B
     adds a read `ts` must delete) → A.
   - Security by structure (both are total) → neutral.

   All lines choose A, so it is decided here, not asked. Reach, measured in §5.1: **two callers change an
   observable value, and one reaches the comparison without changing its answer** (§0.2 row 6).
   - `Selection.extend`: the stored direction (cell X1).
   - `Selection.setBaseAndExtent(h, k, t, j)` and its mirror `(t, j, h, k)`, `t` inside `h`'s shadow tree: **which
     tree holds the selection's range.** Derived from the code (not run): base collapses the range at the host
     point `(h, k)` when `k` is greater than the number of `h`'s tree children stored before the shadow root, and
     at the shadow point otherwise; `tidx` collapses it at the host point for every `k ≥ 1` and at the shadow point
     for `k = 0`. So for `1 ≤ k ≤` (tree children stored before the shadow root) the range moves from the shadow
     tree to the document tree, and with a connected host `rangeCount` goes from 0 to 1; `type` and `getRangeAt(0)`
     follow the same test (`selection.rs:172-176`). Example: `h.append(a, b)` then
     `attachShadow` (stored `[a, b, sr]`), `setBaseAndExtent(h, 1, t, 0)`: base `rangeCount` 0, `tidx` 1; with the
     shadow root stored first, 1 at both. The Selection API gives no value: `setBaseAndExtent()` step 2 admits the
     pair (shadow-including inclusive ancestor), step 5 reads "If anchor is before focus", and *position* is not
     defined across roots. The stored direction changes with it.
   - `Selection.containsNode(node, false)`: the root test is on the argument (`selection.rs:729`), not on the
     range, so a selection whose range lies in `h`'s shadow tree (set by `setBaseAndExtent(t, 0, t, 1)`) is
     compared with `(h, i)`-`(h, i + 1)` for a child of `h` (`:832-833`). The comparison is reached; the answer is
     `false` at base and from `tidx`: both range points climb through the same shadow root, so they get one count
     `c`, and the test needs `c < i` and `c ≥ i + 1` together. Pinned green by cell X3.

   The values are pinned as a property (they no longer depend on where the shadow root is stored: cells X1, X2,
   E10), not as numbers: the number is facet (g)'s to decide.

Every observable API these reach is listed in §3.1.

## §1. Shape and verdict

One code PR: three functions and one private helper in `range/mod.rs` (502 lines), four call sites and one doc
comment in `range/mutation.rs` (608), one line in `selection.rs` (842); unit cells in a new file; VM cells in a new
file. No `vm/host/` code, no elidex-ecs code, no component, no new type. Before it, the plan PR (docs only): this
memo and the umbrella file, which takes the PM 1384 erratum (§8).

It meets the edge-dense trigger (CLAUDE.md *Edge-dense work*): CHILD × ORD, CHILD × RANGE, CAP × OFFSET and
CAP × LIVE of §2 intersect in the six sites. So `/elidex-plan-review` runs on this memo before the code, and the
slice is then a terminal unit (one PR, not split further), as `tq` was.

## §2. Coupled invariants of this slice

The matrix is umbrella §2. `tidx` takes the Range half of two of its rows and adds two pairs for the cap axis,
which the umbrella held fixed until its PM 1384 erratum (§8) gave it the rows IDX × LEN × SPAN and CAP × LIVE in
short form; they are stated in full here.

| Pair | Intersection in `tidx` |
|---|---|
| CHILD × ORD (umbrella §2: "the index counts tree children only (D13 (a))"; owner `tc`, and `tidx` for Range and Selection by the erratum) | the Range and Selection indices count tree children from `tidx`; the umbrella's `tc` cell ("index of a host's children with a shadow root attached before and after them") is delivered for Range here (cells H1-H8 on three stored shapes), and `tc` keeps it for the rest of the child side |
| CHILD × RANGE (umbrella §2; `tq` took the walk) | `compare_points`' index step joins the walk on tree children; the climb halves (`is_ancestor_or_self`, `get_parent`) stay `tr`'s, so a pair across a shadow boundary is still reached (§0.3 item 3) |
| IDX × LEN × SPAN (new; "CAP × OFFSET" in §1) | an offset is valid iff `offset ≤ node_length`; `child_index + 1` must be ≤ `node_length`; the child at an offset must be `list[offset]`. All three hold only if the three reads use one list. Base breaks it past 10,000 stored siblings (length 10,000, a late child's index 0, `compare_points`' count and `insertNode`'s newOffset (*insert* steps 10–11, written by step 13) uncapped, `insertNode`'s reference child capped: at offset exactly 10,000 on a wider node the offset passes validation and the node is appended instead of inserted before the child at that index, cell W9b) and on a host (the comparison's index against the others; a stored shadow root spending one step of the cap, cell W10) |
| CAP × LIVE (new; re-grounded R3.2) | The coupled pair: *an offset a boundary may hold* and *the children whose mutation reports an index*. A live boundary is right only if every child before it reports. **At `4b2c3e7c` the second half was bounded** by `index_in_parent` (10,000 stored preceding siblings) for every writer of §0.2 row 2, and R3 stated the pair as one `tidx` cannot close. **At `51e5e682` the second half is not bounded** (#863 `c54ae210`; §0.2 row 2): insert, remove (with replace, move and destroy), the parent-side top-up of `splitText` and the parent-side migration of `normalize()` report at every width, and the index is missing only for a corrupt (cyclic) predecessor chain. **One cut is left in the second half (R3.3):** `Remove`'s `descendants` snapshot takes at most 10,000 stored children per node (`children_iter`; §0.2 row 2), so a boundary inside a wide removed subtree misses *live range pre-remove steps* 4–5 (DOM §5.6) and stays in the detached tree, at base and after `tidx`. Apart from that cut, the cap is on one side only, the first half's reads. The first half has three writers at base: (1) an explicit offset, validated against `node_length`: bounded at the capped length, refused beyond (`IndexSizeError`; the calls of §0.2 row 2). (2) Live adjustment of a parent-side offset: unbounded, and right at every width. (3) `insertNode`'s newOffset (*insert* steps 10–11, written by step 13): unbounded (the uncapped list). So at base an offset past 10,000 is a correct offset that the capped reads cannot serve (F-1's panic, the capped length, a late child's index 0): IDX × LEN × SPAN's defect, not a stale range. `tidx` moves (1) and the reads to the real length (rank (1): §4.2 *length* has no bound). After it the first half and the second half's index are unbounded on a well-formed tree, but the pair does not hold in full: the snapshot cut above remains, and `tidx` neither causes nor closes it, so the pair's state is open (§12). `tidx` cannot break the second half, because no site of §0.1 feeds an index to a `MutationEvent` (§0.2 row 4). It keeps the fail-safe direction for the pairs that are still not correct ranges (a boundary written without validation, a corrupt chain, a reversed pair: §4.1): every read of rows 4-6 is total on an offset beyond the list (empty span, `None`, `false`); none indexes without a clamp. `#11-index-in-parent-sibling-cap` is closed (PM 1556; the corrupt-chain `None` stays legitimate); `#11-live-range-bridge-wide-sibling-index` stays open, and who receives the snapshot cut is open for the PM (§12) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §5.2 Boundary points | *position* steps 1-5 | step 2 same node (offsets); step 3 / 5 tree order; step 4 nodeA an ancestor of nodeB: "If child's index is less than offsetA, then return after." | `compare_points` (`range/mod.rs:411-446`); step 4.3's index: `child_index_in_ancestor` (`:452-473`) → `child_index` | ✗ (step 1's same-root assert is not enforced inside the function: `tr`; step 3 / 5's order past 100,000 siblings: §0.2 row 1) | yes |
| WHATWG DOM §5.2 Boundary points | "A correct boundary point's offset will be between 0 and the boundary point's node's length, inclusive." | offset ≤ length | `node_length` (`range/mod.rs:399-407`) and its 12 call lines (§5.1: 13 hits less the definition, verified 2026-12-03) | ✓ | yes |
| WHATWG DOM §4.2 Node tree | *length* steps 1-3 | step 1 DocumentType / Attr → 0; step 2 CharacterData → data length; step 3 "Return the number of node's children." | `node_length`: step 2 unchanged; step 3 from `child_list_uncapped` | ✗ (step 1 has no branch: a DocumentType has no children, so step 3 answers 0; Attr is not a node entity) | yes |
| WHATWG DOM §1.1 Trees | *index*: "its number of preceding siblings, or 0 if it has none"; *sibling*: "share the same non-null parent" | a child of the node / not a child (no spec value) | `child_index` (`range/mod.rs:384-388`); `node_fully_contained` (`selection.rs:825`) | ✓ | yes |
| WHATWG DOM §4.2.2 Shadow tree | "A shadow tree is a node tree whose root is a shadow root." | why a shadow root is not a child of its host | none (the reason for the list) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | *set the start or end* steps 2 and 4 | step 2 "If offset is greater than node's length"; step 4 "boundaryPoint is after range's end" / "before range's start" | `set_start_to_boundary` / `set_end_to_boundary` (`range/boundary.rs:45-70`); step 2 in the VM (`crates/script/elidex-js/src/vm/host/range_proto.rs:511`) | ✗ (steps 1-2 live in the host: RC-1b) | yes |
| WHATWG DOM §5.6 Interface Range | `setStartBefore` / `setStartAfter` / `setEndBefore` / `setEndAfter` step 3; *select* steps 3-5 | "(parent, node's index)" / "(parent, node's index plus 1)" | `range/boundary.rs:75-104`, `:118-121` through `child_index` | ✗ (step 2 null parent: RC-1b; the parent relation: `tr`) | yes |
| WHATWG DOM §5.6 Interface Range | `selectNodeContents` steps 2-4 | "Let length be the length of node." | `select_node_contents` (`range/boundary.rs:124-129`) | ✗ (step 1 doctype: host) | yes |
| WHATWG DOM §5.6 Interface Range | `compareBoundaryPoints` step 5; `comparePoint` steps 3-5; `isPointInRange` steps 3-4; `intersectsNode` steps 4-5 | each "position of … relative to …" / "before start" / "after end"; `intersectsNode` step 4 "Let offset be node's index." | `range/boundary.rs:151-291` | ✗ (their root, doctype and `how` steps are unchanged; `compareBoundaryPoints` step 2 is in the host, `range_proto.rs:727`) | yes |
| WHATWG DOM §5.6 Interface Range | *contained*: "(node, 0) is after range's start, and (node, node's length) is before range's end" | the two position clauses | the filter of `contained_top_level_nodes` (`range/mutation.rs:120-126`), unchanged in text; its values change with `compare_points` and `node_length` | ✗ (the root clause: `tq` / `tr`; the walk itself: RC-1a) | yes |
| SELECTION API §3 Selection interface | `containsNode()`: "start of its range is before or visually equivalent to the first boundary point in the node and end of its range is after or visually equivalent to the last boundary point in the node" | `allowPartialContainment` false / true | `node_fully_contained` (`selection.rs:814-834`) / `intersects_node` | ✗ ("visually equivalent" and the boundary points of the node: `#11-selection-api-algorithm-conformance`, named in the function's comment) | yes |
| SELECTION API §3 Selection interface | `setBaseAndExtent()` steps 1, 2, 5, 7; `collapse()` step 3; `extend()` steps 5, 6, 7, 9; `setPosition()` ("The method must be an alias, and behave identically, to collapse().") | the offset bound: `setBaseAndExtent()` step 1 "If anchorOffset is longer than anchorNode's length or if focusOffset is longer than focusNode's length" and `collapse()` step 3 "if offset is longer than node's length"; `extend()` has no offset step of its own, its bound is WHATWG DOM §5.6 *set the start or end* step 2, reached through its steps 5-7. `setBaseAndExtent()` step 2 "not a shadow-including inclusive ancestor of anchorNode or focusNode" (so a pair across a shadow boundary passes) and step 5 "If anchor is before focus". `extend()` step 5 "If node's root is not the same as the this's range's root, set the start newRange's start and end to newFocus." and step 9 "If newFocus is before oldAnchor" | `set_base_and_extent` (`selection.rs:515-541`), `extend` (`:452-484`), `collapse` (`:362`) through `node_length` and `direction_between` (`:777`) | ✗ (`setBaseAndExtent` steps 5 / 7 and `extend` step 9 for points in two trees: no spec value, §0.2 row 6) | yes |
| SELECTION API §3 Selection interface | `selectAllChildren()` steps 3, 5 | step 3 "Let newRange be a new range and childCount be the number of children of node."; step 5 "Set newRange's end to (node, childCount)." | `select_all_children` (`selection.rs:554`; the end offset from `node_length`, `:567`) | ✗ (for a CharacterData node `node_length` is the data length, not the child count, and step 7's direction is not set: `#11-selection-select-all-children-steps`, named in the function's comment. `tidx` changes the value only where the stored child list passes the cap) | yes |
| WHATWG DOM §5.6 Interface Range | *insert* steps 4, 10–11, 13 | step 4 "the child of range's start node whose index is range's start offset if there is such a child; otherwise null"; newOffset: step 10 "parent's length if referenceNode is null; otherwise referenceNode's index", step 11 "Increase newOffset by node's length if node is a DocumentFragment node; otherwise 1."; step 13 writes it ("set range's end to (parent, newOffset)") | `insert_node`: step 4 `range/mutation.rs:450-451` (row 5); newOffset `:573-577`, unchanged | ✗ (step 6 validity: `#11-range-insert-node-validity`; step 13's timing: `#11-range-insert-node-step13-timing`; both named at `range_proto_mutation.rs:154`, `:169`) | yes |
| WHATWG DOM §5.6 Interface Range | `deleteContents()` step 4 | "all the nodes that are contained in this, in tree order, omitting any node whose parent is also contained in this" | same container: the span (`range/mutation.rs:190-192`, row 4); else `contained_top_level_nodes` | ✗ (steps 5-8, the final boundary, unchanged: RC-1a) | yes |
| WHATWG DOM §5.6 Interface Range | *extract* steps 7, 10, 17, 18 | step 10 "all children of commonAncestor that are contained in range"; step 18 "append contained child to fragment"; step 17 a non-CharacterData first partially contained child: "Let clone be a clone of firstPartiallyContainedChild." / "Append subfragment to clone." | same container: the span (`range/mutation.rs:337-339`, row 4); else the walk (`:382-387`) | ✗ (steps 17 and 20 are not implemented: the contained descendants of a partially contained child are moved into the fragment without the clone, **a defect against the spec**, `#11-range-extract-partial-ancestor-clone`, named at `range/mutation.rs:265-267`, `:383-386`; no cell of §7 asserts the flattened shape, H8) | yes |
| WHATWG DOM §5.6 Interface Range | stringification behavior steps 2, 4 | step 4 "the concatenation of the data of all Text nodes that are contained in this, in tree order" | `to_string`'s same-container span (`range/mutation.rs:30-31`, row 4); the cross-container walk reads no index | ✗ (steps 3 and 5, the boundary Text nodes, unchanged) | yes |

**Lookups** (all `.claude/tools/webref`, 2026-12-03): `dfn dom position` → §5.2 Boundary points
`#concept-range-bp-position`; `body dom concept-range-bp-position` (steps 1-5); `body dom concept-range-bp` (the
"correct boundary point" sentence); `heading dom 5.2` → Boundary points; `dfn dom index` → §1.1 Trees
`#concept-tree-index`; `body dom concept-tree-index`; `body dom concept-tree-child` (child, root, sibling, index);
`dfn dom length` → §4.2 Node tree `#concept-node-length`; `body dom concept-node-length` (steps 1-3); `heading dom
4.2` → Node tree; `heading dom 4.2.2` → Shadow tree; `body dom shadow-trees`; `heading dom 5.6` → Interface Range;
`body dom concept-range-bp-set` (steps 1-4); `body dom dom-range-setstartbefore` (the four setters);
`body dom concept-range-select`; `body dom dom-range-selectnodecontents`; `body dom dom-range-compareboundarypoints`;
`body dom dom-range-comparepoint`; `body dom dom-range-ispointinrange`; `body dom dom-range-intersectsnode`;
`dfn dom contained` (§5.6, as in the `tq` plan); R2: `body dom concept-range-insert` (steps 1-13; `dfn dom insert`
→ §5.6 `#concept-range-insert`), `body dom dom-range-deletecontents`, `body dom concept-range-extract` (steps 1-21;
`dfn dom "partially contained"` → §5.6), `body dom dom-range-stringifier`, `body dom dom-node-childnodes` (`dfn dom
childNodes` → §4.4 Interface Node), `body selection-api dom-selection-setbaseandextent` and `body selection-api
dom-selection-setposition` (both `# source: ED rendered via spec-generator (2026-12-02)`);
`dfn selection-api containsNode` → §3 Selection interface
`#dom-selection-containsnode`; `body selection-api dom-selection-containsnode` and `body selection-api
dom-selection-extend` (both answered with `# source: ED rendered via spec-generator (2026-12-02)`, so the quotes
carry no raw-cache marker); R3: `body selection-api dom-selection-collapse`, `body selection-api
dom-selection-selectallchildren`, and `dom-selection-setposition` / `dom-selection-setbaseandextent` /
`dom-selection-extend` again for the step numbers (all `# source: ED rendered via spec-generator (2026-12-03)`),
`body dom concept-range-insert` again (steps 10–13), `body dom concept-text-split` (`dfn dom "split a Text node"` →
§4.11 Interface Text; steps 7.1–7.5) and `body dom dom-node-normalize` (`dfn dom normalize` → §4.4 Interface Node;
steps 6.1–6.4), both for §0.2 row 2; `coverage-map dom 5.2 dom 5.6 dom 4.2 dom 1.1 dom 4.2.2 selection-api 3` → spec=2,
"ok → single PR scope".

**Breadth**: K=2 specs (DOM, Selection API), M=17 rows. **Split decision**: single PR (a terminal slice).

### §3.1 User-input touch audit

All inputs are author-controlled: the boundary points, the tree shape, the order of `attachShadow` and `append`,
the number of children. Each native below reaches a changed site; "host" = declared change 1, "wide" = 2.

| Native | Path | Change |
|---|---|---|
| `Range.setStart` / `setEnd` (`range_proto.rs:561`, `:576`; offset check `:511`) | `node_length`; `set_*_to_boundary` → `compare_points` | host: the collapse decision of step 4. wide: `IndexSizeError` only past the real length |
| `Range.setStartBefore` / `setStartAfter` / `setEndBefore` / `setEndAfter` / `selectNode` (`:590`-`:662`) | `child_index`, then the same setters | host: as above. wide: the real index |
| `Range.selectNodeContents` (`:676`) | `node_length` | wide: the end offset |
| `Range.compareBoundaryPoints` (`:735`), `comparePoint` (`:771`), `isPointInRange` (`:752`), `intersectsNode` (`:786`) | `compare_points`; `node_length` (the two point methods); `child_index` (`intersectsNode`) | host and wide |
| `Range.deleteContents` / `extractContents`, `Selection.deleteFromDocument` | the *contained* filter (`compare_points`, `node_length`); the same-container span (row 4) | host: which light children of a host are contained. wide: the span past 10,000 |
| `Range.toString`, `Selection.toString` | the same-container span (row 4) only; the cross-container walk reads no index | wide only |
| `Range.insertNode` | the reference child (row 5) | wide only |
| `Selection.collapse` and its alias `setPosition` (one native, `crates/script/elidex-js/src/vm/host/dom_selection_proto.rs:120-128`) / `extend` / `setBaseAndExtent` / `selectAllChildren` (`selection.rs:362`, `:452`, `:515`, `:567`) | `node_length`; `direction_between` → `compare_points` (`extend`, `setBaseAndExtent`) | host: the direction, and so which point is the start. wide: the offset bound, the end offset. Points in two trees, declared change 3: `extend` the stored direction; `setBaseAndExtent` the tree that holds the range, so `rangeCount` / `type` / `getRangeAt` |
| `Selection.containsNode` | `node_fully_contained` (row 6) / `intersects_node` | host and wide. A range in another tree than the argument reaches the comparison with partial containment off; the answer stays `false` (§0.3 item 3) |
| `StaticRange.prototype.isValid()` (`crates/script/elidex-js/src/vm/host/static_range_proto.rs:382-391`) | `node_length`, `compare_boundary_points` | host and wide, in value. No cell: the method is non-standard and its removal is tracked (`#11-range-interface-prototype-chain`, named at `static_range_proto.rs:89`) |

The Selection natives' own line numbers in `dom_selection_proto.rs` / `dom_selection_mutation.rs` were not re-read;
the rows cite the `SelectionState` methods they call.

Exposure: no new capability. A closed shadow root is not exposed by any of these values (they are integers and
booleans about light nodes). One class of input becomes accepted that base rejected (offsets 10,001..length on a
wide node), which is why rows 4-5 are in the slice (§11 P-1).

## §4. Mechanism

### §4.1 The edit

```rust
// range/mod.rs — all three count `EcsDom::child_list_uncapped` (tree children, no sibling cap).
fn child_index(parent: Entity, child: Entity, dom: &EcsDom) -> usize {
    dom.child_list_uncapped(parent).iter().position(|&c| c == child).unwrap_or(0)
}
pub fn node_length(node: Entity, dom: &EcsDom) -> usize {
    /* TextContent / CommentData branches unchanged */
    dom.child_list_uncapped(node).len()
}
fn child_index_in_ancestor(descendant: Entity, ancestor: Entity, dom: &EcsDom) -> usize {
    let mut current = descendant;
    loop {
        let Some(parent) = dom.get_parent(current) else { return 0 };   // unchanged: ta / tr
        if parent == ancestor { return child_index(ancestor, current, dom); }
        current = parent;
    }
}
fn children_between_offsets(container: Entity, start: usize, end: usize, dom: &EcsDom) -> Vec<Entity> {
    let mut list = dom.child_list_uncapped(container);
    list.truncate(end); // end.min(len)
    list.drain(..start.min(list.len())); // start.min(end): a start past the end leaves nothing
    list // one allocation: the snapshot is the list itself
}
```

The sketch fixes the reads, the two not-found values and the clamp policy, not the formatting. The clamp policy is
"the end to the list, then the start to the end": a stale pair (both past the list) and a reversed pair in bounds
both give the empty span (W8, W8b). Clamping each offset to the length on its own would pass W8 and panic on the
reversed pair, so W8b is the cell that tells the two apart. The helper returns an owned list, so the DOM borrow is
released before the callers mutate; it copies the selected children once (R1's sketch copied them twice).

**The clamp's value is elidex-defined** (A2 MIN of the plan-review). An offset pair that is not a correct range
(an offset past the list, or a start past the end) has no rank (1) value: §5.2 gives a correct boundary point an
offset "between 0 and the boundary point's node's length, inclusive", *set the start or end* step 4 never leaves a
start after an end, and `deleteContents()`, *extract* and the stringification behavior are written for such a
range only. Decided by rank (2), lens (CLAUDE.md *Design philosophy* / *Design discipline*), options: (A) total,
and empty when the start is at or past the clamped end; (B) base's slice, which panics; (C) an error returned from
the three operations; (D) swap a reversed pair and operate on it:
- Security by structure (a script-reachable panic is not a result) → A or C; rejects B.
- One issue, one way (one helper, one value for every non-correct pair) → A; rejects C (a second, error path in
  three callers) and D (a second meaning of the pair).
- Ideal over pragmatic (spec-faithful: the three algorithms throw nothing for a range and touch only nodes the
  range designates; and the ideal is that no such pair exists, which is RC-1a's validation before the first
  write: A adds nothing RC-1a must undo, and RC-1a deletes the helper; the live-range slot of §0.2 row 2 is a
  separate state, §12) → A; rejects C
  (a script-observable exception the spec's algorithms do not have) and D (it removes or returns nodes the range
  does not designate).
- ECS-native first → neutral.

All lines choose A, so it is decided here, not asked. W8 and W8b pin it as elidex-defined (§7).

**Doc comments (target; §10 item 5).** Each comment cites the definition its function implements, by the numbers
webref gives, and names `child_list_uncapped` as the one list:

| Function | Cites |
|---|---|
| `child_index` | WHATWG DOM §1.1 Trees, *index*; and what its 0 means after `tidx` (below) |
| `node_length` | §4.2 Node tree, *length* (steps 2-3; kept from base) |
| `child_index_in_ancestor` | §5.2 Boundary points, *position* step 4 (steps 4.1–4.3: the inclusive ancestor of nodeB that is a child of nodeA, and that child's index) |
| `children_between_offsets` | the same-container case (the start node is the end node and is not a CharacterData node) of §5.6 `deleteContents()` step 4, *extract* step 10 and the stringification behavior step 4: the children whose index is in [start offset, end offset) are the nodes steps 4 and 10 select, and their Text inclusive descendants are the Text nodes the stringification concatenates. The clamp is marked **elidex-defined** for a pair that is not a correct range (above), per CLAUDE.md *Spec citation* (a value the engine decided is not attributed to the spec) |

`child_index`'s `unwrap_or(0)` is kept as it is: after `tidx` it is reached only by a `child` that is not a tree child of `parent` (a shadow root, §0.3
item 3 and §0.2 row 3; or a corrupted chain), no longer by a child past the cap.

`children_between_offsets` is one home for "offset pair → children" instead of three copies of a two-clamp slice
(One issue, one way); it is not a new abstraction that outlives the program: RC-1a replaces its three callers with
the partition (§0.2 row 8) and deletes it.

### §4.2 ECS-native / layering check

`elidex-dom-api` is the engine-independent crate the algorithm belongs to (CLAUDE.md *Layering mandate*); no
`vm/host/` code changes (the three host calls of `node_length` keep calling it). No component, no side-store, no
accessor: the edit takes the program's relation (tree children) early on six reads, so `tc` renames them with the
rest and nothing but the helper is deleted later.

### §4.3 The shadow-start candidates do not depend on the count (the comment `tidx` rewrites)

`contained_top_level_nodes`' comment says a walk that starts inside a shadow tree is kept out of the host's tree only
by position order, through `child_index_in_ancestor`'s count. Read at `4b2c3e7c` (not run): for a range inside a
shadow tree `S` of host `h`, a candidate outside `S` is reached only by the upward step, so it follows the start in
the stored preorder and is never `h` or an ancestor of `h`; a boundary container is in `S`. So neither is a
(shadow-including) ancestor of the other, `compare_points` takes its tree-order branch (`range/mod.rs:441`), and the
candidate is excluded by `tree_order_cmp`'s stored sibling order (the shadow root is a stored sibling of the light
children), not by the index step. `tidx` does not touch `tree_order_cmp`.

Two premises, both stated in the rewritten clause. (i) **Both climbs complete.** `ancestor_chain` stops after
`MAX_ANCESTOR_DEPTH` parents (`walkers.rs:291-303`); two chains cut at different entities have different last
entries and `tree_order_cmp` then answers by entity bits (`:268-269`), not by stored order. Past that depth the
argument does not hold; the receiver is the depth facet of §0.2 row 5. (ii) **The range has one root** (both
containers in `S`). A range left across two trees by a missed removal (§0.2 row 2: at `51e5e682` the index is
right at every width and is missing only on a corrupt predecessor chain, but a boundary inside a removed subtree past
the `Remove` snapshot's 10,000 stored children per node is not collapsed) is outside the argument; RC-1a
validates before the first write (§8). The rewritten clause names what the exclusion rests on (`tree_order_cmp`,
stored order until `ts`; slot `#11-shadow-root-is-a-tree-root`) with these two premises, and cell PS pins it on a
tree that meets both.

## §5. Populations

### §5.1 Every caller of the three functions and of `compare_points`

Commands at `4b2c3e7c` (`\b` needs `-P`):

- `git grep -n -w child_index_in_ancestor 4b2c3e7c -- crates` → **4**: definition `range/mod.rs:452`; calls `:429`,
  `:436` (both in `compare_points`); one doc mention `range/mutation.rs:92`.
- `git grep -n -P '\bchild_index\(' 4b2c3e7c -- crates` → **6**: definition `range/mod.rs:384`; calls
  `range/boundary.rs:77`, `:85`, `:93`, `:101` (the four before / after setters) and `:236` (`intersects_node`).
  (`-w child_index` also matches a layout field of the same name; the call pattern does not.)
- `git grep -n -P '\bnode_length\(' 4b2c3e7c -- crates` → **13**: definition `range/mod.rs:399`; `range/boundary.rs:128`,
  `:167`, `:206`; `range/mutation.rs:124`; `selection.rs:362`, `:452`, `:515`, `:516`, `:567`;
  `crates/script/elidex-js/src/vm/host/range_proto.rs:511`; `static_range_proto.rs:382`, `:385`.
- `git grep -n -P '\bcompare_points\(' 4b2c3e7c -- crates` → **12**: definition `range/mod.rs:411`;
  `range/boundary.rs:48`, `:63` (the two setters), `:171`, `:174` (`is_point_in_range`), `:209`, `:212`
  (`compare_point`), `:240`, `:241` (`intersects_node`), `:284` (`compare_boundary_points`); `range/mutation.rs:120`,
  `:122` (the *contained* filter).
- Outside `elidex-dom-api`: `git grep -n -P '\b(child_index|child_index_in_ancestor|compare_points|node_length)\('
  4b2c3e7c -- crates ':!crates/dom/elidex-dom-api'` → **3**, all `node_length` (the three host lines above).
  Control: the same pattern without the exclusion gives the hits listed above.
- Test callers: the same pattern over `'crates/dom/elidex-dom-api/src/**/*test*'` → **0** (control: the non-test
  hits above); the cells reach the functions through `Range` / `SelectionState` methods.

`compare_boundary_points` (the one public door of `compare_points` besides the `Range` methods) is called on 5 lines
(`git grep -n -P '\bcompare_boundary_points\(' 4b2c3e7c -- crates ':!*test*'` → 6 with the definition `range/boundary.rs:256`,
verified 2026-12-03): `range_proto.rs:735`, `static_range_proto.rs:391`, `selection.rs:790` (`direction_between`), `:832`, `:833`
(`node_fully_contained`).

**No caller wants the stored count or the cap** (none is written to count a shadow root as a child); two of them
change an undefined value with it (§0.3 item 3). The direct-caller counts above establish the population; which
callers admit a cross-root pair is read per caller below, not counted. Per caller class:

| Caller | Same-root gate before the comparison | Reads the changed value as |
|---|---|---|
| the two setters (`boundary.rs:48`, `:63`) | `find_tree_root` equality in the same expression | step 4's before / after |
| `is_point_in_range`, `compare_point`, `intersects_node` | `find_tree_root` at `boundary.rs:159`, `:200`, `:229` | the method's result |
| `Range.compareBoundaryPoints` | `range_proto.rs:727` | the result |
| `isValid()` | `static_range_proto.rs:375` | start ≤ end |
| the *contained* filter | none in the function. Its input is a one-root range (`tq` plan §4.2, after `tsel`) **unless a missed removal left the range across two trees** (§0.2 row 2: at `51e5e682` a corrupt predecessor chain, or a boundary inside a removed subtree past the `Remove` snapshot's 10,000 stored children per node, at base as after `tidx`; §8, the RC-1a edge); shadow-start walks: §4.3 | contained or not |
| `direction_between` from `set_base_and_extent` (`selection.rs:529`) | **none before the comparison** (`:520-527` test only the shadow-including document); the setters that follow gate each write, which is how the comparison's answer picks the surviving point | reaches §0.3 item 3: the direction, which point is the start, and for points in two trees which tree holds the range |
| `direction_between` from `extend` (`selection.rs:465`) | **after** the call (`:467`); the direction is stored either way (`:484`) | reaches §0.3 item 3: the stored direction |
| `node_fully_contained` | `root_is_document(node)` on the argument (`selection.rs:729`); **none on the range** | contained or not. Reaches a cross-root pair when the range is in a shadow tree; the answer does not change (§0.3 item 3, cell X3) |

A caller that wanted the stored count would have to want a shadow root counted as a child; none does (each compares
a script-supplied offset, which the author counts in tree children). That is not a claim about `childNodes`' own
implementation (§0.2 row 11: at `51e5e682` it reads the same uncapped list, so from `tidx` its length is
`node_length`'s). The VM host callers of `node_length` use it as the offset bound only.

### §5.2 The population by property: every child ↔ offset read in Range and Selection

Property: a non-test line of `range/*.rs` or `selection.rs` that calls a child-side accessor. `git grep -n -P
'\b(get_first_child|get_last_child|get_next_sibling|get_prev_sibling|children_iter|children_iter_rev|child_list_uncapped|index_in_parent|next_exposed_sibling|prev_exposed_sibling)\(|\.children\('
4b2c3e7c -- crates/dom/elidex-dom-api/src/range crates/dom/elidex-dom-api/src/selection.rs`, less the 12 hits in
`range/tests.rs` → **14**:

| Hit | Function | Converts child ↔ offset? | `tidx` |
|---|---|---|---|
| `range/mod.rs:385` | `child_index` | yes | row 2 |
| `range/mod.rs:406` | `node_length` | yes | row 3 |
| `range/mod.rs:461`, `:467` | `child_index_in_ancestor` | yes | row 1 |
| `range/mod.rs:487`, `:492` | `next_in_preorder_global` (`tq`'s two steps) | no (first child, next sibling; the cap cannot cut a first-child read) | unchanged; `tc` renames |
| `range/mutation.rs:30`, `:190`, `:337` | same-container span | yes | row 4 |
| `range/mutation.rs:450` | `insert_node` reference | yes | row 5 |
| `range/mutation.rs:468` | `insert_node`, the fragment's children | no (a node list) | unchanged, already uncapped |
| `range/mutation.rs:521` | `insert_node`, self-reference advance | no | unchanged |
| `range/mutation.rs:573` | `insert_node`'s newOffset (*insert* steps 10–11, written by step 13) | yes | unchanged, already uncapped (§0.2 row 7) |
| `selection.rs:825` | `node_fully_contained` | yes | row 6 |

The VM host files of Range and Selection hold none: the same pattern over
`'crates/script/elidex-js/src/vm/host/range_proto*.rs'`, `static_range_proto.rs` and `'dom_selection*.rs'` → **0**
(control: the same pattern over `crates/script/elidex-js/src/vm/host` → 6). `range/boundary.rs` and `range/live.rs`
hold none (they go through the three functions, or take the event's index).

### §5.3 Existing cells

Read, not run (§10 item 3 measures it): no existing cell expects the stored count or the capped value. The cells
that combine a shadow root with a Range or Selection comparison are `tq`'s host cells (`range/tests.rs:476-678`) and
`tsel`'s. `tq`'s after-shape delete cell (`host_range`: `(host, 0)`-`(body, 2)`, light child stored after the root)
passes the filter with offset 0 against the light child's index: `0 <= 1` at base, `0 <= 0` from `tidx`, the same
answer. `range/tests.rs:257-263` says a wide cell costs "~24s" (an O(n²) build by repeated append); the cells of §7
build by prepending, as `parented_split_in_wide_tree_migrates_endpoint` does (`char_data/split_text.rs:517-526`), which is linear. The Range contents program's own
D13 cell list (`docs/plans/2026-11-range-contents-program.md:1430-1431`: `h.attachShadow`, `h.append(a, b)`, range
`(h, 1)`-`(h, 2)`: "`a` not contained, `comparePoint(h, 1)` / `isPointInRange` on the exposed index, deleteContents
removes `b` only") has a discriminating part and a literal part. The discriminating part is H4 / H5 (points under
the children, which go through the index step). The literal checks (`comparePoint(h, 1)`, `isPointInRange(h, 1)`,
`deleteContents` on that same-host range) compare offsets in one container or take the same-container span, so
they are green at base and at the head on every shape; cell D13 pins them so the list is delivered whole.

## §6. Predicted values at base (no probe was run)

The `tq` plan probed at its base. This memo could not (no cargo). Every "today" column of §7 is derived from the
code at `4b2c3e7c` by the same arithmetic: on a host whose stored children are `[sr, a, b]` (S-first), `a`'s stored
count is 1 and `b`'s 2; `[a, sr, b]` (S-mid) gives 0 and 2; `[a, b, sr]` (S-last) gives 0 and 1, the tree-child
index. `compare_points(A = host, offA, B under child c)` answers `offA <= count(c) ? before : after`, and the
mirrored call `count(c) < offB ? before : after`. The spec value uses the index (0, 1) on all three shapes. The code
PR runs every cell at its base first and records the red runs in the PR body; a cell whose base result differs from
this table is reported to the driver before the edit is applied (umbrella §5.2: a probe that misses is reported).

**Found while deriving (F-1; predicted, not run; for the PM).** Base has a script-reachable out-of-range slice:
`p` with exactly 10,000 children, `r.setStart(p, 9999); r.setEnd(p, 10000); p.prepend(x); p.prepend(y);
r.toString()`. The two inserts fire with index 0 and move both offsets by 2 (10,001 and 10,002); `to_string`'s
same-container branch slices the capped list of 10,000 as `children[10001..10000]`, which panics in Rust.
`deleteContents` and `extractContents` have the same slice. `tidx` row 4 removes it on this path (cells W7b, E9).

**F-1 is the code PR's first step, before any other cell and before the edit.** The prediction is unexecuted, and
P-1's argument and the landing item of §8 lean on it. The code PR writes W7b (three unit tests) and E9 (the script
above, verbatim) first, runs them at its base, and records the executed result (the panic message, or whatever
happened instead) in the PR body. If the executed result differs from the prediction (no panic, a different
failure, or a panic in only some of the three operations), the code PR stops and this memo goes back to
`/elidex-plan-review` with the executed result; it is not absorbed as a cell correction. What a panic does to the
embedder is §11 Q-S1.

## §7. Cells and mutants

Expected values are spec values (§3, rank (1)) except X1, X2 and E10 (properties, §0.3 item 3), W8 and W8b (**elidex-defined**:
an offset pair no correct range has gets a total, empty result; the lens that chooses it is in §4.1) and X3 (a pin of an unchanged answer).
None is taken from another implementation, and **none asserts a known defect as the result**: H8's range has a
partially contained child, where the engine's fragment shape differs from the spec's (`#11-range-extract-partial-ancestor-clone`),
so H8 asserts only what the spec result and the engine's result share.

**Fixtures.** Host tree (HT): `body` = [`pre` Text, `h`, `post` Text]; `h`'s tree children `a`, `b` (each an element
holding one Text, `ta`, `tb`); `sr` = `h`'s shadow root; three stored shapes S-first / S-mid / S-last (§6). Wide
parent (WP): `p` with `N = MAX_ANCESTOR_DEPTH + 2` Text children, the last one `z` ("Z"), built in linear time
(append `z`, then prepend the rest).

**Unit, `crates/dom/elidex-dom-api/src/range/tests_position.rs` (NEW: tidx)**, registered beside `mod tests;` in
`range/mod.rs`. Each H cell runs on the three shapes (one test per shape); "red on" lists the shapes predicted red
at base.

| Cell | Operation | Expected | Predicted at base | Red on |
|---|---|---|---|---|
| H1a | the ruling's counterexample: start `(h, 1)`, `collapse(true)`, `set_end_to_boundary(a, 0)` | `(a, 0)`-`(a, 0)` | S-first: `(h, 1)`-`(a, 0)` (not collapsed) | S-first |
| H1b | start `(h, 2)`, `collapse(true)`, `set_end_to_boundary(b, 0)` | `(b, 0)`-`(b, 0)` | S-first, S-mid: `(h, 2)`-`(b, 0)` | S-first, S-mid |
| H2 | range `(h, 0)`-`(h, 2)`, `set_start_to_boundary(b, 0)` | `(b, 0)`-`(h, 2)` | S-first, S-mid: collapsed at `(b, 0)` | S-first, S-mid |
| H3 | `compare_boundary_points(START_TO_START)` of a range collapsed at `(h, 1)` against one at `(a, 0)`, and the reverse; the same with `(h, 2)` and `(b, 0)` | 1 and −1; 1 and −1 | `a` pair: S-first −1 and 1. `b` pair: S-first, S-mid −1 and 1 | S-first; S-mid (`b` pair) |
| H4 | range `(h, 1)`-`(h, 2)`: `compare_point(a, 0)`, `compare_point(b, 0)`, `compare_point(tb, 0)` | −1, 0, 0 | S-first: 0, 1, 1. S-mid: −1, 1, 1 | S-first, S-mid |
| H5 | the same range: `is_point_in_range(a, 0)`, `(b, 0)` | false, true | S-first: true, false. S-mid: false, false | S-first, S-mid |
| H6 | range `(ta, 0)`-`(ta, 1)`: `intersects_node(a)`; range `(tb, 0)`-`(tb, 1)`: `intersects_node(b)` | true, true | S-first: false, false. S-mid: true, false | S-first, S-mid |
| H7a | range `(h, 1)`-`(body, 2)`: `delete_contents` | one record, target `h`, removed `[b]`; `a` stays; `sr` still `h`'s shadow root | S-first: `a` and `b` both removed | S-first |
| H7b | range `(h, 2)`-`(body, 2)`: `delete_contents` | no record; `a`, `b` stay | S-first, S-mid: `b` removed | S-first, S-mid |
| H8 | H7a's range: `extract_contents` | the original `b` is an inclusive descendant of the returned fragment and no longer a child of `h`; `a` is still `h`'s child and is not in the fragment's subtree. (Spec, *extract* steps 7, 17, 18: `h` is the first partially contained child of `body`, so the fragment is `[clone of h [b]]`. The engine returns `[b]`, the receiver's defect. The cell asserts neither shape and stays green when the receiver lands) | S-first: `a` is in the fragment too | S-first |
| D13 (pin) | range `(h, 1)`-`(h, 2)`: `compare_point(h, 1)`, `is_point_in_range(h, 1)`; then `delete_contents` | 0, true; one record removing `[b]`, `a` stays | the same (one container: §5.3) | — |
| PS (pin) | S-first, `sr` holding Text `t1`, `t2`; range `(t1, 0)`-`(sr, 2)`: `delete_contents` | `t2` removed; `a`, `b` stay in `h` | the same (green at base and head, §4.3) | — |
| W1 | `node_length(p)` | `N` | 10,000 | — |
| W2 | range at `(p, 0)`: `is_point_in_range(p, N)`, `compare_point(p, N)` | `Ok(false)`, `Ok(1)` | `Err(IndexSize)` twice | — |
| W3 | `select_node_contents(p)` | end `(p, N)` | end `(p, 10000)` | — |
| W4 | `set_start_after(z)`; `set_end_before(z)`; `select_node(z)` | `(p, N)`; `(p, N − 1)`; `(p, N − 1)`-`(p, N)` | `(p, 1)`; `(p, 0)`; `(p, 0)`-`(p, 1)` | — |
| W5 | range `(p, N − 1)`-`(p, N)` (raw `set_start` / `set_end`): `intersects_node(z)` | true | false | — |
| W6 | the same range: `compare_point(z, 0)` | `Ok(0)` | `Ok(0)` (the comparison's count is already uncapped; the pin that kills M7) | — |
| W7a | the same range: `to_string`; `delete_contents`; `extract_contents` (three tests) | "Z"; one record removing `z`; fragment `[z]` | a panic in each (`children[N − 1..10000]`) | — |
| W7b | F-1's shape through the live registry: `p` with exactly 10,000 children, range `(p, 9999)`-`(p, 10000)`, two `insert_before` at the front (the range is then `(p, 10001)`-`(p, 10002)`), then `to_string`; `delete_contents`; `extract_contents` (three tests). **Written and run first** (§6) | the last child's text; one record removing the last child; a fragment holding it | a panic in each (`children[10001..10000]`) | — |
| W8 | stale offsets: `q` with 3 children, raw range `(q, 5)`-`(q, 7)`: `to_string`; `delete_contents`; `extract_contents` | ""; no record, 3 children stay; empty fragment | a panic in each (`children[5..3]`) | — |
| W8b | reversed offsets in bounds: `q` with 3 children, raw range `(q, 2)`-`(q, 1)`: the same three operations | the same three results | a panic in each (`children[2..1]`) | — |
| W9 | range collapsed at `(p, N − 1)` (raw): `insert_node(x)` | `x` is the child at `N − 1`, `z` at `N` | `x` appended after `z` | — |
| W9b | the equality boundary: range collapsed at `(p, MAX_ANCESTOR_DEPTH)` by `set_start` after the offset check (`MAX_ANCESTOR_DEPTH ≤ node_length(p)` at base and head): `insert_node(x)` | `x` is the child at index `MAX_ANCESTOR_DEPTH`, before the child that was there (*insert* step 4) | the offset is valid at base, and `x` is appended after `z` (the capped list has no entry at that index) | — |
| W10 | the cap and the shadow root together: `h2` with a shadow root stored first and exactly `MAX_ANCESTOR_DEPTH` Text children, the last `y` (built linearly: attach the shadow root, append `y`, insert each other child before the first tree child, so the shadow root stays first): `node_length(h2)`; `set_start_after(y)` | `MAX_ANCESTOR_DEPTH`; `(h2, MAX_ANCESTOR_DEPTH)` | `MAX_ANCESTOR_DEPTH − 1`; `(h2, 1)` (`y` is past the iterator's budget: index 0) | — |
| X1 | `crates/dom/elidex-dom-api/src/selection_tests.rs` (845 lines; X1-X3 go here): anchor `(h, 1)`, `extend` to a Text inside `h`'s shadow tree, on S-first and S-last | the recorded direction is the same on both shapes | S-first backward, S-last forward | (property) |
| X2 | `t` a Text inside `h`'s shadow tree, `h` connected: `set_base_and_extent(h, 1, t, 0)` and the mirror `(t, 0, h, 1)`, each on S-first and S-last; read the registered range's two points and `range_count` | for each call the range (both points) and `range_count` are the same on both shapes. No value is asserted | first call: S-first collapsed at `(h, 1)`, count 1; S-last collapsed at `(t, 0)`, count 0. Mirror: the same two | (property) |
| X3 (pin) | selection `(t, 0)`-`(t, 1)` (in the shadow tree), on S-first and S-last: `contains_node(a, false)`, `contains_node(b, false)` | false, false | the same (§0.3 item 3) | — |

**VM end-to-end (cells E1-E10), `crates/script/elidex-js/src/vm/tests/tests_range_position.rs` (NEW: tidx)**,
registered in `crates/script/elidex-js/src/vm/tests/mod.rs`; trees built in a connected `body` from script, S-first
by `attachShadow` then `append`.

- E1 the ruling's script, verbatim: `r.setStart(h, 1); r.collapse(true); r.setEnd(a, 0)` → `r.collapsed`,
  `r.startContainer === a`, `r.startOffset === 0`. Predicted at base: not collapsed, start `(h, 1)`.
- E2 `compareBoundaryPoints` (H3's `a` pair) → 1 / −1; E3 `comparePoint` and `isPointInRange` (H4, H5); E4
  `intersectsNode` (H6); E5 `deleteContents` (H7a) with a `MutationObserver` on `h`: one record, `removedNodes`
  `[b]`.
- E6 `getSelection().setBaseAndExtent(h, 1, a, 0)` → `direction === "backward"`, `getRangeAt(0)` is `(a, 0)`-`(h, 1)`.
  Predicted at base: "forward", range `(h, 1)`-`(a, 0)` (reversed).
- E7 selection `(ta, 0)`-`(h, 2)`: `containsNode(b)` → true. Predicted at base: false.
- E8, **one** wide test on one tree (10,002 children by `prepend`): `r.setStart(p, 10002)` succeeds (base:
  `IndexSizeError`); `r.selectNodeContents(p)` → `endOffset === 10002`; `r.selectNode(z); r.toString()` → "Z";
  `getSelection().selectAllChildren(p); getSelection().containsNode(z)` → true. Last, because it changes the tree,
  the equality boundary (W9b): `var y = z.previousSibling; r.setStart(p, 10000); r.collapse(true); r.insertNode(x)`
  → `x.nextSibling === y`. Predicted at base: no exception, and `x.previousSibling === z` (appended).
- E9, F-1's script verbatim (**written and run first**, §6): `p` with exactly 10,000 Text children,
  `r.setStart(p, 9999); r.setEnd(p, 10000); p.prepend(x); p.prepend(y)` → `r.startOffset === 10001`,
  `r.endOffset === 10002`, `r.toString()` is the last child's text. Predicted at base: the two offsets as stated,
  then a panic inside `toString` that unwinds out of the VM call (§11 Q-S1).
- E10 (property, X2 from script): two connected hosts, one built `attachShadow` then `append(a, b)`, the other
  `append(a, b)` then `attachShadow`, each with a Text `t` in its shadow tree. For each:
  `getSelection().setBaseAndExtent(h, 1, t, 0)`, read `getSelection().rangeCount`. The two readings are equal.
  Predicted at base: 1 and 0.

**Live-registry cells (W7b).** The cell snapshots the range out of the registry and releases the registry borrow
before it edits the DOM, as the production caller does (`selection.rs:676-688`). A childList record is expected
from a wide removal: the record is built by the session after the removal succeeds (`apply_remove_child`,
`crates/script/elidex-script-session/src/mutation/child_list.rs:219-243`). R3.2: at `51e5e682` the
`MutationEvent::Remove` fires for it too, with the real index (`remove_child` and `remove_child_at`,
`crates/core/elidex-ecs/src/dom/tree/mutation.rs:337-364`; at `4b2c3e7c` it was skipped past the cap), so the
registered range has been adjusted by that event when the call returns. W7b asserts the record and the tree, not
the range's offsets after the call, so its expected values do not change.

**Cost.** WP is built once per wide test; the build is linear, and `child_list_uncapped` on it is one pass with a
hash insert per child. The unit wide cells are 15 tests (W1-W6 six, W7a three, W7b three, W9, W9b, W10 one each);
the VM has two (E8, E9). The code PR reports their wall time (debug profile); if E8 or E9 alone exceeds about one second it is
reported to the driver before landing, not dropped. The cost of the edit itself (not of the cells) is measured
separately: §11 R-1, §10 item 7.

**Mutants** (run at the final head only, at most 2 in parallel; each must be red on the cells named):

- M1 `child_index_in_ancestor` back to the stored sibling count → H1a-H8 on S-first, E1-E7, X1, X2, E10.
- M2 `node_length` back to `children_iter(node).count()` → W1, W2, W3, W10 (the length), E8.
- M3 `child_index` back to `children_iter` → W4, W5, W10 (`set_start_after`), E8.
- M4 `children_between_offsets` reads `children_iter` → W7a, W7b.
- M5 `children_between_offsets` without the start clamp → W8, W8b.
- M5b `children_between_offsets` clamping the start to the list's length instead of to the end → W8b (W8 stays
  green: that is why W8b exists).
- M6 `node_fully_contained` back to `children_iter` → E8 (`containsNode`).
- M7 `child_index_in_ancestor` counting through `children_iter` (tree children, but capped) → W6.
- M8 `insert_node`'s reference from `children_iter` → W9, W9b, E8 (its last step).

### §7.1 1000-line count at `4b2c3e7c`

`wc -l`: `range/mod.rs` 502, `range/mutation.rs` 608, `range/boundary.rs` 292, `selection.rs` 842,
`range/tests.rs` 678, `selection_tests.rs` 845, VM `tests_range.rs` 572, `tests_selection.rs` 905. None is at 1000.
`range/tests.rs` plus about 30 tests would approach it, and `tests_selection.rs` is at 905, so the cells go in the
two new files (a cohesive unit each: the position and length derivations); `selection_tests.rs` takes X1-X3 only
(about +80, to about 925). Re-counted on the code PR's base (§10 item 6). R3.2: at `51e5e682` the VM's
`tests_selection.rs` is 955 and the other seven counts are as above (their files are unchanged); none is at 1000,
and no cell goes into `tests_selection.rs`.

## §8. Edges and landing items

**Edges.**

- **`tidx` → `ta`: an order, not a code dependency** (PM 1384). `ta` deletes `get_parent` and re-types the climb at
  `range/mod.rs:455`; `tidx` edits the lines below it in the same function. Neither needs the other's names; `ta`'s
  plan re-measures its anchors in `range/mod.rs` on a base that contains `tidx` (as it does for `tq`). `ta` need not
  follow immediately.
- **`tidx` → RC-1a** (Range contents program; ruling Q-1 item 1). RC-1a's enumeration may assume that the setters,
  the lengths and the indices count the list it enumerates. RC-1a still carries its own conditions (ruling item 2:
  its internal reads from the same list, and its validation before the first write), because §0.2 rows 1-2 keep
  reversed and cross-tree input reachable.
- **`tc` renames later.** The six reads are `child_list_uncapped` calls; `tc` renames them into the one set
  (umbrella §1.3), as it renames `tq`'s two steps. Census C-3's row loses `child_index_in_ancestor` at `tidx`'s
  head (its two raw child reads are gone); `tc`'s plan re-measures its count.
- **`tr`**: flips the climbs of §0.2 row 3; from then a host is not an ancestor of a node in its shadow tree, so
  no cross-boundary pair reaches the index step. The two Selection callers still submit pairs from two trees
  (`extend`, `setBaseAndExtent`); those then take `compare_points`' tree-order branch, whose answer for two roots
  is `tr`'s and facet (g)'s to define. So `tr` removes the value `tidx` changes; it does not by itself give the
  cross-root Selection calls a defined result.
- **`tidx` → facet (g)** (`#11-selection-api-algorithm-conformance`). `tidx`'s landing changes two undefined
  Selection results (§0.3 item 3); the facet owns their definition, and its registered text covers both
  (§0.2 row 6).
- **`tidx` → `#11-range-position-read-full-scan`** (PM 1398). With option A landed (§12 OQ-3) the reads cost a
  full scan of the parent's child list (§11 R-1); the slot receives that interim cost until `tc` provides a
  non-allocating uncapped read. `tidx` hands it R-1's measured values (§0.2 row 12).

**The umbrella's PM 1384 erratum is carried by this plan PR** (L3's decision, agreed by the PM; R2 quoted a
proposed row here and edited no other plan). In
[the umbrella](2026-11-tree-model-shadow-root-is-a-root-umbrella.md), each change marked "erratum, tidx plan PR"
and listed in its Changelog (dated 2026-12-03, no rev bump, as the `tq` and `tsel` plan PRs did): the PM 747 Q-2
and PM 758 Q-16 lines and a new PM 1384 line (RC-1a waits on `tidx`, which satisfies D13 (a)'s input contract
first; `tc` renames the reads later, the PM 820 shape); §2 CHILD × ORD and CHILD × RANGE, and the two cap pairs
IDX × LEN × SPAN and CAP × LIVE; §3.1's `tidx` entry; §5's `tidx` row between `tq` and `ta`, the `ta` row's Deps
and the `tc` row's Slot cell; §5.1's order (tq → tidx → ta); §7.1's rows for
`#11-range-compare-points-shadow-index` (closed by `tidx`) and `#11-live-range-bridge-wide-sibling-index` (its
consequence reachable by an explicit offset from `tidx`), and a row for `#11-range-position-read-full-scan`; §7.4
("At `tc`" → "At `tidx`"). **Not changed by this PR**: the umbrella's `tr` row and §7.2's Range contents paragraph
("RC-1 lands after `tc`"); the RC-1 plan PR carries those and lands after `tidx`, so until then that paragraph is
read with the PM 1384 line above it.

**Landing items** (for the PM / pmo at the code PR's landing). Every receiver below is registered (ledger read
2026-12-03, incl. `#11-range-position-read-full-scan`, PM 1398); no item asks for a registration. R3.2 did not
re-read the ledger. Two items (the live-range slot and the `childNodes` facet) recorded a state that does not occur
at `51e5e682`; they are withdrawn below. PM 1556 / 1557 have since closed the index-cap slot and the `childNodes` facet and placed the wide
live-range cell (R3.3, §12); the live-range slot stays open, and the receiver of the `Remove` snapshot's cut is open.

- `#11-range-compare-points-shadow-index`: "closed by `tidx` (<sha>, <date>); PM 1384 amends PM 747 Q-2 / PM 758
  Q-16 (closing slice `tc` → `tidx`)".
- `#11-live-range-bridge-wide-sibling-index`: **no consequence text from `tidx` (R3.2; R3's text is withdrawn).**
  R3's text said that from `tidx` an explicit offset past 10,000 is valid while a mutation of a child with more
  than 10,000 stored preceding siblings reports no index, so a live range is left stale with no error. At
  `51e5e682` the index has no sibling cap (#863 `c54ae210`; §0.2 row 2), so that text would record a state that
  does not occur on a well-formed tree. The slot's pre-landing form, a PM 1371 (c) candidate (ledger read
  2026-12-03), carries the same consequence. R3.3: the slot stays open, its remaining face the `Remove` snapshot's
  cut (§0.2 row 2), which `tidx` neither causes nor closes; its wide `Insert` / `Remove` × live-range cell is in
  L3's regression-test PR (PM 1557). The slot's new text, the (c) mark and who receives the snapshot cut are the
  PM's (§12). The facts `tidx` can hand
  over at landing: from `tidx` (<sha>, <date>) an explicit Range or Selection offset past 10,000 (`setStart` /
  `setEnd`, `comparePoint` / `isPointInRange`, `collapse` / `setPosition` / `extend` / `setBaseAndExtent`) is valid
  where it was an `IndexSizeError`, and the Range reads are total on a pair that is not a correct range (W8, W8b).
- `#11-selection-api-algorithm-conformance` facet (g): record that its trigger "tidx landing" fired at <sha>.
- `#11-capped-walker-deep-element-processing`, the depth facet (§0.2 row 5): record that its trigger fired at
  <sha> on the `compare_points` arm (`tidx` rewrites the index step; no climb and no bound changes), disposition
  "not absorbed". (R3.2: of the three climbs the facet names, `is_ancestor` is no longer capped at `51e5e682`;
  PM 1557 narrows the facet to `ancestor_chain` and `find_tree_root`; §0.2 row 5, §12.)
- `#11-capped-walker-deep-element-processing`, the `childNodes` facet (§0.2 row 11): **no record from `tidx`
  (R3.2; R3's item is withdrawn).** Its "after tidx" condition (an explicit offset can exceed `childNodes.length`)
  cannot hold at `51e5e682`, where `childNodes` reads the uncapped list. The facet closes once a direct engine
  cell is green, which it is now (PM 1557; §12).
- `#11-range-position-read-full-scan`: record R-1a's and R-1b's measured values (§11 R-1) on the slot at <sha>;
  they are its trigger's input.
- F-1 (§6): the executed result of W7b / E9 at base goes to the PM with the PR; the PM decides whether the base
  panic needs a record of its own. `tidx` fixes the path.

## §9. Gate

1. The architect's structural review: PASSED at `13c4d111` (r1). `/elidex-plan-review` ran in full on R2.1
   (`5573a0d9`); R3 answers its findings (§14), and the re-check of R3 (the skill's Step 5) is the driver's.
2. Scope: rows 4-6 are in (PM 1386).
3. Then one code PR by DOM-Codex from a worktree on `origin/main` that contains `tq` (#670): the edits of §0.1 and
   the cells of §7, nothing else. Its first step is F-1's red cells (§6); a result that differs from the prediction
   returns this memo to `/elidex-plan-review` before any edit.

## §10. Definition of done

1. The reads. On the code PR's head:
   - `git grep -n -P '\b(get_first_child|get_next_sibling)\(' -- crates/dom/elidex-dom-api/src/range/mod.rs` → 0
     (base: 2, `:461`, `:467`).
   - `git grep -n -P '\bchildren_iter\(' -- crates/dom/elidex-dom-api/src/range/mod.rs
     crates/dom/elidex-dom-api/src/range/mutation.rs crates/dom/elidex-dom-api/src/range/boundary.rs
     crates/dom/elidex-dom-api/src/range/live.rs crates/dom/elidex-dom-api/src/selection.rs` → 1, the walk's
     `children_iter(current).next()` (base: 8).
   - `git grep -n -P '\bchild_list_uncapped\(' -- crates/dom/elidex-dom-api/src/range/mod.rs
     crates/dom/elidex-dom-api/src/range/mutation.rs crates/dom/elidex-dom-api/src/selection.rs` → 7: `range/mod.rs`
     3 (`child_index`, `node_length`, `children_between_offsets`), `range/mutation.rs` 3 (the two of base and the
     reference child), `selection.rs` 1 (base: 2, both in `range/mutation.rs`).
   - `git grep -n -P '\bchildren_between_offsets\(' -- crates` → 4 (the definition and three calls).
   - `git diff origin/main --stat -- crates/core crates/script/elidex-js/src/vm/host` → empty (no accessor, no host
     code).
   - `git diff origin/main --stat` names only `range/mod.rs`, `range/mutation.rs`, `selection.rs`,
     `selection_tests.rs`, the two new test files and `vm/tests/mod.rs`.
   - The plan PR, before it (branch `tree-model-tidx-plan`): `git diff origin/main --stat` names only this memo and
     `docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md` (the PM 1384 erratum, §8).
2. Red-first, in two steps. (a) W7b and E9 (F-1) are written and run at the PR's base before anything else, and
   the executed result is in the PR body; a result that differs from §6's prediction stops the PR and returns the
   memo to `/elidex-plan-review`. (b) Every other H, W, E and X cell of §7 is run at the base and its result
   recorded beside §7's prediction; a mismatch is reported to the driver before the edit. At the head all are
   green; the pins (PS, D13, X3) and W6 are green at both.
3. `cargo test -p elidex-dom-api --all-features`, `cargo test -p elidex-js --all-features`: no existing cell changes
   its expectation (§5.3's reading, now measured); then `mise run ci`.
4. M1-M8 and M5b each observed red on the cells §7 names, at the final head.
5. The comments: `child_index`, `node_length`, `child_index_in_ancestor` and `children_between_offsets` each cite
   what §4.1's table maps to them (WHATWG DOM §1.1 *index*; §4.2 *length*; §5.2 *position* step 4; §5.6
   `deleteContents()` step 4, *extract* step 10 and the stringification behavior step 4 in the same-container
   case, with the clamp marked elidex-defined for a pair that is not a correct range), by the numbers webref
   gives, and name `child_list_uncapped` as the one list; `child_index`'s comment says what its 0 means after
   `tidx`; the root-clause bullet of `contained_top_level_nodes` no longer names `child_index_in_ancestor`'s count
   (§4.3).
6. The anchors of this memo and §7.1's counts are re-measured on the code PR's base; a file that would cross 1000
   gets its cells in a new file.
7. Cost, in the PR body: the wall time of the wide cells (unit, E8, E9; debug profile), and the two measurements of
   §11 R-1: R-1a (one cross-container `deleteContents` over a 5,000-child parent, end to end) and R-1b (the
   early-child and late-child `compare_point` loops on a prebuilt 5,000-child parent), each at base and head, with
   its command, profile, `rustc --version` and the three runs of each side. The trigger for option B of §12 OQ-3
   (PM 1398): R-1a: head median > 2 × base median, or head median > 250 ms. R-1b: head median > 250 ms only (its
   ratio is structural and is not a trigger). Every value of both is reported to the PM in every case. The PR carries no
   optimisation of its own, and the values are recorded on `#11-range-position-read-full-scan` at landing (§8).

## §11. Premises found wrong or not foreseen

- **P-1 (scope; OQ-1, approved).** PM 1384 and the ruling name three derivations. Uncapping `node_length` and
  `child_index` alone makes offsets 10,001..length valid, and the three same-container spans then slice a list
  capped at 10,000 with a start past its end: a script-reachable panic that base does not have on that path
  (`r.setStart(p, 10500); r.setEnd(p, 10600); r.toString()` on an 11,000-child `p`; base throws `IndexSizeError` at
  the first call). The ruling rejected option A for the same reason (a new script-reachable failure of that kind;
  what the panic does is Q-S1 below). So rows 4-5 are part of making rows 2-3 safe, and row 6 is the last capped
  index of the population. Lens: Security by structure → include; One issue, one way (one list for every
  child ↔ offset read) → include; Ideal over pragmatic → include. All lines agree, so the memo was written with
  them in. **Approved by PM 1386** (2026-12-03).
- **P-2 (the clamp on both offsets).** The span clamps its start as well as its end (base clamps only the end).
  R3 gave the open live-range cap as the reason: a live offset could exceed the uncapped list. At `51e5e682` that
  cap is gone (§0.2 row 2), so the reason is §4.1's alone (R3.2): a pair that is not a correct range has no
  rank (1) value and can still be built (a boundary written without validation, as W8 / W8b do; a corrupt
  predecessor chain; a reversed pair through §0.2 row 1), and the helper is total on it. The decision and its lens
  (§4.1) are unchanged. This completes an existing clamp; it is not the validation RC-1a owes (ruling item 2 (ii)),
  and RC-1a deletes the helper.
- **P-3 (the comment in `mutation.rs`).** It attributes the shadow-start exclusion to the count `tidx` changes.
  Read against the code, the exclusion is `tree_order_cmp`'s (§4.3). The comment is corrected, and PS pins it.
- **F-1** (§6): a predicted panic at base, not run. The code PR runs it first (W7b, E9) and a differing result
  returns the memo to plan-review.
- **R-1 update (PM 3671 and PM 3674, 2026-12-26).** The measurements for option A crossed both triggers below.
  Use the existing `EcsDom::index_in_parent` for the index (uncapped since #863), with zero for a shadow
  root regardless of storage order. PM 3674 reads the host’s shadow root once before the predecessor
  walk and uses the maintained exposed child count for length. Repeat both measurements. Since the base deletion already exceeds
  250 ms, R-1a may land within 1.2 times its base median. Report any excess to the PM. R-1b retains the
  250 ms limit per loop. The analysis below describes the original proposal.

- **R-1 (cost; not measured).** `child_list_uncapped` walks the whole stored child list and allocates a `Vec` and
  a `HashSet` per call, whatever child is asked for. What that changes, per read:
  - **Constant → linear in the parent's width** (the reads that stop early at base and allocate nothing):
    `child_index_in_ancestor`'s count (`range/mod.rs:461-469`) and `child_index` (`:385-387`) both stop at the
    child, so an early child costs a few steps at base and a full scan with n hash inserts from `tidx`. They are
    the index step of every `compare_points` call with an ancestor container, so of: the two boundary setters
    (once per call: `setStart` / `setEnd`, the four before / after setters, `selectNode`), `comparePoint` /
    `isPointInRange` (up to two), `intersectsNode` (two, plus `child_index`), `compareBoundaryPoints`, Selection's
    `direction_between` (`extend`, `setBaseAndExtent`) and `containsNode` (two), and the *contained* filter (two
    per candidate). The setters and comparisons outlive RC-1a; only the filter is deleted by it.
  - **Linear → linear with an allocation**: `node_length` on a non-CharacterData node (base counts the capped
    iterator; every offset check and `selectNodeContents` pays it).
  - **Unchanged in kind** (a `Vec` is already collected at base; `tidx` adds the hash set and removes the cap): the
    three spans, `insert_node`'s reference child, `node_fully_contained`.

  It is transitional in part (`tc` can give the one set a non-allocating uncapped read), and PM 1384 excludes a
  new accessor here. Two measurements (DoD: §10 item 7), both in `elidex-dom-api` as scratch tests beside the
  cells that print the elapsed time, run alone (no other cargo job, no review fan-out) in the release profile,
  three runs at the PR's base and three at its head, the median of each compared, the tree build outside the timed
  region. The scratch tests are not committed (they assert nothing).
  - **R-1a, the filter** (the measurement the architect's review asked for): one `Range::delete_contents` whose
    range is `(p, 0)`-`(body, i)` with `i` the index after `p`, `p` holding 5,000 Text children (every child of `p`
    is a candidate and is compared through the index step). It also times the omit-nested dominance scan
    (`range/mutation.rs:137-140`), which is quadratic at both sides and unchanged, so its ratio understates the
    index step's own change; R-1b isolates that. It is the end-to-end measurement, so both of its numbers are
    triggers (below). Expectation, unmeasured: likely exceeded.
  - **R-1b, the comparison that survives RC-1a**: a prebuilt `p` with 5,000 Text children and a range
    `(p, 1)`-`(p, 2)`; 1,000 calls of `compare_point(c, 0)` with `c` the first child, and the same loop with `c`
    the last child (base scans to the child in both loops, so the pair separates the scan from the allocation).
    Its ratio is structural: for the first child the head is slower by a factor that grows with n by
    construction, so the ratio decides nothing and is **not** a trigger; only its absolute time is. R-1b's median
    is the median over the three runs of one timed 1,000-call loop (each of the two loops is judged on its own);
    the per-call time is that divided by 1,000 and is reported beside it. (The unit, the loop and not the single
    call, is this memo's reading of "absolute median" in PM 1398; it is reported to the PM with R3.)
  - **Trigger for option B of §12 OQ-3 (PM (12-03), application corrected by PM 1398; thresholds unchanged)**: R-1a:
    head median > 2 × base median, or head median > 250 ms. R-1b: head median > 250 ms only (its ratio is structural
    and is not a trigger). Every value of both is reported to the PM in every case.
  - **Rule (unchanged)**: the driver reports to the PM before landing; the code PR does not optimise on its own (no
    cache, no new accessor, no change to the filter, no lowering of n). A remedy is a scope change (PM 1384
    excludes an accessor) and is the PM's to decide, with the choices the memo can see being: land as measured;
    order RC-1a directly behind `tidx` (removes the filter's share only); or bring `tc`'s non-allocating read
    forward (§12 OQ-3).
  - **Receiver of the interim cost (PM 1398)**: `#11-range-position-read-full-scan` (Owner L3). With A landed,
    the setters, `compare_points`, `intersectsNode` and Selection's reads go from O(position) to O(the parent's
    children) until `tc` provides a non-allocating uncapped read; the slot's trigger is R-1's measured values or
    `tc`'s plan (§0.2 row 12, §8).
- **Q-S1 (answered by reading at `4b2c3e7c`; not run): a panic inside a native is neither caught as a script
  exception nor a process abort. It unwinds out of the VM and ends the thread that runs the script.**
  1. No profile sets `panic = "abort"`: `git grep -n -E 'panic *=' -- '*.toml'` → 0 (control: `debug *=` over the
     same files → `Cargo.toml:293`). Panics unwind.
  2. The VM's one production `catch_unwind` is in `VmInner::with_call_mode`
     (`crates/script/elidex-js/src/vm/interpreter.rs:225`). It truncates the frame and value stacks to their
     entry depth and re-raises the payload (`resume_unwind`, `:284`); it does not turn the panic into a `VmError`,
     so script's `try` / `catch` never sees it. The other hits of `git grep -n catch_unwind -- crates/script
     crates/shell` outside tests are comments about that boundary (`engine.rs:299`, `vm/dispatch_class.rs:330`,
     `vm/host/event_target_dispatch.rs:576`, `vm/host/typed_array_ctor.rs:178`, `vm/temp_root.rs`,
     `vm/host/custom_elements/upgrade.rs:55`).
  3. `crates/shell` has no `catch_unwind` (`git grep -c catch_unwind -- crates/shell` → no hit; control: the same
     over `crates/script` hits).
  4. Script runs on the content thread, a `std::thread::spawn` (`crates/shell/elidex-shell/src/content/mod.rs:513`).
     Its `JoinHandle` is joined in `shutdown` (`impl Tab`), which prints "Content thread panicked"
     (`crates/shell/elidex-shell/src/app/tab.rs:75-76`); an out-of-process iframe's thread is joined the same way
     (`content/iframe/lifecycle.rs:182-183`).

  So in the shell a Range native's panic ends that tab's content thread; the browser thread and the process go
  on. In a test or a tool that drives the VM on its own thread, the panic reaches that caller. That is the weight
  of "panic" in F-1 and P-1: the page's thread stops; it is not a process abort and not a memory-safety event (a
  slice bounds check). **Not determinable from this reading**: what the browser thread does with a tab whose content
  thread has ended before `shutdown` (the shell's handling of a closed channel was not read), and whether some
  `Drop` run during the unwind panics again, which would abort. What settles them: E9's red run at base (the
  propagation through the VM call), and loading F-1's page in the shell (the tab's fate; not part of `tidx`).

## §12. Open questions

- **OQ-1: resolved (PM 1386, 2026-12-03).** Rows 4-6 of §0.1 are scope: the same-container span helper
  `children_between_offsets` with the start clamped too, replacing the three spans of `range/mutation.rs`;
  `insert_node`'s reference child; Selection's `node_fully_contained`; all on the uncapped list.
- **OQ-2: resolved (PM 1386).** The receiver of §0.2 row 6 is facet (g) of
  `#11-selection-api-algorithm-conformance` (registered, both halves; ledger read 2026-12-03, §0.2 row 6).
- **Q-S1: answered** in §11 (a panic unwinds out of the VM and ends the content thread; two residues named there).
- **Q-S2: answered.** The slot's text does not name `is_ancestor` or `ancestor_chain`, and names `find_tree_root`
  only for Selection's `root_is_document`. That was the slot's text before 12-03; the depth facet that names
  the three climbs is now registered on it (ledger read 2026-12-03; §0.2 row 5).
- **OQ-3 decision (PM 3671 and PM 3674, 2026-12-26).** Reuse `index_in_parent` for both index paths. Its guarded
  predecessor walk skips shadow roots without allocating. Check every exposed position against
  `child_list_uncapped` on a wide parent and on hosts with the root stored first, in the middle and last.
  Check the same list against `node_length`, which uses `exposed_child_count` for non-CharacterData.
  Spans, insertion references and Selection containment keep the snapshot. This supersedes the index
  and length sketches and scope in §§4.1 and 10 (five snapshot reads, one in range/mod.rs). The ECS
  implementation compares each predecessor with the host's one shadow root. No new ECS API.

- **OQ-3 (for `/elidex-plan-review`; R2, from the pre-review's IMP 4): is `child_list_uncapped` the right read for
  the index and the length, given R-1?** Options: (A) as planned: the existing accessor, the cost measured and
  reported (R-1a, R-1b). (B) a non-allocating uncapped read in `elidex-ecs` (an iterator with the same cycle guard,
  or an index that stops at the child): **a new accessor, which PM 1384 excludes**; it is `tc`'s one set brought
  forward. (C) count with existing accessors that stop early (`prev_exposed_sibling`, `navigation.rs:268-277`, from
  the child to the front): no allocation, but it has no cycle guard and it is a second derivation beside the list.
  Lens: One issue, one way → A or B, rejects C (two derivations of one index); ECS-native first (a reader names its
  relation) → A or B; Security by structure (termination on a corrupted chain) → A or B, rejects C; Ideal over
  pragmatic → B (the ideal is the non-allocating one set); the PM's scope ruling (PM 1384: no new accessor) → A.
  **The lines split between A and B** (Ideal over pragmatic against the ratified scope), so this memo keeps A, adds
  no accessor, and asks: does plan-review hold A with R-1's report rule, or return the scope to the PM for B?
  **Resolution (PM (12-03), application corrected by PM 1398):** A goes to plan-review as planned and lands as A.
  The trigger for B: R-1a: head median > 2 × base median, or head median > 250 ms. R-1b: head median > 250 ms only
  (its ratio is structural and is not a trigger). Every value of both is reported to the PM in every case. If a
  trigger is met, the PM decides B as a revision of PM 1384: Ideal over pragmatic chooses B once a measurement shows
  the weight. The thresholds are those of 12-03; PM 1398 corrects their application (R-1b's ratio is structural,
  §11 R-1). While A stands, the interim cost has a receiver, `#11-range-position-read-full-scan` (PM 1398; §0.2 row 12).
  This resolves the split without escalation to the user.
- Decided by the PM (12-03, relayed without a number) and registered by pmo (ledger read 2026-12-03): facet (g)
  of `#11-selection-api-algorithm-conformance` is widened to `setBaseAndExtent` (§0.2 row 6, §13 IMP 1) and the
  `childNodes` facet is on `#11-capped-walker-deep-element-processing` (§0.2 row 11); tidx's slice is unchanged.
  The same ledger read finds the depth facet of §0.2 row 5 registered on that slot too.
- Registered (PM 1398, 2026-12-03, Re-eval 2026-12-31): the slot `#11-range-position-read-full-scan` (text from
  R3's report).
- Open for the PM: the (c) mark on `#11-live-range-bridge-wide-sibling-index` (§8), F-1's record once executed,
  and the unit of R-1b's 250 ms (§11 R-1: this memo reads it as the 1,000-call loop).
- **Raised for the PM by R3.2 (2026-12-06), by code reading only; the ledger was not re-read.** Kept as R3.2 wrote
  them; each item's disposition (R3.3) follows it.
  1. `#11-index-in-parent-sibling-cap`: the cap is gone (#863 `c54ae210`; §0.2 rows 2 and 4). Is the slot closed,
     and does anything keep the two `Option`s of the event contract and the cyclic-chain `None`? → **decided, PM 1556**
     (below).
  2. `#11-live-range-bridge-wide-sibling-index`: its consequence does not occur on a well-formed tree (§0.2 row 2).
     Its status, its PM 1371 (c) candidate text (R3's open item on the (c) mark is moot if the slot closes), and
     the umbrella §7.1 row's trigger. → **R3.2's premise was too broad (R3.3):** the index is right at every
     width, but `Remove`'s descendant snapshot is cut at 10,000 stored children per node, so the slot's consequence
     (a live range left unadjusted by a wide mutation) still occurs, at base as after `tidx` (§0.2 row 2). The slot
     stays open with that cut as its remaining face; the umbrella §7.1 row's trigger is fixed in this delta (PM 1557
     asked for it here); the (c) mark stays open (above); the receiver of the cut is the open item below.
  3. The `childNodes` facet of `#11-capped-walker-deep-element-processing`: `childNodes` reads the uncapped list
     (§0.2 row 11). → **decided, PM 1557** (below).
  4. The depth facet of the same slot: `is_ancestor` is no longer capped; `ancestor_chain` and `find_tree_root`
     are (§0.2 row 5). → **decided, PM 1557** (below).
  5. No cell on `main` pins a wide `Insert` / `Remove` against a live range's offset (§0.2 row 2). Adding one to
     §7 would widen `tidx`'s scope (PM 1384 / 1386), so none is added; whose cell it is goes with item 2. →
     **decided, PM 1557**: L3's regression-test PR (below); not `tidx`.
- **Decided by PM 1556 (recorded R3.3).** `#11-index-in-parent-sibling-cap` is closed; its cause is #863
  (`c54ae210`). The `Option` of `MutationEvent::SplitText.node_index` and `NormalizeMerge.merged_child_index` stays
  legitimate, because `None` now means a corrupt chain only. New slot: `#11-mutation-index-linear-sibling-walk`.
- **Decided by PM 1557 (recorded R3.3).** (1) The `childNodes` facet of `#11-capped-walker-deep-element-processing`
  closes once a direct engine cell is green; it is now. (2) The depth facet of that slot narrows to `ancestor_chain`
  and `find_tree_root`: `is_ancestor` lost its cap in #863 (`tree/mod.rs:48-51`, `successors(..)` taken to
  `self.world.len()`). (3) The wide `Insert` / `Remove` × live-range cell lives in L3's regression-test PR, not in
  `tidx`. (4) `NodeIterator`'s pre-remove step, `children_iter(parent).nth(removed_index)` on the capped iterator
  (`crates/dom/elidex-dom-api/src/traversal/node_iterator.rs:172`, `:176`), becomes a facet of
  `#11-nodeiterator-candidate-reference`. (5) The trigger of the umbrella §7.1 row for
  `#11-live-range-bridge-wide-sibling-index` is fixed in this tidx delta (umbrella §7.1).
- **Decided by PM 1560 / 1563 (recorded R3.3.1, driver).** PM 1560: `#11-live-range-bridge-wide-sibling-index`
  stays open with the `Remove` snapshot's cut as its remaining face. PM 1563: the cut is a facet of the new slot
  `#11-capped-child-reader-width` (Owner L3, paydown (c)), with `NodeIterator`'s pre-remove step and
  `childElementCount`. Its fix is at the root: the budget of `children_iter` / `children_iter_rev` becomes
  `world.len()`, and the child reader converges on one (with `child_list_uncapped`), in its own per-PR plan after
  this plan PR. So the item below is answered. `tidx` keeps its scope: row 1's stored-sibling count (a shadow root
  stored before the child) is not a cap, and rows 2–3 already read `child_list_uncapped`, the reader that slot
  converges on. Its cells that pin the cap at base (W9b, W10) are base predictions; they stay valid until that
  slot lands.
- **Open for the PM (R3.3): who receives the `Remove` descendant-snapshot cut.** → **answered, PM 1563** (above). `collect_inclusive_descendants`
  (`crates/core/elidex-ecs/src/dom/tree/mutation.rs:982-992`) walks `children_iter`, so a boundary inside a removed
  subtree past 10,000 stored children of a node misses DOM §5.6 *live range pre-remove steps* 4–5 (§0.2 row 2).
  Candidates this memo can name, without choosing: `#11-live-range-bridge-wide-sibling-index` (whose consequence it
  is), or `#11-capped-walker-deep-element-processing` (whose subject is the capped iterator's readers). **Not
  `tidx`'s scope**: no site of §0.1 builds or reads the snapshot, base behaves the same, and taking it would widen
  PM 1384 / 1386's scope.
- Lens splits: none in §0.3 item 3, P-1 or §4.1's clamp (every line on one side); one in OQ-3, resolved above.

## §13. Pre-review dispositions (Codex PM 948 on `2b84196c`)

This is R2's record. Where it says a receiver is "proposed" or "for the PM", the registration has since happened
(§0.2 rows 5, 6, 11; §14). Its "Evidence read" lines are those of `4b2c3e7c`; the rows R3.2 supersedes in part
are listed in §15.

Input: `handoff/l3/tidx-preview-2b84196c.md` (advisory, not a gate): REVISE, 0 CRIT / 4 IMP (1 STRUCTURAL) /
5 MIN / 2 FP. Each claim was checked against the code at `4b2c3e7c` (`git show 4b2c3e7c:<path>`) and the spec
(webref, §3 Lookups) before it was acted on. No cargo command was run; every base value stays *predicted*.

| Finding | Verdict | Evidence read | Where |
|---|---|---|---|
| IMP 1 (STRUCTURAL): a cross-root comparison can change which tree owns the Selection | **real → fixed in the declaration; the hand-off is for the PM** | `selection.rs:520-541` (no root test before `direction_between`), `range/boundary.rs:45-70` (collapse at the point written last), `selection.rs:321-336` (`rangeCount`'s test), `walkers.rs:408-426` (`find_tree_root` stops at a shadow root while `is_ancestor` climbs through it). The pre-review's example re-derived: stored `[a, b, sr]`, `setBaseAndExtent(h, 1, t, 0)`: base forward → collapsed in the shadow tree, `rangeCount` 0; `tidx` backward → collapsed at `(h, 1)`, 1. `containsNode`: reached, answer unchanged (proof in §0.3 item 3) | §0.2 row 6, §0.3 item 3, §3 (the Selection row), §3.1, §5.1 table, cells X2 / X3 / E10, M1, §8 (edges, umbrella row, landing item), §12. **No code or site was added** (the six sites and PM 1384 / 1386's scope are unchanged). What grew is the declared observable surface of change 3 and the text facet (g) needs: the widened facet text is drafted in R2's report for the PM, not registered here |
| IMP 2: H8 makes a known extraction defect an acceptance requirement | **real → fixed** | *extract* steps 7, 17, 18 (webref `body dom concept-range-extract`): `h` is the first partially contained child of `body`, so the spec fragment is `[clone of h [b]]`; base flattens (`range/mutation.rs:265-267`, `:383-386`, `#11-range-extract-partial-ancestor-clone`) | H8 rewritten to what both results share (`b` moved into the fragment's subtree, `a` stays); §7 preamble; four §3 rows added (*insert*, `deleteContents`, *extract*, stringification) with their lookups |
| IMP 3: CAP × LIVE conflates explicit offset validation with offsets script can already produce | **real → fixed** | `range/mutation.rs:573-577` with `range_proto_mutation.rs:173-176` (newOffset (*insert* steps 10–11, written by step 13), from the uncapped list); `range/mutation.rs:450-451` (capped reference at offset exactly 10,000); `dom/mod.rs:912-921` (a stored shadow root spends a step); `navigation.rs:130-141` | §0.2 row 2, §0.3 item 2, §2 (IDX × LEN × SPAN, CAP × LIVE), cells W9b / W10 and E8's last step, M2 / M3 / M8, §8 landing text. The live-event receiver is unchanged (PM 1386) |
| IMP 4: R-1 measures only the consumer scheduled for deletion | **real → fixed; one question raised** | `range/mod.rs:385-387`, `:461-469` (stop at the child, no allocation); `navigation.rs:348-362` (full scan, `Vec` + `HashSet`); `range/mutation.rs:137-140` (the unchanged dominance scan) | §11 R-1 (the paths by class, R-1a kept, R-1b added, report rule kept), §10 item 7, §12 OQ-3 (an accessor that avoids the full allocation is a plan-review question; none is added) |
| MIN 1: scope "one list" to the six conversions | **real → fixed; receiver proposed** | `node_proto.rs:414`; `collect_direct_children` in `live_collection/mod.rs` (`children_iter`; by symbol, the lines moved with #854) | §0.2 rows 10 and 11, §5.1 closing paragraph, §8 landing item. No registered receiver exists for the collection's cap: a facet is proposed to the PM (report) |
| MIN 2: W8 cannot distinguish the two clamp policies | **real → fixed** | the sketch of §4.1; base `children[start..end.min(len)]` | cell W8b, mutant M5b, §4.1 |
| MIN 3: qualify the root-clause comment | **real → fixed** | `walkers.rs:268-269`, `:291-303` (entity-bit order for chains with different last entries) | §4.3 (two premises), §5.1 table (the *contained* filter row) |
| MIN 4: the public alias and inherited cells are described too broadly | **real → fixed** | `dom_selection_proto.rs:120-128` (`setPosition` installs `native_selection_collapse`); `2026-11-range-contents-program.md:1430-1431` | §3 and §3.1 (`setPosition`), §5.3 and cell D13 (the literal checks, pinned), the VM heading (E1-E10) |
| MIN 5: the span sketch copies the selected entities twice | **real → fixed** | the sketch of §4.1 | §4.1 (`truncate` + `drain`, one allocation), §0.1 row 4 |
| FP (the pre-review's own): layering / ECS ownership | **agree (not a finding)** | `shadow.rs:202` (the shadow root is a linked entity), `navigation.rs:356` (the accessor reads the marker), `range/mod.rs:400-405` (the component branches first) | §4.2, unchanged |
| FP (the pre-review's own): live adjustment versus observer records | **agree (not a finding)**; its test-shape note is taken | `tree/mutation.rs:198-206` (the event is conditional), `child_list.rs:320-342` (the record is built after a successful removal), `selection.rs:676-688` (snapshot, then mutate) | §7 "Live-registry cells" |

## §14. Plan-review dispositions (`/elidex-plan-review` on R2.1, `5573a0d9`)

Each finding was checked against the ledger (`project_open-defer-slots.md`, read 2026-12-03), the code at
`5573a0d9` or the spec (webref, §3 Lookups) before it was acted on. No cargo command was run. Decisions applied
with them: PM 1398 (OQ-3's trigger; the slot `#11-range-position-read-full-scan`) and L3's decision, agreed by the
PM, that this plan PR carries the umbrella's PM 1384 erratum.

| Finding | Verdict | Evidence read | Where |
|---|---|---|---|
| A5 IMP / A3 MIN: the receivers' status is stale | **real → fixed** | the ledger: `#11-selection-api-algorithm-conformance` carries "Facet (g) extended (2026-12-03, …)" with `setBaseAndExtent()` steps 5 / 7; `#11-capped-walker-deep-element-processing` carries "Facet (2026-12-03, tidx plan §0.2 row 5; …)" (the three climbs) and "Facet (2026-12-03, tidx R2 MIN 1; …)" (`childNodes`) | Status; §0.2 rows 5, 6, 11; §8 (edge, landing items: firing records only); §12. Row 5's trigger: **fires** for `tidx` on the `compare_points` arm, recorded and not absorbed (§0.2 row 5) |
| A2 IMP: the writers bounded by `index_in_parent` are more than insert / remove | **real → fixed** | `mutation_event.rs` (`SplitText.node_index` and `NormalizeMerge.merged_child_index` are `Option<usize>`; `git grep -n 'Option<usize>'` → 2); `split_text.rs:164`, `node_methods/core.rs:138` (the index from `index_in_parent`); `range/live.rs` `after_split_text` / `after_normalize_merge` (the `Some` guards); `tree/mutation.rs:127`, `:198`, `:279`, `:788`, `teardown.rs:102` (the skipped `Insert` / `Remove`); webref `body dom concept-text-split` (steps 7.4–7.5), `body dom dom-node-normalize` (steps 6.3–6.4) | §0.2 row 2, §2 CAP × LIVE, §8 landing text for `#11-live-range-bridge-wide-sibling-index`; the umbrella's CAP × LIVE row |
| A2 MIN: which line chooses W8 / W8b's "total, empty" | **real → fixed** | §5.2's correct-boundary-point sentence and *set the start or end* step 4 (no rank (1) value for a non-correct pair) | §4.1 (lens, all lines on A; marked elidex-defined), §7 preamble |
| A4 MIN 1: the `setPosition()` quote | **real → fixed** | webref `body selection-api dom-selection-setposition`: "The method must be an alias, and behave identically, to collapse()." | §3 (the Selection row) |
| A4 MIN 2: where "longer than … length" lives; `extend()` step 5 | **real → fixed** | webref: `setBaseAndExtent()` step 1, `collapse()` step 3; `extend()` has no offset step (its bound is DOM §5.6 *set the start or end* step 2), and its step 5 is the root-differs branch | §3 (the Selection row) |
| A4 MIN 3: no row for `selectAllChildren()` | **real → fixed** | webref `body selection-api dom-selection-selectallchildren` (steps 3, 5); `selection.rs:554`, `:567` (`select_all_children` through `node_length`) | §3 (new row; M = 17) |
| A4 MIN 4: the docstring requirement omits `children_between_offsets` and does not map definitions to functions; "they cite" is not true at base | **real → fixed** | `range/mod.rs:383-407`, `:448-452` at `4b2c3e7c` (only `node_length`'s comment cites the spec); webref `body dom dom-range-deletecontents` step 4, `concept-range-extract` step 10, `dom-range-stringifier` step 4 | §0.1 (a target), §4.1 (the table), §10 item 5 |
| A4 MIN 5: `insertNode`'s offset is steps 10–11, written by step 13 | **real → fixed** | webref `body dom concept-range-insert` steps 10, 11, 13 | one wording, "newOffset (*insert* steps 10–11, written by step 13)": §0.2 rows 2 and 7, §2 (both cap pairs), §3 (the *insert* row), §5.2, §8, §13 IMP 3 |
| A3 IMP / A5 IMP: OQ-3's trigger | **decided by PM 1398 → applied** | PM 1398 (12-03): R-1a ratio or 250 ms; R-1b 250 ms only; every value reported | §10 item 7, §11 R-1 (R-1a, R-1b, the trigger line), §12 OQ-3, in the same words. One reading is this memo's and goes to the PM: R-1b's 250 ms is taken on the 1,000-call loop |
| PM 1398: the interim cost has no receiver | **decided → applied** | PM 1398; the ledger has no such slot yet (searched by name 2026-12-03 → 0; control: `#11-index-in-parent-sibling-cap` is found by the same search) | §0.2 row 12, §8 (edge, landing item), §11 R-1, §12; the umbrella's §7.1 row. The ledger text is in R3's report |
| A5 MIN: ledger line numbers; `live_collection/mod.rs` lines; PM numbers | **real → fixed** | the ledger's lines move with every append; `git diff --name-only 4b2c3e7c 5573a0d9` (the one cited file that moved) | ledger slots cited by name with the read date (§0.2, §8, §12); `collect_direct_children` by symbol (§0.2 row 11, §13 MIN 1); PM 1384 / 1386 / 1398 named, and the unnumbered 12-03 relays marked as such (§12) |
| L3 (agreed by the PM): the umbrella's PM 1384 erratum travels with this PR | **applied** | the umbrella at `5573a0d9` (§2, §3.1, §5, §5.1, §7.1, §7.4, the rulings list, the Changelog convention of the `tq` / `tsel` errata) | §1, §8, §10 item 1; the umbrella file. Its `tr` row and §7.2's Range contents paragraph are left to the RC-1 plan PR |

## §15. R3.2 — re-grounded after #863 / #900 (2026-12-06, at `51e5e682`)

`51e5e682` merges `origin/main` `78c34407` into this branch; R3 was grounded at `5573a0d9` (`origin/main`
`7490a59f`). Read: `git diff 7490a59f 51e5e682 -- crates/core/elidex-ecs crates/dom/elidex-dom-api
crates/script/elidex-script-session`, and each cited file at `51e5e682`. No cargo command was run; every value is a
reading. **Which PR changed what** (`git blame` on the lines at `51e5e682`): the sibling cap of
`EcsDom::index_in_parent`, the depth cap of `EcsDom::is_ancestor` and `collect_direct_children`'s capped loop were
all removed by **#863** (`c54ae210`, 2026-12-03, after R3's base). **#900** (`7e78a49f`) added the verified child
prefix and its membership cache (`tree/membership.rs`, `verify_child_prefix`) and moved lines in
`tree/navigation.rs`; it did not change `index_in_parent`. #863 and #872 (`ece6959f`) moved and renamed the fire
paths in `tree/mutation.rs` and `tree/teardown.rs` (`detach_with_hook` is gone as a function: no definition
remains, but comments still name it, `git grep -c detach_with_hook HEAD -- crates` → 4 lines, in
`range/mutation.rs` (1), `traversal/node_iterator.rs` (2) and `focus/tests.rs` (1), re-run at `d5fc0565` for R3.3;
the removals go through `remove_child_at`, the replacement through `replace_child_phases`). Unchanged and still as the memo says: `children_iter`'s `MAX_ANCESTOR_DEPTH` budget
(`navigation.rs:404-411`, `dom/mod.rs:900-914`), `sibling_order`'s 100,000-step cut (`walkers.rs:318`), and all of
`range/mod.rs`, `range/mutation.rs`, `range/boundary.rs`, `selection.rs` (the six sites).

| Claim | R3 | R3.2 | Where |
|---|---|---|---|
| `index_in_parent` past 10,000 stored preceding siblings | `None` | the real index; `None` only without a parent or on a cyclic predecessor chain | §0.2 rows 1, 2, 4 |
| The four writers (insert; remove with replace, move, destroy; `SplitText`; `NormalizeMerge`) past that width | event skipped, or the index `None` and the parent-side step skipped | they report their index at every width on a well-formed tree. *Corrected R3.3:* `Remove`'s `descendants` snapshot is still cut at 10,000 stored children per node (`children_iter`), so *live range pre-remove steps* 4–5 miss a boundary inside a wide removed subtree | §0.2 row 2, §2 CAP × LIVE |
| A live range with an offset past 10,000 | silently stale after a wide mutation; reachable by one explicit call from `tidx` | its parent-side offsets are adjusted correctly; `tidx` adds no way to reach a stale range. Base's defect at this width is the capped reads (IDX × LEN × SPAN, F-1). *Corrected R3.3:* R3.2 also read "wide removal on a well-formed tree is adjusted correctly"; a boundary inside the removed subtree past the snapshot cut is not collapsed, at base as after `tidx` (§16) | §0.2 row 2, §2, §8 |
| CAP × LIVE | open; `tidx` cannot close it | *R3.2 read:* holds on a well-formed tree once the reads are uncapped. *Corrected R3.3:* does not hold in full; the snapshot cut remains, independent of `tidx`; the state is open (§12) | §2; the umbrella's row |
| `childNodes.length` against a Range offset from `tidx` | the offset can exceed it (capped collection) | equal (the collection reads `child_list_uncapped`) | §0.2 row 11, §5.1, §8 |
| The depth caps on `compare_points`' path | `is_ancestor`, `ancestor_chain`, `find_tree_root` | `ancestor_chain`, `find_tree_root`; `is_ancestor` is bounded by the entity count | §0.2 row 5, §8 |
| The landing texts for `#11-live-range-bridge-wide-sibling-index` and the `childNodes` facet | a consequence text; an "after tidx" record | withdrawn; the slots' status is open for the PM (R3.3: decided by PM 1556 / 1557 except the snapshot cut's receiver, §12) | §8, §12 |
| P-2's reason for the start clamp | the open live-range cap | §4.1's (a non-correct pair has no rank (1) value); the decision is unchanged | §11 P-2 |
| W7b's wide removal | a record without a `MutationEvent` | a record and a `Remove` event with the real index; the cell's expected values are unchanged | §7 |

**Not changed by R3.2**: the six sites and the edit (§0.1, §4.1); every cell's operation, expected value and
predicted base value (§7: each prediction rests on `children_iter`'s cap, on the stored shadow root's position, or
on an insert at the front, which fired with index 0 at `4b2c3e7c` as well; W9b and W10 rest on the capped
reference child and on `ChildrenIter`'s budget, both unchanged); the mutants; F-1 and its first-step rule; §8's
edges, including `tidx` → RC-1a; §9; §10; R-1 and OQ-3.

**Records superseded in part** (kept as written, as records of their reviews): §13 IMP 3 (`navigation.rs:130-141`
was the capped walk) and its "live-event receiver is unchanged"; §13 MIN 1 (`collect_direct_children` over
`children_iter`); §13's second FP row (`tree/mutation.rs:198-206`, `child_list.rs:320-342`: the event is no longer
conditional on width); §14 A2 IMP (the writers were bounded at `5573a0d9`; its list of fire sites is by the lines
of that commit); §14's control on the PM 1398 row (a ledger search of 2026-12-03).

**Cites.** Every line cite outside §13 and §14 was checked at `51e5e682`: a cite into a file that differs from
`4b2c3e7c` was re-read and updated (`navigation.rs` `:383-397`, `:159-179`, `:268-277`; `dom/mod.rs:52`,
`:900-914`; `walkers.rs` `:308-324`, `:318`, `:291-303`, `:268-269`, `:437-454`; `shadow.rs:202`;
`split_text.rs:164`, `:517-526`; `node_methods/core.rs:138`; `child_list.rs:219-243`; `tree/mutation.rs:337-364`;
the fire sites of §0.2 row 2 by symbol), and a cite into an unchanged file stands by the file's identity. No spec
citation was added or changed, so §3's lookups stand as of 2026-12-03.

## §16. R3.3 — focused re-review of R3.2 (IMP 1, MIN 3)

Input: a focused review of R3.2 (`d5fc0565`), relayed by the driver (IMP 1 driver-verified). Each claim was checked
at `d5fc0565` (its `crates/` identical to `51e5e682`) and, for the spec, with webref (`body dom
live-range-pre-remove-steps`, steps 4–7; `dfn dom "live range pre-remove steps"` → §5.6 Interface Range). No cargo
command was run; every value is a reading. Decisions recorded with it: PM 1556 and PM 1557 (§12).

| Finding | Verdict | Evidence read | Where |
|---|---|---|---|
| IMP 1: "wide removal on a well-formed tree is adjusted correctly; only a corrupt predecessor chain misses one" is too broad | **real → fixed; the receiver is open for the PM, not `tidx`'s scope** | `tree/mutation.rs:929` (`fire_after_remove` takes the snapshot), `:982-992` (`collect_inclusive_descendants` over `children_iter`); `navigation.rs:404-411`, `dom/mod.rs:52`, `:900-914` (`MAX_ANCESTOR_DEPTH` = 10,000 stored children); `range/mod.rs:152-173` (collapse only if the container is in `descendants`), `range/live.rs:188`; `range/live.rs:428-444` (`finalize_pending`: only a container that no longer exists); `tree/teardown.rs:24`, `:111` (`destroy_entity` orphans, does not despawn, descendants); base `4b2c3e7c` `tree/mutation.rs:754` (the same walk) | Status; §0.2 row 2 (the bridge sentence, (i), the receiver cell); §2 CAP × LIVE; §4.3 (ii); §5.1 the *contained* filter row; §8 (preamble, the live-range item); §12 (R3.2 item 2's disposition, the new open item); §15 table (three rows corrected in place, marked R3.3); the umbrella's CAP × LIVE row, §7.1 row (incl. its trigger, PM 1557) and §7.4 "At `tidx`" |
| MIN 1: CAP × LIVE disagrees between this memo ("the pair holds") and the umbrella ("no closing slice is needed") | **real → fixed** | the two rows at `d5fc0565` | one reading in both: the index is unbounded, the snapshot cut remains, the pair's state is open (§12); neither row says a closing slice is or is not needed |
| MIN 2: §4.1's Ideal-over-pragmatic line rests on §0.2 row 2's withdrawn consequence | **real → fixed** | §4.1 at `d5fc0565` | the line names RC-1a only and points to §12 for the live-range slot; the line still chooses A, so §4.1's decision is unchanged |
| MIN 3: "`detach_with_hook` is gone" | **real → fixed** | `git grep -c detach_with_hook HEAD -- crates` at `d5fc0565` → `focus/tests.rs` 1, `range/mutation.rs` 1, `traversal/node_iterator.rs` 2 (4 lines); `git grep -n 'fn detach_with_hook' HEAD -- crates` → 0 (control: `git grep -c remove_child_at HEAD -- crates/core/elidex-ecs/src/dom/tree/mutation.rs` → 3) | §15's first paragraph |

**Not changed by R3.3**: the six sites and the edit (§0.1, §4.1); every cell, its expected and predicted values
(W7b's boundaries are on `p` and its removal takes one child of `p` with its few descendants, so the snapshot cut does not reach it); the mutants; F-1; §9; §10;
R-1 and OQ-3. No cell is added for the snapshot cut (PM 1557 places the wide live-range cell in L3's regression-test
PR).
