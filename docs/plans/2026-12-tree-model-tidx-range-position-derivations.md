# Tree model tidx — Range's position and length derivations count one uncapped tree-child list (per-PR plan-memo)

**Status.** Draft R1 (2026-12-03). The architect's structural review PASSED at `13c4d111` (r1,
`handoff/architect/reviews/2026-12-tree-model-tidx-range-position-derivations.md-13c4d111.md`). R1 applies PM 1386
(scope, OQ-1 / OQ-2) and answers that review's four plan-review items (§0.2 rows 2 and 10, §2 CAP × LIVE, §11 R-1,
§11 Q-S1). Next: `/elidex-plan-review`. `tidx` is a provisional slice name (PM 1384).

Slice **`tidx`** of the umbrella
[2026-11-tree-model-shadow-root-is-a-root-umbrella.md](2026-11-tree-model-shadow-root-is-a-root-umbrella.md)
(ratified, PR #648). Added by **PM 1384** (2026-12-03), ordered **before `ta`**: tp → tsel → tq → **tidx** → ta.
Census: [2026-11-tree-model-census.md](2026-11-tree-model-census.md) (C-3). Format precedent: the `tq` plan
([2026-11-tree-model-tq-range-contained-walk.md](2026-11-tree-model-tq-range-contained-walk.md), #660; code #670
`398df797`). Base: `origin/main` `4b2c3e7c` (2026-12-03); every code fact below was read there. **No cargo command
was run for this memo** (machine-wide CI queue): each "today" value is a reading of the code, marked *predicted*, and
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
changes, the cells and the mutants.

## §0. Scope

### §0.1 In scope

One fact, for every read in Range and Selection that converts between a child and an offset: **the list is
`EcsDom::child_list_uncapped`** (`crates/core/elidex-ecs/src/dom/tree/navigation.rs:348-362`: the stored children
without `ShadowRoot` entities, no sibling cap, a `visited` set against a cyclic chain). No new `EcsDom` accessor.

| # | Site at `4b2c3e7c` | Base | `tidx` |
|---|---|---|---|
| 1 | `child_index_in_ancestor` (`crates/dom/elidex-dom-api/src/range/mod.rs:452-473`), the index step of `compare_points` (`:411-446`) | climbs by `get_parent` (`:455`), then counts **stored** siblings with `get_first_child` / `get_next_sibling` (`:461`, `:467`): a shadow root stored before the child is counted | the climb is unchanged (`ta` / `tr`); the count is `child_index(ancestor, current, dom)` (row 2), so the function keeps one job, the climb |
| 2 | `child_index` (`range/mod.rs:384-388`) | `children_iter(parent).position(..).unwrap_or(0)`: tree children, capped at `MAX_ANCESTOR_DEPTH` (10,000, `crates/core/elidex-ecs/src/dom/mod.rs:52`) | `child_list_uncapped(parent)`, same `position(..).unwrap_or(0)` |
| 3 | `node_length`, non-CharacterData branch (`range/mod.rs:406`) | `children_iter(node).count()`: capped | `child_list_uncapped(node).len()` |
| 4 | the same-container child span of `to_string`, `delete_contents`, `extract_contents` (`crates/dom/elidex-dom-api/src/range/mutation.rs:30-31`, `:190-192`, `:337-339`) | `children_iter(start).collect()`, then `children[start_offset..end_offset.min(len)]`: capped list, the end clamped, the start not | one private helper `children_between_offsets` (NEW: tidx) in `range/mod.rs`: `child_list_uncapped(container)`, both offsets clamped to the list (`end.min(len)`, then `start.min(end)`), returns the span |
| 5 | `insert_node`'s reference child (`range/mutation.rs:450-451`) | `children_iter(start).collect()`, `children.get(start_offset)`: capped | `child_list_uncapped(start_container).get(start_offset)` |
| 6 | `node_fully_contained` (`crates/dom/elidex-dom-api/src/selection.rs:825-828`), the index of `Selection.containsNode` | `children_iter(parent).collect()`, `position(..)`, `false` when not found: capped | `child_list_uncapped(parent)`, same `position` / `false` |

Rows 1-3 are the three derivations PM 1384 names. Rows 4-6 are the rest of the same population, found by measuring
it (§5.2); rows 4-5 are required for rows 2-3 to be safe (§11 P-1). **PM 1386** (2026-12-03) approved them as scope:
the same-container span helper with both offsets clamped, replacing the three spans of `range/mutation.rs` (row 4),
`insert_node`'s reference child (row 5) and Selection's `node_fully_contained` (row 6), all reading the uncapped
list (§12 OQ-1, resolved).

Plus two doc comments, so no comment keeps reading true over a different list: the three functions' own comments
(they cite WHATWG DOM §1.1 *index*, §4.2 *length*, §5.2 *position* and name the one list), and the root-clause
bullet of `contained_top_level_nodes` (`range/mutation.rs:84-94`), whose last clause says the exclusion of
shadow-start candidates rests on `child_index_in_ancestor` counting the stored shadow root "so this holds only until
that slot changes the count". `tidx` is that change; §4.3 shows the exclusion does not rest on that count, and the
clause is rewritten to name what it does rest on. Plus the cells of §7. Nothing else.

### §0.2 Out of scope (and whose it is)

| # | Not changed by `tidx` | Receiver |
|---|---|---|
| 1 | `tree_order_cmp`'s `sibling_order` stops after 100,000 steps and answers "after" (`crates/core/elidex-ecs/src/dom/tree/walkers.rs:308-324`, the cut at `:318`); `compare_points` reaches it for two containers neither of which is an ancestor of the other (`range/mod.rs:441`), so past 100,000 siblings it can misorder two boundary points | `#11-tree-order-sibling-order-step-cap` (ledger `project_open-defer-slots.md:1869`, registered 2026-12-03; its text names `sibling_order`'s 100,000-step cut and, among what it reaches, `compare_points`' neither-ancestor branch). It is a different cap from `#11-index-in-parent-sibling-cap`'s (ledger `:1868`; `MAX_ANCESTOR_DEPTH` at `navigation.rs:138`), as that slot's text records |
| 2 | Removing or inserting a child that has more than 10,000 preceding siblings fires no `MutationEvent` (`index_in_parent` returns `None`, `navigation.rs:125-144`; the fire sites skip, `crates/core/elidex-ecs/src/dom/tree/mutation.rs:127`, `:198`), so a live range's offsets are not adjusted. **With `tidx` this turns a visible failure into a silent result**: base refuses a script-set offset past 10,000 with `IndexSizeError` (the capped length at `range_proto.rs:511`), so script cannot set a boundary behind such a child (a boundary can only drift there, F-1). From `tidx` the offset is valid, and when a child that lies past the 10,000th sibling and before the boundary is removed or inserted, the range keeps its old offset and designates the child one position away, with no error. Derived from the code, not executed: 10,005 children, range `(p, 10003)`-`(p, 10004)`, remove the child at index 10,001 → the range still reads `(p, 10003)`-`(p, 10004)`; the adjusted range is `(p, 10002)`-`(p, 10003)`. It is not the first wrong answer at this width: base answers `selectNodeContents`' end as 10,000 and a late child's index as 0 (§0.3 item 2) | `#11-live-range-bridge-wide-sibling-index` (ledger `:1036`, which carries this consequence as a PM 1371 (c) candidate, 2026-12-03). `tidx` makes the Range reads total on a stale offset (row 4's clamp, cell W8); it does not restore the right offset, and no cell pins the shifted range (the value is that slot's defect, not a contract). §2 CAP × LIVE states the pair |
| 3 | The upward step: `get_parent` climbs from a shadow root to its host, in `child_index_in_ancestor` (`range/mod.rs:455`), in `is_ancestor_or_self` (the two tests of `compare_points`, `:428`, `:435`), in `next_in_preorder_global` (`:495`) and in the setters' `get_parent(node)` (`range/boundary.rs:76`, `:84`, `:92`, `:100`: `setStartAfter(shadowRoot)` takes the host as the parent) | `ta` (the climb is re-typed, `Flip::Tr` (NEW: `ta`)), then `tr` (flipped); the null-parent step of the setters: RC-1b (ruling Q-3) |
| 4 | `EcsDom::index_in_parent`'s own cap | `#11-index-in-parent-sibling-cap`. `tidx` does not touch it: none of the six sites calls it (`git grep -n -P '\bindex_in_parent\(' 4b2c3e7c -- crates/dom/elidex-dom-api/src/range crates/dom/elidex-dom-api/src/selection.rs` → 0; control: the same pattern over `crates/core/elidex-ecs/src/dom/tree/mutation.rs` → 4), it is elidex-ecs's event index with its own population (`git grep -c 'index_in_parent(' 4b2c3e7c -- crates`, summed → 15 lines, the ledger's count, verified 2026-12-03), and its remedy (uncap, or a distinguishable error) changes the `MutationEvent` contract, which is that slot's design |
| 5 | The depth caps on the same path: `is_ancestor`, `ancestor_chain` and `find_tree_root` stop after `MAX_ANCESTOR_DEPTH` ancestors | **facet proposed to the PM (L3, 2026-12-03)** for `#11-capped-walker-deep-element-processing` (the depth-and-breadth bounding rule); not registered. Read 2026-12-03 (ledger `:1037`): the slot's text names `for_each_shadow_inclusive_descendant` and its callers, `find_tree_root_composed`, and `find_tree_root` only as the climb of Selection's `root_is_document` (its tsel amendment). It names neither `is_ancestor` nor `ancestor_chain`, nor Range's `find_tree_root` gates (§12 Q-S2, answered) |
| 6 | The direction `Selection.extend` records for a focus in another tree: `direction_between` runs before the root test (`selection.rs:465`, `:467`) and its result is stored (`:484`) | facet (g) of `#11-selection-api-algorithm-conformance` (ledger `:1797`, "Facet (g) (2026-12-03, PM 1386 OQ-2; L3 draft)": `extend`'s cross-root direction; its trigger is `tidx`'s landing or a PR touching Selection direction). Not `tidx`'s: the value is undefined by the spec (§0.3 item 3) |
| 7 | `insert_node`'s step-13 offset (`range/mutation.rs:573-577`) and the fragment's child list (`:468`) | already on `child_list_uncapped`; unchanged. RC-1a rewrites `insert_node` |
| 8 | Replacing the walk and its `compare_points` filter by the index partition; reversed / cross-tree input before the first write | RC-1a (ruling Q-1 item 2) |
| 9 | The renaming of these reads into the program's one child set | `tc` (umbrella §1.3) |
| 10 | Which entities the list holds. `child_list_uncapped` leaves out `ShadowRoot` entities only, so the anonymous table entities the table fixup puts into the DOM tree and the generated-content Text entities the style pass puts there are counted in Range's index and length, at base and from `tidx` alike. "One tree-child list" in this memo is the list every DOM read shares; it is the author's child list only after the receiver's exit | `#11-render-constructs-in-dom-tree` (ledger `:2006`, registered 2026-12-03, PM 1383; exit: "no path creates, enumerates or moves a render-only entity as an ordinary DOM node"). The insertion sites are that slot's (not re-read for this memo) |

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
   child past the cap).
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

   All lines choose A, so it is decided here, not asked. Reach, measured in §5.1: one caller, `Selection.extend`
   (§0.2 row 6). The value is pinned as a property (it no longer depends on where the shadow root is stored, cell
   X1), not as a number.

Every observable API these reach is listed in §3.1.

## §1. Shape and verdict

One PR: three functions and one private helper in `range/mod.rs` (502 lines), four call sites and one doc comment
in `range/mutation.rs` (608), one line in `selection.rs` (842); unit cells in a new file; VM cells in a new file. No
`vm/host/` code, no elidex-ecs code, no component, no new type.

It meets the edge-dense trigger (CLAUDE.md *Edge-dense work*): CHILD × ORD, CHILD × RANGE, CAP × OFFSET and
CAP × LIVE of §2 intersect in the six sites. So `/elidex-plan-review` runs on this memo before the code, and the
slice is then a terminal unit (one PR, not split further), as `tq` was.

## §2. Coupled invariants of this slice

The matrix is umbrella §2. `tidx` takes the Range half of two of its rows and adds two pairs the umbrella does not
have (the cap axis; the umbrella holds the cap fixed, §7.1 `#11-live-range-bridge-wide-sibling-index`).

| Pair | Intersection in `tidx` |
|---|---|
| CHILD × ORD (umbrella §2: "the index counts tree children only (D13 (a))", owner `tc`) | the Range and Selection indices count tree children from `tidx`; the umbrella's `tc` cell ("index of a host's children with a shadow root attached before and after them") is delivered for Range here (cells H1-H8 on three stored shapes), and `tc` keeps it for the rest of the child side |
| CHILD × RANGE (umbrella §2; `tq` took the walk) | `compare_points`' index step joins the walk on tree children; the climb halves (`is_ancestor_or_self`, `get_parent`) stay `tr`'s, so a pair across a shadow boundary is still reached (§0.3 item 3) |
| IDX × LEN × SPAN (new; "CAP × OFFSET" in §1) | an offset is valid iff `offset ≤ node_length`; `child_index + 1` must be ≤ `node_length`; the child at an offset must be `list[offset]`. All three hold only if the three reads use one list. Base breaks it past 10,000 children (length 10,000, a late child's index 0, `compare_points`' count uncapped) and on a host (the comparison's index against the others) |
| CAP × LIVE (new) | The coupled pair: *an offset a boundary may hold* (bounded by `node_length`) and *the children whose insert / remove reports an index* (bounded by `index_in_parent`). A live offset is right only if every child before it reports. Base holds the pair at one bound for script-set offsets: both stop at 10,000, and an offset beyond is refused (`IndexSizeError`). `tidx` moves the first to the real length (rank (1): §4.2 *length* has no bound) and leaves the second at 10,000 preceding siblings, so between the two a missed event leaves a live range off by one **silently** (§0.2 row 2: a visible failure becomes a silent result). `tidx` cannot close the pair: the second half is the `MutationEvent` contract (§0.2 row 4). It names the owner (`#11-live-range-bridge-wide-sibling-index`) and keeps the fail-safe direction: every read of rows 4-6 is total on an offset beyond the list (empty span, `None`, `false`); none indexes without a clamp |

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
| SELECTION API §3 Selection interface | `setBaseAndExtent()` steps 1, 5, 7; `extend()` steps 6, 7, 9 | "longer than … length"; "If anchor is before focus"; "If newFocus is before oldAnchor" | `set_base_and_extent` (`selection.rs:515-536`), `extend` (`:452-484`) through `node_length` and `direction_between` (`:777`) | ✗ (`extend` step 9 for a focus in another tree: §0.2 row 6) | yes |

**Lookups** (all `.claude/tools/webref`, 2026-12-03): `dfn dom position` → §5.2 Boundary points
`#concept-range-bp-position`; `body dom concept-range-bp-position` (steps 1-5); `body dom concept-range-bp` (the
"correct boundary point" sentence); `heading dom 5.2` → Boundary points; `dfn dom index` → §1.1 Trees
`#concept-tree-index`; `body dom concept-tree-index`; `body dom concept-tree-child` (child, root, sibling, index);
`dfn dom length` → §4.2 Node tree `#concept-node-length`; `body dom concept-node-length` (steps 1-3); `heading dom
4.2` → Node tree; `heading dom 4.2.2` → Shadow tree; `body dom shadow-trees`; `heading dom 5.6` → Interface Range;
`body dom concept-range-bp-set` (steps 1-4); `body dom dom-range-setstartbefore` (the four setters);
`body dom concept-range-select`; `body dom dom-range-selectnodecontents`; `body dom dom-range-compareboundarypoints`;
`body dom dom-range-comparepoint`; `body dom dom-range-ispointinrange`; `body dom dom-range-intersectsnode`;
`dfn dom contained` (§5.6, as in the `tq` plan); `dfn selection-api containsNode` → §3 Selection interface
`#dom-selection-containsnode`; `body selection-api dom-selection-containsnode` and `body selection-api
dom-selection-extend` (both answered with `# source: ED rendered via spec-generator (2026-12-02)`, so the quotes
carry no raw-cache marker); `coverage-map dom 5.2 dom 5.6 dom 4.2 dom 1.1 dom 4.2.2 selection-api 3` → spec=2,
"ok → single PR scope".

**Breadth**: K=2 specs (DOM, Selection API), M=12 rows. **Split decision**: single PR (a terminal slice).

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
| `Selection.collapse` / `extend` / `setBaseAndExtent` / `selectAllChildren` (`selection.rs:362`, `:452`, `:515`, `:567`) | `node_length`; `direction_between` → `compare_points` | host: the direction, and so which point is the start. wide: the offset bound, the end offset. `extend` with a focus in another tree: declared change 3 |
| `Selection.containsNode` | `node_fully_contained` (row 6) / `intersects_node` | host and wide |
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
    let list = dom.child_list_uncapped(container);
    let end = end.min(list.len());
    let start = start.min(end);
    list[start..end].to_vec()
}
```

The sketch fixes the reads and the two not-found values, not the formatting. `child_index`'s `unwrap_or(0)` is kept
as it is: after `tidx` it is reached only by a `child` that is not a tree child of `parent` (a shadow root, §0.3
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
children), not by the index step. `tidx` does not touch `tree_order_cmp`. The rewritten clause names that
(`tree_order_cmp`, stored order until `ts`; slot `#11-shadow-root-is-a-tree-root`), and cell PS pins it.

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

**No caller depends on the stored count or on the cap.** Per caller class:

| Caller | Same-root gate before the comparison | Reads the changed value as |
|---|---|---|
| the two setters (`boundary.rs:48`, `:63`) | `find_tree_root` equality in the same expression | step 4's before / after |
| `is_point_in_range`, `compare_point`, `intersects_node` | `find_tree_root` at `boundary.rs:159`, `:200`, `:229` | the method's result |
| `Range.compareBoundaryPoints` | `range_proto.rs:727` | the result |
| `isValid()` | `static_range_proto.rs:375` | start ≤ end |
| the *contained* filter | one-root ranges (`tq` plan §4.2, after `tsel`); shadow-start walks: §4.3 | contained or not |
| `direction_between` from `set_base_and_extent` (`selection.rs:529`) | none in the caller; the setters that follow gate each write | the direction, and which point is the start |
| `direction_between` from `extend` (`selection.rs:465`) | **after** the call (`:467`); the direction is stored either way (`:484`) | the one caller that reaches §0.3 item 3 |
| `node_fully_contained` | `root_is_document(node)` (`selection.rs:729`) | contained or not |

A caller that wanted the stored count would have to want a shadow root counted as a child; none does (each compares
a script-supplied offset, which script reads against `childNodes`). The VM host callers of `node_length` use it as
the offset bound only.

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
| `range/mutation.rs:573` | `insert_node` step-13 offset | yes | unchanged, already uncapped (§0.2 row 7) |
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
build by prepending, as `char_data/split_text.rs:519-531` does, which is linear. The Range contents program's own
D13 cell list (`docs/plans/2026-11-range-contents-program.md:1430-1431`: `h.attachShadow`, `h.append(a, b)`, range
`(h, 1)`-`(h, 2)`, `comparePoint` / `isPointInRange` on the exposed index) is delivered by H4 / H5 below.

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

Expected values are spec values (§3, rank (1)) except X1 (a property, §0.3 item 3) and W8 (an elidex definition for
an offset no correct boundary point has: total, empty). None is taken from another implementation.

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
| H8 | H7a's range: `extract_contents` | fragment children `[b]` | S-first: `[a, b]` | S-first |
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
| W9 | range collapsed at `(p, N − 1)` (raw): `insert_node(x)` | `x` is the child at `N − 1`, `z` at `N` | `x` appended after `z` | — |
| X1 | `crates/dom/elidex-dom-api/src/selection_tests.rs` (845 lines; one cell): anchor `(h, 1)`, `extend` to a Text inside `h`'s shadow tree, on S-first and S-last | the recorded direction is the same on both shapes | S-first backward, S-last forward | (property) |

**VM end-to-end (cells E1-E8), `crates/script/elidex-js/src/vm/tests/tests_range_position.rs` (NEW: tidx)**,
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
  `getSelection().selectAllChildren(p); getSelection().containsNode(z)` → true.
- E9, F-1's script verbatim (**written and run first**, §6): `p` with exactly 10,000 Text children,
  `r.setStart(p, 9999); r.setEnd(p, 10000); p.prepend(x); p.prepend(y)` → `r.startOffset === 10001`,
  `r.endOffset === 10002`, `r.toString()` is the last child's text. Predicted at base: the two offsets as stated,
  then a panic inside `toString` that unwinds out of the VM call (§11 Q-S1).

**Cost.** WP is built once per wide test; the build is linear, and `child_list_uncapped` on it is one pass with a
hash insert per child. The unit wide cells are 13 tests (W1-W6 six, W7a three, W7b three, W9 one); the VM has two
(E8, E9). The code PR reports their wall time (debug profile); if E8 or E9 alone exceeds about one second it is
reported to the driver before landing, not dropped. The cost of the edit itself (not of the cells) is measured
separately: §11 R-1, §10 item 7.

**Mutants** (run at the final head only, at most 2 in parallel; each must be red on the cells named):

- M1 `child_index_in_ancestor` back to the stored sibling count → H1a-H8 on S-first, E1-E7.
- M2 `node_length` back to `children_iter(node).count()` → W1, W2, W3, E8.
- M3 `child_index` back to `children_iter` → W4, W5, E8.
- M4 `children_between_offsets` reads `children_iter` → W7a, W7b.
- M5 `children_between_offsets` without the start clamp → W8.
- M6 `node_fully_contained` back to `children_iter` → E8 (`containsNode`).
- M7 `child_index_in_ancestor` counting through `children_iter` (tree children, but capped) → W6.
- M8 `insert_node`'s reference from `children_iter` → W9.

### §7.1 1000-line count at `4b2c3e7c`

`wc -l`: `range/mod.rs` 502, `range/mutation.rs` 608, `range/boundary.rs` 292, `selection.rs` 842,
`range/tests.rs` 678, `selection_tests.rs` 845, VM `tests_range.rs` 572, `tests_selection.rs` 905. None is at 1000.
`range/tests.rs` plus about 30 tests would approach it, and `tests_selection.rs` is at 905, so the cells go in the
two new files (a cohesive unit each: the position and length derivations); `selection_tests.rs` takes X1 only
(about +30). Re-counted on the code PR's base (§10 item 6).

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
- **`tr`**: flips the climbs of §0.2 row 3; from then no cross-boundary pair reaches the index step and §0.3 item 3
  is unreachable.

**Proposed umbrella §5 row** (for #648's slice table, between `tq` and `ta`; a proposal quoted here — this memo
edits no other plan; L3 carries it as an umbrella erratum):

> | **tidx** | **Range's position and length derivations count one uncapped tree-child list** (PM 1384; amends PM 747 Q-2). `child_index_in_ancestor` (the index step of `compare_points`), `child_index` and `node_length`, with the same-container child span, `insert_node`'s reference child and Selection's `node_fully_contained`, all read `EcsDom::child_list_uncapped`; no new accessor; the climbs are untouched (`ta`, `tr`). Declared behaviour changes: boundary comparisons on a shadow host use the tree-child index (D13 (a)); a node with more than 10,000 children has its real length, index and offset span; one spec-undefined cross-root comparison changes value. **Per-PR plan-review: required** (CHILD × ORD, CHILD × RANGE and the cap pairs intersect). | `elidex-dom-api` `range/mod.rs`, `range/mutation.rs`, `selection.rs`; cells in two new test files | closes `#11-range-compare-points-shadow-index` (D13 (a)) | — | tq (same file; no code dependency). `ta` follows it in order; RC-1a (Range contents program) depends on it |

The same erratum would change, in the umbrella: the PM 747 line (`:49`, "amended by PM 1384: RC-1a lands after
`tidx`"), §5.1's order (tq → tidx → ta), the `tc` row's Slot cell and §7.1's row (the closing slice `tc` → `tidx`),
§7.2's Range hand-off, §7.4 ("At `tc`" → "At `tidx`"), and §2 CHILD × ORD's owner for the Range cell.

**Landing items** (proposals for the PM / pmo):

- `#11-range-compare-points-shadow-index`: "closed by `tidx` (<sha>, <date>); PM 1384 amends PM 747 Q-2 / PM 758
  Q-16 (closing slice `tc` → `tidx`)".
- `#11-live-range-bridge-wide-sibling-index`: append the consequence of §0.2 row 2 with the landing sha: "from
  `tidx` (<sha>, <date>) a Range offset past 10,000 is valid where it was an `IndexSizeError`; removing or
  inserting a child past the 10,000th sibling and before the boundary fires no event, so a live range stays off by
  one with no error (silent wrong; derived, not executed). The Range reads are total on such an offset (`tidx` W8);
  the offset itself is this slot's." The slot already carries the pre-landing form of this as a PM 1371 (c)
  candidate (ledger `:1036`, 2026-12-03); the landing item replaces "after tidx lands" by the sha. The (c) mark is
  the PM's.
- `#11-selection-api-algorithm-conformance` facet (g): its trigger "tidx landing" fires at <sha>.
- `#11-capped-walker-deep-element-processing`: the facet of §0.2 row 5 (the three climbs under Range's comparison),
  if the PM registers it; `tidx` does not depend on it.
- F-1 (§6): the executed result of W7b / E9 at base goes to the PM with the PR; the PM decides whether the base
  panic needs a record of its own. `tidx` fixes the path.

## §9. Gate

1. The architect's structural review: PASSED at `13c4d111` (r1). Then `/elidex-plan-review` in full on this memo.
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
2. Red-first, in two steps. (a) W7b and E9 (F-1) are written and run at the PR's base before anything else, and
   the executed result is in the PR body; a result that differs from §6's prediction stops the PR and returns the
   memo to `/elidex-plan-review`. (b) Every other H, W, E and X cell of §7 is run at the base and its result
   recorded beside §7's prediction; a mismatch is reported to the driver before the edit. At the head all are
   green; PS and W6 are green at both.
3. `cargo test -p elidex-dom-api --all-features`, `cargo test -p elidex-js --all-features`: no existing cell changes
   its expectation (§5.3's reading, now measured); then `mise run ci`.
4. M1-M8 each observed red on the cells §7 names, at the final head.
5. The comments: the three functions cite WHATWG DOM §1.1 *index*, §4.2 *length*, §5.2 *position* by the numbers
   webref gives and name `child_list_uncapped` as the one list; `child_index`'s comment says what its 0 means after
   `tidx`; the root-clause bullet of `contained_top_level_nodes` no longer names `child_index_in_ancestor`'s count
   (§4.3).
6. The anchors of this memo and §7.1's counts are re-measured on the code PR's base; a file that would cross 1000
   gets its cells in a new file.
7. Cost, in the PR body: the wall time of the wide cells (unit, E8, E9; debug profile), and the measurement of
   §11 R-1 (one cross-container `deleteContents` over a 5,000-child parent, base and head, with its command,
   profile, `rustc --version` and the three runs of each side). If R-1's threshold is exceeded, the numbers go to
   the PM before landing and the PR carries no optimisation of its own.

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
- **P-2 (the stale-offset clamp).** With §0.2 row 2 open, a live offset can exceed the uncapped list too, so the
  span clamps its start as well as its end (base clamps only the end). This completes an existing clamp; it is not
  the validation RC-1a owes (ruling item 2 (ii)), and RC-1a deletes the helper.
- **P-3 (the comment in `mutation.rs`).** It attributes the shadow-start exclusion to the count `tidx` changes.
  Read against the code, the exclusion is `tree_order_cmp`'s (§4.3). The comment is corrected, and PS pins it.
- **F-1** (§6): a predicted panic at base, not run. The code PR runs it first (W7b, E9) and a differing result
  returns the memo to plan-review.
- **R-1 (cost; not measured).** `child_list_uncapped` allocates a `Vec` and a `HashSet` per call; base's reads
  allocate nothing. A setter pays it once or twice per call. The *contained* filter pays it twice per candidate, so
  a cross-container `deleteContents` over a parent with n contained children goes from n²-pointer-steps to
  n²-hash-inserts. It is transitional (RC-1a deletes the filter; `tc` can give the one set a non-allocating
  uncapped iterator), and PM 1384 excludes a new accessor here. The measurement (DoD: §10 item 7):
  - **What**: the wall time of one `Range::delete_contents` whose range is `(p, 0)`-`(body, i)` with `i` the index
    after `p`, `p` holding 5,000 Text children (every child of `p` is a candidate of the *contained* filter and is
    compared through `child_index(p, _)`); the tree build is outside the timed region.
  - **Where**: `elidex-dom-api`, a scratch test beside the cells that prints the elapsed time, run alone (no other
    cargo job, no review fan-out) in the release profile, three runs at the PR's base and three at its head, the
    median of each compared. The scratch test is not committed: it asserts nothing, and the path it times is
    deleted by RC-1a.
  - **Threshold**: head median > 2 × base median, **or** head median > 250 ms. Expectation, unmeasured: likely
    exceeded (about 25 million hash inserts and 5,000 list allocations at the head, against pointer steps at base).
  - **If exceeded**: the driver reports both medians and the six runs to the PM before landing. The code PR does
    not optimise on its own (no cache, no new accessor, no change to the filter, no lowering of n): a remedy is a
    scope change (PM 1384 excludes an accessor) and is the PM's to decide, with the choices the memo can see
    being: land as measured because RC-1a deletes the filter; order RC-1a directly behind `tidx`; or bring `tc`'s
    non-allocating iterator forward.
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
  `#11-selection-api-algorithm-conformance` (registered; ledger `:1797`).
- **Q-S1: answered** in §11 (a panic unwinds out of the VM and ends the content thread; two residues named there).
- **Q-S2: answered.** The slot's text does not name `is_ancestor` or `ancestor_chain`, and names `find_tree_root`
  only for Selection's `root_is_document` (§0.2 row 5). A facet is proposed to the PM (L3, 2026-12-03); the PM
  decides the registration.
- Open for the PM: the (c) mark on `#11-live-range-bridge-wide-sibling-index` (§8), the facet of §0.2 row 5, and
  F-1's record once executed.
- No lens split is open: §0.3 item 3 and P-1 were decided with every line on one side.
